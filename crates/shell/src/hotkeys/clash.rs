//! The hotkeys that fire with another on their press, among the app's own and the sheets held: each one's holders by
//! name, for its tip and its menu.

use std::collections::HashMap;

use client::{
    bindings::{Global, Store, Target},
    trainer::Sheet,
};
use gpui_kit::{App, SharedString};
use i18n::Arg;

use super::caption;
use crate::ui::{
    key,
    text::{t, tf},
};

pub struct Clash {
    pub tip: SharedString,
    /// What else fires, and its name.
    pub with: Vec<(Target, SharedString)>,
}

pub(super) fn relate(store: &Store, sheets: &[&Sheet], cx: &App) -> HashMap<Target, Clash> {
    let clashes = store.clashes(sheets.iter().map(|sheet| (&sheet.trainer, sheet.cheats(), &sheet.hotkeys[..], &sheet.value_keys[..])));
    let name = |target: &Target| match target {
        // Its caption is only "Hotkey", under the overlay's own heading.
        Target::Global(Global::Overlay) => t(cx, key::SETTINGS_OVERLAY),
        Target::Global(global) => t(cx, caption(*global)),
        Target::Cheat { trainer, cheat, .. } | Target::Value { trainer, cheat, .. } => {
            let sheet = sheets.iter().find(|sheet| sheet.trainer == *trainer);
            let cheat = sheet.and_then(|sheet| sheet.cheats().iter().find(|found| found.id == *cheat));
            cheat.map(|cheat| SharedString::from(cheat.name.clone())).unwrap_or_default()
        }
    };
    clashes
        .iter()
        .map(|(target, others)| {
            let with: Vec<_> = others.iter().map(|other| (other.clone(), name(other))).collect();
            let names = with.iter().map(|(_, name)| name.as_ref()).collect::<Vec<_>>().join(", ");
            (target.clone(), Clash { tip: tf(cx, key::HOTKEYS_CLASH_TIP, &[("names", Arg::Str(&names))]), with })
        })
        .collect()
}
