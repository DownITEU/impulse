//! Over the map: the selected pin's card or the user's own pin's, and the pin's picture or clip full size.
//! A view of its own: what moves on the map does not rebuild it.

mod clip;
mod mark;
mod media;
mod parts;
mod pin;

use std::{mem, path::PathBuf, rc::Rc, sync::Arc};

use gpui_kit::{
    AnyElement, App, Bounds, Context, Div, Entity, FocusHandle, Hsla, IntoElement, Pixels, Render, RenderImage, SharedString, Subscription,
    Task, Window, WindowVisibility, canvas,
    component::input::{InputState, TextareaState},
    div, img,
    prelude::*,
};
use model::{Map, Pin};
use tweak_ui::{
    tokens,
    widgets::{Pager, pager},
};

use super::{
    board::{Board, BoardEvent, Target},
    groups::{GroupPicker, IconPicker},
    kept::KeptPictures,
    markers::Images,
    picture::{ASPECT, fill, picture, stand_in},
};
use crate::{
    Load,
    ui::{
        Look, key,
        text::{Texts, t},
    },
};
use clip::{ClipView, Source};
use parts::Confirm;
use video::ID3D11Device;

// The card's picture, 16:9 across it.
const PICTURE: f32 = 190.;
const LIGHTBOX_PADDING: f32 = 24.;

/// The selected pin's clip or the open mark's, on the card or in the lightbox, with what it was started for.
struct Clip {
    playing: Playing,
    // The window's GPU: after the device is lost and made again, the clip starts again on the new one.
    device: ID3D11Device,
    view: Entity<ClipView>,
}

#[derive(PartialEq)]
enum Playing {
    Pin(usize),
    /// A `map::media` name.
    Kept(String),
}

pub struct Card {
    board: Entity<Board>,
    video_dir: PathBuf,
    media_dir: PathBuf,
    pictures: Entity<KeptPictures>,
    // Which of the open mark's media the card shows, by name; else its first.
    mark_shown: Option<Rc<str>>,
    kept: media::Kept,
    lightbox: bool,
    // The lightbox takes the keys (its pager's arrows) and gives them back to what had them.
    lightbox_focus: FocusHandle,
    lightbox_back: Option<FocusHandle>,
    // A map pin with both: the card and the lightbox show its picture, not its clip.
    photo: bool,
    // An action pressed once that waits for the second press.
    confirm: Option<Confirm>,
    near_open: bool,
    copied: bool,
    mark_name: Entity<InputState>,
    mark_note: Entity<TextareaState>,
    groups: Entity<GroupPicker>,
    icons: Entity<IconPicker>,
    mark_axes: [Entity<InputState>; 3],
    // The mark the axes show, on its map: typed values go to it even once its card has closed.
    axes_for: Option<Target>,
    clip: Option<Clip>,
    // The pins closest to the selected one, worked out once: the card redraws with each frame of its clip.
    near: Vec<usize>,
    // The selected pin's "hide group" line, made once per pin and language: the card redraws with each frame of its clip.
    hide: Option<(usize, SharedString)>,
    // Who hides the open pin (its index, whether the user does, how many packs), worded once.
    hidden_by: Option<((usize, bool, usize), SharedString)>,
    images: Images,
    // Images to drop from the atlas when the card is next drawn.
    stale: Vec<Arc<RenderImage>>,
    // As last laid out: the map's, which the card spans and the lightbox fills.
    bounds: Bounds<Pixels>,
    _flash: Task<()>,
    // The name field's placeholder follows the language.
    _relabel: Subscription,
}

