//! Text inputs whose placeholder follows the language, the filter box built on one, and the folder picker.

use std::path::PathBuf;

use gpui_kit::{
    App, Context, Div, Entity, FontWeight, Hsla, PathPromptOptions, SharedString, Subscription, Window,
    base::input::{InputBaseState, InputModeKind},
    component::{
        h_flex,
        input::{InputEvent, InputState},
    },
    div,
    prelude::*,
};
use i18n::Key;
use tweak_ui::{
    Text, tokens,
    widgets::{Press, TextField, WithTip, icon, icon_button, input as bare, text, text_field, tip},
};

use super::{
    assets::Icon,
    key,
    text::{Texts, t},
};

/// How much of the kit's well a field is darkened by: the well itself is too dark for a field.
const TINT: f32 = 0.4;

/// What a field and a select are sunk with.
pub fn tint(cx: &App) -> Hsla {
    tokens(cx).color.sunken.opacity(TINT)
}

/// The kit's `text_field` as every field of Settings is: darkened a little.
pub fn field(state: &Entity<InputState>, name: impl Into<SharedString>, cx: &App) -> TextField {
    text_field(state, name).bg(tint(cx))
}

/// The text of a `filter`; `V` repaints as it changes (`set_value` sends no change).
pub fn filter_input<V: 'static>(placeholder: Key, window: &mut Window, cx: &mut Context<V>) -> (Entity<InputState>, Subscription) {
    let (state, relabel) = input(placeholder, window, cx);
    let typed = cx.subscribe(&state, |_, _, event: &InputEvent, cx| {
        if matches!(event, InputEvent::Change) {
            cx.notify();
        }
    });
    (state, Subscription::join(typed, relabel))
}

/// An input whose placeholder follows the language while the subscription lives.
pub fn input<V: 'static>(placeholder: Key, window: &mut Window, cx: &mut Context<V>) -> (Entity<InputState>, Subscription) {
    let state = cx.new(|cx| InputState::new(window, cx).placeholder(t(cx, placeholder)));
    let relabel = relabel(&state, placeholder, window, cx);
    (state, relabel)
}

/// What `state` holds, trimmed; `None` when that is nothing.
pub fn trimmed(state: &Entity<InputState>, cx: &App) -> Option<String> {
    Some(state.read(cx).value().trim().to_owned()).filter(|name| !name.is_empty())
}

/// Keeps an input's placeholder in the user's language while the subscription lives.
pub fn relabel<V: 'static, M: InputModeKind>(
    state: &Entity<InputBaseState<M>>,
    placeholder: Key,
    window: &mut Window,
    cx: &mut Context<V>,
) -> Subscription {
    let state = state.downgrade();
    cx.observe_global_in::<Texts>(window, move |_, window, cx| {
        state.update(cx, |state, cx| state.set_placeholder(t(cx, placeholder), window, cx)).ok();
    })
}

/// Asks the system for one folder; `then` gets it, unless the user cancels.
pub fn choose_folder<V: 'static>(
    window: &mut Window,
    cx: &mut Context<V>,
    then: impl FnOnce(&mut V, PathBuf, &mut Window, &mut Context<V>) + 'static,
) {
    let options =
        PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some(t(cx, key::FOLDER_SELECT)), filter: None };
    let picked = cx.prompt_for_paths(options);
    cx.spawn_in(window, async move |view, cx| match picked.await {
        Ok(Ok(Some(paths))) => {
            if let Some(path) = paths.into_iter().next() {
                view.update_in(cx, |view, window, cx| then(view, path, window, cx)).ok();
            }
        }
        Ok(Err(e)) => log::warn!("folder picker: {e:#}"),
        _ => {}
    })
    .detach();
}

/// Clearing programmatically sends no change event to the list.
pub fn clear_filter<V: 'static>(id: &'static str, state: &Entity<InputState>, cx: &Context<V>) -> impl IntoElement + use<V> {
    let label = t(cx, key::CLEAR_FILTER);
    let state = state.clone();
    icon_button(id, label.clone(), icon(Icon::Close.path(), 10., tokens(cx).color.text_3), 24., cx)
        .on_press(cx.listener(move |_, _, window, cx| {
            state.update(cx, |field, cx| {
                field.set_value("", window, cx);
                field.focus(window, cx);
            });
            cx.notify();
        }))
        .tip(tip(label))
}

/// The "/" before a filter.
pub fn slash(cx: &App) -> impl IntoElement {
    text(Text::Field, "/", cx).font_weight(FontWeight::BOLD).text_color(tokens(cx).color.accent.ink)
}

/// A filter on its parent's surface; a boxed one is the kit's `text_field` with a `slash`.
pub fn filter(state: &Entity<InputState>, cx: &App) -> Div {
    h_flex().gap(tokens(cx).u(2.)).child(slash(cx)).child(div().flex_1().min_w_0().child(bare(state, Text::Field, cx)))
}
