//! Every live run's keys bound through `Input`, and their presses taken to `Runs`.

use std::sync::Arc;

use futures::{StreamExt, channel::mpsc};
use gpui_kit::{Context, Task};
use model::{Kind, Trigger};

use super::Hotkeys;
use crate::{
    input::{Action, Bound, Scope},
    run::RunId,
};

/// A chord's press for `run`, as bound at `revision`: its cheat and what it does.
pub(super) struct Press {
    run: RunId,
    revision: u64,
    index: usize,
    act: Act,
}

#[derive(Clone, Copy)]
enum Act {
    Step(usize),
    /// A held toggle's down or up.
    Held(bool),
    Value(u64),
}

impl Act {
    /// A press belongs to the bindings it was made under: one that waited past a rebind, or past the keys being turned
    /// off, is dropped. A held toggle's up is the exception: it ends the hold it came from, whatever was bound since.
    fn current(self, made: u64, now: u64) -> bool {
        matches!(self, Act::Held(false)) || made == now
    }
}

/// Where the bound chords send, and the task that takes their presses to the run they were bound for.
pub(super) fn presses(cx: &mut Context<Hotkeys>) -> (mpsc::UnboundedSender<Press>, Task<()>) {
    let (presses, mut pressed) = mpsc::unbounded::<Press>();
    let task = cx.spawn(async move |hotkeys, cx| {
        while let Some(Press { run, revision, index, act }) = pressed.next().await {
            let sent = hotkeys.update(cx, |hotkeys, cx| {
                // A run is never reached again once it is gone, a restart of the same sheet included.
                if !act.current(revision, hotkeys.revision) || !hotkeys.runs.read(cx).live_slots().any(|slot| slot.id == run) {
                    return;
                }
                hotkeys.runs.update(cx, |runs, cx| match act {
                    Act::Step(slot) => runs.step(run, index, slot, cx),
                    Act::Held(on) => runs.set(run, index, f64::from(u8::from(on)), cx),
                    Act::Value(id) => runs.value_key(run, index, id, cx),
                });
            });
            if sent.is_err() {
                break;
            }
        }
    });
    (presses, task)
}

impl Hotkeys {
    pub(super) fn arm(&mut self, cx: &mut Context<Self>) {
        self.revision = self.revision.wrapping_add(1);
        self.armed.clear();
        self.follow(cx);
    }

    /// A sibling joining or leaving must not release a key still held on this run.
    pub(super) fn follow(&mut self, cx: &mut Context<Self>) {
        let scope = if self.store.game_only() { Scope::Game } else { Scope::Anywhere };
        let runs = self.runs.read(cx);
        let enabled = runs.live_game().is_some_and(|game| self.enabled_for(game, cx));
        self.armed.retain(|(id, _)| enabled && runs.live_slots().any(|slot| slot.id == *id));
        for (run, sheet) in runs.live_sheets(cx).filter(|_| enabled) {
            if self.armed.iter().any(|(id, _)| *id == run) {
                continue;
            }
            let mut bound = Vec::new();
            let send = |index: usize, act: Act| {
                let (presses, revision) = (self.presses.clone(), self.revision);
                Arc::new(move || {
                    let _ = presses.unbounded_send(Press { run, revision, index, act });
                }) as Action
            };
            for (index, (cheat, slots)) in sheet.cheats().iter().zip(&sheet.hotkeys).enumerate() {
                for (slot, chord) in slots.iter().enumerate() {
                    let Some(chord) = *chord else { continue };
                    let flags = self.store.flags(&sheet.trainer, &cheat.id, slot);
                    // A held toggle is on from its press to its release; any other key steps its cheat.
                    let (action, release) = match cheat.kind == Kind::Toggle && flags.hold {
                        true => (send(index, Act::Held(true)), Some(send(index, Act::Held(false)))),
                        false => (send(index, Act::Step(slot)), None),
                    };
                    bound.push(Bound { trigger: Trigger::Chord(chord), scope, hide: flags.block, action, release });
                }
                for key in &sheet.value_keys[index] {
                    let Some(chord) = key.chord else { continue };
                    let action = send(index, Act::Value(key.id));
                    bound.push(Bound { trigger: Trigger::Chord(chord), scope, hide: key.block, action, release: None });
                }
            }
            self.armed.push((run, bound.into()));
        }
        let bindings = self.armed.iter().map(|(_, keys)| keys.clone());
        self.input.update(cx, |input, cx| input.bind_trainers(bindings, cx));
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_made_before_a_rebind_is_dropped_but_a_release_is_not() {
        for act in [Act::Step(0), Act::Held(true), Act::Value(7)] {
            assert!(act.current(3, 3));
            assert!(!act.current(3, 4));
        }
        assert!(Act::Held(false).current(3, 4));
    }
}
