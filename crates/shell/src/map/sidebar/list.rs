//! The sidebar's list: an open group's places, or what the search finds, each with its FOUND box, under MARK ALL AS
//! FOUND for them all. A row brings its pin up close and opens its card.

#[cfg(test)]
mod tests;

use std::{mem, rc::Rc};

use client::map::state::{Face, pack_of};
use gpui_kit::{
    AnyElement, App, Context, Div, IntoElement, MouseButton, Pixels, SharedString, Stateful, Window,
    component::{h_flex, v_flex},
    div, hash,
    prelude::*,
    px,
};
use i18n::Arg;
use model::Map;
use rustc_hash::FxHashMap;
use tweak_ui::{
    Role, Text, tokens,
    widgets::{Check, ListBox, Press, Size, Variant, button, checkbox, clipped, list_option, segmented, text},
};

use super::{ICON, Sidebar, hiding_pack, menu::MenuTarget, mine_dot, tri};
use crate::{
    map::{
        board::{Board, Place},
        markers::legible,
        packs::pack_badge,
        plain,
        reading::Reading,
    },
    ui::{
        key,
        text::{t, tf},
    },
};

// Rows drawn at first, and added by each SHOW MORE.
pub(super) const SHOWN: usize = 100;
// The FOUND box's side and drop, which the dot keeps level with.
const CHECK: f32 = 16.;

/// The places listed, the map's then the user's, names first while searching, and the drawn ones' words.
pub(super) struct Listed {
    places: Rc<[Place]>,
    original: Rc<[Place]>,
    current: std::cell::OnceCell<Option<usize>>,
    found: usize,
    /// Number of descriptions before each row, in display order.
    descriptions: Rc<[usize]>,
    /// By place: a Nearest reorder keeps them.
    words: FxHashMap<Place, Words>,
}

/// A drawn place's description as plain text, and the way to it as last read.
struct Words {
    about: SharedString,
    far: Option<(Reading, SharedString)>,
}

/// What a place's row shows.
struct Row {
    name: SharedString,
    found: bool,
    // Hidden by a pack: listed, not on the map.
    hidden: bool,
    face: Option<Face>,
    color: u32,
    selected: bool,
    // The pack's initials on a pack's pin and on what it hides, the dot on My map's.
    badge: Option<AnyElement>,
}

impl Listed {
    fn new(map: &Map, board: &Board) -> Self {
        let marks = board.marks(map);
        let mut places: Vec<Place> = (0..map.pins.len()).filter(|&index| board.listed(map, index)).map(Place::Map).collect();
        places.extend(board.saved.pins().filter(|pin| marks.listed(pin)).map(|pin| Place::Mine(pin.id.clone())));
        if board.searching() {
            places.sort_by_cached_key(|place| !board.named(place));
        }
        let found = places.iter().filter(|place| board.is_found(map, place)).count();
        let places = Rc::<[Place]>::from(places);
        Self {
            original: places.clone(),
            places,
            current: Default::default(),
            found,
            descriptions: Rc::default(),
            words: FxHashMap::default(),
        }
    }

    pub(super) fn selection_changed(&mut self) {
        self.current.take();
    }

    fn selected(&self, board: &Board, drawn: usize) -> Option<usize> {
        self.current
            .get_or_init(|| {
                let open = board.selected.map(Place::Map).or_else(|| board.mark.clone().map(Place::Mine))?;
                self.places.iter().position(|place| *place == open)
            })
            .filter(|&at| at < drawn)
    }

    fn order(&mut self, board: &Board, nearest: bool) {
        self.selection_changed();
        self.descriptions = Rc::default();
        if !nearest {
            self.places = self.original.clone();
            return;
        }
        if board.fix().is_none() {
            return;
        }
        let mut away: Vec<_> = self
            .places
            .iter()
            .map(|place| (board.course_to_place(place).map_or(f64::MAX, |course| course.distance), place.clone()))
            .collect();
        away.sort_by(|a, b| a.0.total_cmp(&b.0));
        self.places = away.into_iter().map(|(_, place)| place).collect();
    }

