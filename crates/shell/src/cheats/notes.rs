//! The trainer's notes over its cheats, folded like a section.

use client::trainer::{NOTES, Sheet};
use gpui_kit::{Context, IntoElement, SharedString};
use tweak_ui::{
    Role, tokens,
    widgets::{callout, markdown_as},
};

use super::CheatList;
use crate::ui::{assets::Icon, key, text::t};

impl CheatList {
    pub(super) fn notes(&self, notes: &SharedString, sheet: &Sheet, cx: &Context<Self>) -> impl IntoElement {
        let list = cx.weak_entity();
        let body = markdown_as("notes", notes.clone(), tokens(cx).character.note, cx).on_link_click(|url, _, _, cx| {
            if url.starts_with("https://") || url.starts_with("http://") {
                cx.open_url(url);
            }
        });
        let note = callout(Role::Neutral, t(cx, key::CHEATS_NOTES)).glyph(Icon::Info.path()).body(body);
        note.collapsible("fold-notes", !sheet.folded.contains(NOTES), move |_, _, cx| {
            list.update(cx, |list, cx| list.toggle_fold(NOTES, cx)).ok();
        })
    }
}
