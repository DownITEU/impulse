//! The hotkeys that fire on the same press as another (`Trigger::co_fires`), as they fire now.

use std::collections::HashMap;

use model::{Cheat, Chord, Ref, Trigger};

use super::{Global, Store, Target, ValueKey};

/// For each hotkey another fires with, those others.
#[derive(Default)]
pub struct Clashes(HashMap<Target, Vec<Target>>);

impl Clashes {
    pub fn of(&self, target: &Target) -> &[Target] {
        self.0.get(target).map_or(&[], Vec::as_slice)
    }

    /// Each hotkey that clashes, and with what.
    pub fn iter(&self) -> impl Iterator<Item = (&Target, &[Target])> {
        self.0.iter().map(|(target, others)| (target, others.as_slice()))
    }

    /// Each pair of `a` and `b` that fires together, both ways; `same`: they are one list, a hotkey is not its own.
    fn among(&mut self, a: &[(Target, Trigger)], b: &[(Target, Trigger)], same: bool) {
        for (at, (one, fires)) in a.iter().enumerate() {
            let others = if same { &b[at + 1..] } else { b };
            for (other, _) in others.iter().filter(|(_, with)| fires.co_fires(*with)) {
                self.0.entry(one.clone()).or_default().push(other.clone());
                self.0.entry(other.clone()).or_default().push(one.clone());
            }
        }
    }
}

impl Store {
    /// A sheet clashes with itself and the app. Only live sheets also clash with one another.
    pub fn clashes<'a>(
        &self,
        sheets: impl IntoIterator<Item = (&'a Ref, &'a [Cheat], &'a [Vec<Option<Chord>>], &'a [Vec<ValueKey>], bool)>,
    ) -> Clashes {
        let globals: Vec<_> =
            Global::ALL.into_iter().filter_map(|global| Some((Target::Global(global), Trigger::Key(self.global(global)?)))).collect();
        let mut clashes = Clashes::default();
        clashes.among(&globals, &globals, true);
        let mut armed = Vec::new();
        for (trainer, cheats, slots, values, live) in sheets {
            let bound: Vec<_> = cheats
                .iter()
                .zip(slots.iter().zip(values))
                .flat_map(|(cheat, (row, values))| {
                    let slots = row.iter().enumerate().filter_map(move |(slot, chord)| {
                        let target = Target::Cheat { trainer: trainer.clone(), cheat: cheat.id.clone(), slot };
                        Some((target, Trigger::Chord((*chord)?)))
                    });
                    let values = values.iter().filter_map(move |key| {
                        let target = Target::Value { trainer: trainer.clone(), cheat: cheat.id.clone(), id: key.id };
                        Some((target, Trigger::Chord(key.chord?)))
                    });
                    slots.chain(values)
                })
                .collect();
            clashes.among(&bound, &bound, true);
            clashes.among(&bound, &globals, false);
            if live {
                clashes.among(&bound, &armed, false);
                armed.extend(bound);
            }
        }
        clashes
    }
}
