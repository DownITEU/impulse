//! A game's row: its mark, lead and name, with what it says of the game under the name (text) or as dots in its
//! corner; with text and thumbnails, the thumbnail spans both lines in the mark's place. On the rail, its thumbnail
//! alone with the dots in the cell's corner.

use client::library::GameId;
use gpui_kit::{
    AnyElement, App, Context, Div, ElementId, IntoElement, MouseButton, ObjectFit, Role as Aria, SharedString, Stateful,
    component::{h_flex, v_flex},
    div, img,
    prelude::*,
    px,
};
use model::Image;
use tweak_ui::{
    Radius, Role, Text, tokens,
    widgets::{Press, Side, WithTip, badge, clipped, control, dot, eyebrow, flush_row, list_row, ring, text, tip},
};

use super::{CELL, Listed, Sidebar, badges::Mark};
use crate::{
    settings::{Badges, Lead},
    ui::art,
};

const TALL: f32 = 52.;
const ROW: f32 = 40.;
/// A row's mark cell and lead: the badges start under the name.
const MARK: f32 = 8.;
const LEAD: f32 = 22.;
/// A thumbnail beside the name and its badges.
const BIG: f32 = 36.;
const DOT: f32 = 5.;

/// What a row shows of its game.
struct Face<'a> {
    game: &'a GameId,
    name: SharedString,
    /// Its accessible name: the name and its marks' words.
    label: SharedString,
    thumbnail: Option<&'a Image>,
    /// No trainer, or not installed.
    faint: bool,
    marks: &'a [Mark],
}

impl Sidebar {
    pub(super) fn game_row(&self, number: usize, listed: &Listed, rail: bool, cx: &mut Context<Self>) -> AnyElement {
        let game = &listed.game;
        let (id, name) = (game.id.clone(), SharedString::from(&game.name));
        let face = Face {
            game: &game.id,
            name: name.clone(),
            label: listed.label.clone(),
            thumbnail: game.thumbnail.as_ref(),
            faint: listed.faint,
            marks: &listed.marks,
        };
        let key = ("game", listed.place);
        let row = self
            .row(key.into(), number, face, rail, cx)
            .on_press(cx.listener(move |view, _, _, cx| view.library.update(cx, |library, cx| library.open(id.clone(), cx))));
        match rail {
            true => row.tip(tip(name).side(Side::Right)).into_any_element(),
            false => row.into_any_element(),
        }
    }

    /// A starred game not installed: `Not installed` framed under its name, or with dots at the row's end.
    pub(super) fn away_row(&self, number: usize, at: usize, rail: bool, cx: &mut Context<Self>) -> AnyElement {
        let (away, key) = (&self.away[at], ("away", at));
        let (record, id) = (away.record.clone(), away.id.clone());
        let text_marks = self.look == Badges::Text && !rail;
        let face = Face {
            game: &away.id,
            name: away.name.clone(),
            label: away.label.clone(),
            thumbnail: away.thumbnail.as_ref(),
            faint: true,
            marks: if text_marks { &self.not_installed } else { &[] },
        };
        let row =
            self.row(key.into(), number, face, rail, cx).on_press(cx.listener(move |view, _, _, cx| {
                view.library.update(cx, |library, cx| library.browse(record.clone(), Some(id.clone()), cx))
            }));
        if rail {
            return row.tip(tip(away.name.clone()).side(Side::Right)).into_any_element();
        }
        let tag = (self.look == Badges::Dots)
            .then(|| text(Text::Tag, self.not_installed[0].word.clone(), cx).flex_none().text_color(tokens(cx).color.text_4));
        row.children(tag).into_any_element()
    }

    /// `id` is the row's identity: a sort moves its `number`, never it.
    fn row(&self, id: ElementId, number: usize, face: Face, rail: bool, cx: &Context<Self>) -> Stateful<Div> {
        let current = Some(face.game) == self.library.read(cx).open_id();
        let row = if rail {
            let cell = list_row(id, current, cx).relative().size(px(CELL)).flex_none().justify_center();
            let dots = (self.look != Badges::Hidden).then(|| dots(face.marks, cx)).flatten();
            cell.child(thumb(face.thumbnail, face.faint, 28., cx)).children(dots.map(|dots| dots.top(px(3.)).right(px(3.))))
        } else {
            self.line(id, number, &face, current, cx)
        };
        control(row, Aria::Button, face.label, cx).on_mouse_down(MouseButton::Right, Self::on_right(face.game, cx))
    }

