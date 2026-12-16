//! The game's own values of a live run's number and list rows: what the trainer reports by itself, and for one-time rows
//! what its session reads, asked once a second only while a lease is held. Shown only: they never reach the sheet's values.

use std::{
    collections::HashMap,
    rc::{Rc, Weak},
    sync::Arc,
    time::Duration,
};

use client::{library::GameId, trainer::Sheet};
use gpui_kit::{Context, Entity, SharedString, Task};
use model::{Failure, FailureKind, Kind, Session};

use super::{Play, Runs};
use crate::ui::text::number;

const EVERY: Duration = Duration::from_secs(1);
// A trainer reports a burst (a 0, then the value): drawn once it is over.
const BURST: Duration = Duration::from_millis(150);

impl Runs {
    /// The game's values while `game`'s run is live and its trainer has number or list rows.
    pub fn readout(&self, game: &GameId) -> Option<&Entity<Readout>> {
        match &self.play {
            Play::Live { game: live, readout, .. } if live == game => readout.as_ref(),
            _ => None,
        }
    }
}

/// Wants the values read while held.
pub struct ReadLease {
    _held: Rc<()>,
}

/// A value and its print, made once.
struct Shown {
    value: f64,
    text: SharedString,
}

impl Shown {
    fn new(value: f64) -> Self {
        Self { value, text: number(value).into() }
    }
}

pub struct Readout {
    session: Arc<dyn Session>,
    /// The one-time rows read, by cheat index, and the keys asked, in the same order.
    rows: Vec<usize>,
    keys: Vec<String>,
    /// The number and list rows a key's report shows on.
    reported_on: HashMap<String, Vec<usize>>,
    /// By cheat index; a report wins over a read.
    read: HashMap<usize, Shown>,
    reported: HashMap<usize, Shown>,
    /// Reports of the burst under way, by key.
    pending: HashMap<String, f64>,
    /// Every holder shares one: asking stops once the last lets go.
    lease: Weak<()>,
    asking: bool,
    /// The trainer cannot read values: asked no more this run.
    unsupported: bool,
    _asks: Task<()>,
    burst: Option<Task<()>>,
}

impl Readout {
    /// `None` for a sheet with no number or list row that sets a variable.
    pub fn of(sheet: &Sheet, session: Arc<dyn Session>) -> Option<Self> {
        let (mut rows, mut keys, mut reported_on) = (Vec::new(), Vec::new(), HashMap::<String, Vec<usize>>::new());
        // A list the trainer fills by itself (Phasmophobia's ghost type) is reported too.
        for (at, cheat) in sheet.cheats().iter().enumerate().filter(|(_, cheat)| matches!(cheat.kind, Kind::Number | Kind::Selection)) {
            let Some(key) = &cheat.key else { continue };
            if cheat.kind == Kind::Number && cheat.args.once {
                rows.push(at);
                keys.push(key.clone());
            }
            reported_on.entry(key.clone()).or_default().push(at);
        }
        (!reported_on.is_empty()).then(|| Self {
            session,
            rows,
            keys,
            reported_on,
            read: HashMap::new(),
            reported: HashMap::new(),
            pending: HashMap::new(),
            lease: Weak::new(),
            asking: false,
            unsupported: false,
            _asks: Task::ready(()),
            burst: None,
        })
    }

    /// The game's value of the cheat at `index`, printed, as last reported or, while held, read.
    pub fn text(&self, index: usize) -> Option<SharedString> {
        self.shown(index).map(|shown| shown.text.clone())
    }

    /// The game's value of the cheat at `index`, as `text` prints it.
    pub fn value(&self, index: usize) -> Option<f64> {
        self.shown(index).map(|shown| shown.value)
    }

    fn shown(&self, index: usize) -> Option<&Shown> {
        let read = || self.read.get(&index).filter(|_| self.held());
        self.reported.get(&index).or_else(read)
    }

    pub fn lease(&mut self, cx: &mut Context<Self>) -> ReadLease {
        let held = self.lease.upgrade().unwrap_or_else(|| {
            let held = Rc::new(());
            self.lease = Rc::downgrade(&held);
            held
        });
        if !self.asking && !self.unsupported && !self.keys.is_empty() {
            self.ask(cx);
        }
        ReadLease { _held: held }
    }

    /// The trainer set `key` by itself; drawn when its burst is over.
    pub fn reported(&mut self, key: String, value: f64, cx: &mut Context<Self>) {
        if !self.reported_on.contains_key(&key) {
            return;
        }
        self.pending.insert(key, value);
        if self.burst.is_none() {
            self.burst = Some(cx.spawn(async move |readout, cx| {
                cx.background_executor().timer(BURST).await;
                readout.update(cx, |readout, cx| readout.settle(cx)).ok();
            }));
        }
    }

    /// The session took a write of `index`: what the trainer reported of it before is past.
    pub fn taken(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some((key, rows)) = self.reported_on.iter().find(|(_, rows)| rows.contains(&index)) else { return };
        self.pending.remove(key);
        let before = self.reported.len();
        self.reported.retain(|row, _| !rows.contains(row));
        if self.reported.len() != before {
            cx.notify();
        }
    }

    fn settle(&mut self, cx: &mut Context<Self>) {
        self.burst = None;
        let mut changed = false;
        for (key, value) in self.pending.drain() {
            for &index in self.reported_on.get(&key).into_iter().flatten() {
                if self.reported.get(&index).is_none_or(|shown| shown.value != value) {
                    self.reported.insert(index, Shown::new(value));
                    changed = true;
                }
            }
        }
        if changed {
            cx.notify();
        }
    }

    fn held(&self) -> bool {
        self.lease.strong_count() > 0 && !self.unsupported
    }

    /// Reads while held; what was read goes when the asking stops, as nothing keeps it current.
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
            readout.update(cx, |readout, cx| readout.stopped(cx)).ok();
        });
    }

    fn stopped(&mut self, cx: &mut Context<Self>) {
        self.asking = false;
        if !self.read.is_empty() {
            self.read.clear();
            cx.notify();
        }
    }

    /// A failed or skipped read keeps the last values; one the game cannot give now goes. One back after the last
    /// holder let go is past.
    fn answered(&mut self, answer: Result<Vec<Option<f64>>, Failure>, cx: &mut Context<Self>) {
        let read = match answer {
            _ if !self.held() => return,
            Ok(read) => read,
            Err(e) if e.kind == FailureKind::Unsupported => {
                self.unsupported = true;
                return;
            }
            Err(e) => return log::debug!("the game's values: {e}"),
        };
        let values: Vec<(usize, f64)> = self.rows.iter().zip(read).filter_map(|(&index, value)| Some((index, value?))).collect();
        let same = values.len() == self.read.len()
            && values.iter().all(|(index, value)| self.read.get(index).is_some_and(|shown| shown.value == *value));
        if !same {
            self.read = values.into_iter().map(|(index, value)| (index, Shown::new(value))).collect();
            cx.notify();
        }
    }
}
