//! The sidebar's right-click menu: what the row under the press offers, each a command of the board or a dialog. A row
//! names itself (`MenuTarget`) as the press passes it on the way to the sidebar's menu; on no row, the tree's commands.

use std::rc::Rc;

use client::map::state::{Hide, Link, Tally, View, pack_of};
use gpui_kit::{App, Context, Div, MouseDownEvent, Stateful, Window, prelude::*};
use i18n::Key;
use model::Map;
use tweak_ui::widgets::{ContextMenu, Item, context_menu};

use super::{
    Sidebar,
    tree::{FoldKey, fold},
};
use crate::{
    Load,
    map::{
        board::{Board, Place},
        groups::{CategoryEditor, GroupEditor},
    },
    ui::{dialog::ask, key, text::t},
};

/// What a right press was on.
#[derive(Clone)]
pub(super) enum MenuTarget {
    /// A category by its fold key.
    Category(FoldKey),
    Group(Link),
    Place(Place),
    /// A map's pin in HIDDEN PINS.
    Hidden(usize),
    Pack(String),
}

#[derive(Clone)]
enum Command {
    NewGroup(Link),
    NewCategory,
    EditCategory(Rc<str>),
    DeleteCategory(Rc<str>, String),
    EditGroup(Rc<str>),
    DeleteGroup(Rc<str>, String),
    Show(Rc<[Link]>, bool),
    ShowOnly(Rc<[Link]>),
    /// The places of a category, or of one of its groups.
    Found(usize, Option<usize>, bool),
    ToggleFound(Place),
    Teleport(Place),
    /// HIDE THIS PIN, or SHOW THIS PIN again.
    Hide(usize),
    ShowAnyway(usize),
    Copy(usize),
    Adopt(Rc<str>),
    DeletePin(Rc<str>, String),
    TogglePack(String),
    Details(String),
    Compare,
    RemovePack(String, String),
    Fold(bool),
}

/// A menu's items and what each does.
#[derive(Default)]
struct MenuItems(Vec<(Item, Command)>);

impl MenuItems {
    fn push(&mut self, item: Item, command: Command) {
        self.0.push((item, command));
    }

    fn add(&mut self, label: Key, command: Command, cx: &App) {
        self.push(Item::new(t(cx, label)), command);
    }

    /// MARK ALL AS FOUND and CLEAR FOUND, each while it would change `tally`.
    fn found(&mut self, tally: Tally, category: usize, group: Option<usize>, cx: &App) {
        for on in [true, false] {
            let (label, enabled) = super::bulk(tally, on);
            if enabled {
                self.add(label, Command::Found(category, group, on), cx);
            }
        }
    }

    /// SHOW ALL and HIDE ALL (a group's SHOW and HIDE ON MAP), each while it would change `ids`, then SHOW ONLY THIS.
    fn show(&mut self, ids: Rc<[Link]>, view: &View, cx: &App) {
        let (shown, one) = (ids.iter().filter(|id| !view.hides(id)).count(), ids.len() == 1);
        if shown < ids.len() {
            self.add(if one { key::MAP_GROUP_SHOW } else { key::MAP_SHOW_ALL }, Command::Show(ids.clone(), true), cx);
        }
        if shown > 0 {
            self.add(if one { key::MAP_GROUP_HIDE } else { key::MAP_HIDE_ALL }, Command::Show(ids.clone(), false), cx);
        }
        if !ids.is_empty() {
            self.add(key::MAP_VIEW_SHOW_ONLY, Command::ShowOnly(ids), cx);
        }
    }

    /// EDIT… and DELETE… of My map's own, set apart.
    fn own(&mut self, edit: (Key, Command), delete: (Key, Command), cx: &App) {
        self.push(Item::new(t(cx, edit.0)).rule(), edit.1);
        self.push(Item::new(t(cx, delete.0)).danger(), delete.1);
    }
}

impl Sidebar {
    /// A row's right press: what the menu it opens is for.
    pub(super) fn on_right(row: MenuTarget, cx: &Context<Self>) -> impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static {
        cx.listener(move |sidebar, _, _, _| sidebar.menu_for = Some(row.clone()))
    }

