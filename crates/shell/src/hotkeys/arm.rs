//! The live run's keys bound through `Input`, and their presses taken to `Runs`.

use std::sync::Arc;

use client::library::GameId;
use futures::{StreamExt, channel::mpsc};
use gpui_kit::{Context, Task};
use model::{Kind, Trigger};

use super::Hotkeys;
use crate::input::{Action, Bound, Owner, Scope};

/// A chord's press for a run (`session`): its cheat and what it does.
pub(super) type Press = (Arc<GameId>, usize, Act);

#[derive(Clone, Copy)]
pub(super) enum Act {
    Step(usize),
    /// A held toggle's down or up.
    Held(bool),
    Value {
        revision: u64,
        id: u64,
    },
}

/// Where the bound chords send, and the task that takes their presses to the run they were bound for.
pub(super) fn presses(cx: &mut Context<Hotkeys>) -> (mpsc::UnboundedSender<Press>, Task<()>) {
    let (presses, mut pressed) = mpsc::unbounded::<Press>();
    let task = cx.spawn(async move |hotkeys, cx| {
        while let Some((session, index, act)) = pressed.next().await {
            let sent = hotkeys.update(cx, |hotkeys, cx| {
                if !hotkeys.session.as_ref().is_some_and(|live| Arc::ptr_eq(live, &session)) {
                    return;
                }
                hotkeys.runs.update(cx, |runs, cx| match act {
                    Act::Step(slot) => runs.step(index, slot, cx),
                    Act::Held(on) => runs.set(index, f64::from(u8::from(on)), cx),
                    Act::Value { revision, id } if revision == hotkeys.revision => runs.value_key(index, id, cx),
                    Act::Value { .. } => {}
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
    /// Binds the live run's hotkeys, or none when no run is live or they are off.
    pub(super) fn arm(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        // A queued value press belongs to its bindings and scope. Held releases belong to the whole run.
        self.revision = self.revision.wrapping_add(1);
        let scope = if self.store.game_only() { Scope::Game } else { Scope::Anywhere };
        let live = self.runs.read(cx).live();
        if self.session.as_deref() != live {
            self.session = live.cloned().map(Arc::new);
        }
        let enabled = live.is_some_and(|game| self.enabled_for(game, cx));
        let session = self.session.clone().filter(|_| enabled);
        let held = session.and_then(|game| Some((self.trainers.read(cx).sheet(&game)?, game)));
        let mut bound = Vec::new();
        if let Some((sheet, game)) = &held {
            let send = |index: usize, act: Act| {
                let (presses, game) = (self.presses.clone(), game.clone());
                Arc::new(move || {
                    let _ = presses.unbounded_send((game.clone(), index, act));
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
                    let action = send(index, Act::Value { revision: self.revision, id: key.id });
                    bound.push(Bound { trigger: Trigger::Chord(chord), scope, hide: key.block, action, release: None });
                }
            }
        }
        self.armed = held.is_some();
        self.input.update(cx, |input, cx| input.bind(Owner::Trainer, bound, cx));
    }
}
