//! The TRACKING dock's settings: its key.

use client::bindings::Global;
use gpui_kit::{App, Entity};

use crate::{
    hotkeys::{GlobalCap, Hotkeys},
    overlay::docks::{Tweaks, key_row},
};

pub(super) fn tweaks(hotkeys: &Entity<Hotkeys>, cx: &mut App) -> Tweaks {
    let cap = GlobalCap::make(Global::TrackNext, true, hotkeys, cx);
    Tweaks::new(move |cx| vec![key_row(&cap, cx)])
}
