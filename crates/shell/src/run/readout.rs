//! A run's reports and leased reads drive the display and relative actions, never the sheet's stored values.

use std::{
    collections::HashMap,
    rc::{Rc, Weak},
    sync::Arc,
    time::Duration,
};

use client::{library::GameId, trainer::Sheet};
use gpui_kit::{Context, Entity, SharedString, Task};
use model::{Failure, FailureKind, Kind, Session};

use super::{RunId, Runs};
use crate::ui::text::number;

const EVERY: Duration = Duration::from_secs(1);
// A trainer reports a burst (a 0, then the value): drawn once it is over.
const BURST: Duration = Duration::from_millis(150);

impl Runs {
    /// A relative input cannot wait for the display burst to end.
    pub fn latest(&self, game: &GameId, index: usize, cx: &gpui_kit::App) -> Option<f64> {
        self.report(self.live_id(game, cx)?, index, cx)
    }

    pub(super) fn report(&self, id: RunId, index: usize, cx: &gpui_kit::App) -> Option<f64> {
        let key = self.live_sheet(id, cx)?.cheats().get(index)?.key.as_deref()?;
        self.trainer(id)?.readout.as_ref()?.read(cx).latest(index, key)
    }

    pub fn readout(&self, game: &GameId, cx: &gpui_kit::App) -> Option<&Entity<Readout>> {
        self.selected(game, cx)?.live()?.readout.as_ref()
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

#[derive(Default)]
struct Target {
    rows: Vec<usize>,
    revision: u64,
}

#[derive(Default)]
struct Readings {
    targets: HashMap<String, Target>,
    read: HashMap<usize, Shown>,
    reported: HashMap<usize, Shown>,
    pending: HashMap<String, f64>,
}

pub struct Readout {
    session: Arc<dyn Session>,
    /// The one-time rows read, by cheat index, and the keys asked, in the same order.
    rows: Vec<usize>,
    keys: Vec<String>,
    values: Readings,
    /// Every holder shares one: asking stops once the last lets go.
    lease: Weak<()>,
    asking: bool,
    /// The trainer cannot read values: asked no more this run.
    unsupported: bool,
    _asks: Task<()>,
    burst: Option<Task<()>>,
}

pub struct ReadingsChanged;

impl gpui_kit::EventEmitter<ReadingsChanged> for Readout {}

impl Readout {
    fn changed(cx: &mut Context<Self>) {
        cx.emit(ReadingsChanged);
        cx.notify();
    }

    /// Only one-time number rows need polling; other controls listen for reports.
    pub fn of(sheet: &Sheet, session: Arc<dyn Session>) -> Option<Self> {
        let (mut rows, mut keys, mut values) = (Vec::new(), Vec::new(), Readings::default());
        for (at, cheat) in sheet.cheats().iter().enumerate() {
            if matches!(cheat.kind, Kind::Button | Kind::Unknown) {
                continue;
            }
            let Some(key) = &cheat.key else { continue };
            if cheat.kind == Kind::Number && cheat.args.once {
                rows.push(at);
                keys.push(key.clone());
            }
            values.targets.entry(key.clone()).or_default().rows.push(at);
        }
        (!values.targets.is_empty()).then(|| Self {
            session,
            rows,
            keys,
            values,
            lease: Weak::new(),
            asking: false,
            unsupported: false,
            _asks: Task::ready(()),
            burst: None,
        })
    }

    fn latest(&self, index: usize, key: &str) -> Option<f64> {
        self.values.pending.get(key).copied().or_else(|| self.value(index))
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
        let read = || self.values.read.get(&index).filter(|_| self.held());
        self.values.reported.get(&index).or_else(read)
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
        self.values.report(key, value);
        if self.burst.is_none() && !self.values.pending.is_empty() {
            self.burst = Some(cx.spawn(async move |readout, cx| {
                cx.background_executor().timer(BURST).await;
                _ = readout.update(cx, |readout, cx| {
                    readout.burst = None;
                    if readout.values.settle() {
                        Self::changed(cx);
                    }
                });
            }));
        }
    }

    pub(super) fn revision(&self, key: &str) -> u64 {
        self.values.targets.get(key).map_or(0, |target| target.revision)
    }

    pub(super) fn verdict(&mut self, key: &str, revision: u64, taken: bool, cx: &mut Context<Self>) {
        if self.values.verdict(key, revision, taken) {
            Self::changed(cx);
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
        if !self.values.read.is_empty() {
            self.values.read.clear();
            Self::changed(cx);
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
        let values: Vec<(usize, f64)> =
            self.rows.iter().zip(read).filter_map(|(&index, value)| Some((index, value.filter(|v| v.is_finite())?))).collect();
        let same = values.len() == self.values.read.len()
            && values.iter().all(|(index, value)| self.values.read.get(index).is_some_and(|shown| shown.value == *value));
        if !same {
            self.values.read = values.into_iter().map(|(index, value)| (index, Shown::new(value))).collect();
            Self::changed(cx);
        }
    }
}

impl Readings {
    fn report(&mut self, key: String, value: f64) {
        let Some(target) = self.targets.get_mut(&key) else { return };
        if value.is_finite() {
            target.revision = target.revision.wrapping_add(1);
            self.pending.insert(key, value);
        }
    }

    fn settle(&mut self) -> bool {
        let mut changed = false;
        for (key, value) in self.pending.drain() {
            for &index in &self.targets[&key].rows {
                if self.reported.get(&index).is_none_or(|shown| shown.value != value) {
                    self.reported.insert(index, Shown::new(value));
                    changed = true;
                }
            }
        }
        changed
    }

    /// A report after dispatch may be waiting for its burst or already on screen.
    fn verdict(&mut self, key: &str, revision: u64, taken: bool) -> bool {
        let Some(target) = self.targets.get(key) else { return false };
        if taken && target.revision == revision {
            self.pending.remove(key);
        }
        let discard = taken && (target.revision == revision || self.pending.contains_key(key));
        let mut redraw = false;
        for row in &target.rows {
            redraw |= self.reported.contains_key(row) || self.read.contains_key(row);
            if discard {
                self.reported.remove(row);
            }
            if taken {
                self.read.remove(row);
            }
        }
        redraw
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_write_supersedes_only_reports_from_before_its_dispatch() {
        let mut values = Readings::default();
        values.targets.insert("rate".into(), Target { rows: vec![1, 2], revision: 0 });
        values.report("rate".into(), 1.);
        assert!(values.settle());
        let first = values.targets["rate"].revision;
        values.report("rate".into(), 0.);
        values.report("rate".into(), 0.1);
        assert!(values.verdict("rate", first, true));
        assert!(values.reported.is_empty());
        assert_eq!(values.pending["rate"], 0.1);
        assert!(values.settle());
        assert_eq!(values.reported[&1].value, 0.1);
        assert_eq!(values.reported[&2].value, 0.1);

        let second = values.targets["rate"].revision;
        assert!(values.verdict("rate", second, true));
        assert!(values.reported.is_empty());
        let third = values.targets["rate"].revision;
        values.report("rate".into(), 2.);
        assert!(values.settle());
        assert!(values.verdict("rate", third, true));
        assert_eq!(values.reported[&1].value, 2.);
    }

    #[test]
    fn a_refusal_keeps_the_game_value_and_an_accepted_retry_clears_the_old_burst() {
        let mut values = Readings::default();
        values.targets.entry("coins".into()).or_default().rows.push(0);
        values.read.insert(0, Shown::new(10.));
        values.report("coins".into(), 15.);
        values.report("coins".into(), f64::NAN);
        let retry = values.targets["coins"].revision;
        assert!(values.verdict("coins", retry, false));
        assert_eq!(values.read[&0].value, 10.);
        assert_eq!(values.pending["coins"], 15.);
        assert!(values.verdict("coins", retry, true));
        assert!(values.read.is_empty());
        assert!(!values.settle());
    }
}
