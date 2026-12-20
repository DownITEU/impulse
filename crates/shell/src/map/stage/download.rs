//! The stage owns the queue; its sibling draws progress without repainting terrain.

use std::rc::Rc;

use client::media::preload::{Plan, Progress, same_media};
use gpui_kit::{
    App, Context, Div, Entity, EventEmitter, FocusHandle, IntoElement, Render, Task, Window,
    component::{h_flex, v_flex},
    div,
    prelude::*,
    px,
};
use i18n::Arg;
use model::Map;
use tweak_ui::{
    Radius, Role, Text, tokens,
    widgets::{Press, Size, Variant, button, checkbox, icon, icon_button, pop, pressable, progress, text},
};

use super::{Menu, Stage};
use crate::{
    map::{BUTTON, CONTROLS},
    ui::{
        art::Router,
        assets::Icon,
        key,
        text::{sized, t, tf},
    },
};

pub(super) struct Download {
    map: Rc<Map>,
    phase: Phase,
    _work: Task<()>,
}

enum Phase {
    Checking,
    Ready { plan: Plan, videos: bool },
    Transfer(Progress),
}

pub(super) struct Changed;
impl EventEmitter<Changed> for Stage {}

impl Stage {
    pub(in crate::map) fn pin_media(&mut self, limit: Option<u64>, window: &mut Window, cx: &mut Context<Self>) {
        if !self.download.as_ref().is_some_and(Download::running) {
            let Some((map, paths)) = self.board.read(cx).pin_media() else { return };
            let source = map.clone();
            let work = cx.spawn(async move |stage, cx| {
                let plan = Plan::inspect(&source, paths, limit).await;
                stage
                    .update(cx, |stage, cx| {
                        if let Some(job) = &mut stage.download {
                            job.phase = Phase::Ready { plan, videos: false };
                            cx.emit(Changed);
                        }
                    })
                    .ok();
            });
            self.download = Some(Download { map, phase: Phase::Checking, _work: work });
        }
        self.set_menu(Menu::Media, window, cx);
    }

    pub(super) fn clear_download(&mut self, cx: &mut Context<Self>) {
        if self.download.take().is_none() {
            return;
        }
        if self.menu == Menu::Media {
            self.menu = Menu::Closed;
        }
        cx.emit(Changed);
    }

    pub(super) fn refresh_download(&mut self, first: bool, cx: &mut Context<Self>) {
        let Some(job) = &mut self.download else { return };
        if !first
            && let crate::Load::Ready(map) = &self.board.read(cx).map
            && same_media(&job.map, map)
        {
            job.map = map.clone();
            // A refresh can close the pin card without a separate selection event.
            if self.menu == Menu::Media {
                cx.emit(Changed);
            }
        } else {
            self.clear_download(cx);
        }
    }

    fn start_download(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(job) = &mut self.download else { return };
        let Phase::Ready { plan, videos } = &job.phase else { return };
        let total = plan.total(*videos);
        if total == 0 || plan.budget() == 0 {
            return;
        }
        let start = Phase::Transfer(Progress { total, ..Progress::default() });
        let Phase::Ready { plan, videos } = std::mem::replace(&mut job.phase, start) else { return };
        let registry = Router::registry(cx);
        job._work = cx.spawn(async move |stage, cx| {
            plan.run(videos, registry, |step| {
                stage
                    .update(cx, |stage, cx| {
                        let Some(Download { phase: Phase::Transfer(old), .. }) = &mut stage.download else { return };
                        let changed = step.finished() || stage.menu == Menu::Media || percent(*old) != percent(step);
                        *old = step;
                        if changed {
                            cx.emit(Changed);
                        }
                    })
                    .ok();
            })
            .await;
        });
        self.set_menu(Menu::Closed, window, cx);
    }
}

fn percent(step: Progress) -> usize {
    step.done * 100 / step.total
}

impl Download {
    pub(super) fn running(&self) -> bool {
        matches!(self.phase, Phase::Transfer(step) if !step.finished())
    }
}

#[derive(Clone, Copy)]
enum Details {
    Checking,
    Ready { pictures: usize, videos: usize, include: bool, cached: usize, unavailable: usize, budget: u64 },
    Transfer(Progress),
}

enum Display {
    Hidden,
    Chip(Progress),
    Open(Details),
}

impl Stage {
    fn display(&self) -> Display {
        let Some(job) = &self.download else { return Display::Hidden };
        match (&job.phase, self.menu) {
            (Phase::Transfer(step), Menu::Closed) => Display::Chip(*step),
            (Phase::Transfer(step), Menu::Media) => Display::Open(Details::Transfer(*step)),
            (Phase::Checking, Menu::Media) => Display::Open(Details::Checking),
            (Phase::Ready { plan, videos }, Menu::Media) => Display::Open(Details::Ready {
                pictures: plan.pictures(),
                videos: plan.videos(),
                include: *videos,
                cached: plan.cached,
                unavailable: plan.unavailable,
                budget: plan.budget(),
            }),
            _ => Display::Hidden,
        }
    }
}

pub(in crate::map) struct DownloadView {
    stage: Entity<Stage>,
    focus: FocusHandle,
    display: Display,
    compact: bool,
}

impl DownloadView {
    pub(in crate::map) fn new(stage: Entity<Stage>, cx: &mut Context<Self>) -> Self {
        let focus = stage.read(cx).corner_focus.clone();
        // Reading the stage in render would invalidate the cached chip on every pan.
        cx.subscribe(&stage, |view, stage, _: &Changed, cx| {
            let stage = stage.read(cx);
            view.display = stage.display();
            if matches!(view.display, Display::Open(_)) {
                let board = stage.board.read(cx);
                view.compact = board.selected.is_some() || board.open_mark().is_some();
            }
            cx.notify();
        })
        .detach();
        Self { stage, focus, display: Display::Hidden, compact: false }
    }