    fn offsets(&mut self, drawn: usize, map: &Map, board: &Board, window: &Window, cx: &App) -> impl Fn(usize) -> Pixels + use<> {
        if self.descriptions.len() <= drawn {
            let mut before = 0;
            self.descriptions = std::iter::once(0)
                .chain(self.places[..drawn].iter().map(|place| {
                    before += usize::from(!snippet(&mut self.words, map, board, place).about.is_empty());
                    before
                }))
                .collect();
        }
        let tk = tokens(cx);
        let line = |role| {
            let face = tk.character.of_text(role);
            (tk.text(face.size) * face.leading).round()
        };
        let main = line(Text::Name).max(line(Text::Meta)).max(px(CHECK + 2.));
        let height = window.pixel_snap(main + tk.u(1.5) * 2.);
        let extra = window.pixel_snap(tk.u(0.5) + line(Text::Hint) * 2.);
        let descriptions = self.descriptions.clone();
        move |i| height * i as f32 + extra * descriptions[i] as f32
    }
}

impl Sidebar {
    /// The words of a language: a new one words the ways again.
    pub(super) fn reword(&mut self) {
        if let Some(listed) = &mut self.listed {
            listed.words.clear();
        }
    }

    pub(super) fn list(&mut self, map: &Rc<Map>, board: &Board, window: &Window, cx: &Context<Self>) -> Vec<AnyElement> {
        let tk = tokens(cx);
        let listed = self.listed.get_or_insert_with(|| {
            self.shown = SHOWN;
            self.resort = self.nearest;
            Listed::new(map, board)
        });
        if mem::take(&mut self.resort) {
            listed.order(board, self.nearest);
        }
        let places = listed.places.clone();
        let (count, drawn) = (places.len(), self.shown.min(places.len()));
        let offset = listed.offsets(drawn, map, board, window, cx);
        let label = tf(cx, key::MAP_PLACES, &[("places", Arg::Num(count as f64)), ("count", Arg::Num(count as f64))]);
        let header = header(listed, label.clone(), cx);
        if count == 0 {
            let empty = text(Text::Hint, t(cx, key::MAP_NO_MATCHES), cx).px(tk.u(3.5)).text_color(tk.color.text_4);
            return vec![header.into_any_element(), empty.into_any_element()];
        }
        let current = listed.selected(board, drawn);
        let controls = board.can_track().then(|| self.sorting(&places, cx));
        let (keys, ids, map) = (places.clone(), map.clone(), map.clone());
        let list = ListBox::windowed(
            v_flex().id("map-places"),
            label,
            current,
            drawn,
            offset,
            move |i, _| match &keys[i] {
                Place::Map(index) => super::pin_key(&ids, *index),
                Place::Mine(id) => ("mark", hash(id)).into(),
            },
            cx.processor(move |sidebar, i: usize, window, cx| {
                let board = sidebar.board.clone();
                sidebar.place_row(&places[i], &map, board.read(cx), window, cx).unwrap_or_else(|| div().id("gone"))
            }),
        );
        let mut body = vec![header.into_any_element()];
        body.extend(controls.map(IntoElement::into_any_element));
        body.push(list.into_any_element());
        let more = SHOWN.min(count - drawn);
        if more > 0 {
            let label = tf(cx, key::MAP_SHOW_MORE, &[("count", Arg::Num(more as f64))]);
            let button = button("map-show-more", label, Variant::Ghost, Role::Neutral, Size::Sm, cx).mx(tk.u(2.)).mt(tk.u(1.)).on_press(
                cx.listener(|sidebar, _, _, cx| {
                    sidebar.shown += SHOWN;
                    cx.notify();
                }),
            );
            body.push(button.into_any_element());
        }
        body
    }

