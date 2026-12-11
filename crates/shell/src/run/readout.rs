//! The game's own values of a live run's one-time number rows, asked once a second only while a lease is held. Shown
//! only: they never reach the sheet's values.

use std::{
    collections::HashMap,
    rc::{Rc, Weak},
    sync::Arc,
    time::Duration,
};

use client::{library::GameId, trainer::Sheet};
use gpui_kit::{Context, Entity, Task};
use model::{Failure, FailureKind, Kind, Session};

use super::{Play, Runs};

const EVERY: Duration = Duration::from_secs(1);

impl Runs {
    /// The game's values while `game`'s run is live and its trainer has one-time number rows.
    pub fn readout(&self, game: &GameId) -> Option<&Entity<Readout>> {
        match &self.play {
            Play::Live { game: live, readout, .. } if live == game => readout.as_ref(),
            _ => None,
        }
    }
}

/// Wants the values while held.
pub struct ReadLease {
    _held: Rc<()>,
}

pub struct Readout {
    session: Arc<dyn Session>,
    /// The rows read, by cheat index, and the keys asked, in the same order.
    rows: Vec<usize>,
    keys: Vec<String>,
    /// By cheat index.
    values: HashMap<usize, f64>,
    /// Every holder shares one: asking stops once the last lets go.
    lease: Weak<()>,
    asking: bool,
    /// The trainer cannot read values: asked no more this run.
    unsupported: bool,
    _asks: Task<()>,
}

impl Readout {
    /// `None` for a sheet with no one-time number row.
    pub fn of(sheet: &Sheet, session: Arc<dyn Session>) -> Option<Self> {
        let read = |cheat: &model::Cheat| cheat.kind == Kind::Number && cheat.args.once;
        let (rows, keys): (Vec<usize>, Vec<String>) = sheet
            .cheats()
            .iter()
            .enumerate()
            .filter(|(_, cheat)| read(cheat))
            .filter_map(|(at, cheat)| Some((at, cheat.key.clone()?)))
            .unzip();
        (!rows.is_empty()).then(|| Self {
            session,
            rows,
            keys,
            values: HashMap::new(),
            lease: Weak::new(),
            asking: false,
            unsupported: false,
            _asks: Task::ready(()),
        })
    }

    /// The game's value of the cheat at `index`, as last read.
    pub fn value(&self, index: usize) -> Option<f64> {
        self.values.get(&index).copied()
    }

    pub fn lease(&mut self, cx: &mut Context<Self>) -> ReadLease {
        let held = self.lease.upgrade().unwrap_or_else(|| {
            let held = Rc::new(());
            self.lease = Rc::downgrade(&held);
            held
        });
        if !self.asking && !self.unsupported {
            self.ask(cx);
        }
        ReadLease { _held: held }
    }

    fn held(&self) -> bool {
        self.lease.strong_count() > 0 && !self.unsupported
    }

    fn ask(&mut self, cx: &mut Context<Self>) {
        self.asking = true;
        let (session, keys) = (self.session.clone(), self.keys.clone());
        self._asks = cx.spawn(async move |readout, cx| {
            while let Ok(true) = readout.update(cx, |readout, _| readout.held()) {
                let answer = session.read(&keys).await;
                if readout.update(cx, |readout, cx| readout.answered(answer, cx)).is_err() {
                    return;
                }
                cx.background_executor().timer(EVERY).await;
            }
            readout.update(cx, |readout, _| readout.asking = false).ok();
        });
    }

    /// A failed or skipped read keeps the last values; one the game cannot give now goes.
    fn answered(&mut self, answer: Result<Vec<Option<f64>>, Failure>, cx: &mut Context<Self>) {
        let read = match answer {
            Ok(read) => read,
            Err(e) if e.kind == FailureKind::Unsupported => {
                self.unsupported = true;
                return;
            }
            Err(e) => return log::debug!("the game's values: {e}"),
        };
        let values: HashMap<usize, f64> = self.rows.iter().zip(read).filter_map(|(&index, value)| Some((index, value?))).collect();
        if values != self.values {
            self.values = values;
            cx.notify();
        }
    }
}
