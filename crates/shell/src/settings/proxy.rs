//! The proxy downloads and Drive take: `Settings` keeps it and puts it in force, the APP tab's field edits it. The field
//! keeps it on Enter or blur, then shows the one in force: one that did not parse goes back.

use gpui_kit::{
    Context, Div, Entity, Window,
    component::input::{InputEvent, InputState},
    prelude::*,
    px,
};

use super::{Settings, SettingsView, view::row};
use crate::ui::{
    input::{field, input},
    key,
    text::t,
};

impl Settings {
    pub fn proxy(&self) -> &str {
        &self.prefs.proxy
    }

    /// Puts the proxy in force and saves it; one that does not parse is neither.
    pub fn set_proxy(&mut self, address: &str, cx: &mut Context<Self>) {
        let address = address.trim();
        if address != self.prefs.proxy && fetch::set_proxy(address).is_ok() {
            self.edit(|prefs| prefs.proxy = address.to_owned(), cx);
        }
    }
}

/// The loaded proxy in force; one that does not parse (a hand-edited file) leaves the system's.
pub(super) fn use_proxy(address: &str) {
    // The error never quotes the address: it may hold a password.
    if let Err(e) = fetch::set_proxy(address) {
        log::warn!("proxy not used: {e}");
    }
}

/// The APP tab's field.
pub(super) fn proxy_field(window: &mut Window, cx: &mut Context<SettingsView>) -> Entity<InputState> {
    let (state, relabel) = input(key::PROXY_PLACEHOLDER, window, cx);
    relabel.detach();
    cx.subscribe_in(&state, window, |view, _, event: &InputEvent, window, cx| {
        if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
            view.keep_proxy(window, cx);
        }
    })
    .detach();
    state
}

impl SettingsView {
    pub(super) fn proxy_row(&self, cx: &Context<Self>) -> Div {
        let name = t(cx, key::PROXY);
        row(name.clone(), t(cx, key::PROXY_HINT), cx).child(field(&self.proxy, name, cx).w(px(240.)))
    }

    fn keep_proxy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let address = self.proxy.read(cx).value().to_string();
        self.settings.update(cx, |settings, cx| settings.set_proxy(&address, cx));
        self.proxy_follows(window, cx);
    }

    /// The field shows the proxy kept.
    pub(super) fn proxy_follows(&self, window: &mut Window, cx: &mut Context<Self>) {
        let kept = self.settings.read(cx).proxy().to_owned();
        if self.proxy.read(cx).value() != kept.as_str() {
            self.proxy.update(cx, |state, cx| state.set_value(kept, window, cx));
        }
    }
}