    /// SORT (the map's order or the nearest first) and TRACK NEAREST UNFOUND among `places`.
    fn sorting(&self, places: &Rc<[Place]>, cx: &Context<Self>) -> Div {
        let tk = tokens(cx);
        let (name, options) = (t(cx, key::MAP_SORT), [t(cx, key::MAP_SORT_DEFAULT), t(cx, key::MAP_SORT_NEAREST)]);
        let sort = segmented("map-sort", name.clone(), options, usize::from(self.nearest), {
            let sidebar = cx.weak_entity();
            move |at, _, cx| {
                sidebar
                    .update(cx, |sidebar, cx| {
                        sidebar.nearest = at == 1;
                        sidebar.resort = true;
                        sidebar.shown = SHOWN;
                        cx.notify();
                    })
                    .ok();
            }
        });
        let among = places.clone();
        let nearest = button("map-track-nearest", t(cx, key::MAP_ROUTE_NEAREST), Variant::Outline, Role::Neutral, Size::Sm, cx)
            .on_press(cx.listener(move |sidebar, _, _, cx| sidebar.board.update(cx, |board, cx| board.track_nearest(&among, cx))));
        let sort =
            h_flex().gap(tk.u(2.5)).items_center().child(text(Text::Label, name, cx).text_color(tk.color.text_3)).child(sort.flex_1());
        v_flex().gap(tk.u(2.)).px(tk.u(3.5)).pb(tk.u(1.5)).child(sort).child(nearest)
    }

    /// A place's row: its FOUND box, its icon, name and description, how far it is, its badge; it opens the pin. `None`
    /// for a pin of the user's deleted since the list was made.
    fn place_row(&mut self, place: &Place, map: &Map, board: &Board, window: &Window, cx: &Context<Self>) -> Option<Stateful<Div>> {
        let tk = tokens(cx);
        let Row { name, found, hidden, face, color, selected, badge } = row(map, board, place, cx)?;
        let Some(Listed { words, .. }) = &mut self.listed else { unreachable!("made by `listed`") };
        let Words { about, far } = worded(words, map, board, place, cx);
        let (about, far) = (about.clone(), far.as_ref().map(|(_, far)| far.clone()));
        let glyph = self.images.glyph(board.icon(face.as_ref(), cx), legible(color, cx), ICON, window, cx);
        let toggled = place.clone();
        let mark = checkbox("map-place-found", t(cx, key::MAP_MARK_FOUND), found, cx).mt(px(2.)).on_press(cx.listener(
            move |sidebar, _, _, cx| {
                // The row under it opens the pin.
                cx.stop_propagation();
                sidebar.board.update(cx, |board, cx| board.toggle_place_found(&toggled, cx));
            },
        ));
        let words = v_flex()
            .flex_1()
            .min_w_0()
            .gap(tk.u(0.5))
            .child(clipped("map-place-name", Text::Name, name.clone()).text_color(match (hidden, found) {
                (true, _) => tk.color.text_4,
                (false, true) => tk.color.text_3,
                (false, false) => tk.color.text_1,
            }))
            .when(!about.is_empty(), |words| words.child(text(Text::Hint, about, cx).line_clamp(2).text_color(tk.color.text_3)));
        let opened = place.clone();
        let option = list_option("map-place", name, selected, cx)
            .on_mouse_down(MouseButton::Right, Self::on_right(MenuTarget::Place(place.clone()), cx))
            .items_start()
            .px(tk.u(3.5))
            .py(tk.u(1.5))
            .gap(tk.u(2.5))
            .child(mark)
            .child(glyph)
            .child(words)
            .children(far.map(|far| text(Text::Meta, far, cx).flex_none().text_color(tk.color.text_3)))
            .children(badge)
            .on_activate(cx.listener(move |sidebar, _, _, cx| {
                sidebar.board.update(cx, |board, cx| match &opened {
                    Place::Map(pin) => board.select(*pin, true, cx),
                    Place::Mine(id) => board.select_mark(id.clone(), true, cx),
                })
            }));
        Some(option)
    }
}

