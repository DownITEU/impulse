//! Trainer hotkeys: the live run's chords, binding a slot or someone else's hotkey by pressing its keys or buttons, and
//! the saved choices. Both go through the app's one hook (`Input`); a capture hides what it takes from every app.

mod caps;
mod clash;
mod popover;
mod scope;
mod settings;

use std::{cell::Cell, sync::Arc};

use client::{
    bindings::{Choice, Store},
    library::GameId,
    storage::Paths,
    trainer::Sheet,
};
use futures::{
    StreamExt,
    channel::{mpsc, oneshot},
};
use gpui_kit::{App, Context, Entity, FocusHandle, Task, Window};
use i18n::Arg;
use keyhook::{Outcome, Step, Trigger};
use model::{Chord, Ref};
use tweak_ui::widgets::{Toasts, toast};

use crate::{
    input::{Action, Input, Owner, Scope},
    library::{Library, LibraryEvent},
    run::{RunEvent, Runs},
    trainer::{TrainerEvent, Trainers},
    ui::{
        key,
        text::{t, tf},
    },
};

use clash::Conflict;

pub use caps::{caps, slot};
pub use popover::bind_keys;
pub use scope::hotkeys_scope;
pub use settings::HotkeySettings;

#[derive(Clone, PartialEq)]
pub enum Target {
    // An id, not an index: a newer cheat list may arrive meanwhile.
    Slot {
        game: GameId,
        cheat: String,
        slot: usize,
    },
    /// Someone else's hotkey; a `required` one cannot be unbound.
    Key {
        name: &'static str,
        required: bool,
    },
}

struct Capturing {
    target: Target,
    held: Option<Chord>,
    // Dropped unsent when the capture is cancelled.
    asker: oneshot::Sender<Outcome>,
    _steps: Task<()>,
}

pub struct Hotkeys {
    store: Store,
    trainers: Entity<Trainers>,
    runs: Entity<Runs>,
    input: Entity<Input>,
    // Dropping it drops the presses of chords bound before.
    armed: Option<Task<()>>,
    capture: Option<Capturing>,
    // A pressed chord that another hotkey holds, waiting for its answer.
    conflict: Option<Conflict>,
    focus: FocusHandle,
}

impl Hotkeys {
    pub fn new(
        paths: &Paths,
        library: &Entity<Library>,
        trainers: Entity<Trainers>,
        runs: Entity<Runs>,
        input: Entity<Input>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.subscribe(&runs, |hotkeys, _, event: &RunEvent, cx| {
            if event.changes_state() {
                hotkeys.arm(cx);
            }
        })
        .detach();
        cx.subscribe(&trainers, |hotkeys, trainers, event: &TrainerEvent, cx| {
            let game = match event {
                TrainerEvent::Installed(game) => game,
                TrainerEvent::HotkeysSwitched(game) if hotkeys.runs.read(cx).live() == Some(game) => return hotkeys.arm(cx),
                _ => return,
            };
            let slots = trainers.read(cx).sheet(game).map(|sheet| hotkeys.slots(sheet, cx));
            if let Some(slots) = slots {
                trainers.update(cx, |trainers, cx| trainers.bind(game, slots, cx));
            }
            // Its cap may be gone, and with it the click that ends the capture or the question.
            if hotkeys.binding_game() == Some(game) {
                hotkeys.cancel(cx);
            }
        })
        .detach();
        cx.subscribe(library, |hotkeys, _, event: &LibraryEvent, cx| match event {
            LibraryEvent::Opened => hotkeys.cancel(cx),
            LibraryEvent::Deleted(trainer) => hotkeys.store.forget(trainer),
            _ => {}
        })
        .detach();
        // A capture hides keys from every app: it must not outlive the user's attention.
        cx.observe_window_activation(window, |hotkeys, window, cx| {
            if !window.is_window_active() {
                // A question holds the focus: it goes back while there is a window to give it in.
                hotkeys.dismiss(window, cx);
                hotkeys.cancel(cx);
            }
        })
        .detach();
        let focus = cx.focus_handle();
        Self { store: Store::load(paths), trainers, runs, input, armed: None, capture: None, conflict: None, focus }
    }

    /// Each cheat's slots, with the user's choices laid over the source's; defaults held by another owner stay hidden.
    pub fn slots(&self, sheet: &Sheet, cx: &App) -> Vec<Vec<Option<Chord>>> {
        Self::slots_with(&self.store, self.input.read(cx), sheet)
    }

    pub(super) fn slots_with(store: &Store, input: &Input, sheet: &Sheet) -> Vec<Vec<Option<Chord>>> {
        sheet
            .cheats()
            .iter()
            .map(|cheat| {
                store
                    .slots(&sheet.trainer, cheat)
                    .into_iter()
                    .map(|chord| chord.filter(|&chord| !input.taken(Owner::Trainer, chord)))
                    .collect()
            })
            .collect()
    }

