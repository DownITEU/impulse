//! The list's headers: a section's, a deeper group's, and the line that folds what cannot be set.

use std::hash::{DefaultHasher, Hash, Hasher};

use client::trainer::PINNED;
use gpui_kit::{Context, Div, SharedString, component::h_flex, div, prelude::*, px};
use i18n::Arg;
use tweak_ui::{
    Text, tokens,
    widgets::{Collapsible, Press, collapsible, icon, icon_button, text},
};

use super::CheatList;
use crate::ui::{assets::Icon, key, text::tf};

/// A header's counts: its rows, and how many of them are on.
#[derive(Clone, Copy)]
pub(super) struct Counts {
    pub rows: usize,
    pub live: usize,
}

impl CheatList {
    /// `fold`: whether it is folded, `None` while filtering (open, nothing to press); `why`: what locks the rows, said
    /// instead of the count of those on.
    pub(super) fn section(
        &self,
        (id, title): (&str, SharedString),
        counts: Counts,
        fold: Option<bool>,
        why: Option<SharedString>,
        cx: &Context<Self>,
    ) -> Div {
        let tk = tokens(cx);
        let id = id.to_owned();
        h_flex()
            .h(px(40.))
            .flex_none()
            .px(tk.u(4.))
            .gap(tk.u(2.5))
            .when(id == PINNED, |header| header.child(icon(Icon::Pin.path(), 13., tk.color.accent.ink)))
            .child(text(Text::Group, title.clone(), cx))
            .child(text(Text::Meta, format!("{:02}", counts.rows), cx).text_color(tk.color.text_3))
            .child(div().flex_1())
            .children(aside(counts, why, cx))
            .when_some(fold, |header, folded| {
                let chevron = if folded { Icon::ChevronRight } else { Icon::ChevronDown };
                header.child(
                    icon_button(("fold", key(&id)), title, icon(chevron.path(), 13., tk.color.text_3), 26., cx)
                        .on_press(cx.listener(move |list, _, _, cx| list.toggle_fold(&id, cx))),
                )
            })
    }

    /// A group below a section, `level` deep: its own fold and count.
    pub(super) fn group(
        &self,
        (id, name): (&str, SharedString),
        level: usize,
        counts: Counts,
        fold: Option<bool>,
        cx: &Context<Self>,
    ) -> Collapsible {
        let tk = tokens(cx);
        let header = h_flex()
            .gap(tk.u(2.))
            .child(text(Text::Label, name.clone(), cx).text_color(tk.color.text_2))
            .child(text(Text::Meta, format!("{:02}", counts.rows), cx).text_color(tk.color.text_3))
            .child(div().flex_1())
            .children(aside(counts, None, cx));
        let group = collapsible(header).level(level);
        match fold {
            Some(folded) => {
                let (id, list) = (id.to_owned(), cx.weak_entity());
                group.fold(("group", key(&id)), name, !folded, move |_, _, cx| {
                    list.update(cx, |list, cx| list.toggle_fold(&id, cx)).ok();
                })
            }
            None => group,
        }
    }

    /// What cannot be set in a section or group: `count` rows of `kinds`, opened for the session; open with nothing to
    /// press while filtering.
    pub(super) fn unsupported(
        &self,
        (id, level): (String, usize),
        (count, kinds): (usize, &str),
        open: Option<bool>,
        cx: &Context<Self>,
    ) -> Collapsible {
        let count = Arg::Num(count as f64);
        let said = match kinds.is_empty() {
            true => tf(cx, key::CHEATS_UNSUPPORTED_COUNT, &[("count", count)]),
            false => tf(cx, key::CHEATS_UNSUPPORTED_FOLD, &[("count", count), ("kinds", Arg::Str(kinds))]),
        };
        let line = collapsible(said.clone()).inline(level);
        let list = cx.weak_entity();
        match open {
            Some(open) => line.fold(("unsupported", key(&id)), said, open, move |_, _, cx| {
                list.update(cx, |list, cx| list.toggle_unsupported(&id, cx)).ok();
            }),
            None => line,
        }
    }
}

/// A header's element key from its fold id, not its line: GPUI's focus and hover follow the key, and a line moves when
/// a pin from the remote panel adds one above.
fn key(id: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    id.hash(&mut hasher);
    hasher.finish()
}

/// Why the rows are locked, else how many are on.
fn aside(counts: Counts, why: Option<SharedString>, cx: &Context<CheatList>) -> Option<Div> {
    let tk = tokens(cx);
    match why {
        Some(why) => Some(text(Text::Meta, why, cx).text_color(tk.color.text_3)),
        None => (counts.live > 0).then(|| {
            text(Text::Meta, tf(cx, key::CHEATS_ON, &[("count", Arg::Num(counts.live as f64))]), cx).text_color(tk.color.accent.ink)
        }),
    }
}
