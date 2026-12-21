//! The stage owns the queue; its sibling draws progress without repainting terrain.

mod job;

use std::rc::Rc;

use client::media::preload::{Include, MAX_PARALLEL, Progress};
use gpui_kit::{
    App, Context, Div, Entity, FocusHandle, IntoElement, Render, SharedString, TextTransform, Window,
    component::{h_flex, v_flex},
    div,
    prelude::*,
    px,
};
use i18n::{Arg, Key};
use tweak_ui::{
    Radius, Role, Text, tokens,
    widgets::{
        Dropdown, KEY_CONTEXT, MenuEvent, Press, Size, Slider, SliderLook, Variant, WithTip, badge, button, caption, checkbox, clipped,
        icon, icon_button, list_row, pop, pressable, progress, text, tip, well,
    },
};

use super::{Menu, Stage};
use crate::{
    map::{BUTTON, CONTROLS},
    ui::{
        assets::Icon,
        key,
        text::{sized, t, tf},
    },
};
pub(super) use job::{Changed, Download};
use job::{Counts, Details, Display, fraction, percent};
use tweak_ui::widgets::MultiSelection;

/// The popover's width, and its padding in units: a field inside is as wide, less the padding on both sides.
const POPOVER: f32 = 300.;
const PADDING: f32 = 3.;

fn file_count(n: usize, cx: &App) -> SharedString {
    let mut value = n.to_string();
    let mut end = value.len();
    while end > 3 {
        end -= 3;
        value.insert_str(end, &t(cx, key::NUMBER_GROUP));
    }
    value.into()
}

pub(in crate::map) struct DownloadView {
    stage: Entity<Stage>,
    focus: FocusHandle,
    display: Display,
    compact: bool,
    help: bool,
    regions_open: bool,
}

impl DownloadView {
    pub(in crate::map) fn new(stage: Entity<Stage>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = stage.read(cx).corner_focus.clone();
        // Reading the stage in render would invalidate the cached chip on every pan.
        cx.subscribe_in(&stage, window, |view, stage, _: &Changed, window, cx| {
            let stage = stage.read(cx);
            let display = stage.display();
            if let Display::Open(..) = display {
                let board = stage.board.read(cx);
                view.compact = board.selected.is_some() || board.open_mark().is_some();
            } else {
                view.help = false;
                if matches!(view.display, Display::Open(..)) && view.focus.contains_focused(window, cx) {
                    let focus = stage.focus.clone();
                    focus.focus(window, cx);
                }
            }
            view.regions_open &= view.display.picker().zip(display.picker()).is_some_and(|(old, new)| old.same_options(new));
            view.display = display;
            cx.notify();
        })
        .detach();
        Self { stage, focus, display: Display::Hidden, compact: false, help: false, regions_open: false }
    }

    fn status(step: Progress) -> (Icon, Role) {
        if !step.finished() {
            (Icon::Download, Role::Accent)
        } else if step.full || step.failed != 0 {
            (Icon::Info, Role::Warning)
        } else {
            (Icon::Check, Role::Success)
        }
    }

    fn chip(&self, step: Progress, window: &Window, cx: &App) -> Div {
        let tk = tokens(cx);
        let (glyph, role) = Self::status(step);
        let ink = tk.color.tone(role).ink;
        let percent = Self::percent(step, cx);
        let line =
            h_flex().justify_between().child(icon(glyph.path(), 13., ink)).child(text(Text::Code, percent.clone(), cx).text_color(ink));
        let bar = progress("pin-download-bar", percent, fraction(step)).role(role).thin();
        let open = pressable("pin-download-chip", t(cx, key::MAP_DOWNLOAD_TITLE), Variant::Ghost, role, Size::Sm, cx)
            .size_full()
            .px(tk.u(2.))
            .aria_expanded(false)
            .child(v_flex().w_full().gap(tk.u(0.5)).child(line).child(bar))
            .on_press(window.listener_for(&self.stage, |stage, _, window, cx| {
                stage.take_focus(window, cx);
                stage.set_menu(Menu::Media, window, cx);
            }));
        pop(cx).rounded(tk.radius(Radius::Base)).w(px(84.)).h(px(BUTTON)).child(open)
    }