impl Card {
    pub fn new(
        board: Entity<Board>,
        pictures: Entity<KeptPictures>,
        video_dir: PathBuf,
        media_dir: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (mark_name, mark_note, relabel) = mark::inputs(window, cx);
        let mark_axes = mark::axes(window, cx);
        let groups = cx.new(|cx| GroupPicker::new(board.clone(), mark_name.clone(), window, cx));
        let (chosen, shown) = (board.clone(), board.clone());
        let icons = cx.new(|cx| {
            let choose = move |target: &Target, icon, cx: &mut App| chosen.update(cx, |board, cx| board.set_icon(target, icon, cx));
            let shown = move |target: &Target, cx: &App| shown.read(cx).target_pin(target).and_then(|pin| pin.icon.clone());
            IconPicker::new(board.clone(), Board::mark_target, choose, shown, window, cx)
        });
        cx.observe(&board, |_, _, cx| cx.notify()).detach();
        cx.observe(&pictures, |_, _, cx| cx.notify()).detach();
        // Hidden, the clip would keep the GPU and wake for frames nothing draws; shown, `render` starts it again.
        cx.observe_window_visibility(window, |card, visibility, _, cx| match visibility {
            WindowVisibility::Hidden => card.clip = None,
            WindowVisibility::Visible => cx.notify(),
        })
        .detach();
        let view = cx.entity_id();
        cx.on_release(move |card: &mut Self, cx| card.pictures.update(cx, |pictures, cx| pictures.release(view, cx))).detach();
        cx.observe_global::<Look>(|card, _| card.stale.extend(card.images.clear())).detach();
        cx.observe_global::<Texts>(|card, cx| {
            card.hide = None;
            cx.notify();
        })
        .detach();
        cx.subscribe_in(&board, window, |card, board, event: &BoardEvent, window, cx| match event {
            // Pin indexes may point elsewhere in a fresher copy; the open pin stays, found by id.
            BoardEvent::Installed { .. } => {
                card.dismiss_pickers(window, cx);
                card.close_lightbox(window, cx);
                (card.confirm, card.clip) = (None, None);
                (card.near, card.hide) = (pin::nearest(board.read(cx)), None);
                card.stale.extend(card.images.clear());
            }
            BoardEvent::Selected => {
                card.dismiss_pickers(window, cx);
                card.close_lightbox(window, cx);
                (card.confirm, card.mark_shown, card.photo) = (None, None, false);
                card.near = pin::nearest(board.read(cx));
                card.fill_mark(board, window, cx);
            }
            BoardEvent::MarkAdded => {
                // Typing replaces the name it was given.
                card.mark_name.update(cx, |input, cx| {
                    input.focus(window, cx);
                    input.select_all(window, cx);
                });
            }
            BoardEvent::MarkMoved => card.refill_mark(window, cx),
            // What hides may have changed: a pack switched, taken in or removed.
            BoardEvent::Filtered => (card.near, card.hidden_by) = (pin::nearest(board.read(cx)), None),
            _ => {}
        })
        .detach();
        Self {
            board,
            video_dir,
            media_dir,
            pictures,
            mark_shown: None,
            kept: media::Kept::default(),
            lightbox: false,
            lightbox_focus: cx.focus_handle(),
            lightbox_back: None,
            photo: false,
            confirm: None,
            near_open: false,
            copied: false,
            mark_name,
            mark_note,
            groups,
            icons,
            mark_axes,
            axes_for: None,
            clip: None,
            near: Vec::new(),
            hide: None,
            hidden_by: None,
            images: Images::default(),
            stale: Vec::new(),
            bounds: Bounds::default(),
            _flash: Task::ready(()),
            _relabel: relabel,
        }
    }

    fn dismiss_pickers(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.groups.update(cx, |groups, cx| groups.dismiss(window, cx));
        self.icons.update(cx, |icons, cx| icons.dismiss(window, cx));
    }

    /// Escape: the lightbox; false when it was not open.
    pub fn close_top(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.close_lightbox(window, cx)
    }

    /// The lightbox over the map, which takes the keys: its arrows page through the media.
    fn open_lightbox(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.lightbox_back = window.focused(cx);
        self.lightbox = true;
        window.focus(&self.lightbox_focus, cx);
        cx.notify();
    }

