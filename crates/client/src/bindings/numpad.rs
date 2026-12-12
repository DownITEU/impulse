//! Numpad keys moved to the main block with Alt, for keyboards without a numpad (TKL).

use model::{Cheat, Chord, Ref};

use super::{Choice, Store, clash};

const CTRL: u16 = 0xA2;
const SHIFT: u16 = 0xA0;
const ALT: u16 = 0xA4;
/// Tried in turn: a bare digit row is the game's (weapons, abilities).
const ADDED: [&[u16]; 3] = [&[ALT], &[ALT, SHIFT], &[CTRL, ALT]];

/// The main block's key for a numpad one, and whether it needs Shift there (`*`).
fn main_key(vk: u8) -> Option<(u8, bool)> {
    match vk {
        0x60..=0x69 => Some((vk - 0x60 + 0x30, false)),
        0x6A => Some((0x38, true)),
        0x6B => Some((0xBB, false)),
        0x6D => Some((0xBD, false)),
        0x6E => Some((0xBE, false)),
        0x6F => Some((0xBF, false)),
        _ => None,
    }
}

/// `chord` with its numpad keys on the main block, as tried (`ADDED`); none without a numpad key.
fn moves(chord: Chord) -> Vec<Chord> {
    let (mut moved, mut shift) = (false, false);
    let base: Vec<u16> = chord
        .vks()
        .map(|vk| match main_key(vk) {
            Some((key, shifted)) => {
                (moved, shift) = (true, shift || shifted);
                u16::from(key)
            }
            None => u16::from(vk),
        })
        .collect();
    if !moved {
        return Vec::new();
    }
    let shift: &[u16] = if shift { &[SHIFT] } else { &[] };
    ADDED.iter().filter_map(|added| Chord::from_vks(&[added, shift, &base[..]].concat())).collect()
}

impl Store {
    /// Moves each slot of `trainer` holding a numpad key to its first free move, as the user's choice; one with none
    /// free keeps its key. How many moved.
    pub fn adapt_numpad(&mut self, trainer: &Ref, cheats: &[Cheat], reserved: impl Fn(Chord) -> bool) -> usize {
        let mut moved = 0;
        // A move may show a default its choice hid (`slots`): sweep again until none moves.
        loop {
            let before = moved;
            for (index, cheat) in cheats.iter().enumerate() {
                for slot in 0..cheat.kind.slots() {
                    let Some(held) = self.slots(trainer, cheat)[slot] else { continue };
                    let bind =
                        |store: &mut Self, to| store.rebind(trainer, cheats, (index, slot), Choice::Bound(to), None, &reserved).is_ok();
                    if moves(held).into_iter().any(|to| bind(self, to)) {
                        moved += 1;
                    }
                }
            }
            if moved == before {
                return moved;
            }
        }
    }

    /// Whether a slot of `trainer` holds a numpad key that `adapt_numpad` can move.
    pub fn adaptable(&self, trainer: &Ref, cheats: &[Cheat], reserved: impl Fn(Chord) -> bool) -> bool {
        let slots: Vec<_> = cheats.iter().map(|cheat| self.slots(trainer, cheat)).collect();
        let free = |at, held| moves(held).into_iter().any(|to| clash(&slots, at, to, &reserved).is_none());
        let held = slots.iter().enumerate().flat_map(|(index, row)| row.iter().enumerate().map(move |(slot, held)| ((index, slot), *held)));
        held.filter_map(|(at, held)| Some((at, held?))).any(|(at, held)| free(at, held))
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use model::{Args, Kind, Shown};

    use super::*;
    use crate::storage::Paths;

    fn chord(vks: &[u16]) -> Chord {
        Chord::from_vks(vks).unwrap()
    }

    fn cheat(id: &str, hotkey: Chord) -> Cheat {
        Cheat {
            id: id.into(),
            key: None,
            name: String::new(),
            category: String::new(),
            category_name: None,
            kind: Kind::Toggle,
            args: Args::default(),
            hotkeys: vec![Some(hotkey)],
            instructions: None,
            description: None,
            parent: None,
            shown: Shown::default(),
        }
    }

    #[test]
    fn numpad_keys_move_to_alt_digits_and_the_next_modifiers_on_a_clash() {
        let alt = |vks: &[u16]| chord(&[&[ALT], vks].concat());
        assert_eq!(moves(chord(&[0x61])), [alt(&[0x31]), chord(&[ALT, SHIFT, 0x31]), chord(&[CTRL, ALT, 0x31])]);
        assert_eq!(moves(chord(&[CTRL, 0x6B]))[0], chord(&[CTRL, ALT, 0xBB]));
        assert_eq!(moves(chord(&[0x6A]))[0], chord(&[ALT, SHIFT, 0x38]), "* is Shift+8");
        assert!(moves(chord(&[0x70])).is_empty());

        let dir = std::env::temp_dir().join(format!("impulse-numpad-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let mut store = Store::load(&Paths::new(dir.clone()));
        let g = Ref::parse("s:g").unwrap();
        let cheats = [
            cheat("a", chord(&[0x61])),
            cheat("b", chord(&[CTRL, 0x61])),
            cheat("c", alt(&[0x31])),
            cheat("d", chord(&[0x70])),
            cheat("e", chord(&[0x62])),
        ];
        let slots = |store: &Store| cheats.iter().map(|cheat| store.slots(&g, cheat)[0]).collect::<Vec<_>>();
        let reserved = |held: Chord| held == alt(&[0x32]);
        assert!(store.adaptable(&g, &cheats, reserved));
        assert_eq!(store.adapt_numpad(&g, &cheats, reserved), 3);
        let moved = [chord(&[ALT, SHIFT, 0x31]), chord(&[CTRL, ALT, 0x31]), alt(&[0x31]), chord(&[0x70]), chord(&[ALT, SHIFT, 0x32])];
        assert_eq!(slots(&store), moved.map(Some), "Alt+1 is c's, Alt+2 reserved: the next free");
        assert!(!store.adaptable(&g, &cheats, reserved));
        store.forget(&g);
        assert!(store.adaptable(&g, &cheats, reserved), "a reset brings the numpad back");

        // A newer list gives slot 0 the key slot 1 was bound to: the choice hides it until slot 1 moves.
        let number = |hotkeys| Cheat { kind: Kind::Number, hotkeys, ..cheat("n", chord(&[0x70])) };
        store.rebind(&g, &[number(vec![None, None])], (0, 1), Choice::Bound(chord(&[0x61])), None, |_| false).unwrap();
        let newer = [number(vec![Some(chord(&[0x61])), None])];
        assert_eq!(store.adapt_numpad(&g, &newer, |_| false), 2, "the default a move showed moves in the same pick");
        assert_eq!(store.slots(&g, &newer[0]), [Some(chord(&[ALT, SHIFT, 0x31])), Some(alt(&[0x31]))]);
        fs::remove_dir_all(&dir).unwrap();
    }
}
