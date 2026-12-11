//! DATA's packs: EXPORT PACK… writes My map as one, IMPORT PACK… reads one and takes it in; DETAILS… of one taken in;
//! COMPARE ON MAP's bar.

mod compare;
mod details;
mod export;
mod import;

use client::map::state::{Pack, PackCounts};
use gpui_kit::{AnyElement, App, SharedString, prelude::*};
use i18n::Arg;
use tweak_ui::{
    Role,
    widgets::{Toast, Toasts, badge},
};

pub use compare::CompareBar;
pub use details::{OnCompare, details};
pub use export::PackExport;
pub use import::PackImport;

use crate::ui::{key, text::tf};

/// What a pack holds, in a line.
fn counts(counts: PackCounts, cx: &App) -> SharedString {
    let count = |n: usize| Arg::Num(n as f64);
    let PackCounts { categories, groups, pins, hidden, .. } = counts;
    let counts = [("pins", count(pins)), ("groups", count(groups)), ("categories", count(categories)), ("hidden", count(hidden))];
    tf(cx, key::MAP_PACK_COUNTS, &counts)
}

/// A pack's initials, on its row and on what it brings.
pub(super) fn pack_badge(pack: &Pack) -> AnyElement {
    badge(pack.badge.to_string(), Role::Info).into_any_element()
}

pub(super) fn say(note: Toast, window: &mut gpui_kit::Window, cx: &mut App) {
    if let Some(toasts) = Toasts::of(window, cx) {
        toasts.push(note, cx);
    }
}