    /// Shuts the lightbox and gives the keys back to what had them; false when it was not open.
    fn close_lightbox(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let open = mem::take(&mut self.lightbox);
        if open {
            if let Some(back) = self.lightbox_back.take() {
                window.focus(&back, cx);
            }
            cx.notify();
        }
        open
    }

    /// The map's key for the next or the previous of the open card's media (a pin's video and picture, a mark's list).
    pub fn turn(&mut self, forward: bool, cx: &mut Context<Self>) {
        let board = self.board.read(cx);
        let (at, count, of_map) = match (&board.map, board.selected) {
            (Load::Ready(map), Some(index)) => (self.page_of(&map.pins[index]), pages(&map.pins[index]), true),
            _ if board.open_mark().is_some() => (self.mark_page(), self.media_count(), false),
            _ => return,
        };
        if count < 2 {
            return;
        }
        let to = if forward { (at + 1) % count } else { (at + count - 1) % count };
        if of_map {
            self.photo = to == 1;
        } else {
            self.show_media(to);
        }
        cx.notify();
    }

    /// The page of a map pin that shows: its video (0) or, when it has both and the picture is asked for, its picture (1).
    fn page_of(&self, pin: &Pin) -> usize {
        usize::from(self.photo && pages(pin) == 2)
    }

    /// A pager over the card's media, page `at` of `count`; `set` shows the page asked for.
    fn pages(&self, id: &'static str, at: usize, count: usize, set: impl Fn(&mut Self, usize) + 'static, cx: &Context<Self>) -> Pager {
        let card = cx.weak_entity();
        pager(id, t(cx, key::MAP_MEDIA), at, count).on_page(move |at, _, cx| {
            card.update(cx, |card, cx| {
                set(card, at);
                cx.notify();
            })
            .ok();
        })
    }

    pub fn hide(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dismiss_pickers(window, cx);
        self.place_mark(window, cx);
        self.close_lightbox(window, cx);
        (self.clip, self.confirm) = (None, None);
        self.stale.extend(self.images.clear());
        self.follow_kept(None, window, cx);
        for image in self.stale.drain(..) {
            let _ = window.drop_image(image);
        }
    }

    /// The clip due on screen, on the card or in the lightbox, and the window's GPU it plays on, when that is not the
    /// one playing: `Some(None)` stops it. Made only on a change: the card redraws with each frame of its clip.
    fn clip_change(&self, board: &Board, window: &Window) -> Option<Option<(Playing, ID3D11Device)>> {
        let device = window.d3d11_device();
        let wanted = match (&board.map, board.selected, board.open_mark()) {
            (Load::Ready(map), Some(index), _) => {
                let pin = &map.pins[index];
                (pin.video.is_some() && self.page_of(pin) == 0).then_some(Ok(index))
            }
            (_, _, Some(_)) => self.mark_clip().map(Err),
            _ => None,
        };
        let same = match (&self.clip, wanted) {
            (None, None) => true,
            (Some(clip), Some(wanted)) => {
                let what = match (&clip.playing, wanted) {
                    (Playing::Pin(pin), Ok(index)) => *pin == index,
                    (Playing::Kept(name), Err(wanted)) => name == wanted,
                    _ => false,
                };
                what && device.as_ref() == Some(&clip.device)
            }
            _ => false,
        };
        if same {
            return None;
        }
        let playing = |wanted: Result<usize, &str>| wanted.map_or_else(|name| Playing::Kept(name.to_owned()), Playing::Pin);
        Some(wanted.zip(device).map(|(wanted, device)| (playing(wanted), device)))
    }

    /// Starts the clip wanted; the one it replaces stops.
    fn play(&mut self, wanted: Option<(Playing, ID3D11Device)>, cx: &mut Context<Self>) {
        self.clip = wanted.and_then(|(playing, device)| {
            let source = match &playing {
                Playing::Pin(pin) => {
                    let Load::Ready(map) = &self.board.read(cx).map else { return None };
                    Source::Cached { dir: self.video_dir.clone(), url: map.pins[*pin].video.clone()? }
                }
                Playing::Kept(name) => Source::File(client::map::media::path(&self.media_dir, name)),
            };
            let view = cx.new(|cx| ClipView::new(source, device.clone(), cx));
            Some(Clip { playing, device, view })
        });
    }

