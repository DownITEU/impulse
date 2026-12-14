//! `bindings.json`: every hotkey the user chose over the defaults (the app's own, `Global`, and each trainer's cheats'),
//! and whether and where hotkeys fire. Each choice is stamped, so another PC's copy can merge in by the later one.

mod clashes;
mod global;
mod layer;
mod legacy;
mod numpad;
mod wire;

use model::{Cheat, Chord, Key, Kind, Ref};

pub use clashes::Clashes;
pub use global::Global;
pub use layer::Flags;
pub use numpad::Adapted;
pub use wire::{VERSION as WIRE, readable};

use self::layer::{Kept, Layer, Record, Saved, slot_key};
use crate::storage::{Paths, Stored, stamp};

/// A hotkey of the app's or of a trainer's cheat. An id, not an index: a newer cheat list may arrive meanwhile.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Target {
    Global(Global),
    Cheat { trainer: Ref, cheat: String, slot: usize },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Choice {
    Bound(Chord),
    Unbound,
    /// Back to the default: the source's key or the app's own.
    Default,
}

/// A whole layer of keys: the app's own, or a trainer's.
#[derive(Clone, PartialEq, Debug)]
pub enum Scope {
    Global,
    Trainer(Ref),
}

pub struct Store {
    saved: Stored<Saved>,
    /// The latest stamp given or seen: the next is past it.
    clock: u64,
}

impl Store {
    pub fn load(paths: &Paths) -> Self {
        let file = paths.bindings();
        let missing = file.try_exists().is_ok_and(|there| !there);
        let mut saved = Stored::<Saved>::load(file);
        if missing && let Some(taken) = legacy::take_over(paths) {
            saved.edit(|saved| *saved = taken);
            log::info!("the hotkeys of hotkeys.json and overlay.json taken over");
        }
        let clock = saved.latest();
        Self { saved, clock }
    }

    fn stamp(&mut self) -> u64 {
        self.clock = stamp(self.clock);
        self.clock
    }

    pub fn enabled(&self) -> bool {
        self.saved.enabled
    }

    pub fn set_enabled(&mut self, on: bool) {
        self.saved.edit(|saved| saved.enabled = on);
    }

    pub fn game_only(&self) -> bool {
        self.saved.game_only
    }

    pub fn set_game_only(&mut self, on: bool) {
        self.saved.edit(|saved| saved.game_only = on);
    }

    /// `global`'s key; the overlay's own always has one.
    pub fn global(&self, global: Global) -> Option<Key> {
        let key = self.saved.global.key(global.name(), global.default_key());
        key.or_else(|| global.required().then(|| global.default_key()))
    }

    /// The cheat's slots: the source's keys with the user's choices over them.
    pub fn slots(&self, trainer: &Ref, cheat: &Cheat) -> Vec<Option<Chord>> {
        let default = |slot: usize| cheat.hotkeys.get(slot).copied().flatten();
        let (slots, floor) = (0..cheat.kind.slots(), self.saved.trainers_since);
        match self.saved.trainers.get(trainer) {
            Some(layer) => slots.map(|slot| layer.chord(&slot_key(&cheat.id, slot), floor, default(slot))).collect(),
            None => slots.map(default).collect(),
        }
    }

    /// Hides a press of the cheat's `slot` from the game, or lets it through.
    pub fn set_blocks(&mut self, trainer: &Ref, cheat: &str, slot: usize, block: bool) {
        self.set_flags(trainer, cheat, slot, |flags| flags.block = block);
    }

    /// Makes the cheat on only while its `slot`'s key is held, or a toggle again.
    pub fn set_holds(&mut self, trainer: &Ref, cheat: &str, slot: usize, hold: bool) {
        self.set_flags(trainer, cheat, slot, |flags| flags.hold = hold);
    }

    /// How the cheat's `slot` acts: hidden from the game, on only while held.
    pub fn flags(&self, trainer: &Ref, cheat: &str, slot: usize) -> Flags {
        let layer = self.saved.trainers.get(trainer);
        layer.map(|layer| layer.flags(&slot_key(cheat, slot), self.saved.trainers_since)).unwrap_or_default()
    }