    fn percent(step: Progress, cx: &App) -> SharedString {
        tf(cx, key::MAP_DOWNLOAD_PERCENT, &[("percent", Arg::Num(percent(step) as f64))])
    }

    fn parallel(&self, value: u8, cx: &App) -> Div {
        let label = t(cx, key::MAP_DOWNLOAD_PARALLEL);
        let row = h_flex()
            .justify_between()
            .gap(tokens(cx).u(2.))
            .child(clipped("pin-download-limit-label", Text::Body, label.clone()).min_w_0())
            .child(badge(value.to_string(), Role::Neutral));
        let stage = self.stage.downgrade();
        let slider = Slider::new("pin-download-parallel", label, value as f32, (1., MAX_PARALLEL as f32), move |n, _, cx| {
            _ = stage.update(cx, |stage, cx| stage.set_parallel(n.round() as u8, cx));
        })
        .steps(MAX_PARALLEL)
        .look(SliderLook::Rail)
        .w_full();
        v_flex().gap(tokens(cx).u(1.)).child(row).child(slider)
    }

    fn volume(step: Progress, cx: &App) -> Div {
        let mut size = sized(cx, step.bytes);
        if let Some(total) = step.estimate.filter(|&n| !step.finished() && n > step.bytes) {
            size = tf(cx, key::MAP_DOWNLOAD_VOLUME, &[("size", Arg::Str(&size)), ("total", Arg::Str(&sized(cx, total)))]);
        }
        text(Text::Body, size, cx).text_color(tokens(cx).color.text_2)
    }

    fn estimate(step: Option<Progress>, cx: &App) -> Div {
        let cached = step.map(|s| file_count(s.cached, cx));
        let size = step.and_then(|s| s.estimate).map(|size| sized(cx, size));
        Self::summary(
            [
                (key::MAP_DOWNLOAD_CACHED, cached),
                (key::MAP_DOWNLOAD_ESTIMATE, size),
                (key::MAP_DOWNLOAD_BUDGET, step.map(|s| sized(cx, s.available))),
            ],
            cx,
        )
    }

    fn speed(step: Progress, cx: &App) -> Div {
        let speed = (step.per_second > 0).then(|| tf(cx, key::MAP_DOWNLOAD_SPEED, &[("size", Arg::Str(&sized(cx, step.per_second)))]));
        let eta = step.seconds_left().map(|seconds| {
            let (key, n) = match seconds {
                0..60 => (key::MAP_DOWNLOAD_SECONDS, seconds),
                60..5400 => (key::MAP_DOWNLOAD_MINUTES, (seconds + 30) / 60),
                _ => (key::MAP_DOWNLOAD_HOURS, seconds.saturating_add(1800) / 3600),
            };
            tf(cx, key, &[("n", Arg::Num(n as f64))])
        });
        Self::summary(
            [(key::MAP_DOWNLOAD_RATE, speed), (key::MAP_DOWNLOAD_ETA, eta), (key::MAP_DOWNLOAD_BUDGET, Some(sized(cx, step.available)))],
            cx,
        )
    }

    fn summary(cells: [(Key, Option<SharedString>); 3], cx: &App) -> Div {
        let tk = tokens(cx);
        well(cx).flex().gap(tk.u(1.)).px(tk.u(1.5)).py(tk.u(2.)).children(cells.into_iter().enumerate().map(|(at, (label, value))| {
            let ink = if value.is_some() { tk.color.text_1 } else { tk.color.text_2 };
            let value = value.unwrap_or_else(|| t(cx, key::MAP_DOWNLOAD_UNKNOWN));
            v_flex()
                .flex_1()
                .min_w_0()
                .text_center()
                .gap(tk.u(0.5))
                .child(caption(label.0, t(cx, label), Size::Md, cx).text_color(tk.color.text_2))
                .child(caption(("pin-download-value", at), value, Size::Md, cx).text_transform(TextTransform::None).text_color(ink))
        }))
    }

