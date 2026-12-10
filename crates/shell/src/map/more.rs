//! The map's `⋯`: PIN HERE and PIN HERE WITH A SHOT with their hotkeys where the trainer places the player (off until
//! the game runs), TELEPORT HEIGHT where it teleports on a map with a frame, the map's own keys, DATA (EXPORT PACK…, IMPORT PACK…, and
//! IMPORT FROM where the map's source keeps the user's record of it), REFRESH, MAP TOUR (not in a dock).

use gpui_kit::{
    AnyView, App, Context, Div, ElementId, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, Render, SharedString, Stateful,
    Window,
    component::{
        h_flex,
        input::{InputEvent, InputState},
        v_flex,
    },
    prelude::*,
    px,
};
use i18n::{Arg, Key};
use tweak_ui::{
    Role, Text, tokens,
    widgets::{Press, Size, Variant, anchor, caption, icon, keycap, menu_control, pop, pressable, rule, text, text_field},
};

use super::{
    Maps,
    board::{Board, BoardEvent},
    decimal,
    packs::{PackExport, PackImport},
};
use crate::{
    Load,
    ui::{
        anchor,
        assets::Icon,
        key,
        menu::menu_title,
        text::{t, text as said, tf},
    },
};

const WIDTH: f32 = 300.;
// The height field's box.
const FIELD: f32 = 72.;

pub struct More {
    maps: Entity<Maps>,
    board: Entity<Board>,
    // TELEPORT HEIGHT, kept as typed: a teleport may come before the field loses the focus.
    lift: Entity<InputState>,
    // PIN HERE's and WITH A SHOT's hotkey caps, the overlay's.
    caps: [AnyView; 2],
    // The pin rows', given away with the rows.
    pins_focus: FocusHandle,
    // Takes the focus a row held when the row goes.
    fallback: FocusHandle,
    // Whether the pin buttons work; a fix changes it by `Moved`, which notifies no one.
    pins: bool,
    // No tour runs over a game: no MAP TOUR in a dock.
    docked: bool,
}

pub struct TourAsked;

impl EventEmitter<TourAsked> for More {}

impl More {
    pub fn new(maps: Entity<Maps>, caps: [AnyView; 2], fallback: FocusHandle, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let board = maps.read(cx).board().clone();
        let lift = cx.new(|cx| InputState::new(window, cx).default_value(board.read(cx).lift().to_string()));
        cx.subscribe_in(&lift, window, |more, _, event: &InputEvent, window, cx| match event {
            InputEvent::Change => more.keep_lift(cx),
            InputEvent::PressEnter { .. } | InputEvent::Blur => more.show_lift(window, cx),
            _ => {}
        })
        .detach();
        cx.observe_in(&board, window, |more, _, window, cx| {
            more.drop_focus(window, cx);
            if !more.lift.focus_handle(cx).is_focused(window) {
                more.show_lift(window, cx);
            }
            cx.notify();
        })
        .detach();
        cx.subscribe(&board, |more, board, event: &BoardEvent, cx| {
            // A disabled button keeps its focus: it stays focusable.
            if matches!(event, BoardEvent::Moved { .. }) && pinnable(board.read(cx)) != more.pins {
                cx.notify();
            }
        })
        .detach();
        // IMPORT FROM waits while an import is on its way.
        cx.observe(&maps, |_, _, cx| cx.notify()).detach();
        Self { maps, board, lift, caps, pins_focus: cx.focus_handle(), fallback, pins: false, docked: false }
    }

    pub fn set_docked(&mut self, docked: bool, cx: &mut Context<Self>) {
        self.docked = docked;
        cx.notify();
    }

