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
    widgets::{
        Press, Side, WithTip, badge, clipped, control, dot, eyebrow, flush_row, icon, icon_button, list_row, ring, text, tip, tipped,
    },
};

use super::{CELL, Listed, Sidebar, badges::Mark};
use crate::{
    settings::{Badges, Lead},
    ui::{art, assets::Icon, key, text::t},
};

const GROUP: &str = "library-row";

const TALL: f32 = 52.;
const ROW: f32 = 40.;
const STAR: f32 = 24.;
/// A row's mark cell and lead: the badges start under the name.
const MARK: f32 = 8.;
const LEAD: f32 = 22.;
/// A thumbnail beside the name and its badges.
const BIG: f32 = 36.;
const DOT: f32 = 5.;

/// What a row shows of its game.
struct Face<'a> {
    game: &'a GameId,
    away: Option<&'a model::Ref>,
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
        let face = Face {
            game: &game.id,
            away: None,
            name: SharedString::from(&game.name),
            label: listed.label.clone(),
            thumbnail: game.thumbnail.as_ref(),
            faint: listed.faint,
            marks: &listed.marks,
        };
        let id = ("game", listed.place);
        self.row(id.into(), number, face, rail, cx)
    }

    pub(super) fn away_row(&self, number: usize, at: usize, rail: bool, cx: &mut Context<Self>) -> AnyElement {
        let away = &self.away[at];
        let face = Face {
            game: &away.id,
            away: Some(&away.record),
            name: away.name.clone(),
            label: away.label.clone(),
            thumbnail: away.thumbnail.as_ref(),
            faint: true,
            marks: &self.not_installed,
        };
        let id = ("away", at);
        self.row(id.into(), number, face, rail, cx)
    }

    /// The context target keeps its hover wash, not the open game's accent.
    fn row(&self, id: ElementId, number: usize, face: Face, rail: bool, cx: &Context<Self>) -> AnyElement {
        let tk = tokens(cx);
        let (game, away) = (face.game.clone(), face.away.cloned());
        let current = Some(face.game) == self.library.read(cx).open_id();
        let open = cx.listener(move |sidebar, _, _, cx| {
            sidebar.library.update(cx, |library, cx| match &away {
                Some(record) => library.browse(record.clone(), Some(game.clone()), cx),
                None => library.open(game.clone(), cx),
            })
        });
        let row = if rail { list_row(id.clone(), current, cx) } else { flush_row(id.clone(), current, cx) };
        let row = row
            .relative()
            .flex_none()
            .when(!current && self.row_menu.targets(face.game), |row| row.bg(tk.color.hover))
            .on_mouse_down(MouseButton::Right, Self::on_right(face.game, cx));
        if rail {
            let dots = (self.look != Badges::Hidden).then(|| dots(face.marks, cx)).flatten();
            let cell = row
                .size(px(CELL))
                .justify_center()
                .child(thumb(face.thumbnail, face.faint, 28., cx))
                .children(dots.map(|dots| dots.top(px(3.)).right(px(3.))));
            return control(cell, Aria::Button, face.label.clone(), cx)
                .on_press(open)
                .tip(tip(face.label).side(Side::Right))
                .into_any_element();
        }
        // Under the pointer, the name ends before the star laid over the row's end.
        let hot = self.hot.as_ref() == Some(&id);
        let line = self.line(number, &face, current, cx).when(hot, |line| line.pr(px(STAR) + tk.u(3.)));
        let game = control(line, Aria::Button, face.label, cx).on_press(open);
        let star = div().absolute().top_0().bottom_0().right(tk.u(1.5)).flex().items_center().child(self.star(face.game, cx));
        row.group(GROUP)
            .h(px(if self.look == Badges::Text { TALL } else { ROW }))
            .on_hover(cx.listener(move |sidebar, over: &bool, _, cx| {
                match over {
                    true => sidebar.hot = Some(id.clone()),
                    false if sidebar.hot.as_ref() == Some(&id) => sidebar.hot = None,
                    false => return,
                }
                cx.notify();
            }))
            .child(game)
            .child(star)
            .into_any_element()
    }

    fn star(&self, game: &GameId, cx: &App) -> impl IntoElement + use<> {
        let tk = tokens(cx);
        let (label, glyph, ink) = if self.marks.favorites.contains_key(game) {
            (key::PAGE_UNSTAR, Icon::StarFill, tk.color.accent.ink)
        } else {
            (key::PAGE_STAR, Icon::Star, tk.color.text_3)
        };
        let (name, game, toggle) = (t(cx, label), game.clone(), self.row_menu.favorite());
        icon_button("star", name.clone(), icon(glyph.path(), 14., ink), STAR, cx)
            .opacity(0.)
            .group_hover(GROUP, |style| style.opacity(1.))
            .focus(|style| style.opacity(1.))
            .on_press(move |_, _, cx| toggle(&game, cx))
            .tip(tip(name).side(Side::Right))
    }

    fn line(&self, number: usize, face: &Face, current: bool, cx: &Context<Self>) -> Stateful<Div> {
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
        let big = text_marks && lead == Lead::Thumbnail;
        let lead = match lead {
            Lead::Number => text(Text::Meta, format!("{number:02}"), cx).w(px(LEAD)).flex_none().text_color(if current {
                tk.color.accent.ink
            } else {
                tk.color.text_4
            }),
            Lead::Thumbnail => thumb(face.thumbnail, face.faint, if big { BIG } else { LEAD }, cx),
        };
        let details = || tip(face.label.clone()).side(Side::Right);
        let lead = if face.label == face.name { lead.into_any_element() } else { tipped("lead", lead, details()).into_any_element() };
        let body = if big {
            h_flex().gap(tk.u(2.5)).child(lead).child(v_flex().flex_1().min_w_0().gap(px(3.)).child(name).children(words))
        } else {
            let mark =
                div().w(px(MARK)).flex_none().when(current, |cell| cell.child(div().size(px(6.)).flex_none().bg(tk.color.accent.base)));
            let line = h_flex().gap(tk.u(2.5)).min_w_0().child(mark).child(lead).child(name);
            v_flex().gap(px(3.)).child(line).children(words.map(|words| words.pl(px(MARK + LEAD) + tk.u(5.))))
        };
        let row = h_flex()
            .id("open")
            .relative()
            .h_full()
            .flex_1()
            .min_w_0()
            .pl(tk.u(4.))
            .pr(tk.u(1.5))
            .gap(tk.u(2.))
            .child(body.flex_1().min_w_0());
        match self.look {
            Badges::Dots if face.away.is_some() => {
                row.child(text(Text::Tag, self.not_installed[0].word.clone(), cx).flex_none().text_color(tk.color.text_4))
            }
            Badges::Dots => {
                row.children(dots(face.marks, cx).map(|dots| tipped("marks", dots.top_0().right_0().px(px(6.)).pt(px(5.)), details())))
            }
            _ => row,
        }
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