    /// `body`, with the menu of the row a right press was on.
    pub(super) fn with_menu(&self, body: Stateful<Div>, map: &Map, board: &Board, cx: &Context<Self>) -> ContextMenu {
        let offer = if self.menu_open { self.offer(map, board, cx) } else { MenuItems::default() };
        let (items, commands): (Vec<Item>, Vec<Command>) = offer.0.into_iter().unzip();
        let (picked, opened) = (cx.weak_entity(), cx.weak_entity());
        let pick = move |at: usize, window: &mut Window, cx: &mut App| {
            let command = commands[at].clone();
            _ = picked.update(cx, |sidebar, cx| sidebar.run(command, window, cx));
        };
        context_menu(t(cx, key::MAP_ACTIONS), body, items, pick).open(self.menu_open, move |open, _, cx| {
            _ = opened.update(cx, |sidebar, cx| {
                sidebar.menu_open = open;
                if !open {
                    sidebar.menu_for = None;
                }
                cx.notify();
            });
        })
    }

    fn offer(&self, map: &Map, board: &Board, cx: &App) -> MenuItems {
        let mut offer = MenuItems::default();
        let Some(results) = &self.results else { return offer };
        match &self.menu_for {
            Some(MenuTarget::Category(key)) => offer_category(key, board, results, &mut offer, cx),
            Some(MenuTarget::Group(id)) => offer_group(id, board, results, &mut offer, cx),
            Some(MenuTarget::Place(place)) => offer_place(place, map, board, &mut offer, cx),
            Some(MenuTarget::Hidden(index)) => offer_hidden(*index, map, board, &mut offer, cx),
            Some(MenuTarget::Pack(id)) => offer_pack(id, board, &mut offer, cx),
            None => {}
        }
        // On no row, or one gone since the press.
        if offer.0.is_empty() {
            offer.add(key::MAP_CATEGORY_NEW, Command::NewCategory, cx);
            if !self.listing(board) {
                offer.add(key::MAP_FOLD_ALL, Command::Fold(true), cx);
                offer.add(key::MAP_UNFOLD_ALL, Command::Fold(false), cx);
            }
        }
        offer
    }

    fn run(&mut self, command: Command, window: &mut Window, cx: &mut Context<Self>) {
        let Some(target) = self.board.read(cx).map_target() else { return };
        let (board, weak) = (self.board.clone(), self.board.downgrade());
        match command {
            Command::NewGroup(category) => {
                let editor = cx.new(|cx| GroupEditor::new(board, target, Some(category), window, cx));
                editor.update(cx, |editor, cx| editor.open(window, cx));
            }
            Command::EditGroup(id) => {
                let Some(group) = board.read(cx).saved.groups().find(|group| group.id == id).cloned() else { return };
                let editor = cx.new(|cx| GroupEditor::edit(board, target, group, window, cx));
                editor.update(cx, |editor, cx| editor.open(window, cx));
            }
            Command::NewCategory => {
                let editor = cx.new(|cx| CategoryEditor::new(board, target, window, cx));
                editor.update(cx, |editor, cx| editor.open(window, cx));
            }
            Command::EditCategory(id) => {
                let Some(category) = board.read(cx).saved.categories().find(|category| category.id == id).cloned() else { return };
                let editor = cx.new(|cx| CategoryEditor::edit(board, target, category, window, cx));
                editor.update(cx, |editor, cx| editor.open(window, cx));
            }
            Command::DeleteGroup(id, name) => {
                let delete = move |_: &mut Window, cx: &mut App| _ = weak.update(cx, |board, cx| board.delete_group(&target, &id, cx));
                ask((key::MAP_GROUP_DELETE_TITLE, key::MAP_GROUP_DELETE_ASK, key::MAP_DELETE), &name, delete, window, cx);
            }
            Command::DeleteCategory(id, name) => {
                let delete = move |_: &mut Window, cx: &mut App| _ = weak.update(cx, |board, cx| board.delete_category(&target, &id, cx));
                ask((key::MAP_CATEGORY_DELETE_TITLE, key::MAP_CATEGORY_DELETE_ASK, key::MAP_DELETE), &name, delete, window, cx);
            }
            Command::DeletePin(id, name) => {
                let delete = move |_: &mut Window, cx: &mut App| _ = weak.update(cx, |board, cx| board.delete_mark(&id, cx));
                ask((key::MAP_DELETE_PIN, key::MAP_PIN_DELETE_ASK, key::MAP_DELETE), &name, delete, window, cx);
            }
            Command::RemovePack(id, name) => {
                let sidebar = cx.weak_entity();
                let remove = move |window: &mut Window, cx: &mut App| {
                    _ = sidebar.update(cx, |sidebar, cx| sidebar.drop_pack(&target, &id, window, cx));
                };
                ask((key::MAP_PACK_REMOVE, key::MAP_PACK_REMOVE_ASK, key::MAP_PACK_REMOVE_YES), &name, remove, window, cx);
            }
            Command::Details(id) => self.show_details(&id, window, cx),
            Command::Fold(all) => self.fold_all(all, cx),
            Command::Show(ids, show) => {
                board.update(cx, |board, cx| board.filter(|view| ids.iter().for_each(|id| view.hide(id, !show)), cx))
            }
            Command::ShowOnly(ids) => {
                board.update(cx, |board, cx| board.views(|saved, layers| saved.view_mut().show_only(&ids, layers), cx))
            }
            Command::Found(category, group, on) => self.confirm_found(Some((category, group)), on, window, cx),
            Command::ToggleFound(place) => board.update(cx, |board, cx| board.toggle_place_found(&place, cx)),
            Command::Teleport(Place::Map(index)) => board.update(cx, |board, cx| {
                let Load::Ready(map) = &board.map else { return };
                if let Some(to) = board.pin_teleport(map, index) {
                    board.teleport(to, cx);
                }
            }),
            Command::Teleport(Place::Mine(id)) => board.update(cx, |board, cx| board.teleport_to_mark(&id, cx)),
            Command::Hide(index) => board.update(cx, |board, cx| board.toggle_hidden(index, cx)),
            Command::ShowAnyway(index) => board.update(cx, |board, cx| board.show_anyway(index, cx)),
            Command::Copy(index) => board.update(cx, |board, cx| board.clone_pin(index, cx)),
            Command::Adopt(id) => board.update(cx, |board, cx| board.adopt_mark(&id, cx)),
            Command::TogglePack(id) => board.update(cx, |board, cx| board.toggle_pack(&id, cx)),
            Command::Compare => board.update(cx, |board, cx| board.start_compare(cx)),
        }
    }