    fn regions(&self, picker: Rc<MultiSelection>, window: &Window, cx: &Context<Self>) -> Div {
        let label = t(cx, key::MAP_REGIONS);
        let head = h_flex()
            .h(px(24.))
            .justify_between()
            .child(caption("download-regions-label", label.clone(), Size::Md, cx).text_color(tokens(cx).color.text_2))
            .when(!picker.is_empty(), |row| {
                let picker = picker.clone();
                row.child(
                    button("download-all", t(cx, key::MAP_DOWNLOAD_WHOLE), Variant::Ghost, Role::Neutral, Size::Sm, cx)
                        .on_press(window.listener_for(&self.stage, move |stage, _, _, cx| stage.pick_region(&picker, None, cx))),
                )
            });
        let view = cx.weak_entity();
        let field = (*picker).clone();
        let on_event = move |event, _: &mut Window, cx: &mut App| {
            _ = view.update(cx, |view, cx| match event {
                MenuEvent::Open(open) if view.display.picker().is_some_and(|current| current.same_options(&picker)) => {
                    view.regions_open = open;
                    cx.notify();
                }
                MenuEvent::Pick(at) => view.stage.update(cx, |stage, cx| stage.pick_region(&picker, Some(at), cx)),
                _ => {}
            });
        };
        let width = px(POPOVER) - tokens(cx).u(PADDING) * 2.;
        let menu = Dropdown::windowed_multi("download-regions", label, field, width, on_event, cx)
            .open(self.regions_open)
            .when(self.regions_open, |menu| menu.key_context(KEY_CONTEXT))
            .w_full();
        v_flex().gap(tokens(cx).u(1.)).child(head).child(menu)
    }

    fn options(&self, counts: Option<Counts>, mut include: Include, window: &Window, cx: &App) -> Div {
        let tk = tokens(cx);
        let mut row = |key: Key, count: Option<usize>, field: fn(&mut Include) -> &mut bool| {
            let label = t(cx, key);
            let toggle = || {
                window.listener_for(&self.stage, move |stage, _, _, cx| {
                    cx.stop_propagation();
                    stage.toggle_media(field, cx);
                })
            };
            let check = checkbox("check", label.clone(), *field(&mut include), cx).on_press(toggle());
            list_row(key.0, false, cx)
                .h(px(30.))
                .gap(tk.u(2.))
                .px(tk.u(1.5))
                .mx(-tk.u(1.5))
                .child(check)
                .child(clipped("name", Text::Body, label).flex_1().min_w_0().text_color(tk.color.text_1))
                .children(count.map(|n| badge(file_count(n, cx), Role::Neutral)))
                .on_click(toggle())
        };
        v_flex()
            .gap(tk.u(0.5))
            .child(row(key::MAP_DOWNLOAD_PICTURES, counts.map(|c| c.pictures), |include| &mut include.pictures))
            .child(row(key::MAP_DOWNLOAD_VIDEOS, counts.map(|c| c.videos), |include| &mut include.videos))
    }

