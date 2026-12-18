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

/// A value on its way to the trainer; `write`: its number on the sheet, none for a press.
pub(super) struct Write {
    index: usize,
    key: String,
    value: f64,
    write: Option<u32>,
}

enum Answer {
    Taken,
    Refused(Failure),
    /// Not sent: its parent's activation was refused meanwhile.
    Dropped,
}

/// By cheat: what a value key's next press puts back (`Runs::value_key`), as its last write taken left it and as each of
/// its writes not yet answered would: one refused or dropped leaves it as it was.
#[derive(Default)]
pub(super) struct Memory(HashMap<usize, Kept>);

#[derive(Default)]
struct Kept {
    taken: Option<f64>,
    pending: Vec<(u32, Option<f64>)>,
}

impl Memory {
    fn get(&self, index: usize) -> Option<f64> {
        let kept = self.0.get(&index)?;
        kept.pending.last().map_or(kept.taken, |&(_, value)| value)
    }

    fn forget(&mut self, index: usize) {
        self.0.remove(&index);
    }

    fn keep(&mut self, index: usize, write: u32, value: Option<f64>) {
        self.0.entry(index).or_default().pending.push((write, value));
    }

    fn answered(&mut self, index: usize, write: u32, taken: bool) {
        let Some(kept) = self.0.get_mut(&index) else { return };
        let Some(at) = kept.pending.iter().position(|&(id, _)| id == write) else { return };
        let (_, value) = kept.pending.remove(at);
        if taken {
            kept.taken = value;
        }
    }
}

/// Sends a run's values one by one, each answered before the next goes: a child's after its parent's, and the answers
/// in the order sent. Dropping the task drops what waits.
pub(super) fn writer(session: Arc<dyn Session>, cx: &mut Context<Runs>) -> (UnboundedSender<Write>, Task<()>) {
    let (writes, mut queued) = mpsc::unbounded::<Write>();
    let task = cx.spawn(async move |runs, cx| {
        while let Some(Write { index, key, value, write }) = queued.next().await {
            let Ok(sendable) = runs.update(cx, |runs, cx| runs.sendable(index, value, cx)) else { return };
            let answer = match sendable {
                false => Answer::Dropped,
                true => session.set(&key, value).await.map_or_else(
                    |e| {
                        log::warn!("{key} = {value}: {e:#}");
                        Answer::Refused(e)
                    },
                    |()| Answer::Taken,
                ),
            };
            if runs.update(cx, |runs, cx| runs.answered(index, value, write, answer, cx)).is_err() {
                return;
            }
        }
    });
    (writes, task)
}

impl Runs {
    /// Sets a live cheat and sends it, unless it waits for its parent. One that sets nothing (no `key`) takes it at once.
    pub fn set(&mut self, index: usize, value: f64, cx: &mut Context<Self>) {
        if let Play::Live { memory, .. } = &mut self.play {
            memory.forget(index);
        }
        self.put(index, value, cx);
    }

    /// A value key's press (`Sheet::value_key`): the value it leaves is kept for its next press, unless a set comes between.
    pub fn value_key(&mut self, index: usize, to: f64, cx: &mut Context<Self>) {
        let Play::Live { game, memory, .. } = &self.play else { return };
        let sheet = self.trainers.read(cx).sheet(game);
        let Some((next, after)) = sheet.and_then(|sheet| sheet.value_key(index, to, memory.get(index))) else { return };
        // Kept before it is sent: a cheat that sets nothing is answered at once.
        let Some(write) = self.trainers.update(cx, |trainers, cx| trainers.set(game, index, next, cx)) else { return };
        if let Play::Live { memory, .. } = &mut self.play {
            memory.keep(index, write, after);
        }
        self.sent(index, next, write, cx);
    }

    /// `set` itself.
    fn put(&mut self, index: usize, value: f64, cx: &mut Context<Self>) {
        let Some(game) = self.live().cloned() else { return };
        if let Some(write) = self.trainers.update(cx, |trainers, cx| trainers.set(&game, index, value, cx)) {
            self.sent(index, value, write, cx);
        }
    }