    /// A row about to go with the focus in it gives the focus to the map.
    fn drop_focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        let board = self.board.read(cx);
        let (tracks, _, lifts) = abilities(board);
        let pins_go = !tracks && self.pins_focus.contains_focused(window, cx);
        let lift_goes = !lifts && self.lift.focus_handle(cx).is_focused(window);
        if pins_go || lift_goes {
            window.focus(&self.fallback, cx);
        }
    }

    /// What is not a number, a blank field too, is 0: a teleport never adds a lift the field does not show.
    fn keep_lift(&mut self, cx: &mut Context<Self>) {
        let lift = decimal(&self.lift.read(cx).value()).unwrap_or(0.);
        if lift != self.board.read(cx).lift() {
            self.maps.update(cx, |maps, cx| maps.set_lift(lift, cx));
        }
    }

    /// The board's lift in the field, unless it shows that already.
    fn show_lift(&self, window: &mut Window, cx: &mut Context<Self>) {
        let lift = self.board.read(cx).lift().to_string();
        if *self.lift.read(cx).value() != lift {
            self.lift.update(cx, |field, cx| field.set_value(lift, window, cx));
        }
    }

    fn item(&self, id: &'static str, label: SharedString, cx: &App) -> Stateful<Div> {
        let words = caption((ElementId::from(id), "label"), label.clone(), Size::Sm, cx).min_w_0();
        pressable(id, label, Variant::Ghost, Role::Neutral, Size::Sm, cx).w_full().justify_start().child(words)
    }

    /// An action that works only while the player's place is known, beside its hotkey's cap.
    fn pin_row(&self, pin: Pin, cap: &AnyView, cx: &Context<Self>) -> Div {
        let tk = tokens(cx);
        let (id, label, glyph) = match pin {
            Pin::Here => ("map-pin-here", key::MAP_PIN_HERE, Icon::Place),
            Pin::Shot => ("map-pin-shot", key::MAP_PIN_SHOT, Icon::Camera),
        };
        let name = t(cx, label);
        // Off, it stays focusable and does nothing: a focus that goes with a row would leave the map's keys.
        let action = pressable(id, name.clone(), Variant::Ghost, Role::Neutral, Size::Sm, cx)
            .flex_1()
            .min_w_0()
            .justify_start()
            .px(tk.u(1.5))
            .gap(tk.u(2.))
            .child(icon(glyph.path(), 14., tk.color.text_3))
            .child(caption((ElementId::from(id), "label"), name, Size::Sm, cx).min_w_0().text_color(tk.color.text_2))
            .on_press(cx.listener(move |more, _, _, cx| match pin {
                _ if !more.pins => {}
                Pin::Here => more.board.update(cx, |board, cx| board.mark_player(cx)),
                Pin::Shot => more.maps.update(cx, |maps, cx| maps.ask_shot_pin(cx)),
            }));
        // The cap lines up with the map keys' below.
        h_flex()
            .h(px(32.))
            .pl(tk.u(1.))
            .pr(tk.u(2.5))
            .gap(tk.u(2.5))
            .child(action.when(!self.pins, |action| action.unavailable()))
            .child(cap.clone())
    }
}

