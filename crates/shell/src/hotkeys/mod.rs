//! Every hotkey: the app's own (`Global`) and the live run's chords, binding one by pressing its keys or buttons, the saved
//! choices and the hotkeys that fire on the same press (`clash`). All go through the app's one hook (`Input`); a capture
//! hides what it takes from every app.

mod caps;
mod clash;
mod global_cap;
mod menu;
mod scope;
mod settings;

use std::{cell::Cell, collections::HashMap, sync::Arc};

use client::{
    bindings::{Choice, Flags, Global, Scope as Keys, Store, Target},
    library::GameId,
    storage::Paths,
    trainer::Sheet,
};
use futures::{StreamExt, channel::mpsc};
use gpui_kit::{App, Context, Entity, EventEmitter, Task, Window};
use i18n::Arg;
use keyhook::{Outcome, Step};
use model::{Chord, Key, Kind, Ref, Trigger};
use tweak_ui::widgets::{Toasts, toast};

use crate::{
    input::{Action, Bound, Input, Owner, Scope},
    library::{Library, LibraryEvent},
    run::{RunEvent, Runs},
    trainer::{TrainerEvent, Trainers},
    ui::{
        key,
        text::{Texts, t, tf},
    },
};

pub use caps::{caps, slot};
use clash::Clash;
pub use global_cap::{GlobalCap, caption, hint, key_text};
pub use scope::hotkeys_scope;
pub use settings::HotkeySettings;

/// The app's own keys changed: their users read them again.
pub struct GlobalsChanged;

/// The user changed a key here: the sync carries it.
pub struct KeysEdited;

struct Capturing {
    target: Target,
    held: Option<Chord>,
    _steps: Task<()>,
}

pub struct Hotkeys {
    store: Store,
    trainers: Entity<Trainers>,
    runs: Entity<Runs>,
    input: Entity<Input>,
    /// Where the bound chords send: one for the app's life, so a release owed by keys bound before still arrives.
    presses: mpsc::UnboundedSender<Press>,
    _presses: Task<()>,
    /// The live run's game, made anew per run: a press bound for an earlier run, of the same game too, is not taken.
    session: Option<Arc<GameId>>,
    armed: bool,
    capture: Option<Capturing>,
    clashes: HashMap<Target, Clash>,
    /// How many keys of each trainer held clash.
    clash_counts: HashMap<Ref, usize>,
    /// The keys of the sheets held that act otherwise than a plain key.
    flags: HashMap<Target, Flags>,
    /// The hotkey whose menu is open.
    menu: Option<Target>,
}

/// A chord's press for a run (`session`): its cheat, its slot, and for a held toggle on or off.
type Press = (Arc<GameId>, usize, usize, Option<bool>);