/// MARK ALL AS FOUND (or CLEAR FOUND, once all are) for every place listed, and how many there are.
fn header(listed: &Listed, label: SharedString, cx: &Context<Sidebar>) -> Div {
    let tk = tokens(cx);
    let count = listed.places.len();
    let all = tri(listed.found, count);
    let mark_label = t(cx, if all == Check::On { key::MAP_CLEAR_FOUND } else { key::MAP_MARK_ALL_FOUND });
    let every = listed.places.clone();
    let mark_all =
        checkbox("map-found-all", mark_label.clone(), all, cx).disabled(count == 0).on_press(cx.listener(move |sidebar, _, _, cx| {
            sidebar.board.update(cx, |board, cx| board.set_found(&every, all != Check::On, cx));
        }));
    h_flex()
        .px(tk.u(3.5))
        .pt(tk.u(2.))
        .pb(tk.u(1.5))
        .gap(tk.u(2.5))
        .child(mark_all)
        .child(clipped("map-found-all-name", Text::Label, mark_label).flex_1().min_w_0().text_color(tk.color.text_2))
        .child(text(Text::Meta, label, cx).text_color(tk.color.text_3))
}

fn snippet<'a>(words: &'a mut FxHashMap<Place, Words>, map: &Map, board: &Board, place: &Place) -> &'a mut Words {
    words.entry(place.clone()).or_insert_with(|| {
        let description = match place {
            Place::Map(index) => &map.pins[*index].description,
            Place::Mine(id) => board.saved.pin(id).map_or("", |pin| &pin.description),
        };
        Words { about: plain(description).into(), far: None }
    })
}

/// A place's description, kept, and its way, worded again only when its reading changes.
fn worded<'a>(words: &'a mut FxHashMap<Place, Words>, map: &Map, board: &Board, place: &Place, cx: &App) -> &'a Words {
    let kept = snippet(words, map, board, place);
    let reading = board.course_to_place(place).map(|course| Reading::of(&course));
    if kept.far.as_ref().map(|(read, _)| *read) != reading {
        kept.far = reading.map(|reading| (reading, reading.words(cx)));
    }
    kept
}

/// `None`: a pin of the user's deleted since the list was made.
fn row(map: &Map, board: &Board, place: &Place, cx: &App) -> Option<Row> {
    Some(match place {
        Place::Map(index) => {
            let pin = &map.pins[*index];
            let (found, color) = (board.saved.found(&pin.id), map.categories[pin.group.0].color);
            let selected = board.selected == Some(*index);
            // A pack hides it: HIDDEN and who.
            let hider = hiding_pack(board, map, *index);
            let badge = hider.map(|pack| {
                let words = text(Text::Tag, t(cx, key::MAP_PACK_HIDDEN), cx).text_color(tokens(cx).color.text_4);
                h_flex().flex_none().gap(tokens(cx).u(1.5)).child(words).child(pack_badge(pack)).into_any_element()
            });
            let hidden = hider.is_some();
            Row { name: pin.name.clone().into(), found, hidden, face: Some(Face::Map(pin.group)), color, selected, badge }
        }
        Place::Mine(id) => {
            let pin = board.saved.pin(id)?;
            let selected = board.mark.as_deref() == Some(&**id);
            let badge = match pack_of(id).and_then(|pack| board.saved.pack(pack)) {
                Some(pack) => pack_badge(pack),
                None => div().flex_none().h(px(CHECK)).mt(px(2.)).flex().items_center().child(mine_dot(cx)).into_any_element(),
            };
            let (face, color) = (board.layers.face_of(pin).cloned(), board.layers.color_of(pin));
            let found = board.saved.found_mine(pin);
            Row { name: pin.name.clone().into(), found, hidden: false, face, color, selected, badge: Some(badge) }
        }
    })
}