    fn chip(&self, step: Progress, window: &Window, cx: &App) -> Div {
        let tk = tokens(cx);
        let (glyph, role) = if !step.finished() {
            (Icon::Download, Role::Accent)
        } else if step.full || step.failed != 0 {
            (Icon::Info, Role::Warning)
        } else {
            (Icon::Check, Role::Success)
        };
        let ink = tk.color.tone(role).ink;
        let percent = tf(cx, key::MAP_DOWNLOAD_PERCENT, &[("percent", Arg::Num(percent(step) as f64))]);
        let line =
            h_flex().justify_between().child(icon(glyph.path(), 13., ink)).child(text(Text::Code, percent.clone(), cx).text_color(ink));
        let bar = progress("pin-download-bar", percent, step.done as f32 / step.total as f32).role(role).thin();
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

    fn popover(&self, details: Details, window: &Window, cx: &App) -> Div {
        let tk = tokens(cx);
        let close = icon_button("pin-download-close", t(cx, key::CLOSE), icon(Icon::Close.path(), 11., tk.color.text_3), 24., cx)
            .on_press(window.listener_for(&self.stage, |stage, _, window, cx| stage.set_menu(Menu::Closed, window, cx)));
        let head = h_flex().justify_between().child(text(Text::Name, t(cx, key::MAP_DOWNLOAD_TITLE), cx)).child(close);
        let content = v_flex().gap(tk.u(2.)).child(head);
        let hint = |label| text(Text::Hint, label, cx).text_color(tk.color.text_3);
        let count = |n: usize| Arg::Num(n as f64);
        let content = match details {
            Details::Checking => content.child(hint(t(cx, key::SETUP_CHECKING))),
            Details::Ready { pictures, videos, include, cached, unavailable, budget } => {
                let cached = tf(cx, key::MAP_DOWNLOAD_CACHED, &[("cached", count(cached)), ("missing", count(unavailable))]);
                let content = content.child(hint(cached));
                if pictures + videos == 0 {
                    content.child(text(Text::Body, t(cx, key::MAP_DOWNLOAD_EMPTY), cx))
                } else if budget == 0 {
                    content.child(text(Text::Body, t(cx, key::MAP_DOWNLOAD_FULL), cx))
                } else {
                    let start = button("pin-download-start", t(cx, key::SETUP_DOWNLOAD), Variant::Solid, Role::Accent, Size::Md, cx)
                        .on_press_unless(
                            pictures == 0 && !include,
                            window.listener_for(&self.stage, |stage, _, window, cx| stage.start_download(window, cx)),
                        );
                    let budget = tf(cx, key::MAP_DOWNLOAD_BUDGET, &[("size", Arg::Str(&sized(cx, budget)))]);
                    content
                        .child(self.options(pictures, videos, include, window, cx))
                        .child(hint(budget))
                        .child(hint(t(cx, key::MAP_DOWNLOAD_HINT)))
                        .child(start)
                }
            }
            Details::Transfer(step) => {
                let stats = tf(
                    cx,
                    key::MAP_DOWNLOAD_PROGRESS,
                    &[("done", count(step.done)), ("total", count(step.total)), ("size", Arg::Str(&sized(cx, step.bytes)))],
                );
                let percent = tf(cx, key::MAP_DOWNLOAD_PERCENT, &[("percent", count(percent(step)))]);
                let bar = progress("pin-download-detail", stats.clone(), step.done as f32 / step.total as f32);
                let row = h_flex().justify_between().child(text(Text::Body, stats, cx)).child(text(Text::Code, percent, cx));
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
                    .when(step.full, |body| body.child(hint(t(cx, key::MAP_DOWNLOAD_FULL))))
                    .when(step.failed > 0, |body| body.child(hint(tf(cx, key::MAP_DOWNLOAD_FAILED, &[("count", count(step.failed))]))))
                    .child(action)
            }
        };
        pop(cx).w(px(300.)).p(tk.u(3.)).child(content)
    }

    fn options(&self, pictures: usize, videos: usize, include: bool, window: &Window, cx: &App) -> Div {
        let label = |key, n: usize| tf(cx, key, &[("count", Arg::Num(n as f64))]);
        v_flex()
            .gap(tokens(cx).u(2.))
            .when(pictures > 0, |body| body.child(text(Text::Body, label(key::MAP_DOWNLOAD_PICTURES, pictures), cx)))
            .when(videos > 0, |body| {
                let include = checkbox("pin-download-videos", label(key::MAP_DOWNLOAD_VIDEOS, videos), include, cx).labelled();
                body.child(include.on_press(window.listener_for(&self.stage, |stage, _, _, cx| {
                    if let Some(Download { phase: Phase::Ready { videos, .. }, .. }) = &mut stage.download {
                        *videos = !*videos;
                        cx.emit(Changed);
                    }
                })))
            })
    }
}

impl Render for DownloadView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let corner = v_flex().size_full().items_end().justify_end().pr(px(BUTTON) + tokens(cx).u(2.));
        match self.display {
            Display::Hidden => div(),
            Display::Chip(step) => corner.child(self.chip(step, window, cx).occlude()),
            Display::Open(details) => corner.child(
                div()
                    .id("pin-download")
                    .occlude()
                    .track_focus(&self.focus)
                    .min_h_0()
                    .when(self.compact, |pop| pop.max_h(px(CONTROLS)))
                    .overflow_y_scroll()
                    .child(self.popover(details, window, cx)),
            ),
        }
    }
}
