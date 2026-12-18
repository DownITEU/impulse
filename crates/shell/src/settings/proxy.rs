//! The proxy downloads and Drive take: `Settings` keeps it and puts it in force, the APP tab's field edits it. The field
//! keeps it on Enter or blur, then shows the one in force; one that did not parse stays to be fixed, said so.

use gpui_kit::{
    Context, Div, Entity, Window,
    component::{
        input::{InputEvent, InputState},
        v_flex,
    },
    prelude::*,
    px,
};
use tweak_ui::{
    Text, tokens,
    widgets::{Anchored, text},
};

use super::{Setting, Settings, SettingsView, setting};
use crate::ui::{
    input::{field, input},
    key,
    text::t,
};

impl Settings {
    pub fn proxy(&self) -> &str {
        &self.prefs.proxy
    }

    /// Puts the proxy in force and saves it; one that does not parse is neither, and `false`.
    pub fn set_proxy(&mut self, address: &str, cx: &mut Context<Self>) -> bool {
        // Parsed even when unchanged: a hand-edited file may hold one never put in force.
        let address = address.trim();
        let parsed = fetch::set_proxy(address).is_ok();
        if parsed && address != self.prefs.proxy {
            self.edit(|prefs| prefs.proxy = address.to_owned(), cx);
        }
        parsed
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

pub(super) const PROXY: Setting = Setting::new(key::PROXY, key::PROXY_HINT);

impl SettingsView {
    pub(super) fn proxy_row(&self, cx: &Context<Self>) -> Anchored<Div> {
        let (tk, name) = (tokens(cx), t(cx, key::PROXY));
        // Never the address itself: it may hold a password.
        let refused = self.proxy_refused.then(|| text(Text::Hint, t(cx, key::PROXY_REFUSED), cx).text_color(tk.color.danger.ink));
        let field = v_flex().items_end().gap(tk.u(1.)).child(field(&self.proxy, name.clone(), cx).w(px(240.))).children(refused);
        setting(&PROXY, cx).child(field)
    }

    /// A proxy that does not parse stays in the field, said so, while the one before stays in force.
    fn keep_proxy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let address = self.proxy.read(cx).value().to_string();
        match self.settings.update(cx, |settings, cx| settings.set_proxy(&address, cx)) {
            true => self.proxy_follows(window, cx),
            false => self.proxy_refused = true,
        }
        cx.notify();
    }

    /// The field shows the proxy kept.
    pub(super) fn proxy_follows(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.proxy_refused = false;
        let kept = self.settings.read(cx).proxy().to_owned();
        if self.proxy.read(cx).value() != kept.as_str() {
            self.proxy.update(cx, |state, cx| state.set_value(kept, window, cx));
        }
    }
}
