//! The PLUGINS tab: INSTALL and the approval card, then each plugin's switch, scopes, size, failure, REMOVE and
//! settings.

use gpui_kit::{
    AnyElement, Context, Div, Entity, IntoElement, Render, Window,
    component::{h_flex, v_flex},
    prelude::*,
    px,
};
use i18n::{Arg, Key};
use model::{Approval, Installed};
use tweak_ui::{
    Role, Text, tokens,
    widgets::{Press, Size, Variant, button, callout, eyebrow, frame, hint, name, switch, text as drawn},
};

use super::{Plugins, fields};
use crate::{
    settings::{Setting, label, setting},
    ui::{
        assets::Icon,
        key,
        text::{sized, t, tf, why},
    },
};

const INSTALL: Setting = Setting::new(key::PLUGINS_INSTALL, key::PLUGINS_INSTALL_HINT);

pub struct PluginsView {
    pub(super) plugins: Entity<Plugins>,
    pub(super) fields: fields::Fields,
}

impl PluginsView {
    /// Its settings for the search, in the order drawn.
    pub fn listed() -> Vec<Setting> {
        vec![INSTALL]
    }

    pub fn new(plugins: Entity<Plugins>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe_in(&plugins, window, |view, plugins, window, cx| {
            let list = plugins.read(cx).list().to_vec();
            view.fields.sync(&list, window, cx);
            cx.notify();
        })
        .detach();
        Self { plugins, fields: fields::Fields::default() }
    }

    fn approval(&self, approval: &Approval, cx: &Context<Self>) -> Div {
        let (digest, tk) = (approval.digest.clone(), tokens(cx));
        let title = tf(cx, key::PLUGINS_APPROVE_TITLE, &[("name", Arg::Str(&approval.name)), ("version", Arg::Str(&approval.version))]);
        let approve = button("plugin-approve", t(cx, key::PLUGINS_APPROVE), Variant::Solid, Role::Accent, Size::Sm, cx)
            .on_press(cx.listener(move |view, _, _, cx| view.plugins.update(cx, |plugins, cx| plugins.approve(&digest, cx))));
        let cancel = button("plugin-cancel", t(cx, key::PLUGINS_CANCEL), Variant::Outline, Role::Neutral, Size::Sm, cx)
            .on_press(cx.listener(|view, _, _, cx| view.plugins.update(cx, |plugins, cx| plugins.cancel(cx))));
        let replaces = approval.replaces.as_ref().map(|version| hint(tf(cx, key::PLUGINS_REPLACES, &[("version", Arg::Str(version))]), cx));
        frame(cx)
            .flex()
            .flex_col()
            .gap(tk.u(2.5))
            .my(tk.u(3.))
            .p(tk.u(3.5))
            .border_color(tk.color.accent.edge)
            .child(name(title, cx))
            .children(replaces)
            .child(scope(key::PLUGINS_HOSTS, &approval.hosts, &approval.widened, cx))
            .child(scope(key::PLUGINS_LINKS, &approval.links, &approval.widened, cx))
            .child(drawn(Text::Meta, t(cx, key::PLUGINS_SANDBOX), cx).text_color(tk.color.warning.ink))
            .child(h_flex().gap(tk.u(2.)).child(approve).child(cancel))
    }