    /// A row of the open list: its mark, lead and name, and what it says of the game.
    fn line(&self, id: ElementId, number: usize, face: &Face, current: bool, cx: &Context<Self>) -> Stateful<Div> {
        let tk = tokens(cx);
        let name_color = match (current, face.faint) {
            (true, _) => tk.color.accent.ink,
            (false, true) => tk.color.text_4,
            (false, false) => tk.color.text_2,
        };
        let text_marks = self.look == Badges::Text;
        // 13 px, not the role's 14: a list of names reads tighter.
        let name = clipped("game-name", Text::Name, face.name.clone()).text_size(tk.text(13.)).flex_1().min_w_0().text_color(name_color);
        let words = (text_marks && !face.marks.is_empty()).then(|| {
            let words = face.marks.iter().map(|mark| {
                let word = badge(mark.word.clone(), mark.role).small();
                if mark.framed { word.outline(None) } else { word }
            });
            h_flex().gap(px(4.)).min_w_0().overflow_hidden().children(words)
        });
        let lead = self.settings.read(cx).prefs().lead;
        // The current row shows by its wash and name alone: the thumbnail takes the mark's place.
        let body = if text_marks && lead == Lead::Thumbnail {
            h_flex()
                .gap(tk.u(2.5))
                .child(thumb(face.thumbnail, face.faint, BIG, cx))
                .child(v_flex().flex_1().min_w_0().gap(px(3.)).child(name).children(words))
        } else {
            let lead = match lead {
                Lead::Number => text(Text::Meta, format!("{number:02}"), cx)
                    .w(px(LEAD))
                    .flex_none()
                    .text_color(if current { tk.color.accent.ink } else { tk.color.text_4 })
                    .into_any_element(),
                Lead::Thumbnail => thumb(face.thumbnail, face.faint, LEAD, cx).into_any_element(),
            };
            let mark =
                div().w(px(MARK)).flex_none().when(current, |cell| cell.child(div().size(px(6.)).flex_none().bg(tk.color.accent.base)));
            let line = h_flex().gap(tk.u(2.5)).min_w_0().child(mark).child(lead).child(name);
            v_flex().gap(px(3.)).child(line).children(words.map(|words| words.pl(px(MARK + LEAD) + tk.u(5.))))
        };
        let corner = (self.look == Badges::Dots).then(|| dots(face.marks, cx)).flatten().map(|dots| dots.top(px(5.)).right(px(10.)));
        // Edge to edge: the wash fills the list's width, the content stays where the list's padding put it.
        flush_row(id, current, cx)
            .relative()
            .h(px(if text_marks { TALL } else { ROW }))
            .flex_none()
            .px(tk.u(4.))
            .gap(tk.u(2.))
            .child(body.flex_1().min_w_0())
            .children(corner)
    }
}

/// A dot per mark, a ring for a framed one, in a box the caller places; none without marks. A framed neutral one
/// (no trainer) has none: the faint name says it.
fn dots(marks: &[Mark], cx: &App) -> Option<Div> {
    let tk = tokens(cx);
    let ink = |role: Role| if role == Role::Accent { tk.color.accent.base } else { tk.color.tone(role).ink };
    let mut marks = marks.iter().filter(|mark| !(mark.framed && mark.role == Role::Neutral)).peekable();
    marks.peek()?;
    let dots = marks.map(|mark| if mark.framed { ring(ink(mark.role), DOT, cx) } else { dot(ink(mark.role), DOT, cx) });
    Some(h_flex().absolute().gap(px(3.)).children(dots))
}

/// A game's art, `side` px square: the image rounds its own corners, as a parent's clip is square.
fn thumb(image: Option<&Image>, faint: bool, side: f32, cx: &App) -> Div {
    let tk = tokens(cx);
    let radius = tk.radius(Radius::Sm);
    div().size(px(side)).flex_none().rounded(radius).bg(tk.color.hover).when_some(image, |lead, image| {
        lead.child(img(art::source(image)).size_full().rounded(radius).object_fit(ObjectFit::Cover).grayscale(faint))
    })
}

pub(super) fn section_title(title: SharedString, count: usize, cx: &App) -> impl IntoElement {
    let tk = tokens(cx);
    h_flex()
        .h(px(26.))
        .flex_none()
        .px(tk.u(4.))
        .gap(tk.u(1.75))
        .child(eyebrow(title, cx))
        .child(text(Text::Eyebrow, format!("{count:02}"), cx).text_color(tk.color.text_4))
}