    pub fn enabled(&self) -> bool {
        self.store.enabled()
    }

    /// Whether `game`'s hotkeys fire: its own switch, else the app's.
    pub fn enabled_for(&self, game: &GameId, cx: &App) -> bool {
        self.trainers.read(cx).game_profile(game).hotkeys.unwrap_or(self.store.enabled())
    }

    pub fn game_only(&self) -> bool {
        self.store.game_only()
    }

    pub fn is_armed(&self) -> bool {
        self.armed.is_some()
    }

    pub fn capturing(&self) -> Option<&Target> {
        self.capture.as_ref().map(|capture| &capture.target)
    }

    /// What the slot being bound holds so far.
    pub fn held_slot(&self, game: &GameId, cheat: &str, slot: usize) -> Option<Option<Chord>> {
        let capture = self.capture.as_ref()?;
        let bound = matches!(&capture.target, Target::Slot { game: at, cheat: id, slot: on } if at == game && id == cheat && *on == slot);
        bound.then_some(capture.held)
    }

    /// What `target`, being bound, holds so far.
    pub fn held(&self, target: &Target) -> Option<Option<Chord>> {
        self.capture.as_ref().filter(|capture| capture.target == *target).map(|capture| capture.held)
    }

    /// Whether the user has changed any slot from its source's key.
    pub fn customized(&self) -> bool {
        self.store.customized()
    }