    fn set_flags(&mut self, trainer: &Ref, cheat: &str, slot: usize, change: impl FnOnce(&mut Flags)) {
        let mut flags = self.flags(trainer, cheat, slot);
        change(&mut flags);
        flags.at = self.stamp();
        self.saved.edit(|saved| {
            saved.trainers.entry(trainer.clone()).or_default().flags.insert(slot_key(cheat, slot), flags);
        });
    }

    /// Binds `choice` to `target`; `false` when refused: an app's key takes a modifier and one key, and the overlay's
    /// own is never unbound.
    pub fn choose(&mut self, target: &Target, choice: Choice) -> bool {
        let vks = |vks: &mut dyn Iterator<Item = u8>| Kept::Bound(vks.map(u16::from).collect());
        let keys = match (target, choice) {
            (_, Choice::Default) => Kept::Base,
            (Target::Global(global), Choice::Unbound) if global.required() => return false,
            (_, Choice::Unbound) => Kept::Unbound,
            (Target::Global(_), Choice::Bound(chord)) => match Key::from_vks(chord.vks()) {
                Some(key) => vks(&mut key.vks()),
                None => return false,
            },
            (Target::Cheat { .. }, Choice::Bound(chord)) => vks(&mut chord.vks()),
        };
        let at = self.stamp();
        self.saved.edit(|saved| {
            let (layer, slot) = match target {
                Target::Global(global) => (&mut saved.global, global.name().to_owned()),
                Target::Cheat { trainer, cheat, slot } => (saved.trainers.entry(trainer.clone()).or_default(), slot_key(cheat, *slot)),
            };
            layer.slots.insert(slot, Record { keys, at });
        });
        true
    }

    /// Every key of `scope` back to its default, here and, through sync, on the user's other PCs.
    pub fn reset(&mut self, scope: &Scope) {
        self.renew(scope, false);
    }

    /// Every key of `scope` unbound, and its defaults off: a trainer's newer cheats come without keys too. The overlay's
    /// own keeps its key.
    pub fn unset(&mut self, scope: &Scope) {
        self.renew(scope, true);
    }

    fn renew(&mut self, scope: &Scope, blank: bool) {
        let at = self.stamp();
        self.saved.edit(|saved| match scope {
            Scope::Global => saved.global = Layer::fresh(blank, at),
            Scope::Trainer(trainer) => {
                saved.trainers.insert(trainer.clone(), Layer::fresh(blank, at));
            }
        });
    }

    /// Every trainer's keys back to their defaults; the switches and the app's own keys stay.
    pub fn reset_trainers(&mut self) {
        let at = self.stamp();
        self.saved.edit(|saved| {
            saved.trainers.clear();
            saved.trainers_since = at;
        });
    }

    /// Whether a key of `scope` differs from its default.
    pub fn chose(&self, scope: &Scope) -> bool {
        match scope {
            Scope::Global => self.saved.global.chose(0),
            Scope::Trainer(trainer) => self.saved.trainers.get(trainer).is_some_and(|layer| layer.chose(self.saved.trainers_since)),
        }
    }

    /// Whether a key of any trainer differs from its default.
    pub fn customized(&self) -> bool {
        self.saved.trainers.values().any(|layer| layer.chose(self.saved.trainers_since))
    }
}

/// A slot's cap, as the window's row and the panel print it: a pair's arrow (`Kind::slots` order), then `body`.
pub fn cap(kind: Kind, slot: usize, body: &str) -> String {
    let arrow = match (kind, slot) {
        (Kind::Selection, 0) => "← ",
        (Kind::Selection, _) => "→ ",
        (Kind::Number | Kind::Slider, 0) => "↓ ",
        (Kind::Number | Kind::Slider, _) => "↑ ",
        _ => "",
    };
    format!("{arrow}{body}")
}

/// The bound slots' caps; none for a cheat without keys.
pub fn bound_caps(kind: Kind, slots: &[Option<Chord>]) -> Vec<String> {
    slots.iter().enumerate().filter_map(|(slot, chord)| chord.map(|chord| cap(kind, slot, &chord.to_string()))).collect()
}

#[cfg(test)]
mod tests;
