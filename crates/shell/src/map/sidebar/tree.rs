//! The sidebar's tree: the user's pins, the packs, the hidden ones, regions, then the categories (the map's and the
//! packs', then the user's), whose boxes show or hide all their groups and whose groups open their lists; what the packs
//! on change shows where it happens.

use client::map::state::{Link, View};
use gpui_kit::{
    AnyElement, App, Context, Entity, IntoElement, MouseButton, Role as Aria, Toggled, Window, component::h_flex, div, prelude::*, px, rgb,
};
use model::Map;
use rustc_hash::FxHashSet;
use tweak_ui::{
    Role, Text, tokens,
    widgets::{Check, Press, badge, checkbox, clipped, control, eyebrow, icon, list_row, text},
};

use super::{ICON, Sidebar, changed, menu::MenuTarget, mine_dot, note, section, tally, tri};
use crate::{
    map::{board::Board, markers::legible, named_regions, packs::pack_badge},
    ui::{assets::Icon, key, text::t},
};

impl Sidebar {
    pub(super) fn tree(&mut self, map: &std::rc::Rc<Map>, board: &Board, window: &Window, cx: &Context<Self>) -> Vec<AnyElement> {
        let sections = self.sections.get_or_init(|| super::marks::Sections::new(map, board));
        let mut rows = Vec::new();
        rows.extend(self.marks_section(board, sections, cx));
        rows.extend(self.packs_section(board, sections, cx));
        rows.extend(self.hidden_section(map, board, sections, cx));
        rows.extend(self.regions(map, board, cx));
        // The map's and the packs', then MY MAP's under its heading.
        let categories = &board.layers.categories;
        let mine = |index: &usize| categories[*index].id.mine().is_some();
        for index in (0..categories.len()).filter(|index| !mine(index)) {
            rows.extend(self.category(board, index, window, cx));
        }
        let mut own = (0..categories.len()).filter(mine).peekable();
        if own.peek().is_some() {
            let tk = tokens(cx);
            rows.push(eyebrow(t(cx, key::MAP_MY_MAP), cx).px(tk.u(3.5)).pt(tk.u(3.)).pb(tk.u(1.)).into_any_element());
        }
        for index in own {
            rows.extend(self.category(board, index, window, cx));
        }
        rows
    }

    fn regions(&self, map: &Map, board: &Board, cx: &Context<Self>) -> Vec<AnyElement> {
        let tk = tokens(cx);
        let hidden = &board.saved.view().filters.hidden_regions;
        // A region in parts: one row, shown while any part shows.
        let names: Vec<(&str, u32, Vec<String>, bool)> = named_regions(map)
            .into_iter()
            .map(|(region, parts)| {
                let shown = parts.iter().any(|part| !hidden.contains(part));
                (region.name.as_str(), region.color, parts, shown)
            })
            .collect();
        if names.is_empty() {
            return Vec::new();
        }
        // The box is every region's, unnamed outlines too.
        let every: Vec<String> = map.regions.iter().map(|region| region.id.clone()).collect();
        let check = tri(every.iter().filter(|id| !hidden.contains(*id)).count(), every.len());
        let title = t(cx, key::MAP_REGIONS);
        let mark = checkbox("map-regions-check", title.clone(), check, cx).on_press(cx.listener(move |sidebar, _, _, cx| {
            flip(&sidebar.board, |view| &mut view.filters.hidden_regions, &every, check == Check::On, cx)
        }));
        let header = section(
            "map-regions",
            self.regions_open,
            None,
            title,
            note(names.len().to_string(), cx),
            Some(mark),
            cx.listener(|sidebar, _, _, cx| {
                sidebar.regions_open ^= true;
                cx.notify();
            }),
            cx,
        );
        let mut rows = vec![header.into_any_element()];
        if self.regions_open {
            for (index, (name, color, parts, shown)) in names.into_iter().enumerate() {
                let row = list_row(("map-region", index), false, cx)
                    .h(px(28.))
                    .pl(tk.u(8.))
                    .pr(tk.u(3.5))
                    .gap(tk.u(2.5))
                    .text_color(if shown { tk.color.text_2 } else { tk.color.text_4 })
                    .child(checkbox(("map-region-box", index), name.to_owned(), shown, cx))
                    .child(div().size(px(8.)).flex_none().bg(rgb(color)))
                    .child(clipped(("map-region-name", index), Text::Name, name.to_owned()).flex_1().min_w_0());
                let toggle =
                    cx.listener(move |sidebar, _, _, cx| flip(&sidebar.board, |view| &mut view.filters.hidden_regions, &parts, shown, cx));
                let row =
                    control(row, Aria::CheckBox, name.to_owned(), cx).aria_toggled(if shown { Toggled::True } else { Toggled::False });
                rows.push(row.on_press(toggle).into_any_element());
            }
        }
        rows
    }

