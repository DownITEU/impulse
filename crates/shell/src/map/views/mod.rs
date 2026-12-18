//! The user's views of a map: VIEW's face and list (`ViewPicker`), SAVE VIEW and RENAME VIEW (`ViewEditor`), the bar of
//! a changed one and the reminder on the map while one is on (`Reminder`).

mod editor;
mod picker;
mod reminder;

use client::map::state::{Builtin, CurrentView, Filters, Layers, Tally};
use gpui_kit::{
    App, Div, Entity, FocusHandle, SharedString,
    component::{h_flex, v_flex},
    prelude::*,
};
use i18n::{Arg, Key};
use model::Map;
use tweak_ui::{
    Role, Text, tokens,
    widgets::{Press, Size, Variant, button, text},
};

pub use picker::ViewPicker;
pub use reminder::Reminder;

use super::{board::Board, named_regions};
use crate::ui::{
    key,
    text::{t, tf},
};

/// What VIEW shows: the user's view by name, a built-in one or CUSTOM with how many places show.
pub fn face(board: &Board, current: CurrentView, shown: usize, cx: &App) -> SharedString {
    match current {
        CurrentView::Own { at, .. } => board.saved.views()[at].name.clone().into(),
        CurrentView::Pack { pack, at, .. } => board.saved.packs()[pack].views()[at].name.clone().into(),
        CurrentView::Builtin(view) => counted(builtin_name(view), shown, cx),
        CurrentView::Custom => counted(key::MAP_VIEW_CUSTOM, shown, cx),
    }
}

fn builtin_name(view: Builtin) -> Key {
    match view {
        Builtin::Everything => key::MAP_VIEW_EVERYTHING,
        Builtin::Unfound => key::MAP_UNFOUND,
        Builtin::Found => key::MAP_FOUND,
        Builtin::Nothing => key::MAP_VIEW_NOTHING,
    }
}

fn builtin(view: Builtin, Tally { found, total }: Tally, cx: &App) -> SharedString {
    let count = match view {
        Builtin::Everything => total,
        Builtin::Unfound => total - found,
        Builtin::Found => found,
        Builtin::Nothing => return t(cx, key::MAP_VIEW_NOTHING),
    };
    counted(builtin_name(view), count, cx)
}

fn counted(view: Key, count: usize, cx: &App) -> SharedString {
    tf(cx, key::MAP_VIEW_COUNT, &[("view", Arg::Str(&t(cx, view))), ("count", Arg::Num(count as f64))])
}

/// Under VIEW while the view on differs from what it keeps: RESET, UPDATE (the user's own), SAVE AS NEW…. `back` takes
/// the focus from the bar, which goes with them.
pub fn changed(board: &Entity<Board>, picker: &Entity<ViewPicker>, own: bool, back: &FocusHandle, cx: &App) -> Div {
    let tk = tokens(cx);
    let act = |id: &'static str, name: Key, variant, role| button(id, t(cx, name), variant, role, Size::Sm, cx);
    let (reset, update, picker) = ((board.clone(), back.clone()), (board.clone(), back.clone()), picker.clone());
    let update = own.then(|| {
        act("map-view-update", key::MAP_VIEW_UPDATE, Variant::Soft, Role::Accent).on_press(move |_, window, cx| {
            window.focus(&update.1, cx);
            update.0.update(cx, |board, cx| board.views(|saved, _| saved.update_view(), cx))
        })
    });
    let buttons = h_flex()
        .gap(tk.u(1.5))
        .child(act("map-view-reset", key::MAP_VIEW_RESET, Variant::Ghost, Role::Neutral).on_press(move |_, window, cx| {
            window.focus(&reset.1, cx);
            reset.0.update(cx, |board, cx| board.views(|saved, _| saved.reset_view(), cx))
        }))
        .children(update)
        .child(
            act("map-view-save-new", key::MAP_VIEW_SAVE_NEW, Variant::Ghost, Role::Neutral)
                .on_press(move |_, window, cx| picker.update(cx, |picker, cx| picker.save_as(window, cx))),
        );
    v_flex()
        .px(tk.u(3.5))
        .pt(tk.u(2.))
        .gap(tk.u(1.5))
        .child(text(Text::Hint, t(cx, key::MAP_VIEW_CHANGED), cx).text_color(tk.color.text_3))
        .child(buttons)
}

/// The groups `filters` show, in words.
fn groups(filters: &Filters, layers: &Layers, cx: &App) -> SharedString {
    some(layers.groups().map(|group| (group.name.as_str(), !filters.hides(&group.id))), cx)
}

/// The named regions `filters` show, in words (a region in parts shows while any part does); `None` on a map without.
fn regions(filters: &Filters, map: &Map, cx: &App) -> Option<SharedString> {
    let regions = named_regions(map);
    let shown = |parts: &[String]| parts.iter().any(|id| !filters.hidden_regions.contains(id));
    (!regions.is_empty()).then(|| some(regions.iter().map(|(region, parts)| (region.name.as_str(), shown(parts))), cx))
}

/// The found filter, and TELEPORTABLE ONLY.
fn found(filters: &Filters, cx: &App) -> SharedString {
    let found = match (filters.unfound_only, filters.found_only) {
        (true, _) => t(cx, key::MAP_UNFOUND),
        (_, true) => t(cx, key::MAP_FOUND),
        _ => t(cx, key::MAP_VIEW_ALL),
    };
    match filters.teleport_only {
        true => format!("{found} · {}", t(cx, key::MAP_TELEPORTABLE_ONLY)).into(),
        false => found,
    }
}

/// ALL, NONE, or the names shown and how many of how many.
fn some<'a>(items: impl Iterator<Item = (&'a str, bool)>, cx: &App) -> SharedString {
    let (mut names, mut all) = (Vec::new(), 0);
    for (name, shown) in items {
        all += 1;
        if shown {
            names.push(name);
        }
    }
    match names.len() {
        0 => t(cx, key::MAP_VIEW_NONE),
        shown if shown == all => t(cx, key::MAP_VIEW_ALL),
        shown => {
            let args = [("names", Arg::Str(&names.join(", "))), ("shown", Arg::Num(shown as f64)), ("all", Arg::Num(all as f64))];
            tf(cx, key::MAP_VIEW_SOME, &args)
        }
    }
}
