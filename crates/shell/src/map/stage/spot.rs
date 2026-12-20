//! THIS SPOT, a right click's popover beside the spot.

use std::rc::Rc;

use gpui_kit::{
    AnyElement, Context, Div, ElementId, EventEmitter, IntoElement, SharedString, Stateful,
    component::{h_flex, v_flex},
    div,
    prelude::*,
    px,
};
use i18n::Key;
use model::{Map, Point};
use tweak_ui::{
    Role, Text, tokens,
    widgets::{Press, Size, Variant, caption, icon, icon_button, pop, pressable, text},
};

use super::Stage;
use crate::{
    map::{BUTTON, MARGIN, MapEvent, board::Board},
    ui::{assets::Icon, key, text::t},
};

const WIDTH: f64 = 268.;
// Approximate height with the pin and teleport actions.
const HEIGHT: f64 = 150.;
// The corner's column, kept clear: its buttons are drawn over the map.
const CORNER: f64 = (MARGIN * 2. + BUTTON) as f64;
// Between the spot and the popover.
const GAP: f64 = 18.;
const RING: f32 = 12.;

pub(super) struct Target {
    pub at: Point,
    pub region: Option<Rc<str>>,
}

impl EventEmitter<MapEvent> for Stage {}

impl Stage {
    pub(super) fn spot(&self, map: &Map, board: &Board, cx: &Context<Self>) -> Option<AnyElement> {
        let (target, camera) = (self.shown.target.as_ref()?, self.camera?);
        let at = target.at;
        let download = target.region.clone().filter(|_| !self.download.as_ref().is_some_and(|job| job.running())).map(|region| {
            action("map-spot-download", key::MAP_DOWNLOAD_REGION, Icon::Download, cx).on_press(cx.listener(move |stage, _, window, cx| {
                stage.close_spot(window, cx);
                cx.emit(MapEvent::Download(Some(region.clone())));
            }))
        });
        let half = (HEIGHT + if download.is_some() { 44. } else { 0. }) / 2.;
        let tk = tokens(cx);
        let ((x, y), (width, height)) = (camera.to_view(at, self.size()), self.size());
        // Right of the spot, or left of it short of the corner; within the view.
        let room = width - CORNER;
        let left = if x + GAP + WIDTH > room { x - GAP - WIDTH } else { x + GAP };
        let left = left.min(room - WIDTH).max(0.);
        // Level with the spot; near the bottom its bottom edge holds, however tall it came out.
        let low = y + half > height;
        let close = icon_button("map-spot-close", t(cx, key::CLOSE), icon(Icon::Close.path(), 10., tk.color.text_3), 24., cx)
            .keeps_focus()
            .on_press(cx.listener(|stage, _, window, cx| stage.close_spot(window, cx)));
        let head = h_flex()
            .items_start()
            .justify_between()
            .child(
                v_flex()
                    .gap(tk.u(0.5))
                    .child(text(Text::Meta, t(cx, key::MAP_THIS_SPOT), cx).text_color(tk.color.text_3))
                    .children(coordinates(map, at, cx).map(|xy| text(Text::Code, xy, cx).text_color(tk.color.text_1))),
            )
            .child(close);
        // The new pin's card takes the focus for its name.
        let add = action("map-spot-pin", key::MAP_ADD_PIN, Icon::Place, cx).on_press(cx.listener(move |stage, _, _, cx| {
            stage.board.update(cx, |board, cx| board.add_mark(at, None, false, cx));
        }));
        let teleport = board.teleports(map).then(|| {
            let off = !board.can_teleport_to_plane(map);
            let teleport = action("map-spot-teleport", key::MAP_TELEPORT_HERE, Icon::Zap, cx).on_press_unless(
                off,
                cx.listener(move |stage, _, window, cx| {
                    stage.close_spot(window, cx);
                    stage.board.update(cx, |board, cx| board.teleport_to_plane(at, cx));
                }),
            );
            let reason = (!board.running()).then(|| text(Text::Hint, t(cx, key::MAP_TELEPORT_OFF), cx).text_color(tk.color.text_4));
            v_flex().gap(tk.u(1.5)).child(teleport).children(reason)
        });
        let ring = div()
            .absolute()
            .left(px(x as f32 - RING / 2.))
            .top(px(y as f32 - RING / 2.))
            .size(px(RING))
            .rounded_full()
            .border_2()
            .border_color(tk.color.accent.base);
        let popover = pop(cx)
            .track_focus(&self.spot_focus)
            .occlude()
            .absolute()
            .left(px(left as f32))
            .map(|popover| match low {
                true => popover.bottom_0(),
                false => popover.top(px((y - half).max(0.) as f32)),
            })
            .w(px(WIDTH as f32))
            .p(tk.u(3.))
            .flex()
            .flex_col()
            .gap(tk.u(1.5))
            .child(head)
            .child(add)
            .children(download)
            .children(teleport);
        // Over the whole map, as the spot is placed on it; no hitbox of its own but the popover's.
        Some(div().absolute().top_0().left_0().size_full().child(ring).child(popover).into_any_element())
    }
}

/// An action of the popover: the focus stays on the map, whose keys go on working as the popover goes.
fn action(id: &'static str, label: Key, glyph: Icon, cx: &Context<Stage>) -> Stateful<Div> {
    let tk = tokens(cx);
    let name = t(cx, label);
    pressable(id, name.clone(), Variant::Outline, Role::Neutral, Size::Md, cx)
        .w_full()
        .justify_start()
        .gap(tk.u(2.5))
        .keeps_focus()
        .child(icon(glyph.path(), 15., tk.color.text_2))
        .child(caption((ElementId::from(id), "label"), name, Size::Md, cx).min_w_0().text_color(tk.color.text_1))
}

/// The game's coordinates of the spot along the plane, on a map that has them.
fn coordinates(map: &Map, at: Point, cx: &Context<Stage>) -> Option<SharedString> {
    let frame = map.frame.as_ref()?;
    let position = frame.to_game(at, 0.);
    let [along, across] = [frame.axes[0], frame.axes[1]].map(|axis| format!("{} {:.0}", t(cx, key::MAP_AXES[axis]), position[axis]));
    Some(format!("{along}  {across}").into())
}
