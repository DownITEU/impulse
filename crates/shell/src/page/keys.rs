//! The page's own keys, seen whatever has the focus, and what covers the page from them; the search's pages.

use std::rc::Rc;

use gpui_kit::{App, Context, KeystrokeEvent, Modifiers, WeakEntity, Window};
use tweak_ui::widgets::Dialogs;

use super::Page;
use crate::{
    library::{Command, Commands},
    settings::{SettingsLink, SettingsTab},
    ui::{key, text::t},
};

impl Page {
    /// Something over the page has the input: the game, a dialog, a tour, the log or the map.
    pub(super) fn covered(&self, window: &Window, cx: &App) -> bool {
        Dialogs::of(window, cx).is_some_and(|dialogs| dialogs.any_open(cx))
            || self.first_run.read(cx).is_up()
            || self.help.read(cx).touring(cx)
            || self.log.read(cx).is_open()
            || self.layer.read(cx).is_over()
            || self.map_modal(cx)
    }

    /// Ctrl+K (the search), Ctrl+F (the mods' filter) and F1 (HELP), seen whatever has the focus (a key nobody binds
    /// reaches no element then); not over the game, a dialog or a tour.
    pub(super) fn keys(&mut self, event: &KeystrokeEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        let control = keystroke.modifiers == Modifiers::control();
        let help = keystroke.key == "f1" && !keystroke.modifiers.modified();
        let (search, filter) = (control && keystroke.key == "k", control && keystroke.key == "f");
        if !(search || filter || help) {
            return;
        }
        if self.covered(window, cx) {
            return;
        }
        if search {
            self.picker.update(cx, |picker, cx| picker.find(window, cx));
        } else if filter {
            self.cheat_list.update(cx, |list, cx| list.find(window, cx));
        } else {
            self.help.update(cx, |help, cx| help.open(window, cx));
        }
    }
}

/// Settings' pages for the search, each tagged as Settings' and opening it there.
pub(super) fn settings_pages(page: WeakEntity<Page>) -> Commands {
    Box::new(move |cx| {
        let tag = t(cx, key::SETTINGS);
        let command = |(tab, name, icon)| {
            let page = page.clone();
            let run = move |window: &mut Window, cx: &mut App| {
                page.update(cx, |page, cx| page.open_at(SettingsLink::Tab(tab), window, cx)).ok();
            };
            Command { name: t(cx, name), tag: tag.clone(), icon, run: Rc::new(run) }
        };
        SettingsTab::all().map(command).collect()
    })
}
