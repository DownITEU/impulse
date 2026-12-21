//! A run of a table: our copy of the user's CE opens the game, loads the table and sets what the sheet's cheats bind.
//! A stop or the drop switches every record off before CE ends: CE ended with a hook on leaves the game patched.

#[cfg(test)]
mod tests;
mod text;

use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use anyhow::{Context, Result};
use blocking::unblock;
use futures::{
    FutureExt, StreamExt,
    future::{self, BoxFuture},
    stream::{self, BoxStream},
};
use model::{Attach, Event, Failure, FailureKind, Live, Process};

use crate::{
    cheat_engine::CheatEngine,
    engine::{Engine, Write},
    index::Index,
    mapping::Binding,
    table::{self, ForCe},
    texts::{CE_CLOSED, SET_REFUSED, UNREACHED, text},
};

type Answer<T> = std::result::Result<T, Failure>;
type Bindings = Arc<HashMap<String, Binding>>;

/// A table's revision with the bindings its sheet was mapped with.
pub struct Runner {
    index: Arc<Index>,
    ce: Arc<CheatEngine>,
    revision: String,
    /// The user trusts its Lua: its start script runs too.
    trusted: bool,
    bindings: Bindings,
}

impl Runner {
    pub fn new(index: Arc<Index>, ce: Arc<CheatEngine>, revision: String, trusted: bool, bindings: HashMap<String, Binding>) -> Self {
        Self { index, ce, revision, trusted, bindings: Arc::new(bindings) }
    }
}

impl model::Runner for Runner {
    /// Our copy of CE and the table's text: no CE fails before the game is looked for.
    fn prepare(&self) -> BoxFuture<'_, Answer<Box<dyn Attach>>> {
        let (index, ce, revision, bindings) = (self.index.clone(), self.ce.clone(), self.revision.clone(), self.bindings.clone());
        let trusted = self.trusted;
        async move {
            let prepared = unblock(move || {
                let folder = ce.copy()?;
                let table = table::for_ce(&index.text(&revision)?, trusted).context(Failure::new(FailureKind::TrainerFailed))?;
                anyhow::Ok((folder, table))
            });
            let (folder, table) = prepared.await.context("table run")?;
            Ok(Box::new(Prepared { folder, table, bindings }) as Box<dyn Attach>)
        }
        .boxed()
    }
}

struct Prepared {
    folder: PathBuf,
    table: ForCe,
    bindings: Bindings,
}

impl Attach for Prepared {
    fn attach(self: Box<Self>, process: Process, _: Option<u32>) -> BoxFuture<'static, Answer<Live>> {
        async move {
            let (session, events) = self.run(process).await.context("table run")?;
            Ok(Live { session: Box::new(session), events })
        }
        .boxed()
    }
}

impl Prepared {
    /// The events end with the game, or fail with CE.
    async fn run(self, game: Process) -> Result<(Session, BoxStream<'static, Event>)> {
        let engine = Engine::start(&self.folder, Some(&game)).await.context(Failure::new(FailureKind::LoadFailed))?;
        engine.open(game.pid).await.context(Failure::new(FailureKind::LoadFailed))?;
        let found = game.clone();
        if !unblock(move || running(&found)).await {
            return Err(anyhow::anyhow!("the game exited as Cheat Engine opened it").context(Failure::new(FailureKind::GameExited)));
        }
        let (ce, watched) = (engine.pid(), game.clone());
        // A start script may switch records on before the load fails or the start is given up.
        let mut loading = Loading(Some(engine));
        let engine = loading.0.as_ref().expect("held until the load ends");
        let loaded = async {
            engine.load(self.table).await.context(Failure::new(FailureKind::TrainerFailed))?;
            unblock(move || agent::exit(&[watched, agent::of(ce).context("Cheat Engine is gone")?])).await
        };
        let result = loaded.await;
        let engine = loading.0.take().expect("held until the load ends");
        let exit = match result {
            Ok(exit) => exit,
            Err(error) => {
                // A retry must not race the previous table switching its records off.
                engine.stop().await.context(Failure::new(FailureKind::Cleanup))?;
                return Err(error);
            }
        };
        let ending = Arc::<AtomicBool>::default();
        let engine = Arc::new(engine);
        // Weak: the events must not keep CE alive past the session.
        let weak = Arc::downgrade(&engine);
        let session = Session { engine, bindings: self.bindings, game: game.clone(), ending: ending.clone() };
        let events = stream::once(exit).filter_map(move |gone| {
            let failed = gone != game && !ending.load(Ordering::SeqCst);
            future::ready(failed.then(|| {
                let code = weak.upgrade().and_then(|engine| engine.exit_code());
                let detail = code.map_or_else(|| "Cheat Engine exited".into(), |code| format!("Cheat Engine exited with code {code:#x}"));
                Event::Failed(Failure { detail, ..Failure::new(FailureKind::TrainerFailed).saying(text(CE_CLOSED)) })
            }))
        });
        Ok((session, events.boxed()))
    }
}

/// CE while a table loads: dropped, it switches every record off.
struct Loading(Option<Engine>);

