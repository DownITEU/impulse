//! The sync's state beside the map, small and quiet while all is well: a press opens the SYNC tab.

use gpui_kit::{Context, Entity, EventEmitter, IntoElement, Render, Window, div, prelude::*};
use tweak_ui::{
    Role, tokens,
    widgets::{Press, Size, Variant, icon, pressable_on_media, spinner},
};

use super::{Status, Syncer};
use crate::ui::{assets::Icon, text::t};

/// A press on the chip: whoever shows Settings opens its SYNC tab.
pub struct OpenSync;

pub struct SyncChip {
    sync: Entity<Syncer>,
}

impl EventEmitter<OpenSync> for SyncChip {}

impl SyncChip {
    pub fn new(sync: Entity<Syncer>, cx: &mut Context<Self>) -> Self {
        cx.observe(&sync, |_, _, cx| cx.notify()).detach();
        Self { sync }
    }
}

impl Render for SyncChip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        // Only while the sign-in stands, where the pins change. The glyph says it too: a cloud that holds, one that
        // turns while it works, one that is cut off.
        let status = self.sync.read(cx).status();
        let Some(name) = status.caption() else { return div().into_any_element() };
        let (role, glyph) = match status {
            Status::Synced => (Role::Neutral, Icon::CloudOk),
            Status::Syncing => (Role::Info, Icon::Sync),
            Status::Offline | Status::SignedOut | Status::Full => (Role::Warning, Icon::CloudOff),
            Status::Failed => (Role::Danger, Icon::CloudOff),
            _ => (Role::Neutral, Icon::Cloud),
        };
        let tone = tk.color.tone(role);
        // A quiet state keeps the quiet ink.
        let ink = if role == Role::Neutral { tk.color.text_3 } else { tone.ink };
        let mark = if matches!(glyph, Icon::Sync) { spinner(glyph.path(), 12., ink, cx) } else { icon(glyph.path(), 12., ink) };
        // Over the map: the scrim stays under its hover too.
        pressable_on_media(true, "sync-chip", t(cx, name), Variant::Ghost, role, Size::Sm, cx)
            .child(mark)
            .child(t(cx, name))
            .border_1()
            .border_color(tone.edge)
            .on_press(cx.listener(|_, _, _, cx| cx.emit(OpenSync)))
            .into_any_element()
    }
}