    pub(super) fn confirm_found(&self, within: Option<(usize, Option<usize>)>, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        let board = self.board.read(cx);
        let (Load::Ready(map), Some(target), Some(results)) = (&board.map, board.map_target(), &self.results) else { return };
        let changes = results.changes(map, board, within, on);
        if changes.is_empty() {
            return;
        }
        let name = super::places(changes.len(), cx);
        let (sidebar, snapshot) = (cx.weak_entity(), Rc::downgrade(results));
        let confirm = move |_: &mut Window, cx: &mut App| {
            // A refreshed copy of the same map may reuse indices for other places.
            let Some(snapshot) = snapshot.upgrade() else { return };
            _ = sidebar.update(cx, |sidebar, cx| {
                if sidebar.results.as_ref().is_some_and(|current| Rc::ptr_eq(current, &snapshot)) {
                    sidebar.board.update(cx, |board, cx| {
                        if board.holds_map(&target) {
                            board.set_found(&changes, on, cx);
                        }
                    });
                }
            });
        };
        let (label, _) = super::bulk(results.progress, on);
        let words = if on { key::MAP_BULK_MARK } else { key::MAP_BULK_CLEAR };
        ask((label, words, label), &name, confirm, window, cx);
    }

    /// FOLD ALL or UNFOLD ALL: every section and category.
    fn fold_all(&mut self, fold_all: bool, cx: &mut Context<Self>) {
        let board = self.board.read(cx);
        let categories = &board.layers.categories;
        self.folded =
            if fold_all { (0..categories.len()).map(|index| fold(index, &categories[index].id)).collect() } else { Default::default() };
        self.packs_open =
            if fold_all { Default::default() } else { board.saved.packs().iter().map(|pack| pack.about.id.clone()).collect() };
        (self.marks_open, self.regions_open, self.hidden_open) = (!fold_all, !fold_all, !fold_all);
        cx.notify();
    }
}

fn offer_category(key: &FoldKey, board: &Board, results: &super::Results, offer: &mut MenuItems, cx: &App) {
    let categories = &board.layers.categories;
    let Some(index) = (0..categories.len()).find(|&index| fold(index, &categories[index].id) == *key) else { return };
    let category = &categories[index];
    if category.takes_groups() {
        offer.add(key::MAP_GROUP_NEW_HERE, Command::NewGroup(category.id.clone()), cx);
    }
    offer.show(category.groups.iter().map(|group| group.id.clone()).collect(), board.saved.view(), cx);
    offer.found(results.categories[index].count, index, None, cx);
    if let Some(id) = category.id.mine() {
        let id: Rc<str> = id.into();
        let delete = Command::DeleteCategory(id.clone(), category.name.clone());
        offer.own((key::MAP_CATEGORY_EDIT, Command::EditCategory(id)), (key::MAP_CATEGORY_DELETE, delete), cx);
    }
}

