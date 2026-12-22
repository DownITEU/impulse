//! The window's content: the kit's stage under the page, replayed as drawn while the open map over it moves, and the
//! window's dialogs, toasts and tooltips, and a tour over them all. Over a game the page is the overlay's HUD, with no
//! stage behind it.

use std::{path::PathBuf, sync::Arc};

use client::{Registry, storage::Paths};
use gpui_kit::{App, Context, Entity, FocusHandle, IntoElement, Render, StyleRefinement, Window, deferred, div, prelude::*, px};
use tweak_ui::{
    Stage, Text, effects, tokens,
    widgets::{Dialogs, TipLayer, ToastLook, Toasts, dim, navigable, pop, root_context, styled},
};

use crate::{
    drop::Drops,
    help::Help,
    map::{MapEvent, MapView},
    overlay::Layer,
    page::{Page, Provided},
    placement::{self, Keeper},
};

const MAP_INSET: f32 = 40.;
/// Under the kit's dialogs (8 to 10) and over the page: LINK A MAP, or a notice that comes up, opens over the map.
const MAP_LAYER: usize = 7;

pub struct Root {
    page: Entity<Page>,
    map: Entity<MapView>,
    layer: Entity<Layer>,
    stage: Entity<Stage>,
    help: Entity<Help>,
    drops: Entity<Drops>,
    dialogs: Dialogs,
    toasts: Toasts,
    tips: TipLayer,
    /// The focus when nothing else has it: the kit's keys reach the root only through a focused element.
    focus: FocusHandle,
    _placement: Entity<Keeper>,
}

impl Root {
    pub fn new(
        registry: Arc<Registry>,
        plugins: Arc<client::plugins::Plugins>,
        data_dir: PathBuf,
        provided: Provided,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let paths = Paths::new(data_dir);
        let placement = cx.new(|cx| Keeper::new(&paths, window, cx));
        // Before the page: it opens the disclaimer as it is made.
        let dialogs = Dialogs::new(window, cx);
        // The page opens the look (its settings): the kit's hosts and the stage read it.
        let page = cx.new(|cx| Page::new(registry, plugins, paths, provided, window, cx));
        let (toasts, tips) = (Toasts::new(window, cx), TipLayer::new(window, cx));
        // One look for a note, in the window as over the game.
        toasts.look(ToastLook::Edge, cx);
        let stage = page.read(cx).stage().clone();
        placement::show(&stage, window, cx);
        let (map, layer, help) = (page.read(cx).map().clone(), page.read(cx).layer().clone(), page.read(cx).help().clone());
        let drops = page.read(cx).drops().clone();
        cx.observe(&map, |_, _, cx| cx.notify()).detach();
        cx.observe(&layer, |_, _, cx| cx.notify()).detach();
        let focus = cx.focus_handle();
        // A dialog the page opened (the disclaimer) keeps its focus.
        if window.focused(cx).is_none() {
            focus.focus(window, cx);
        }
        cx.on_focus_lost(window, |root, window, cx| root.focus.focus(window, cx)).detach();
        Self { page, map, layer, stage, help, drops, dialogs, toasts, tips, focus, _placement: placement }
    }

    /// The map over the dimmed page; a click beside it closes it.
    fn modal(&self, cx: &App) -> impl IntoElement {
        let map = self.map.clone();
        div()
            .id("map-backdrop")
            .occlude()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .bg(dim(cx))
            .p(px(MAP_INSET))
            .on_click(move |_, _, cx| map.update(cx, |_, cx| cx.emit(MapEvent::Close)))
            // Square: a mask cuts the map's tiles only to a rectangle.
            .child(pop(cx).rounded_none().id("map-modal").size_full().overflow_hidden().occlude().child(self.map.clone()))
    }
}

impl Render for Root {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        effects::hold(self.page.read(cx).stands_still(cx), window, cx);
        let t = tokens(cx);
        let modal = self.page.read(cx).map_modal(cx);
        let full = || StyleRefinement::default().absolute().top_0().left_0().size_full();
        navigable(styled(div(), Text::Body, t))
            .track_focus(&self.focus)
            .key_context(root_context("Impulse"))
            .relative()
            .size_full()
            .font(t.ui_font())
            .text_color(t.color.text_1)
            .when(!self.layer.read(cx).is_over(), |root| root.child(self.stage.clone().cached(full())))
            .child(div().absolute().size_full().child(self.page.clone().cached(StyleRefinement::default().size_full())))
            .child(self.drops.clone())
            .child(self.dialogs.clone())
            .when(modal, |root| root.child(deferred(self.modal(cx)).with_priority(MAP_LAYER)))
            .child(self.toasts.clone())
            .child(self.tips.clone())
            .child(Help::layer(&self.help, cx))
    }
}