    /// Takes back every choice: each slot is its source's key again, in the sheets held and in the live run.
    pub fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dismiss(window, cx);
        self.cancel(cx);
        self.store.reset();
        let mut held: Vec<Ref> = Vec::new();
        for sheet in self.trainers.read(cx).sheets() {
            if !held.contains(&sheet.trainer) {
                held.push(sheet.trainer.clone());
            }
        }
        self.rebound(&held, cx);
    }

    /// `reset` for `game`'s trainer alone.
    pub fn reset_game(&mut self, game: &GameId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(trainer) = self.trainers.read(cx).sheet(game).map(|sheet| sheet.trainer.clone()) else { return };
        self.dismiss(window, cx);
        self.cancel(cx);
        self.store.forget(&trainer);
        self.rebound(&[trainer], cx);
    }

    /// Whether a slot of `game`'s trainer holds a choice of the user's.
    pub fn chose(&self, game: &GameId, cx: &App) -> bool {
        self.trainers.read(cx).sheet(game).is_some_and(|sheet| self.store.chose(&sheet.trainer))
    }

    /// Whether `game`'s trainer holds numpad keys `adapt_numpad` can move.
    pub fn adaptable(&self, game: &GameId, cx: &App) -> bool {
        let Some(sheet) = self.trainers.read(cx).sheet(game) else { return false };
        let input = self.input.read(cx);
        self.store.adaptable(&sheet.trainer, sheet.cheats(), |chord| input.taken(Owner::Trainer, chord))
    }

    /// Moves the numpad keys of `game`'s trainer to the main block, for a keyboard without a numpad.
    pub fn adapt_numpad(&mut self, game: &GameId, window: &mut Window, cx: &mut Context<Self>) {
        self.dismiss(window, cx);
        self.cancel(cx);
        let app: &App = cx;
        let Some(sheet) = self.trainers.read(app).sheet(game) else { return };
        let input = self.input.read(app);
        let adapted = self.store.adapt_numpad(&sheet.trainer, sheet.cheats(), |chord| input.taken(Owner::Trainer, chord));
        let trainer = sheet.trainer.clone();
        self.rebound(&[trainer], cx);
        let (Some(adapted), Some(toasts)) = (adapted, Toasts::of(window, cx)) else { return };
        let said = tf(cx, key::CHEATS_NUMPAD_MOVED, &[("count", Arg::Num(adapted.moved as f64))]);
        let (hotkeys, adapted) = (cx.weak_entity(), Cell::new(Some(adapted)));
        let note = toast(said).action(t(cx, key::PAGE_UNDO), move |_, cx| {
            let Some(adapted) = adapted.take() else { return };
            hotkeys
                .update(cx, |hotkeys, cx| {
                    if let Some(trainer) = hotkeys.store.undo(adapted) {
                        hotkeys.rebound(&[trainer], cx);
                    }
                })
                .ok();
        });
        toasts.push(note, cx);
    }

    /// Lays the store's choices over the sheets of `held`, then binds the live run's anew when it is one of them: arming
    /// drops a press still queued.
    fn rebound(&mut self, held: &[Ref], cx: &mut Context<Self>) {
        let (trainers, input) = (self.trainers.clone(), self.input.clone());
        trainers.update(cx, |trainers, cx| {
            for trainer in held {
                trainers.rebind(trainer, |sheet, cx| Self::slots_with(&self.store, input.read(cx), sheet), cx);
            }
        });
        let live = self.runs.read(cx).live().and_then(|game| trainers.read(cx).sheet(game));
        if live.is_some_and(|sheet| held.contains(&sheet.trainer)) {
            self.arm(cx);
        }
    }

    pub fn set_enabled(&mut self, on: bool, cx: &mut Context<Self>) {
        self.store.set_enabled(on);
        self.arm(cx);
    }

    pub fn set_game_only(&mut self, on: bool, cx: &mut Context<Self>) {
        self.store.set_game_only(on);
        self.arm(cx);
    }

    /// Starts binding `target`; its outcome goes to the asker. `None` when the window is not active, or when it
    /// was being bound: a second click ends that.
    pub fn capture(&mut self, target: Target, window: &Window, cx: &mut Context<Self>) -> Option<oneshot::Receiver<Outcome>> {
        let again = self.capturing() == Some(&target);
        self.cancel(cx);
        // Only the active window's user may be typing for it.
        if again || !window.is_window_active() {
            return None;
        }
        let mut steps = self.input.update(cx, |input, cx| input.capture(cx))?;
        let task = cx.spawn(async move |hotkeys, cx| {
            while let Some(step) = steps.next().await {
                if hotkeys.update(cx, |hotkeys, cx| hotkeys.step(step, cx)).is_err() {
                    break;
                }
            }
        });
        let (asker, outcome) = oneshot::channel();
        self.capture = Some(Capturing { target, held: None, asker, _steps: task });
        cx.notify();
        Some(outcome)
    }

    /// Ends a capture and drops a question with no focus to give back: its window is not at hand.
    pub fn cancel(&mut self, cx: &mut Context<Self>) {
        let (capture, conflict) = (self.end_capture(cx), self.conflict.take());
        if capture.is_some() || conflict.is_some() {
            cx.notify();
        }
    }

    fn end_capture(&mut self, cx: &mut Context<Self>) -> Option<Capturing> {
        let capture = self.capture.take();
        if capture.is_some() {
            self.input.update(cx, |input, cx| input.end_capture(cx));
        }
        capture
    }

    /// Binds a cheat's slot as a capture ended; a chord another hotkey holds becomes a question over the slot's cap.
    pub fn rebind(&mut self, game: &GameId, cheat: &str, slot: usize, outcome: Outcome, window: &mut Window, cx: &mut Context<Self>) {
        let choice = match outcome {
            Outcome::Cancelled => return,
            Outcome::Reset => Choice::Default,
            Outcome::Unbound => Choice::Unbound,
            Outcome::Bound(chord) => Choice::Bound(chord),
        };
        self.bind(game, cheat, slot, choice, None, window, cx);
    }

    fn step(&mut self, step: Step, cx: &mut Context<Self>) {
        match step {
            Step::Preview(held) => {
                if let Some(capture) = &mut self.capture {
                    capture.held = held;
                }
            }
            Step::Done(outcome) => {
                if let Some(capture) = self.end_capture(cx) {
                    let _ = capture.asker.send(outcome);
                }
            }
        }
        cx.notify();
    }

    /// Binds the live run's hotkeys, or none when no run is live or they are off.
    fn arm(&mut self, cx: &mut Context<Self>) {
        self.armed = None;
        cx.notify();
        let (tx, mut presses) = mpsc::unbounded();
        let scope = if self.store.game_only() { Scope::Game } else { Scope::Anywhere };
        let live = self.runs.read(cx).live().filter(|game| self.enabled_for(game, cx));
        let sheet = live.and_then(|game| self.trainers.read(cx).sheet(game));
        let mut bound = Vec::new();
        for (index, slots) in sheet.iter().flat_map(|sheet| sheet.hotkeys.iter().enumerate()) {
            for (slot, chord) in slots.iter().enumerate() {
                if let Some(chord) = *chord {
                    let tx = tx.clone();
                    let press: Action = Arc::new(move || {
                        let _ = tx.unbounded_send((index, slot));
                    });
                    bound.push((Trigger::Chord(chord), scope, press));
                }
            }
        }
        let armed = sheet.is_some();
        self.input.update(cx, |input, cx| input.bind(Owner::Trainer, bound, cx));
        if !armed {
            return;
        }
        let runs = self.runs.downgrade();
        self.armed = Some(cx.spawn(async move |_, cx| {
            while let Some((index, slot)) = presses.next().await {
                if runs.update(cx, |runs, cx| runs.step(index, slot, cx)).is_err() {
                    break;
                }
            }
        }));
    }
}
