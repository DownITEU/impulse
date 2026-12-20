//! What a live run sends its trainer: a control's value, a hotkey's, a collection's, one at a time in order; a value
//! refused goes back.

use std::{collections::HashMap, sync::Arc};

use client::{library::GameId, profile::Values, trainer::Step};
use futures::{
    StreamExt,
    channel::mpsc::{self, UnboundedSender},
};
use gpui_kit::{Context, Task};
use model::{Failure, Session};

use super::{Play, RunEvent, Runs};

/// A value on its way to the trainer; `write`: its number on the sheet, none for a press or a text.
pub(super) struct Write {
    index: usize,
    key: String,
    value: Value,
    write: Option<u32>,
}

/// A number, or a text cheat's text: one queue keeps both behind their parents.
pub(super) enum Value {
    Number(f64),
    Text(Arc<str>),
}

enum Answer {
    Taken,
    Refused(Failure),
    /// Not sent: its parent's activation was refused meanwhile.
    Dropped,
}

/// Sends a run's values one by one, each answered before the next goes: a child's after its parent's, and the answers
/// in the order sent. Dropping the task drops what waits.
pub(super) fn writer(session: Arc<dyn Session>, cx: &mut Context<Runs>) -> (UnboundedSender<Write>, Task<()>) {
    let (writes, mut queued) = mpsc::unbounded::<Write>();
    let task = cx.spawn(async move |runs, cx| {
        while let Some(Write { index, key, value, write }) = queued.next().await {
            // Another write ahead of this one may have produced a report since enqueue.
            let Ok((sendable, revision)) = runs.update(cx, |runs, cx| {
                let readout = runs.live().and_then(|game| runs.readout(game));
                (runs.sendable(index, &value, cx), readout.map_or(0, |r| r.read(cx).revision(&key)))
            }) else {
                return;
            };
            let sent = match &value {
                _ if !sendable => None,
                Value::Number(number) => Some(session.set(&key, *number).await),
                Value::Text(text) => Some(session.write_text(&key, text).await),
            };
            let answer = match sent {
                None => Answer::Dropped,
                Some(sent) => sent.map_or_else(
                    |e| {
                        // The user's text stays out of the log.
                        match &value {
                            Value::Number(number) => log::warn!("{key} = {number}: {e:#}"),
                            Value::Text(text) => log::warn!("{key} = a text of {} bytes: {e:#}", text.len()),
                        }
                        Answer::Refused(e)
                    },
                    |()| Answer::Taken,
                ),
            };
            if runs
                .update(cx, |runs, cx| {
                    runs.answered(index, &value, write, answer, Some((&key, revision)), cx);
                })
                .is_err()
            {
                return;
            }
        }
    });
    (writes, task)
}

impl Runs {
    /// Sets a live cheat and sends it, unless it waits for its parent. One that sets nothing (no `key`) takes it at once.
    pub fn set(&mut self, index: usize, value: f64, cx: &mut Context<Self>) {
        let Some(game) = self.live() else { return };
        let Some(write) = self.trainers.update(cx, |trainers, cx| trainers.set(game, index, value, cx)) else { return };
        if !self.send(index, Value::Number(value), Some(write), cx) {
            self.answered(index, &Value::Number(value), Some(write), Answer::Taken, None, cx);
        }
    }

    /// Sends a live text cheat's text, unless it waits for its parent; `RunEvent::Written` once taken.
    pub fn write_text(&mut self, index: usize, text: Arc<str>, cx: &mut Context<Self>) {
        let Some(game) = self.live() else { return };
        let sheet = self.trainers.read(cx).sheet(game).filter(|sheet| sheet.ready(index));
        if sheet.is_some_and(|sheet| sheet.cheats()[index].kind == model::Kind::Text) {
            self.send(index, Value::Text(text), None, cx);
        }
    }

    pub fn value_key(&mut self, index: usize, id: u64, cx: &mut Context<Self>) {
        let Some(game) = self.live() else { return };
        let report = self.latest(game, index, cx);
        if let Some(next) = self.trainers.read(cx).sheet(game).and_then(|sheet| sheet.value_key(index, id, report)) {
            self.set(index, next, cx);
        }
    }

    /// A hotkey slot of a live cheat.
    pub fn step(&mut self, index: usize, slot: usize, cx: &mut Context<Self>) {
        let Some(game) = self.live() else { return };
        let report = self.latest(game, index, cx);
        match self.trainers.read(cx).sheet(game).and_then(|sheet| sheet.step(index, slot, report)) {
            Some(Step::Press) => self.press(index, cx),
            Some(Step::Set(next)) => self.set(index, next, cx),
            None => {}
        }
    }

