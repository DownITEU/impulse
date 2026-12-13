//! The notes over the game (the kit's `EdgeToasts`), at the TOASTS dock's place and on its side: the overlay is ready,
//! and what the map's keys did (TELEPORT, MARK FOUND, PIN HERE). Each kind as `prefs.toasts` says; none while the
//! overlay is up, and those there go as it comes up or the run ends.

use std::sync::Arc;

use client::{bindings::Global, map::state::Tally};
use gpui_kit::{App, AppContext, Context, Entity, RenderImage, SharedString};
use i18n::{Arg, Key};
use tweak_ui::widgets::{EdgeToast, EdgeToasts, Side, Trail, edge_toast};

use super::{
    Layer, Playing,
    docks::{Docks, Spec},
};
use crate::{
    hotkeys::key_text,
    map::{Maps, MapsEvent, Went},
    settings::{Settings, ToastChoices},
    ui::{
        assets::Icon,
        key,
        text::{t, tf},
    },
};

#[derive(Clone, Copy)]
pub(super) enum Kind {
    Ready,
    Teleported,
    Found,
    Pinned,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::Ready, Kind::Teleported, Kind::Found, Kind::Pinned];

    /// A note of the same kind takes the place of the one shown; its switch in the dock's settings is named so too.
    pub fn id(self) -> &'static str {
        match self {
            Kind::Ready => "toasts-ready",
            Kind::Teleported => "toasts-teleported",
            Kind::Found => "toasts-found",
            Kind::Pinned => "toasts-pinned",
        }
    }

    pub fn title(self) -> Key {
        match self {
            Kind::Ready => key::OVERLAY_READY,
            Kind::Teleported => key::MAP_TELEPORTED,
            Kind::Found => key::MAP_FOUND,
            Kind::Pinned => key::OVERLAY_PIN_SAVED,
        }
    }

    /// Whether it shows.
    pub fn on(self, mut choices: ToastChoices) -> bool {
        *self.choice(&mut choices)
    }

    pub fn set(self, choices: &mut ToastChoices, on: bool) {
        *self.choice(choices) = on;
    }

    fn choice(self, choices: &mut ToastChoices) -> &mut bool {
        match self {
            Kind::Ready => &mut choices.ready,
            Kind::Teleported => &mut choices.teleported,
            Kind::Found => &mut choices.found,
            Kind::Pinned => &mut choices.pinned,
        }
    }
}

pub(super) struct Notes {
    rail: Entity<EdgeToasts>,
    layer: Entity<Layer>,
    settings: Entity<Settings>,
}

impl Notes {
    /// At `dock`'s place, on its side.
    pub fn new(
        layer: &Entity<Layer>,
        docks: &Entity<Docks>,
        dock: &'static Spec,
        maps: &Entity<Maps>,
        settings: &Entity<Settings>,
        cx: &mut Context<Self>,
    ) -> Self {
        let rail = cx.new(|_| EdgeToasts::default());
        let side = move |docks: &Docks| if docks.on_left(dock) { Side::Left } else { Side::Right };
        let first = side(docks.read(cx));
        rail.update(cx, |rail, cx| rail.set_side(first, cx));
        cx.observe(docks, move |notes, docks, cx| {
            let side = side(docks.read(cx));
            notes.rail.update(cx, |rail, cx| rail.set_side(side, cx));
        })
        .detach();
        cx.subscribe(layer, |notes, _, playing: &Playing, cx| {
            if matches!(playing, Playing::Idle) {
                notes.clear(cx);
            }
        })
        .detach();
        cx.observe(layer, |notes, layer, cx| {
            if layer.read(cx).is_over() {
                notes.clear(cx);
            }
        })
        .detach();
        cx.subscribe(maps, |notes, _, event: &MapsEvent, cx| notes.heard(event, cx)).detach();
        Self { rail, layer: layer.clone(), settings: settings.clone() }
    }

    pub fn rail(&self) -> &Entity<EdgeToasts> {
        &self.rail
    }

    /// The overlay can open now, with its key.
    pub fn ready(&mut self, cx: &mut Context<Self>) {
        let toast = ready(key_text(Some(self.layer.read(cx).hotkey())), cx);
        self.push(Kind::Ready, toast, cx);
    }

    fn heard(&mut self, event: &MapsEvent, cx: &mut Context<Self>) {
        let (kind, toast) = match event {
            MapsEvent::Teleported { went, back } => {
                let back = back.then(|| self.layer.read(cx).key(Global::TeleportBack)).flatten();
                (Kind::Teleported, teleported(went, back.map(|key| key_text(Some(key))), cx))
            }
            MapsEvent::Found(found) => (Kind::Found, self::found(found.name.clone(), found.group.clone(), found.tally, cx)),
            MapsEvent::Pinned { map, shot } => (Kind::Pinned, pinned(map.clone(), shot.clone(), cx)),
            MapsEvent::Retile | MapsEvent::PinWithShot | MapsEvent::Imported(_) | MapsEvent::Edited => return,
        };
        self.push(kind, toast, cx);
    }

    fn push(&mut self, kind: Kind, toast: EdgeToast, cx: &mut Context<Self>) {
        let choices = self.settings.read(cx).prefs().toasts;
        if kind.on(choices) && !self.layer.read(cx).is_over() {
            self.rail.update(cx, |rail, cx| rail.push(kind.id(), toast.timeout(choices.shows_for()), cx));
        }
    }

    fn clear(&self, cx: &mut App) {
        self.rail.update(cx, |rail, cx| rail.clear(cx));
    }
}

/// What each note says; the dock's sample too.
pub(super) fn ready(hotkey: SharedString, cx: &App) -> EdgeToast {
    let toast = edge_toast(t(cx, Kind::Ready.title())).detail(t(cx, key::OVERLAY_READY_OPEN));
    toast.icon(Icon::Layers.path()).trail(Trail::Key(hotkey))
}

/// With TELEPORT BACK's key while it can go back.
pub(super) fn teleported(went: &Went, back: Option<SharedString>, cx: &App) -> EdgeToast {
    let detail = match went {
        Went::Pin(name) => name.clone(),
        Went::Back => t(cx, key::OVERLAY_TELEPORTED_BACK),
    };
    let toast = edge_toast(t(cx, Kind::Teleported.title())).detail(detail).icon(Icon::Navigation.path());
    match back {
        Some(key) => toast.trail(Trail::Labeled(t(cx, key::OVERLAY_BACK), key)),
        None => toast,
    }
}

pub(super) fn found(name: SharedString, group: Option<SharedString>, tally: Option<Tally>, cx: &App) -> EdgeToast {
    let detail = match group {
        Some(group) => tf(cx, key::OVERLAY_FOUND_DETAIL, &[("group", Arg::Str(&group)), ("name", Arg::Str(&name))]),
        None => name,
    };
    let toast = edge_toast(t(cx, Kind::Found.title())).detail(detail).icon(Icon::Flag.path());
    match tally {
        Some(Tally { found, total }) => toast.trail(Trail::Count(format!("{found} / {total}").into())),
        None => toast,
    }
}

pub(super) fn pinned(map: SharedString, shot: Option<Arc<RenderImage>>, cx: &App) -> EdgeToast {
    let toast = edge_toast(t(cx, Kind::Pinned.title())).detail(map);
    match shot {
        Some(shot) => toast.picture(shot),
        None => toast.icon(Icon::Pin.path()),
    }
}