fn offer_group(id: &Link, board: &Board, results: &super::Results, offer: &mut MenuItems, cx: &App) {
    let Some(at) = board.layers.at(id) else { return };
    let group = board.layers.group(at);
    offer.show(Rc::from([id.clone()]), board.saved.view(), cx);
    offer.found(results.groups[at.0][at.1], at.0, Some(at.1), cx);
    if let Some(own) = id.mine() {
        let own: Rc<str> = own.into();
        let delete = Command::DeleteGroup(own.clone(), group.name.clone());
        offer.own((key::MAP_GROUP_EDIT, Command::EditGroup(own)), (key::MAP_GROUP_DELETE, delete), cx);
    }
}

fn offer_place(place: &Place, map: &Map, board: &Board, offer: &mut MenuItems, cx: &App) {
    let (found, teleports) = match place {
        Place::Map(index) => (board.saved.found(&map.pins[*index].id), board.pin_teleport(map, *index).is_some()),
        Place::Mine(id) => {
            let Some(pin) = board.saved.pin(id) else { return };
            (board.saved.found_mine(pin), board.can_teleport_to_mark(map, pin))
        }
    };
    offer.add(if found { key::MAP_MARK_UNFOUND } else { key::MAP_MARK_FOUND }, Command::ToggleFound(place.clone()), cx);
    if board.teleports(map) {
        offer.push(Item::new(t(cx, key::MAP_TELEPORT)).disabled(!teleports), Command::Teleport(place.clone()));
    }
    match place {
        Place::Map(index) if board.layers.hider(*index) == Hide::Packs => {
            offer.push(Item::new(t(cx, key::MAP_PIN_SHOW_ANYWAY)).rule(), Command::ShowAnyway(*index));
        }
        Place::Map(index) => {
            offer.push(Item::new(t(cx, key::MAP_PIN_HIDE)).rule(), Command::Hide(*index));
            offer.add(key::MAP_PIN_COPY, Command::Copy(*index), cx);
        }
        Place::Mine(id) if pack_of(id).is_some() => offer.push(Item::new(t(cx, key::MAP_PIN_COPY)).rule(), Command::Adopt(id.clone())),
        Place::Mine(id) => {
            let name = board.saved.pin(id).map(|pin| pin.name.trim()).filter(|name| !name.is_empty()).map(str::to_owned);
            let name = name.unwrap_or_else(|| t(cx, key::MAP_MY_PIN).to_string());
            offer.push(Item::new(t(cx, key::MAP_PIN_DELETE)).danger().rule(), Command::DeletePin(id.clone(), name));
        }
    }
}

/// SHOW ANYWAY while a pack hides it too (it shows it whoever hides it), else SHOW THIS PIN.
fn offer_hidden(index: usize, map: &Map, board: &Board, offer: &mut MenuItems, cx: &App) {
    if board.saved.pack_hides(&map.pins[index].id) {
        offer.add(key::MAP_PIN_SHOW_ANYWAY, Command::ShowAnyway(index), cx);
    } else {
        offer.add(key::MAP_PIN_UNHIDE, Command::Hide(index), cx);
    }
}

fn offer_pack(id: &str, board: &Board, offer: &mut MenuItems, cx: &App) {
    let Some(pack) = board.saved.pack(id) else { return };
    let toggle = if board.saved.pack_on(id) { key::MAP_PACK_TURN_OFF } else { key::MAP_PACK_TURN_ON };
    offer.add(toggle, Command::TogglePack(id.to_owned()), cx);
    offer.add(key::MAP_PACK_DETAILS, Command::Details(id.to_owned()), cx);
    if board.can_compare(id) {
        offer.add(key::MAP_PACK_COMPARE, Command::Compare, cx);
    }
    let remove = Command::RemovePack(id.to_owned(), pack.about.name.clone());
    offer.push(Item::new(t(cx, key::MAP_PACK_REMOVE_MENU)).danger().rule(), remove);
}