    /// Sends a value the sheet has taken as `write`.
    fn sent(&mut self, index: usize, value: f64, write: u32, cx: &mut Context<Self>) {
        if !self.send(index, value, Some(write), cx) {
            self.answered(index, value, Some(write), Answer::Taken, cx);
        }
    }

    /// A hotkey slot of a live cheat.
    pub fn step(&mut self, index: usize, slot: usize, cx: &mut Context<Self>) {
        let Some(game) = self.live() else { return };
        match self.trainers.read(cx).sheet(game).and_then(|sheet| sheet.step(index, slot)) {
            Some(Step::Press) => self.press(index, cx),
            Some(Step::Set(next)) => self.set(index, next, cx),
            None => {}
        }
    }

    /// A live button cheat's press: sent, kept nowhere.
    pub fn press(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(game) = self.live() else { return };
        let sheet = self.trainers.read(cx).sheet(game).filter(|sheet| sheet.ready(index));
        if let Some(pressed) = sheet.map(|sheet| sheet.cheats()[index].args.pressed) {
            self.send(index, pressed, None, cx);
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
        // A cheat already at rest is not set again, and forgets too.
        if let Play::Live { memory, .. } = &mut self.play {
            *memory = Memory::default();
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
    fn send(&self, index: usize, value: f64, write: Option<u32>, cx: &mut Context<Self>) -> bool {
        let Play::Live { game, writes, .. } = &self.play else { return false };
        let Some(key) = self.trainers.read(cx).sheet(game).and_then(|sheet| sheet.cheats()[index].key.clone()) else { return false };
        // Gone only with the run.
        let _ = writes.unbounded_send(Write { index, key, value, write });
        true
    }

    fn sendable(&self, index: usize, value: f64, cx: &Context<Self>) -> bool {
        let sheet = self.live().and_then(|game| self.trainers.read(cx).sheet(game));
        sheet.is_some_and(|sheet| sheet.sendable(index, value))
    }

    /// The trainer's answer to a value of the live run.
    fn answered(&mut self, index: usize, sent: f64, write: Option<u32>, answer: Answer, cx: &mut Context<Self>) {
        let Some(game) = self.live().cloned() else { return };
        let taken = matches!(answer, Answer::Taken);
        if let Some(write) = write {
            self.trainers.update(cx, |trainers, cx| trainers.answered(&game, index, write, sent, taken, cx));
        }
        let Play::Live { refused, readout, memory, .. } = &mut self.play else { return };
        if let Some(write) = write {
            memory.answered(index, write, taken);
        }
        let changed = match answer {
            Answer::Taken => {
                if let Some(readout) = readout {
                    readout.update(cx, |readout, cx| readout.taken(index, cx));
                }
                refused.remove(&index).is_some()
            }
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

#[cfg(test)]
mod tests {
    use super::Memory;

    #[test]
    fn a_write_not_taken_leaves_the_memory_as_its_last_taken_one_left_it() {
        let mut memory = Memory::default();
        memory.keep(0, 1, Some(5.));
        memory.answered(0, 1, true);
        memory.keep(0, 2, None);
        memory.answered(0, 2, false);
        assert_eq!(memory.get(0), Some(5.), "a refused way back keeps the value it would have put back");
        memory.keep(0, 3, None);
        memory.keep(0, 4, Some(2.));
        assert_eq!(memory.get(0), Some(2.), "a press reads what the one before it left, answered or not");
        memory.answered(0, 3, false);
        memory.answered(0, 4, false);
        assert_eq!(memory.get(0), Some(5.), "a burst refused whole leaves nothing of it");
        memory.keep(0, 5, Some(7.));
        memory.forget(0);
        memory.answered(0, 5, true);
        assert_eq!(memory.get(0), None, "a set in between forgets it for good");
    }
}
