//! Controls of the mounted plugin cards.

use gpui_kit::{
    AnyElement, App, Context, Entity, Focusable, SharedString, Subscription, Window,
    component::input::{InputEvent, InputState},
    prelude::*,
    px,
};
use model::{Installed, SettingKind, SourceId, Value};
use tweak_ui::widgets::{Size, segmented, switch};

use super::{Plugins, PluginsView};
use crate::{
    settings::row,
    ui::{
        input::{field as boxed, input},
        key,
        text::text,
    },
};

pub(super) struct Field {
    state: Entity<InputState>,
    revision: usize,
    _relabel: Subscription,
    _keep: Subscription,
}

impl Field {
    fn new(
        view: gpui_kit::WeakEntity<PluginsView>,
        id: SourceId,
        name: String,
        number: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (state, relabel) = input(key::PLUGINS_VALUE, window, cx);
        let keep = cx.subscribe(&state, move |_, state, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                return;
            }
            // The focus path changes after a tab's keyed state is retired.
            let field = cx.entity();
            let Ok(plugins) = view.update(cx, |view, _| {
                match event {
                    InputEvent::Focus => view.editing = Some(field),
                    InputEvent::Blur if view.editing.as_ref() == Some(&field) => view.editing = None,
                    _ => {}
                }
                view.plugins.clone()
            }) else {
                return;
            };
            if matches!(event, InputEvent::Focus) {
                return;
            }
            let typed = state.read(cx).value().to_string();
            let Some(plugin) = plugins.read(cx).list().iter().find(|p| p.id == id && p.enabled) else { return };
            let Some(at) = plugin.settings.iter().position(|s| s.id == name) else { return };
            if plugin.values.get(at).is_none_or(|value| printed(value) == typed) {
                return;
            }
            // Invalid numbers go as text for the plugin's validation message.
            let value = match (number, typed.trim().replace(',', ".").parse::<f64>()) {
                (true, Ok(number)) => Value::Number(number),
                _ => Value::Text(typed),
            };
            plugins.update(cx, |plugins, cx| plugins.set_value(id.clone(), name.clone(), value, cx));
        });
        Self { state, revision: usize::MAX, _relabel: relabel, _keep: keep }
    }

    fn sync(&mut self, value: &Value, revision: usize, window: &mut Window, cx: &mut Context<Self>) -> Entity<InputState> {
        if self.revision != revision {
            self.revision = revision;
            let shown = printed(value);
            if !self.state.focus_handle(cx).is_focused(window) && self.state.read(cx).value() != shown.as_str() {
                self.state.update(cx, |state, cx| state.set_value(shown, window, cx));
            }
        }
        self.state.clone()
    }
}

fn printed(value: &Value) -> String {
    match value {
        Value::Text(text) => text.clone(),
        Value::Number(number) if number.fract() == 0. && number.abs() < 1e15 => format!("{number:.0}"),
        Value::Number(number) => number.to_string(),
        Value::Switch(_) => String::new(),
    }
}

fn commit(plugins: Entity<Plugins>, plugin: SourceId, setting: String, value: Value) -> impl Fn(&mut App) + 'static {
    move |cx| plugins.update(cx, |plugins, cx| plugins.set_value(plugin.clone(), setting.clone(), value.clone(), cx))
}

pub fn rows(view: &PluginsView, plugin: &Installed, window: &mut Window, cx: &mut Context<PluginsView>) -> Vec<AnyElement> {
    let revision = view.plugins.read(cx).revision;
    plugin
        .settings
        .iter()
        .zip(&plugin.values)
        .map(|(setting, value)| {
            let id = SharedString::from(setting.id.clone());
            let hint = setting.hint.as_ref().map_or_else(SharedString::default, |hint| text(cx, hint));
            let name = text(cx, &setting.label);
            let row = row(name.clone(), hint, cx).border_b_0();
            let set = |value: Value| commit(view.plugins.clone(), plugin.id.clone(), setting.id.clone(), value);
            match (&setting.kind, value) {
                (SettingKind::Switch, Value::Switch(on)) => {
                    let set = set(Value::Switch(!on));
                    row.child(switch(id, name, *on, cx).on_press(move |_, _, cx| set(cx))).into_any_element()
                }
                (SettingKind::Choice { options }, Value::Text(current)) => {
                    let labels: Vec<SharedString> = options.iter().map(|(_, label)| text(cx, label)).collect();
                    let sets: Vec<_> = options.iter().map(|(option, _)| set(Value::Text(option.clone()))).collect();
                    let at = options.iter().position(|(option, _)| option == current).unwrap_or_default();
                    row.child(segmented(id, name, labels, at, move |at, _, cx| sets[at](cx)).size(Size::Md)).into_any_element()
                }
                _ => {
                    let number = matches!(setting.kind, SettingKind::Number { .. });
                    let owner = cx.weak_entity();
                    let field = window.use_keyed_state((id, usize::from(number)), cx, |window, cx| {
                        Field::new(owner, plugin.id.clone(), setting.id.clone(), number, window, cx)
                    });
                    let state = field.update(cx, |field, cx| field.sync(value, revision, window, cx));
                    row.child(boxed(&state, name, cx).w(px(200.))).into_any_element()
                }
            }
        })
        .collect()
}