impl Drop for Loading {
    fn drop(&mut self) {
        let Some(engine) = self.0.take() else { return };
        unblock(move || {
            if let Err(e) = async_io::block_on(engine.stop()) {
                log::warn!("Cheat Engine let go during a load, its records maybe on: {e:#}");
            }
        })
        .detach();
    }
}

struct Session {
    engine: Arc<Engine>,
    bindings: Bindings,
    game: Process,
    /// Set once a stop or the drop starts: CE ending after it is no failure.
    ending: Arc<AtomicBool>,
}

impl Session {
    /// `false`: CE cannot reach the value yet.
    async fn write(&self, binding: &Binding, value: f64) -> Result<bool> {
        let engine = &self.engine;
        match binding {
            Binding::Active(id) => engine.switch(*id, value != 0.).await.map(|()| true),
            Binding::Press(id) => engine.press(*id).await.map(|()| true),
            Binding::Value { record, float: true, .. } => engine.write(*record, Write::Number(value)).await,
            Binding::Value { record, hex, .. } => engine.write(*record, Write::Text(&integer(value, *hex))).await,
            Binding::Choice { record, values } => {
                engine.write(*record, Write::Text(values.get(value as usize).context("no such entry")?)).await
            }
            Binding::Hotkey { record, hotkey } => engine.hotkey(*record, *hotkey).await,
            Binding::Text { .. } => anyhow::bail!("a text is written as text"),
        }
    }

    /// As `set`: what CE answered in the user's words.
    fn answered(reached: Result<bool>) -> Answer<()> {
        let refused = |detail, message| Err(Failure { detail, ..Failure::new(FailureKind::Refused).saying(text(message)) });
        match reached {
            Ok(true) => Ok(()),
            Ok(false) => refused("no address yet".into(), UNREACHED),
            Err(e) => refused(format!("{e:#}"), SET_REFUSED),
        }
    }
}

impl model::Session for Session {
    fn set<'a>(&'a self, key: &'a str, value: f64) -> BoxFuture<'a, Answer<()>> {
        async move { self.write(self.bindings.get(key).context("no such cheat")?, value).await }.map(Self::answered).boxed()
    }

    fn write_text<'a>(&'a self, key: &'a str, typed: &'a str) -> BoxFuture<'a, Answer<()>> {
        async move {
            let Some(&Binding::Text { record, form, size }) = self.bindings.get(key) else {
                return Err(Failure::new(FailureKind::Internal).saying(text(SET_REFUSED)));
            };
            let encoded = text::encoded(typed, form, size)?;
            Self::answered(self.engine.write(record, Write::Text(&encoded)).await)
        }
        .boxed()
    }

    fn stop(&self) -> BoxFuture<'_, Answer<()>> {
        self.ending.store(true, Ordering::SeqCst);
        self.engine.stop().map(|stopped| stopped.map_err(Failure::from)).boxed()
    }

    fn position(&self) -> BoxFuture<'_, Answer<[f64; 3]>> {
        future::ready(Err(Failure::new(FailureKind::Unsupported))).boxed()
    }

    fn teleport(&self, _: [f64; 3], _: &(dyn Fn() -> bool + Sync)) -> BoxFuture<'_, Answer<()>> {
        future::ready(Err(Failure::new(FailureKind::Unsupported))).boxed()
    }

    /// A value's record only; refused while a write or a stop holds CE.
    fn read<'a>(&'a self, keys: &'a [String]) -> BoxFuture<'a, Answer<Vec<Option<f64>>>> {
        async move {
            let record = |key: &String| match self.bindings.get(key) {
                Some(Binding::Value { record, .. }) => Some(*record),
                _ => None,
            };
            let records: Vec<i64> = keys.iter().filter_map(record).collect();
            let values = self.engine.values(&records).await.map_err(Failure::from)?;
            let values = values.ok_or_else(|| Failure::new(FailureKind::Refused))?;
            Ok(keys.iter().map(|key| record(key).and_then(|record| values.get(&record).copied())).collect())
        }
        .boxed()
    }
}

/// The stop, off the dropping thread; after one it ends at once. CE ends with the last `Engine`.
impl Drop for Session {
    fn drop(&mut self) {
        self.ending.store(true, Ordering::SeqCst);
        let (engine, game) = (self.engine.clone(), self.game.clone());
        unblock(move || {
            // A game gone has nothing to switch off.
            if running(&game)
                && let Err(e) = async_io::block_on(engine.stop())
            {
                log::warn!("Cheat Engine let go, its records maybe on: {e:#}");
            }
        })
        .detach();
    }
}

/// Still the process found: its pid goes to another only once it is gone.
fn running(game: &Process) -> bool {
    agent::of(game.pid).is_some_and(|now| now == *game)
}

/// As CE reads the record's value: in hex when it shows hex.
fn integer(value: f64, hex: bool) -> String {
    let value = value.round() as i64;
    match hex {
        true if value < 0 => format!("-{:X}", value.unsigned_abs()),
        true => format!("{value:X}"),
        false => value.to_string(),
    }
}
