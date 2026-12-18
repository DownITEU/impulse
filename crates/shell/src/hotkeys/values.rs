//! Value keys: a Number, Slider or Selection cheat's hotkeys that each set a value the user picked.

use std::collections::HashMap;

use client::{
    bindings::{Flags, Scope as Layer, Target},
    library::GameId,
    trainer::{Sheet, settle_key},
};
use gpui_kit::{Context, Window};
use model::Ref;

use super::{Hotkeys, clash::Clash};

/// By trainer and cheat: whether a key of it fires with another, and whether one acts otherwise than a plain key.
pub(super) type Marks = HashMap<Ref, HashMap<String, (bool, bool)>>;

impl Hotkeys {
    pub fn add_value_key(
        &mut self,
        game: &GameId,
        index: usize,
        value: f64,
        alternate: Option<f64>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        // Enter can repeat while the new key is already waiting for a chord.
        if self.capturing().is_some() {
            return;
        }
        let Some(sheet) = self.trainers.read(cx).sheet(game) else { return };
        let Some(cheat) = sheet.cheats().get(index) else { return };
        let Some((value, alternate)) = settle_key(cheat, value, alternate) else { return };
        let trainer = sheet.trainer.clone();
        let target = self.store.add_value(&trainer, &cheat.id, value, alternate);
        self.changed(&Layer::Trainer(trainer), cx);
        self.capture(target, window, cx);
    }

    pub fn remove_value_key(&mut self, target: &Target, cx: &mut Context<Self>) {
        let Some(trainer) = target.trainer().cloned() else { return };
        if self.capturing() == Some(target) {
            self.cancel(cx);
        }
        self.store.remove_value(target);
        self.changed(&Layer::Trainer(trainer), cx);
    }

    /// Conflict and block/hold indicators for the row, including its hosted actions.
    pub fn marks(&self, trainer: &Ref, cheat: &str) -> (bool, bool) {
        self.marks.get(trainer).and_then(|cheats| cheats.get(cheat)).copied().unwrap_or_default()
    }
}

/// `Marks` of the keys that clash and those flagged, made once per `relate`: a row reads them every frame.
pub(super) fn marks(clashes: &HashMap<Target, Clash>, flags: &HashMap<Target, Flags>, sheets: &[&Sheet]) -> Marks {
    let mut marks = Marks::new();
    for (target, clash) in clashes.keys().map(|target| (target, true)).chain(flags.keys().map(|target| (target, false))) {
        let (Target::Cheat { trainer, cheat, .. } | Target::Value { trainer, cheat, .. }) = target else { continue };
        let mark = marks.entry(trainer.clone()).or_default().entry(cheat.clone()).or_default();
        if clash { mark.0 = true } else { mark.1 = true }
    }
    for sheet in sheets {
        let Some(rows) = marks.get_mut(&sheet.trainer) else { continue };
        for (i, cheat) in sheet.cheats().iter().enumerate() {
            for action in sheet.actions(i) {
                if let Some(&(conflict, flagged)) = rows.get(&sheet.cheats()[action].id) {
                    let mark = rows.entry(cheat.id.clone()).or_default();
                    mark.0 |= conflict;
                    mark.1 |= flagged;
                }
            }
        }
    }
    marks
}
