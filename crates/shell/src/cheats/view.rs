//! Layout and the Pinned tab are trainer preferences, Active is the run's. Typed text belongs only to the open list.

use client::profile::{ModLayout, TrainerProfile};
use gpui_kit::{App, Context, Div, IntoElement, SharedString, component::h_flex, div, prelude::*, px};
use i18n::Arg;
use tweak_ui::{
    Text, tokens,
    widgets::{Press, Size, WithTip, clipped, icon, icon_button, segmented, text, tip},
};

use super::{CheatList, Printed, controls::column, shown::Shown};
use crate::ui::{
    assets::Icon,
    key,
    text::{t, tf},
};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Scope {
    All,
    Pinned,
    Active,
}

#[derive(Clone, Copy, Hash)]
pub(super) struct View {
    pub layout: ModLayout,
    pub numbers: bool,
    pub digits: usize,
    pub narrow_depth: Option<usize>,
}

const MAX_DEPTH: usize = 7;

/// Keep room for the name, its actions and the value as the dock narrows.
pub(super) fn narrow_depth(width: gpui_kit::Pixels, cx: &App) -> Option<usize> {
    (width < px(580.)).then(|| {
        let levels = (width - px(400.)) / tweak_ui::widgets::indent(1, cx);
        (levels as usize).clamp(1, MAX_DEPTH)
    })
}

impl View {
    pub fn size(self) -> Size {
        if self.layout == ModLayout::List { Size::Md } else { Size::Sm }
    }

    pub fn inset(self) -> f32 {
        if self.narrow_depth.is_some() {
            return 6.;
        }
        if self.layout == ModLayout::List { 16. } else { 10. }
    }

    pub fn pitch(self, cx: &App) -> f32 {
        let padding = if self.layout == ModLayout::List { 14. } else { 5. };
        tokens(cx).character.controls[self.size() as usize].height + padding
    }

    pub fn gap(self) -> f32 {
        if self.narrow_depth.is_some() {
            5.
        } else if self.layout == ModLayout::List {
            12.
        } else {
            8.
        }
    }

    pub fn gutter(self, cx: &App) -> gpui_kit::Pixels {
        if !self.numbers {
            return px(0.);
        }
        let tk = tokens(cx);
        let digit = tk.text(tk.character.of_text(Text::Meta).size) * 0.65;
        (digit * self.digits as f32).ceil() + tk.u(if self.layout == ModLayout::List { 2.5 } else { 0.5 })
    }

    pub fn key_width(self) -> f32 {
        if self.narrow_depth.is_some() { 72. } else { 142. }
    }

    pub fn indent(self, level: usize) -> usize {
        level.min(self.narrow_depth.unwrap_or(MAX_DEPTH))
    }
}

impl CheatList {
    /// Show them looks past the tab, which is back after it.
    pub(super) fn scope(&self, profile: &TrainerProfile) -> Scope {
        if self.only_refused {
            Scope::All
        } else if self.printed.as_ref().and_then(|p| p.run).is_some_and(|id| self.active_in.contains(&id)) {
            Scope::Active
        } else if profile.pinned_only {
            Scope::Pinned
        } else {
            Scope::All
        }
    }

    pub(super) fn set_scope(&mut self, scope: Scope, cx: &mut Context<Self>) {
        let Some(game) = self.selected(cx) else { return };
        if scope != Scope::Active {
            self.trainers.update(cx, |trainers, cx| trainers.set_pinned_only(&game, scope == Scope::Pinned, cx));
        }
        if let Some(id) = self.attempt(cx) {
            if scope == Scope::Active {
                self.active_in.insert(id);
            } else {
                self.active_in.remove(&id);
            }
        }
        (self.only_refused, self.shown) = (false, None);
        cx.notify();
    }