    fn plugin(&self, at: usize, plugin: &Installed, next: &mut usize, cx: &Context<Self>) -> Div {
        let size = sized(cx, plugin.bytes);
        let meta = tf(cx, key::PLUGINS_VERSION, &[("version", Arg::Str(&plugin.version)), ("size", Arg::Str(&size))]);
        let (id, on, tk) = (plugin.id.clone(), plugin.enabled, tokens(cx));
        let remove = plugin.id.clone();
        let toggle = switch(("plugin-on", at), plugin.name.clone(), on, cx).on_press(cx.listener(move |view, _, _, cx| {
            let id = id.clone();
            view.plugins.update(cx, |plugins, cx| plugins.set_enabled(id, !on, cx));
        }));
        let erase = button(("plugin-remove", at), t(cx, key::PLUGINS_REMOVE), Variant::Outline, Role::Neutral, Size::Sm, cx).on_press(
            cx.listener(move |view, _, _, cx| {
                let id = remove.clone();
                view.plugins.update(cx, |plugins, cx| plugins.remove(id, cx));
            }),
        );
        let head = h_flex().gap(tk.u(3.5)).child(label(plugin.name.clone(), meta, cx).flex_1().min_w_0()).child(toggle).child(erase);
        let settings = if plugin.enabled { fields::rows(self, plugin, next, cx) } else { Vec::new() };
        let failed = plugin.failure.as_ref().map(|failure| drawn(Text::Meta, why(cx, failure), cx).text_color(tk.color.danger.ink));
        v_flex()
            .gap(tk.u(2.))
            .py(tk.u(3.))
            .border_b_1()
            .border_color(tk.color.stroke_1)
            .child(head)
            .child(scope(key::PLUGINS_HOSTS, &plugin.hosts, &[], cx))
            .when(!plugin.links.is_empty(), |card| card.child(scope(key::PLUGINS_LINKS, &plugin.links, &[], cx)))
            .children(failed)
            .children(settings)
    }
}

/// A scope's caption and its hosts, those not approved before marked.
fn scope(caption: Key, hosts: &[String], widened: &[String], cx: &Context<PluginsView>) -> Div {
    let tk = tokens(cx);
    let hosts: Vec<AnyElement> = match hosts.is_empty() {
        true => vec![hint(t(cx, key::PLUGINS_NO_HOSTS), cx).into_any_element()],
        false => hosts
            .iter()
            .map(|host| {
                h_flex()
                    .gap(tk.u(1.5))
                    .child(drawn(Text::Code, host.clone(), cx).text_color(tk.color.text_1))
                    .when(widened.contains(host), |line| {
                        line.child(drawn(Text::Meta, t(cx, key::PLUGINS_NEW), cx).text_color(tk.color.accent.ink))
                    })
                    .into_any_element()
            })
            .collect(),
    };
    h_flex()
        .items_start()
        .gap(tk.u(3.))
        .child(eyebrow(t(cx, caption), cx).w(px(120.)).flex_none())
        .child(v_flex().gap(tk.u(0.5)).children(hosts))
}

impl Render for PluginsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let plugins = self.plugins.read(cx);
        let (list, approval, failure) = (plugins.list().to_vec(), plugins.approval().cloned(), plugins.failure().cloned());
        let tk = tokens(cx);
        let pick = |id: &'static str, caption: Key, zip: bool| {
            button(id, t(cx, caption), Variant::Outline, Role::Neutral, Size::Sm, cx)
                .on_press(cx.listener(move |view, _, _, cx| view.plugins.update(cx, |plugins, cx| plugins.pick(zip, cx))))
        };
        let picks = h_flex().gap(tk.u(2.)).child(pick("plugin-folder", key::PLUGINS_FOLDER, false)).child(pick(
            "plugin-zip",
            key::PLUGINS_ZIP,
            true,
        ));
        let install = setting(&INSTALL, cx).child(picks);
        let mut next = 0;
        let cards: Vec<Div> = list.iter().enumerate().map(|(at, plugin)| self.plugin(at, plugin, &mut next, cx)).collect();
        // The format and the host may still change, so it stays in view for as long as plugins are alpha.
        let warning =
            callout(Role::Warning, t(cx, key::ALPHA)).description(t(cx, key::PLUGINS_ALPHA_HINT)).glyph(Icon::Warn.path()).my(tk.u(2.5));
        v_flex()
            .child(warning)
            .child(install)
            .children(failure.map(|failure| drawn(Text::Meta, why(cx, &failure), cx).pt(tk.u(2.5)).text_color(tk.color.danger.ink)))
            .children(approval.map(|approval| self.approval(&approval, cx)))
            .when(list.is_empty(), |tab| tab.child(hint(t(cx, key::PLUGINS_NONE), cx).py(tk.u(3.5))))
            .children(cards)
    }
}
