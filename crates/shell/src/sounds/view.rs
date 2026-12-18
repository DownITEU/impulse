//! The SOUNDS tab: a row per cue with LISTEN, the file to play instead, and its switch.

use gpui_kit::{
    Context, Entity, IntoElement, Render, Window,
    component::{h_flex, v_flex},
    prelude::*,
};
use i18n::Key;
use sound::Cue;
use tweak_ui::{
    tokens,
    widgets::{Press, WithTip, icon, icon_button, switch, tip},
};

use super::Cues;
use crate::{
    settings::{Setting, Settings, setting, setting_about},
    ui::{assets::Icon, key, text::t},
};

/// Each cue's id, title and hint.
const ROWS: [(Cue, &str, Key, Key); 7] = [
    (Cue::ToggleOn, "toggle-on", key::SOUNDS_TOGGLE_ON, key::SOUNDS_TOGGLE_ON_HINT),
    (Cue::ToggleOff, "toggle-off", key::SOUNDS_TOGGLE_OFF, key::SOUNDS_TOGGLE_OFF_HINT),
    (Cue::Slider, "slider", key::SOUNDS_SLIDER, key::SOUNDS_SLIDER_HINT),
    (Cue::Number, "number", key::SOUNDS_NUMBER, key::SOUNDS_NUMBER_HINT),
    (Cue::Button, "button", key::SOUNDS_BUTTON, key::SOUNDS_BUTTON_HINT),
    (Cue::Selection, "selection", key::SOUNDS_SELECTION, key::SOUNDS_SELECTION_HINT),
    (Cue::Rejected, "rejected", key::SOUNDS_REJECTED, key::SOUNDS_REJECTED_HINT),
];

/// A cue's row, for the page and the search alike.
fn cue_row(&(_, _, title, hint): &(Cue, &str, Key, Key)) -> Setting {
    Setting::new(title, hint)
}

pub struct SoundsView {
    settings: Entity<Settings>,
    cues: Entity<Cues>,
}

impl SoundsView {
    pub fn new(settings: Entity<Settings>, cues: Entity<Cues>, cx: &mut Context<Self>) -> Self {
        cx.observe(&settings, |_, _, cx| cx.notify()).detach();
        cx.observe(&cues, |_, _, cx| cx.notify()).detach();
        Self { settings, cues }
    }

    /// Its settings for the search, in the order drawn.
    pub fn listed() -> Vec<Setting> {
        ROWS.iter().map(cue_row).collect()
    }
}

impl Render for SoundsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (refused, tk) = (self.cues.read(cx).refused(), tokens(cx));
        let glyph = |shape: Icon| icon(shape.path(), 12., tk.color.text_3);
        let rows = ROWS.iter().enumerate().map(|(at, row @ &(cue, id, ..))| {
            let entry = cue_row(row);
            let sounds = &self.settings.read(cx).prefs().cues;
            let on = sounds.plays(cue);
            let file = sounds.file(cue).and_then(|file| file.file_name()).map(|name| name.to_string_lossy().into_owned());
            let (listen, choose, reset) = (t(cx, key::SOUNDS_LISTEN), t(cx, key::SOUNDS_CHOOSE), t(cx, key::SOUNDS_RESET));
            let listen = icon_button(("listen", at), listen.clone(), glyph(Icon::Play), 28., cx)
                .on_press(cx.listener(move |view, _, _, cx| view.cues.read(cx).play(cue, cx)))
                .tip(tip(listen));
            let choose = icon_button(("choose", at), choose.clone(), glyph(Icon::Folder), 28., cx)
                .on_press(cx.listener(move |view, _, _, cx| view.cues.update(cx, |cues, cx| cues.choose(cue, cx))))
                .tip(tip(choose));
            let reset = icon_button(("reset", at), reset.clone(), glyph(Icon::Close), 28., cx)
                .on_press(cx.listener(move |view, _, _, cx| view.cues.update(cx, |cues, cx| cues.clear(cue, cx))))
                .tip(tip(reset));
            let toggle = switch(id, t(cx, entry.title), on, cx).ml(tk.u(1.5)).on_press(cx.listener(move |view, _, _, cx| {
                view.settings.update(cx, |settings, cx| settings.edit(|prefs| prefs.cues.set(cue, !on), cx));
            }));
            let buttons = h_flex().gap(tk.u(1.)).child(listen).child(choose).when(file.is_some(), |row| row.child(reset)).child(toggle);
            let row = match (&file, refused == Some(cue)) {
                (_, true) => setting_about(&entry, t(cx, key::SOUNDS_REFUSED), cx),
                (Some(name), _) => setting_about(&entry, name.clone(), cx),
                _ => setting(&entry, cx),
            };
            row.when(at + 1 == ROWS.len(), |row| row.border_b_0()).child(buttons)
        });
        v_flex().flex_1().children(rows)
    }
}