    fn popover(&self, details: Details, parallel: u8, window: &Window, cx: &Context<Self>) -> Div {
        let tk = tokens(cx);
        let close = icon_button("pin-download-close", t(cx, key::CLOSE), icon(Icon::Close.path(), 11., tk.color.text_3), 24., cx)
            .on_press(window.listener_for(&self.stage, |stage, _, window, cx| stage.set_menu(Menu::Closed, window, cx)));
        let guidance = t(cx, key::MAP_DOWNLOAD_HINT);
        let help = icon_button("pin-download-help", t(cx, key::HELP), icon(Icon::Info.path(), 13., tk.color.text_3), 24., cx)
            .aria_description(guidance.clone())
            .aria_expanded(self.help)
            .on_press(cx.listener(|view, _, _, cx| {
                view.help = !view.help;
                cx.notify();
            }));
        let help = if self.help { help.into_any_element() } else { help.tip(tip(guidance.clone())).into_any_element() };
        let head = h_flex()
            .gap(tk.u(1.))
            .child(clipped("pin-download-title", Text::Name, t(cx, key::MAP_DOWNLOAD_TITLE)).min_w_0())
            .child(help)
            .child(close.ml_auto());
        let hint = |label| text(Text::Body, label, cx).text_color(tk.color.text_2);
        let content = v_flex().gap(tk.u(2.5)).child(head).when(self.help, |body| body.child(hint(guidance.clone())));
        let warning = |key: Key, count: usize| {
            let label = tf(cx, key, &[("count", Arg::Num(count as f64))]);
            h_flex().child(badge(label, Role::Warning).outline(Some(Icon::Info.path())))
        };
        let content = match details {
            Details::Draft { picker, include, counts } => {
                let step = counts.map(|c| c.step);
                let unavailable = step.map_or(0, |s| s.unavailable);
                let content = content
                    .children(picker.map(|picker| self.regions(picker, window, cx)))
                    .child(self.options(counts, include, window, cx))
                    .child(Self::estimate(step, cx))
                    .when(unavailable > 0, |body| body.child(warning(key::MAP_DOWNLOAD_MISSING, unavailable)));
                if counts.is_some_and(|c| c.pictures + c.videos == 0) {
                    content.child(hint(t(cx, key::MAP_DOWNLOAD_EMPTY)))
                } else if step.is_some_and(|s| s.available == 0) {
                    content.child(hint(t(cx, key::MAP_DOWNLOAD_FULL)))
                } else {
                    let label = if step.is_some() { key::SETUP_DOWNLOAD } else { key::SETUP_CHECKING };
                    let start = button("pin-download-start", t(cx, label), Variant::Solid, Role::Accent, Size::Md, cx).on_press_unless(
                        step.is_none_or(|s| s.total == 0),
                        window.listener_for(&self.stage, |stage, _, window, cx| stage.start_download(window, cx)),
                    );
                    content.child(self.parallel(parallel, cx)).child(start.aria_description(guidance))
                }
            }
            Details::Transfer(step) => {
                let stats = tf(
                    cx,
                    key::MAP_DOWNLOAD_PROGRESS,
                    &[("done", Arg::Str(&file_count(step.done, cx))), ("total", Arg::Str(&file_count(step.total, cx)))],
                );
                let (_, role) = Self::status(step);
                let bar = progress("pin-download-detail", stats.clone(), fraction(step)).role(role);
                let row = h_flex().justify_between().child(text(Text::Body, stats, cx)).child(badge(Self::percent(step, cx), role));
                let label = if step.finished() { key::DONE } else { key::CANCEL };
                let action = button("pin-download-stop", t(cx, label), Variant::Outline, Role::Neutral, Size::Sm, cx).on_press(
                    window.listener_for(&self.stage, |stage, _, window, cx| {
                        stage.download = None;
                        stage.set_menu(Menu::Closed, window, cx);
                    }),
                );
                content
                    .child(row)
                    .child(bar)
                    .child(Self::volume(step, cx))
                    .when(!step.finished(), |body| body.child(Self::speed(step, cx)).child(self.parallel(parallel, cx)))
                    .when(step.full, |body| body.child(hint(t(cx, key::MAP_DOWNLOAD_FULL))))
                    .when(step.failed > 0, |body| body.child(warning(key::MAP_DOWNLOAD_FAILED, step.failed)))
                    .child(action)
            }
        };
        pop(cx).w(px(POPOVER)).p(tk.u(PADDING)).child(content)
    }
}

impl Render for DownloadView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let corner = v_flex().size_full().items_end().justify_end().pr(px(BUTTON) + tokens(cx).u(2.));
        match &self.display {
            Display::Hidden => div(),
            Display::Chip(step) => corner.child(self.chip(*step, window, cx).occlude()),
            Display::Open(details, parallel) => corner.child(
                div()
                    .id("pin-download")
                    .occlude()
                    .track_focus(&self.focus)
                    .min_h_0()
                    .when(self.compact, |pop| pop.max_h(px(CONTROLS)))
                    .overflow_y_scroll()
                    .child(self.popover(details.clone(), *parallel, window, cx)),
            ),
        }
    }
}