    fn lightbox_size(&self) -> (f32, f32) {
        let area = |side: Pixels| (f32::from(side) - LIGHTBOX_PADDING * 2.).max(1.);
        let width = area(self.bounds.size.width).min(area(self.bounds.size.height) * ASPECT);
        (width, width / ASPECT)
    }

    /// The selected pin's clip or picture over the whole map, paged when it has both; a click anywhere but an arrow closes it.
    fn lightbox(&mut self, map: &Map, board: &Board, window: &Window, cx: &Context<Self>) -> Option<AnyElement> {
        let index = board.selected.filter(|_| self.lightbox)?;
        let pin = &map.pins[index];
        let clip = self.clip.as_ref().map(|clip| clip.view.clone().into_any_element());
        // The preview is on disk already: it holds the place while the full size loads, or under the clip.
        let preview = pin.image.as_ref().map(|image| fill(img(image.preview.clone()), ("pin-media", index)));
        let top = clip.or_else(|| pin.image.as_ref().map(|image| fill(img(image.full.clone()), ("pin-full", index))));
        let under = stand_in(pin.group, map, board, &mut self.images, window, cx);
        let shown = picture(("pin-pictures", index), under, preview.into_iter().chain(top), self.lightbox_size());
        let count = pages(pin);
        let label = (count == 2).then(|| t(cx, if self.photo { key::MAP_PHOTO } else { key::MAP_VIDEO }));
        Some(self.lightbox_frame(shown, self.page_of(pin), count, label, |card, at| card.photo = at == 1, cx))
    }

    /// A picture or clip over the whole map, its pager's arrows at the sides; a click anywhere but an arrow closes it.
    fn lightbox_frame(
        &self,
        shown: Div,
        at: usize,
        count: usize,
        label: Option<SharedString>,
        set: impl Fn(&mut Self, usize) + 'static,
        cx: &Context<Self>,
    ) -> AnyElement {
        let shut = cx.listener(|card, _, window, cx| {
            card.close_lightbox(window, cx);
        });
        self.pages("pin-lightbox", at, count, set, cx)
            .when_some(label, |pager, label| pager.label(label))
            .occlude()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(Hsla { a: 0.94, ..tokens(cx).stage.base })
            .cursor_pointer()
            .track_focus(&self.lightbox_focus)
            .child(shown)
            .on_click(shut)
            .into_any_element()
    }
}

/// How many pages a map pin's media make: its video and its picture.
fn pages(pin: &Pin) -> usize {
    usize::from(pin.video.is_some()) + usize::from(pin.image.is_some())
}

impl Render for Card {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let board = self.board.clone();
        let open = board.read(cx).open_mark();
        if !self.kept_follows(open) {
            let mark = open.map(|mark| (mark.id.clone(), mark.media.clone()));
            self.follow_kept(mark, window, cx);
        }
        for image in self.stale.drain(..) {
            let _ = window.drop_image(image);
        }
        if let Some(wanted) = self.clip_change(board.read(cx), window) {
            self.play(wanted, cx);
        }
        let board = board.read(cx);
        // Its size is known once laid out: a change takes one more frame.
        let view = cx.entity();
        let measure = canvas(
            move |bounds, window, cx| {
                if view.update(cx, |card, _| mem::replace(&mut card.bounds, bounds) != bounds) {
                    window.request_animation_frame();
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();
        let root = div().relative().size_full().child(measure);
        let Load::Ready(map) = &board.map else { return root };
        let pin = self.pin_card(map, board, window, cx);
        let lightbox = self.lightbox(map, board, window, cx).or_else(|| self.mark_lightbox(board, cx));
        root.children(pin).children(self.mark_card(map, board, window, cx)).children(lightbox)
    }
}