impl EventEmitter<GlobalsChanged> for Hotkeys {}
impl EventEmitter<KeysEdited> for Hotkeys {}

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
                TrainerEvent::Rebound(_) => return hotkeys.relate(cx),
                TrainerEvent::HotkeysSwitched(game) if hotkeys.runs.read(cx).live() == Some(game) => return hotkeys.arm(cx),
                _ => return,
            };
            let Some(sheet) = trainers.read(cx).sheet(game) else { return };
            let (slots, trainer) = (hotkeys.slots(sheet), sheet.trainer.clone());
            // Its cap may be gone, and with it the click that ends the capture.
            if matches!(hotkeys.capturing(), Some(Target::Cheat { trainer: of, .. }) if *of == trainer) {
                hotkeys.cancel(cx);
            }
            trainers.update(cx, |trainers, cx| trainers.bind(game, slots, cx));
        })
        .detach();
        cx.subscribe(library, |hotkeys, _, event: &LibraryEvent, cx| {
            if matches!(event, LibraryEvent::Opened) {
                hotkeys.cancel(cx);
            }
        })
        .detach();
        // A capture hides keys from every app: it must not outlive the user's attention.
        cx.observe_window_activation(window, |hotkeys, window, cx| {
            if !window.is_window_active() {
                hotkeys.cancel(cx);
            }
        })
        .detach();
        cx.observe_global::<Texts>(Self::relate).detach();
        let (presses, mut pressed) = mpsc::unbounded::<Press>();
        let _presses = cx.spawn(async move |hotkeys, cx| {
            while let Some((session, index, slot, held)) = pressed.next().await {
                let sent = hotkeys.update(cx, |hotkeys, cx| {
                    if !hotkeys.session.as_ref().is_some_and(|live| Arc::ptr_eq(live, &session)) {
                        return;
                    }
                    hotkeys.runs.update(cx, |runs, cx| match held {
                        Some(on) => runs.set(index, f64::from(u8::from(on)), cx),
                        None => runs.step(index, slot, cx),
                    });
                });
                if sent.is_err() {
                    break;
                }
            }
        });
        let mut hotkeys = Self {
            store: Store::load(paths),
            trainers,
            runs,
            input,
            presses,
            _presses,
            session: None,
            armed: false,
            capture: None,
            clashes: HashMap::new(),
            clash_counts: HashMap::new(),
            flags: HashMap::new(),
            menu: None,
        };
        hotkeys.relate(cx);
        hotkeys
    }

    /// Each cheat's slots, with the user's choices laid over the source's.
    pub fn slots(&self, sheet: &Sheet) -> Vec<Vec<Option<Chord>>> {
        sheet.cheats().iter().map(|cheat| self.store.slots(&sheet.trainer, cheat)).collect()
    }

    /// `global`'s key; the overlay's own always has one.
    pub fn global(&self, global: Global) -> Option<Key> {
        self.store.global(global)
    }

    /// What else fires on `target`'s press.
    pub fn clash(&self, target: &Target) -> Option<&Clash> {
        self.clashes.get(target)
    }

    /// How many of `trainer`'s keys fire with another.
    pub fn clash_count(&self, trainer: &Ref) -> usize {
        self.clash_counts.get(trainer).copied().unwrap_or_default()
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
        self.armed
    }

    pub fn capturing(&self) -> Option<&Target> {
        self.capture.as_ref().map(|capture| &capture.target)
    }

    /// What `target`, being bound, holds so far.
    pub fn held(&self, target: &Target) -> Option<Option<Chord>> {
        self.capture.as_ref().filter(|capture| capture.target == *target).map(|capture| capture.held)
    }

    /// Whether a key of `game`'s trainer differs from its default.
    pub fn chose(&self, game: &GameId, cx: &App) -> bool {
        self.trainer(game, cx).is_some_and(|trainer| self.store.chose(&Keys::Trainer(trainer)))
    }

    /// Whether a key of any trainer differs from its default.
    pub fn customized(&self) -> bool {
        self.store.customized()
    }

    pub fn set_enabled(&mut self, on: bool, cx: &mut Context<Self>) {
        self.store.set_enabled(on);
        self.arm(cx);
    }

    pub fn set_game_only(&mut self, on: bool, cx: &mut Context<Self>) {
        self.store.set_game_only(on);
        self.arm(cx);
    }

    /// The trainer of `game`'s sheet, held now.
    fn trainer(&self, game: &GameId, cx: &App) -> Option<Ref> {
        self.trainers.read(cx).sheet(game).map(|sheet| sheet.trainer.clone())
    }

    /// How `target`, a cheat's key, acts: hidden from the game, on only while held.
    pub fn flags(&self, target: &Target) -> Flags {
        self.flags.get(target).copied().unwrap_or_default()
    }

    /// Makes `target`, a toggle's key, turn it on only while held, or toggle it again.
    pub fn set_holds(&mut self, target: &Target, hold: bool, cx: &mut Context<Self>) {
        if let Target::Cheat { trainer, cheat, slot } = target {
            self.store.set_holds(trainer, cheat, *slot, hold);
            self.changed(&Keys::Trainer(trainer.clone()), cx);
        }
    }

    /// Hides a press of `target`, a cheat's key, from the game, or lets it through.
    pub fn set_blocks(&mut self, target: &Target, block: bool, cx: &mut Context<Self>) {
        if let Target::Cheat { trainer, cheat, slot } = target {
            self.store.set_blocks(trainer, cheat, *slot, block);
            self.changed(&Keys::Trainer(trainer.clone()), cx);
        }
    }

    /// Every key of `game`'s trainer back to the trainer's own, or off (`unset`).
    pub fn renew_game(&mut self, game: &GameId, unset: bool, cx: &mut Context<Self>) {
        if let Some(trainer) = self.trainer(game, cx) {
            self.renew(&Keys::Trainer(trainer), unset, cx);
        }
    }

    /// Every key of `scope` back to its default, or off (`unset`); the overlay's own keeps one.
    pub fn renew(&mut self, scope: &Keys, unset: bool, cx: &mut Context<Self>) {
        self.cancel(cx);
        match unset {
            false => self.store.reset(scope),
            true => self.store.unset(scope),
        }
        self.changed(scope, cx);
    }

    /// Every trainer's keys back to their defaults, in the sheets held and in the live run.
    pub fn reset_trainers(&mut self, cx: &mut Context<Self>) {
        self.cancel(cx);
        self.store.reset_trainers();
        self.rebound_all(cx);
        cx.emit(KeysEdited);
    }

    /// Takes in the other PCs' hotkeys (`client::bindings::Store::merge`) and answers this PC's.
    pub fn merge(&mut self, documents: &[Vec<u8>], cx: &mut Context<Self>) -> anyhow::Result<Vec<u8>> {
        if self.store.merge(documents)? {
            cx.emit(GlobalsChanged);
            self.rebound_all(cx);
        }
        Ok(self.store.document())
    }

    /// `rebound` for every sheet held, the app's keys read again with them.
    fn rebound_all(&mut self, cx: &mut Context<Self>) {
        let mut held: Vec<Ref> = Vec::new();
        for sheet in self.trainers.read(cx).sheets() {
            if !held.contains(&sheet.trainer) {
                held.push(sheet.trainer.clone());
            }
        }
        self.rebound(&held, cx);
        self.relate(cx);
    }

    /// Binds `choice` to `target`; an app's key needs a modifier and one key, and the overlay's own keeps one.
    pub fn choose(&mut self, target: &Target, choice: Choice, cx: &mut Context<Self>) {
        if self.store.choose(target, choice) {
            let scope = match target {
                Target::Global(_) => Keys::Global,
                Target::Cheat { trainer, .. } => Keys::Trainer(trainer.clone()),
            };
            self.changed(&scope, cx);
        }
    }

    fn changed(&mut self, scope: &Keys, cx: &mut Context<Self>) {
        match scope {
            Keys::Global => {
                cx.emit(GlobalsChanged);
                self.relate(cx);
            }
            Keys::Trainer(trainer) => self.rebound(std::slice::from_ref(trainer), cx),
        }
        cx.emit(KeysEdited);
    }

    /// Whether `game`'s trainer holds numpad keys `adapt_numpad` can move.
    pub fn adaptable(&self, game: &GameId, cx: &App) -> bool {
        self.trainers.read(cx).sheet(game).is_some_and(|sheet| self.store.adaptable(sheet.cheats(), &sheet.hotkeys))
    }

    /// Moves the numpad keys of `game`'s trainer to the main block, for a keyboard without a numpad.
    pub fn adapt_numpad(&mut self, game: &GameId, window: &mut Window, cx: &mut Context<Self>) {
        self.cancel(cx);
        let Some(sheet) = self.trainers.read(cx).sheet(game) else { return };
        let trainer = sheet.trainer.clone();
        let adapted = self.store.adapt_numpad(&trainer, sheet.cheats(), &sheet.hotkeys);
        self.changed(&Keys::Trainer(trainer.clone()), cx);
        let (Some(adapted), Some(toasts)) = (adapted, Toasts::of(window, cx)) else { return };
        let said = tf(cx, key::CHEATS_NUMPAD_MOVED, &[("count", Arg::Num(adapted.moved as f64))]);
        let (hotkeys, adapted) = (cx.weak_entity(), Cell::new(Some(adapted)));
        let note = toast(said).action(t(cx, key::PAGE_UNDO), move |_, cx| {
            let Some(adapted) = adapted.take() else { return };
            hotkeys
                .update(cx, |hotkeys, cx| {
                    if let Some(trainer) = hotkeys.store.undo(adapted) {
                        hotkeys.changed(&Keys::Trainer(trainer), cx);
                    }
                })
                .ok();
        });
        toasts.push(note, cx);
    }

    /// Lays the store's choices over the sheets of `held`, then binds the live run's anew when it is one of them: arming
    /// drops a press still queued.
    fn rebound(&mut self, held: &[Ref], cx: &mut Context<Self>) {
        let trainers = self.trainers.clone();
        trainers.update(cx, |trainers, cx| {
            for trainer in held {
                trainers.rebind(trainer, |sheet, _| self.slots(sheet), cx);
            }
        });
        let live = self.runs.read(cx).live().and_then(|game| trainers.read(cx).sheet(game));
        if live.is_some_and(|sheet| held.contains(&sheet.trainer)) {
            self.arm(cx);
        }
    }

    /// Finds the hotkeys that fire with another again, among the app's own and the sheets held.
    fn relate(&mut self, cx: &mut Context<Self>) {
        let sheets: Vec<&Sheet> = self.trainers.read(cx).sheets().collect();
        self.clashes = clash::relate(&self.store, &sheets, cx);
        let store = &self.store;
        let slots = sheets.iter().flat_map(|sheet| {
            let cheats = sheet.cheats().iter().zip(&sheet.hotkeys);
            cheats.flat_map(|(cheat, slots)| (0..slots.len()).map(|slot| (&sheet.trainer, &cheat.id, slot)))
        });
        let flagged = slots.filter_map(|(trainer, cheat, slot)| {
            let flags = store.flags(trainer, cheat, slot);
            flags.any().then(|| (Target::Cheat { trainer: trainer.clone(), cheat: cheat.clone(), slot }, flags))
        });
        self.flags = flagged.collect();
        self.clash_counts.clear();
        for target in self.clashes.keys() {
            if let Target::Cheat { trainer, .. } = target {
                *self.clash_counts.entry(trainer.clone()).or_default() += 1;
            }
        }
        cx.notify();
    }

    /// Starts binding `target`; its outcome is bound as the capture ends. Nothing when the window is not active, or
    /// when it was being bound: a second click ends that.
    pub fn capture(&mut self, target: Target, window: &Window, cx: &mut Context<Self>) {
        let again = self.capturing() == Some(&target);
        self.cancel(cx);
        // Only the active window's user may be typing for it.
        if again || !window.is_window_active() {
            return;
        }
        let Some(mut steps) = self.input.update(cx, |input, cx| input.capture(cx)) else { return };
        let task = cx.spawn(async move |hotkeys, cx| {
            while let Some(step) = steps.next().await {
                if hotkeys.update(cx, |hotkeys, cx| hotkeys.step(step, cx)).is_err() {
                    return;
                }
            }
            // Ended with no answer (the hook could not start): the cap waits for no keys.
            hotkeys.update(cx, |hotkeys, cx| hotkeys.cancel(cx)).ok();
        });
        self.capture = Some(Capturing { target, held: None, _steps: task });
        cx.notify();
    }

    /// Ends a capture, and closes a hotkey's menu.
    pub fn cancel(&mut self, cx: &mut Context<Self>) {
        if self.end_capture(cx).is_some() | self.menu.take().is_some() {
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

    fn step(&mut self, step: Step, cx: &mut Context<Self>) {
        match step {
            Step::Preview(held) => {
                if let Some(capture) = &mut self.capture {
                    capture.held = held;
                }
            }
            Step::Done(outcome) => {
                let Some(Capturing { target, .. }) = self.end_capture(cx) else { return };
                let choice = match outcome {
                    Outcome::Cancelled => None,
                    Outcome::Reset => Some(Choice::Default),
                    Outcome::Unbound => Some(Choice::Unbound),
                    Outcome::Bound(chord) => Some(Choice::Bound(chord)),
                };
                if let Some(choice) = choice {
                    self.choose(&target, choice, cx);
                }
            }
        }
        cx.notify();
    }

    /// Binds the live run's hotkeys, or none when no run is live or they are off.
    fn arm(&mut self, cx: &mut Context<Self>) {
        cx.notify();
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
            for (index, (cheat, slots)) in sheet.cheats().iter().zip(&sheet.hotkeys).enumerate() {
                for (slot, chord) in slots.iter().enumerate() {
                    let Some(chord) = *chord else { continue };
                    let flags = self.store.flags(&sheet.trainer, &cheat.id, slot);
                    let send = |held: Option<bool>| {
                        let (presses, game) = (self.presses.clone(), game.clone());
                        Arc::new(move || {
                            let _ = presses.unbounded_send((game.clone(), index, slot, held));
                        }) as Action
                    };
                    // A held toggle is on from its press to its release; any other key steps its cheat.
                    let (action, release) = match cheat.kind == Kind::Toggle && flags.hold {
                        true => (send(Some(true)), Some(send(Some(false)))),
                        false => (send(None), None),
                    };
                    bound.push(Bound { trigger: Trigger::Chord(chord), scope, hide: flags.block, action, release });
                }
            }
        }
        self.armed = held.is_some();
        self.input.update(cx, |input, cx| input.bind(Owner::Trainer, bound, cx));
    }
}