    fn category(&mut self, board: &Board, index: usize, window: &Window, cx: &Context<Self>) -> Vec<AnyElement> {
        let tk = tokens(cx);
        let category = &board.layers.categories[index];
        let ids: Vec<Link> = category.groups.iter().map(|group| group.id.clone()).collect();
        let shown = ids.iter().filter(|id| !board.saved.view().hides(id)).count();
        let check = tri(shown, ids.len());
        let fold = fold(index, &category.id);
        let open = !self.folded.contains(&fold);
        let mark =
            checkbox(("map-category-check", index), category.name.clone(), check, cx).on_press(cx.listener(move |sidebar, _, _, cx| {
                let hide = |view: &mut View| ids.iter().for_each(|id| view.hide(id, check == Check::On));
                sidebar.board.update(cx, |board, cx| board.filter(hide, cx));
            }));
        let folded = fold.clone();
        // A pack's own: its badge and NEW.
        let badge =
            category.id.pack().and_then(|pack| board.saved.pack(pack)).map(|pack| {
                h_flex().gap(tk.u(1.)).child(pack_badge(pack)).child(badge(t(cx, key::MAP_NEW), Role::Accent)).into_any_element()
            });
        let diff = category.groups.iter().map(|group| &group.diff).sum();
        let count = note(tally(category.groups.iter().map(|group| &group.tally).sum()), cx);
        let header = section(
            ("map-category", index),
            open,
            badge,
            category.name.clone(),
            h_flex().gap(tk.u(2.)).child(changed(diff, cx)).child(count),
            Some(mark),
            cx.listener(move |sidebar, _, _, cx| {
                if !sidebar.folded.remove(&folded) {
                    sidebar.folded.insert(folded.clone());
                }
                cx.notify();
            }),
            cx,
        )
        .on_mouse_down(MouseButton::Right, Self::on_right(MenuTarget::Category(fold), cx));
        let mut rows = vec![header.into_any_element()];
        if open {
            let cells: Vec<_> = (0..category.groups.len()).map(|group| self.group_cell(board, (index, group), window, cx)).collect();
            rows.push(
                div()
                    .id(("map-groups", index))
                    .grid()
                    .grid_cols(2)
                    .gap_x(tk.u(1.))
                    .px(tk.u(2.5))
                    .pb(tk.u(1.5))
                    .children(cells)
                    .into_any_element(),
            );
        }
        rows
    }

    /// A group: its mark, name and count (a dot: it holds the user's pins), a crossed eye while hidden; a press opens
    /// its list.
    fn group_cell(&mut self, board: &Board, at: (usize, usize), window: &Window, cx: &Context<Self>) -> AnyElement {
        let tk = tokens(cx);
        let group = board.layers.group(at);
        let shown = !board.saved.view().hides(&group.id);
        let color = if shown { legible(group.color, cx) } else { tk.color.text_4 };
        let glyph = self.images.glyph(board.icon(group.face.as_ref(), cx), color, ICON, window, cx);
        let dim = if shown { tk.color.text_3 } else { tk.color.text_4 };
        let row = list_row(("map-group", at.1), false, cx)
            .h(px(32.))
            .px(tk.u(1.5))
            .gap(tk.u(1.5))
            .text_color(if shown { tk.color.text_2 } else { tk.color.text_4 })
            .child(glyph)
            .child(clipped(("map-group-name", at.0 * 1000 + at.1), Text::Name, group.name.clone()).flex_1().min_w_0())
            .when(!shown, |row| row.child(icon(Icon::EyeOff.path(), 12., dim)))
            .when(group.mine, |row| row.child(mine_dot(cx)))
            .when_some(group.id.pack().and_then(|pack| board.saved.pack(pack)), |row, pack| row.child(pack_badge(pack)))
            .child(changed(group.diff, cx))
            .child(text(Text::Meta, tally(group.tally), cx).text_color(dim))
            .child(icon(Icon::ChevronRight.path(), 9., dim));
        control(row, Aria::Button, group.name.clone(), cx)
            .on_press(cx.listener(move |sidebar, _, window, cx| sidebar.open_group(Some(at), window, cx)))
            .on_mouse_down(MouseButton::Right, Self::on_right(MenuTarget::Group(group.id.clone()), cx))
            .into_any_element()
    }
}

/// A category's fold key: the map's by place, the others by id, which stays as packs come and go.
#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) enum FoldKey {
    Map(usize),
    Own(Link),
}

pub(super) fn fold(index: usize, id: &Link) -> FoldKey {
    if matches!(id, Link::Map(_)) { FoldKey::Map(index) } else { FoldKey::Own(id.clone()) }
}

/// A box's press: `ids` hide when all show, else they all show.
fn flip(board: &Entity<Board>, set: fn(&mut View) -> &mut FxHashSet<String>, ids: &[String], all_shown: bool, cx: &mut App) {
    let apply = |view: &mut View| {
        let set = set(view);
        if all_shown {
            set.extend(ids.iter().cloned());
        } else {
            ids.iter().for_each(|id| {
                set.remove(id);
            });
        }
    };
    board.update(cx, |board, cx| board.filter(apply, cx));
}