    pub(super) fn scopes(&self, shown: &Shown, cx: &Context<Self>) -> impl IntoElement + use<> {
        let counted = |label, n: usize| tf(cx, key::CHEATS_MATCH, &[("name", Arg::Str(&t(cx, label))), ("count", Arg::Num(n as f64))]);
        let choices = [
            (Scope::All, t(cx, key::CHEATS_ALL), Icon::Layers),
            (Scope::Pinned, counted(key::CHEATS_PINNED, shown.listing.pinned), Icon::Pin),
            (Scope::Active, counted(key::RUN_ACTIVE, if shown.running { shown.listing.active } else { 0 }), Icon::Zap),
        ];
        let owner = self.owner(cx);
        let scopes = choices.each_ref().map(|choice| choice.0);
        let icons = choices.each_ref().map(|choice| choice.2.path());
        let selected = scopes.iter().position(|scope| *scope == shown.scope).unwrap();
        let captions = choices.map(|(_, caption, _)| caption);
        segmented("mod-filter", t(cx, key::CHEATS_FILTER), captions, selected, move |at, _, cx| {
            owner.update(cx, |list, cx| {
                list.set_scope(scopes[at], cx);
                list.selection = None;
            });
        })
        .size(Size::Sm)
        .when(self.narrow_depth.is_some(), |bar| bar.icons(icons))
        .flex_none()
    }

    pub(super) fn view_tools(&self, shown: &Shown, cx: &Context<Self>) -> Div {
        let tk = tokens(cx);
        let numbers = shown.view.numbers;
        let ink = if numbers { tk.color.accent.ink } else { tk.color.text_3 };
        let label = t(cx, key::OVERLAY_MODS_NUMBERS);
        let numbers = icon_button("row-numbers", label.clone(), icon(Icon::Numbers.path(), 15., ink), 26., cx)
            .when(numbers, |b| b.bg(tk.color.accent.soft))
            .on_press(self.action(cx, move |list, _, _, cx| {
                if let Some(game) = list.selected(cx) {
                    list.trainers.update(cx, |trainers, cx| trainers.set_numbers(&game, !numbers, cx));
                }
            }))
            .tip(tip(label));
        let fold = |folded, label, glyph: Icon| {
            let said = t(cx, label);
            icon_button(glyph.path(), said.clone(), icon(glyph.path(), 14., tk.color.text_3), 26., cx)
                .on_press(self.action(cx, move |list, _, window, cx| {
                    let Some(game) = list.selected(cx) else { return };
                    list.clear_filters(window, cx);
                    list.trainers.update(cx, |trainers, cx| trainers.fold_all(&game, folded, cx));
                }))
                .tip(tip(said))
        };
        h_flex()
            .flex_none()
            .gap(tk.u(1.5))
            .when(self.docked.is_none(), |bar| bar.child(numbers))
            .child(fold(true, key::MAP_FOLD_ALL, Icon::Shrink))
            .child(fold(false, key::MAP_UNFOLD_ALL, Icon::Expand))
    }

    pub(super) fn columns(&self, printed: &Printed, shown: &Shown, count: SharedString, cx: &Context<Self>) -> Div {
        let tk = tokens(cx);
        let view = shown.view;
        let path = self.selection.as_ref().map(|(_, path)| path.clone());
        h_flex()
            .px(px(view.inset()))
            .gap(px(view.gap()))
            .py(tk.u(1.))
            .text_color(tk.color.text_3)
            .child(text(Text::Meta, count, cx).flex_none())
            .child(div().flex_1().min_w_0().children(path.map(|path| clipped("mod-path", Text::Meta, path))))
            .when(shown.caps, |bar| {
                bar.child(clipped("keys-label", Text::Meta, t(cx, key::HOTKEYS_BUTTON)).min_w_0().max_w(px(view.key_width())))
            })
            .child(
                h_flex()
                    .flex_none()
                    .w(px(column(printed, tk, view.size())))
                    .justify_end()
                    .child(clipped("value-label", Text::Meta, t(cx, key::CHEATS_STATE)).min_w_0()),
            )
    }
}