impl Render for More {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        let board = self.board.read(cx);
        let (tracks, teleports, lifts) = abilities(board);
        self.pins = pinnable(board);
        let title = |label: Key| menu_title(label, cx);
        let pins = tracks.then(|| {
            let [here, shot] = &self.caps.clone();
            let rows = v_flex()
                .track_focus(&self.pins_focus)
                .child(title(key::MAP_KEYS_GAME))
                .child(self.pin_row(Pin::Here, here, cx))
                .child(self.pin_row(Pin::Shot, shot, cx))
                .when(!board.running(), |pins| {
                    pins.child(text(Text::Hint, t(cx, key::MAP_PIN_OFF), cx).px(tk.u(2.5)).pb(tk.u(1.)).text_color(tk.color.text_4))
                });
            anchor(anchor::MAP_PIN_HERE, rows)
        });
        let lift = lifts.then(|| {
            let title = t(cx, key::MAP_TELEPORT_HEIGHT);
            let field = text_field(&self.lift, title.clone()).w(px(FIELD)).editor(|editor| editor.text_center());
            v_flex()
                .gap(tk.u(1.))
                .px(tk.u(2.5))
                .py(tk.u(1.5))
                .child(h_flex().justify_between().child(text(Text::Label, title, cx).text_color(tk.color.text_2)).child(field))
                .child(text(Text::Hint, t(cx, key::MAP_TELEPORT_HEIGHT_HINT), cx).text_color(tk.color.text_4))
        });
        let keys = MAP_KEYS
            .into_iter()
            .filter(|&(label, _)| (label != key::MAP_FOLLOW || tracks) && (label != key::MAP_TELEPORT || teleports))
            .map(|(label, keys)| menu_control((ElementId::from(label.0), "name"), t(cx, label), keycap(label.0, t(cx, keys), cx), cx));
        let refresh = self.item("map-refresh", t(cx, key::MAP_REFRESH), cx).on_press(cx.listener(|more, _, _, cx| {
            more.maps.update(cx, |maps, cx| maps.refresh(cx));
        }));
        let maps = self.maps.read(cx);
        let up = matches!(board.map, Load::Ready(_));
        // `unavailable` alone leaves a click's handler on.
        let export = self.item("map-pack-export", t(cx, key::MAP_PACK_EXPORT), cx).on_press_unless(
            !up,
            cx.listener(|more, _, window, cx| {
                let maps = more.maps.read(cx);
                let title = maps.offers().get(maps.chosen()).map(|offer| offer.name.clone()).unwrap_or_default();
                PackExport::open(more.board.clone(), title, window, cx);
            }),
        );
        let import = self
            .item("map-pack-import", t(cx, key::MAP_PACK_IMPORT), cx)
            .on_press_unless(!up, cx.listener(|more, _, window, cx| PackImport::pick(more.board.clone(), window, cx)));
        let account = maps.account_source(cx).map(|source| {
            let label = tf(cx, key::MAP_IMPORT_FROM, &[("source", Arg::Str(&said(cx, &source)))]);
            self.item("map-import", label, cx)
                .on_press_unless(!maps.importable(cx), cx.listener(|more, _, _, cx| more.maps.update(cx, |maps, cx| maps.import(cx))))
        });
        let data = v_flex().child(title(key::MAP_DATA)).child(export).child(import).children(account);
        let tour = (!self.docked).then(|| {
            let row = self.item("map-tour", t(cx, key::MAP_TOUR), cx);
            anchor(anchor::MAP_TOUR, row.on_press_unless(!up, cx.listener(|_, _, _, cx| cx.emit(TourAsked))))
        });
        pop(cx)
            .w(px(WIDTH))
            .p(tk.u(1.))
            .flex()
            .flex_col()
            .when_some(pins, |pop, pins| pop.child(pins).child(rule(cx)))
            .children(lift)
            .child(title(key::MAP_KEYS_MAP))
            .children(keys)
            .child(rule(cx))
            .child(anchor(anchor::MAP_DATA, data))
            .child(rule(cx))
            .child(refresh)
            .children(tour)
    }
}

#[derive(Clone, Copy)]
enum Pin {
    Here,
    Shot,
}

/// The map's keys, fixed (`keys.rs`), and their caps: FOLLOW only where the trainer places the player, TELEPORT where it
/// teleports.
const MAP_KEYS: [(Key, Key); 8] = [
    (key::MAP_SIDEBAR, key::MAP_SIDEBAR_KEY),
    (key::MAP_FIND, key::MAP_SEARCH_KEY),
    (key::MAP_FOLLOW, key::MAP_FOLLOW_KEY),
    (key::MAP_MARK_FOUND, key::MAP_FOUND_KEY),
    (key::MAP_TELEPORT, key::MAP_TELEPORT_KEY),
    (key::MAP_TURN, key::MAP_TURN_KEY),
    (key::MAP_NORTH, key::MAP_NORTH_KEY),
    (key::MAP_MEDIA_TURN, key::MAP_MEDIA_TURN_KEY),
];

/// The player's place on a shown map that places them.
fn pinnable(board: &Board) -> bool {
    board.here && abilities(board).0
}

/// Whether the trainer places the player, teleports, and takes TELEPORT HEIGHT on the shown map.
pub(super) fn abilities(board: &Board) -> (bool, bool, bool) {
    match &board.map {
        Load::Ready(map) => (board.tracks(map), board.teleports(map), board.lifts(map)),
        _ => (false, false, false),
    }
}
