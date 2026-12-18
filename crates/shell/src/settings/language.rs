//! The APP tab's language row: language dropdown, override badge, coverage and disk tools.

use std::iter;

use gpui_kit::{App, Context, Div, SharedString, Window, component::h_flex, div, prelude::*, px};
use i18n::{Arg, LANGUAGES, Language};
use tweak_ui::{
    Role, tokens,
    widgets::{Dropdown, MenuEvent, Press, Size, Variant, WithTip, badge, button, tip},
};

use super::{Setting, SettingsView, setting, view::Menu};
use crate::ui::{
    key,
    select::select_face,
    text::{t, tf},
};

pub(super) const LANGUAGE: Setting = Setting::new(key::LANGUAGE, key::LANGUAGE_HINT);

impl SettingsView {
    pub(super) fn language_row(&self, cx: &mut Context<Self>) -> Div {
        let settings = self.settings.read(cx);
        let prefs = settings.prefs();
        let has_override = settings.has_override();
        let names: Vec<SharedString> =
            languages().map(|ours| ours.map_or_else(|| t(cx, key::LANGUAGE_SYSTEM), |ours| option(ours, cx))).collect();
        let current = languages().position(|ours| ours == prefs.chosen()).unwrap_or_default();
        let (settings_entity, view) = (self.settings.clone(), cx.weak_entity());
        let on_event = move |event, _: &mut Window, cx: &mut App| {
            if let MenuEvent::Pick(at) = event {
                let tag = languages().nth(at).flatten().map(|ours| ours.tag.to_owned());
                settings_entity.update(cx, |settings, cx| settings.edit(|prefs| prefs.language = tag, cx));
            }
            view.update(cx, |view, cx| {
                view.menu = matches!(event, MenuEvent::Open(true)).then_some(Menu::Language);
                cx.notify();
            })
            .ok();
        };
        let dropdown =
            Dropdown::new(|label| select_face("language", label, cx).w(px(200.)), t(cx, key::LANGUAGE), names, current, on_event)
                .open(self.menu == Some(Menu::Language));
        let tk = tokens(cx);
        let status =
            h_flex().items_center().gap(tk.u(2.)).when(has_override, |row| row.child(badge(t(cx, key::LANGUAGE_OVERRIDE), Role::Accent)));
        let tools = h_flex()
            .items_center()
            .gap(tk.u(1.5))
            .child(
                button("language-folder", t(cx, key::LANGUAGE_FOLDER), Variant::Outline, Role::Neutral, Size::Sm, cx)
                    .on_press(cx.listener(|view, _, _, cx| view.settings.update(cx, |settings, cx| settings.open_locales(cx))))
                    .tip(tip(t(cx, key::LANGUAGE_FOLDER_TIP))),
            )
            .child(
                button("language-export", t(cx, key::LANGUAGE_EXPORT), Variant::Outline, Role::Neutral, Size::Sm, cx)
                    .on_press(cx.listener(|view, _, _, cx| view.settings.update(cx, |settings, cx| settings.export_language(cx))))
                    .tip(tip(t(cx, key::LANGUAGE_EXPORT_TIP))),
            )
            .child(
                button("language-reload", t(cx, key::LANGUAGE_RELOAD), Variant::Outline, Role::Neutral, Size::Sm, cx)
                    .on_press(cx.listener(|view, _, _, cx| view.settings.update(cx, |settings, cx| settings.reload(cx))))
                    .tip(tip(t(cx, key::LANGUAGE_RELOAD_TIP))),
            );
        let bar = h_flex().flex_wrap().items_center().justify_between().gap(tk.u(2.)).pb(tk.u(2.5)).child(status).child(tools);
        div()
            .flex()
            .flex_col()
            .border_b_1()
            .border_color(tk.color.stroke_1)
            .child(setting(&LANGUAGE, cx).border_b_0().pb(tk.u(1.5)).child(dropdown))
            .child(bar)
    }
}

/// A language's name, with how much of English it has when not all.
fn option(language: Language, cx: &App) -> SharedString {
    match i18n::percent(language.tag).filter(|&percent| percent < 100) {
        Some(percent) => tf(cx, key::LANGUAGE_OPTION, &[("name", Arg::Str(language.name)), ("percent", Arg::Num(f64::from(percent)))]),
        None => language.name.into(),
    }
}

/// The language menu: the system's (`None`), then each language we ship.
fn languages() -> impl Iterator<Item = Option<Language>> {
    iter::once(None).chain(LANGUAGES.iter().copied().map(Some))
}