    /// A live button cheat's press: sent, kept nowhere.
    pub fn press(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(game) = self.live() else { return };
        let sheet = self.trainers.read(cx).sheet(game).filter(|sheet| sheet.ready(index));
        if let Some(pressed) = sheet.filter(|s| s.cheats()[index].kind == model::Kind::Button).map(|s| s.cheats()[index].args.pressed) {
            self.send(index, Value::Number(pressed), None, cx);
            cx.emit(RunEvent::Pressed(index));
        }
    }

    /// Sets the live cheats to `values`, as moving each control would.
    pub fn apply(&mut self, values: &Values, cx: &mut Context<Self>) {
        let Some(game) = self.live() else { return };
        let Some(changes) = self.trainers.read(cx).sheet(game).map(|sheet| sheet.changes(values)) else { return };
        for (index, value) in changes {
            self.set(index, value, cx);
        }
    }

    /// RESET: every live mod at rest; with no run, the kept ones are forgotten.
    pub fn reset(&mut self, game: &GameId, cx: &mut Context<Self>) {
        if !self.is_live(game) {
            return self.trainers.update(cx, |trainers, cx| trainers.forget_kept(game, cx));
        }
        if let Some(rest) = self.trainers.read(cx).sheet(game).map(|sheet| sheet.rest(&sheet.live_values())) {
            self.apply(&rest, cx);
        }
    }

    /// The live game's collection `at`: its mods on, or at rest when all of them are.
    pub fn toggle_collection(&mut self, game: &GameId, at: usize, cx: &mut Context<Self>) {
        if !self.is_live(game) {
            return;
        }
        let trainers = self.trainers.read(cx);
        let (Some(collection), Some(sheet)) = (trainers.trainer_profile(game).collections.get(at), trainers.sheet(game)) else { return };
        let values = if sheet.holds(&collection.mods) { sheet.rest(&collection.mods) } else { collection.mods.clone() };
        self.apply(&values, cx);
    }

    /// Queues the value for the trainer; `false` for a cheat that sets nothing.
    fn send(&self, index: usize, value: Value, write: Option<u32>, cx: &mut Context<Self>) -> bool {
        let Play::Live { game, writes, .. } = &self.play else { return false };
        let Some(key) = self.trainers.read(cx).sheet(game).and_then(|sheet| sheet.cheats()[index].key.clone()) else { return false };
        // Gone only with the run.
        let _ = writes.unbounded_send(Write { index, key, value, write });
        true
    }

    fn sendable(&self, index: usize, value: &Value, cx: &Context<Self>) -> bool {
        let sheet = self.live().and_then(|game| self.trainers.read(cx).sheet(game));
        sheet.is_some_and(|sheet| match value {
            Value::Number(value) => sheet.sendable(index, *value),
            Value::Text(_) => sheet.takes_text(index),
        })
    }

    /// The trainer's answer to a value of the live run.
    fn answered(
        &mut self,
        index: usize,
        sent: &Value,
        write: Option<u32>,
        answer: Answer,
        target: Option<(&str, u64)>,
        cx: &mut Context<Self>,
    ) {
        let Some(game) = self.live().cloned() else { return };
        let taken = matches!(answer, Answer::Taken);
        match (write, sent) {
            (Some(write), &Value::Number(sent)) => {
                self.trainers.update(cx, |trainers, cx| trainers.answered(&game, index, write, sent, taken, cx));
            }
            (_, Value::Text(text)) if taken => cx.emit(RunEvent::Written(index, text.clone())),
            _ => {}
        }
        let Play::Live { refused, readout, .. } = &mut self.play else { return };
        if let (Some(readout), Some((key, revision))) = (readout, target) {
            readout.update(cx, |readout, cx| readout.verdict(key, revision, taken, cx));
        }
        let changed = match answer {
            Answer::Taken => refused.remove(&index).is_some(),
            Answer::Refused(failure) => {
                refused.insert(index, failure);
                true
            }
            Answer::Dropped => false,
        };
        if changed {
            cx.emit(RunEvent::Refusals { rejected: !taken });
            cx.notify();
        }
    }

    /// Why the live run's session refused `index`'s last write, until one is taken.
    pub fn refusal(&self, game: &GameId, index: usize) -> Option<&Failure> {
        self.refusals(game)?.get(&index)
    }

    /// The live run's refused cheats, each until a write of it is taken; `None` while there is none.
    pub fn refusals(&self, game: &GameId) -> Option<&HashMap<usize, Failure>> {
        match &self.play {
            Play::Live { game: live, refused, .. } if live == game && !refused.is_empty() => Some(refused),
            _ => None,
        }
    }

    /// Why `game`'s live run ended by itself, until the next run: its trainer may have left mods on.
    pub fn ended_by_itself(&self, game: &GameId) -> Option<&Failure> {
        match &self.play {
            Play::Failed { game: failed, error, live: true } if failed == game => Some(error),
            _ => None,
        }
    }
}
