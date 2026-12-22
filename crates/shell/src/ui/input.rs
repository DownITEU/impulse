//! Text inputs whose placeholder follows the language, the filter box built on one, and the system's file pickers.

use std::path::PathBuf;

use futures::channel::oneshot;
use gpui_kit::{
    App, Context, Entity, FileFilter, FontWeight, Hsla, PathPromptOptions, SharedString, Subscription, Window,
    base::input::{InputBaseState, InputModeKind},
    component::input::{InputEvent, InputState},
    prelude::*,
};
use i18n::Key;
use tweak_ui::{
    Text, tokens,
    widgets::{Press, TextField, WithTip, icon, icon_button, text, text_field, tip},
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

/// Repaints the owner when the filter text changes.
pub fn filter_input<V: 'static>(placeholder: Key, window: &mut Window, cx: &mut Context<V>) -> (Entity<InputState>, Subscription) {
    filter_with(placeholder, window, cx, |_, _, _| {})
}

/// Updates a cached filter before repainting. IME composition and `set_value` notify without a `Change` event.
pub fn filter_with<V: 'static>(
    placeholder: Key,
    window: &mut Window,
    cx: &mut Context<V>,
    changed: impl Fn(&mut V, &InputState, &App) + 'static,
) -> (Entity<InputState>, Subscription) {
    let (state, relabel) = input(placeholder, window, cx);
    let mut previous = state.read(cx).text().clone();
    let typed = cx.observe(&state, move |view, field, cx| {
        let field = field.read(cx);
        if field.text() != &previous {
            previous = field.text().clone();
            changed(view, field, cx);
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

/// A form's field: Enter runs `keep`, typing draws the form again, whose button waits for a name.
pub fn form_input<V: 'static>(
    placeholder: Key,
    keep: fn(&mut V, &mut Window, &mut Context<V>),
    window: &mut Window,
    cx: &mut Context<V>,
) -> (Entity<InputState>, Subscription) {
    let (state, relabel) = input(placeholder, window, cx);
    let typed = cx.subscribe_in(&state, window, move |view, _, event: &InputEvent, window, cx| match event {
        InputEvent::PressEnter { .. } => keep(view, window, cx),
        _ => cx.notify(),
    });
    (state, Subscription::join(typed, relabel))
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

/// What the system's picker is asked for.
pub enum Pick {
    File,
    Files,
    Folder,
}

/// The system's picker on `pick`; the paths taken, none when cancelled or failed.
pub fn ask_paths(pick: Pick, prompt: Key, filter: Option<FileFilter>, cx: &mut App) -> impl Future<Output = Vec<PathBuf>> + use<> {
    let folder = matches!(pick, Pick::Folder);
    let multiple = matches!(pick, Pick::Files);
    let asked =
        cx.prompt_for_paths(PathPromptOptions { files: !folder, directories: folder, multiple, prompt: Some(t(cx, prompt)), filter });
    async move { answered(asked).await.unwrap_or_default() }
}

/// A system prompt's answer; `None` when cancelled or failed.
pub async fn answered<T>(asked: oneshot::Receiver<anyhow::Result<Option<T>>>) -> Option<T> {
    match asked.await {
        Ok(Ok(answer)) => answer,
        Ok(Err(e)) => {
            log::warn!("file picker: {e:#}");
            None
        }
        Err(_) => None,
    }
}

/// Asks the system for one folder; `then` gets it, unless the user cancels.
pub fn choose_folder<V: 'static>(
    window: &mut Window,
    cx: &mut Context<V>,
    then: impl FnOnce(&mut V, PathBuf, &mut Window, &mut Context<V>) + 'static,
) {
    let picked = ask_paths(Pick::Folder, key::FOLDER_SELECT, None, cx);
    cx.spawn_in(window, async move |view, cx| {
        let Some(path) = picked.await.pop() else { return };
        view.update_in(cx, |view, window, cx| then(view, path, window, cx)).ok();
    })
    .detach();
}

pub fn clear_filter(id: &'static str, state: &Entity<InputState>, cx: &App) -> impl IntoElement + use<> {
    let label = t(cx, key::CLEAR_FILTER);
    let state = state.clone();
    icon_button(id, label.clone(), icon(Icon::Close.path(), 10., tokens(cx).color.text_3), 24., cx)
        .on_press(move |_, window, cx| {
            state.update(cx, |field, cx| {
                field.set_value("", window, cx);
                field.focus(window, cx);
            });
        })
        .tip(tip(label))
}

/// The "/" before a filter.
pub fn slash(cx: &App) -> impl IntoElement {
    text(Text::Field, "/", cx).font_weight(FontWeight::BOLD).text_color(tokens(cx).color.accent.ink)
}
