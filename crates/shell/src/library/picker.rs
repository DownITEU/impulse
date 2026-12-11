//! `+ ADD`: a game by its executable. The catalog games that keep their `exe` beside it are offered;
//! one is added at once, several or none open the picker, where the user finds it by name. The same picker chooses
//! the trainer of a listed game: its title's other records first, then every trainer by likeness of name. And it is
//! the search (Ctrl+K): a listed game or a catalog one to open, by name.

use std::{path::PathBuf, sync::Arc};

use anyhow::Result;
use futures::channel::oneshot;
use gpui_kit::{
    App, Context, Entity, IntoElement, PathPromptOptions, Render, ScrollHandle, SharedString, Subscription, Window,
    component::{
        h_flex,
        input::{InputEvent, InputState},
        scroll::ScrollableElement,
        v_flex,
    },
    div,
    prelude::*,
    px,
};
use i18n::{Arg, Key};
use model::Ref;
use tweak_ui::{
    Role, Text, tokens,
    widgets::{DialogHandle, ListBox, Press, badge, clipped, dialog, drives, list_option, text, text_field},
};

use super::{Found, Library};
use crate::ui::{
    dialog::{Kept, headed, show},
    input::input,
    key,
    text::{t, tf},
};
use client::library::{self as listing, Find, GameId, by_name, rank, store_of};

/// Rows shown at once: the filter narrows the rest.
const SHOWN: usize = 50;

enum Purpose {
    /// `owned`: the choices are the games the executable belongs to.
    Add { exe: PathBuf, owned: bool },
    /// `current`: the record whose trainer the game uses now.
    Trainer { game: GameId, current: Option<Ref> },
    /// A listed game or a title, ranked by name.
    Find,
}

impl Purpose {
    /// The dialog's title and its caption over the filter.
    fn words(&self) -> (Key, Key) {
        match self {
            Purpose::Add { owned: true, .. } => (key::PICKER_TITLE, key::PICKER_OWNED),
            Purpose::Add { owned: false, .. } => (key::PICKER_TITLE, key::PICKER_UNOWNED),
            Purpose::Trainer { .. } => (key::PICKER_TRAINER_TITLE, key::PICKER_TRAINER),
            Purpose::Find => (key::PICKER_FIND_TITLE, key::PICKER_FIND),
        }
    }
}

/// A row, its texts made once.
struct Choice {
    /// Its record, into `games`; `None` for a listed game no catalog names (the search).
    at: Option<usize>,
    /// The listed game it opens (the search).
    row: Option<GameId>,
    name: SharedString,
    /// Lower case, for the filter; the search's as `Find::search`.
    search: String,
    store: SharedString,
}

impl Choice {
    fn of(games: &[model::Game], at: usize) -> Self {
        let (name, store) = (games[at].name.clone(), store_of(&games[at]).into());
        Self { at: Some(at), row: None, search: name.to_lowercase(), name: name.into(), store }
    }

    fn found(find: Find) -> Self {
        Self { at: find.at, row: find.row, name: find.name.into(), search: find.search, store: find.store.into() }
    }
}

struct Picker {
    purpose: Purpose,
    games: Arc<Vec<model::Game>>,
    /// In the order shown.
    choices: Vec<Choice>,
    /// The choices the filter shows, by index.
    shown: Vec<usize>,
    /// Into `shown`: what Enter picks.
    selected: usize,
    scroll: ScrollHandle,
    /// The line over the caption: the executable, the game, or none.
    subject: SharedString,
    filter: Entity<InputState>,
    _typed: Subscription,
}

pub struct GamePicker {
    library: Entity<Library>,
    /// What the last dialog showed: it stays for the card's exit, and the next one replaces it.
    picker: Option<Picker>,
    dialog: Option<DialogHandle>,
}

impl GamePicker {
    pub fn new(library: Entity<Library>) -> Self {
        Self { library, picker: None, dialog: None }
    }

    pub fn is_open(&self, cx: &App) -> bool {
        self.dialog.is_open(cx)
    }

    fn title(&self) -> Key {
        self.picker.as_ref().map_or(key::PICKER_TITLE, |picker| picker.purpose.words().0)
    }

    /// Asks for the game's executable, then adds it as `add_exe` does.
    pub fn add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let paths = prompt(cx);
        cx.spawn_in(window, async move |view, cx| {
            let Some(exe) = picked_file(paths).await else { return };
            view.update_in(cx, |view, window, cx| view.add_exe(exe, window, cx)).ok();
        })
        .detach();
    }

    /// Adds the game whose executable `exe` is, opens it when listed, or opens the picker when the catalog has several.
    pub fn add_exe(&mut self, exe: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let found = self.library.update(cx, |library, cx| library.find(exe, cx));
        cx.spawn_in(window, async move |view, cx| {
            let found = found.await;
            view.update_in(cx, |view, window, cx| view.offer(found, window, cx)).ok();
        })
        .detach();
    }

    /// ADD GAME MANUALLY: asks for the executable of the catalog record `record` and adds it as that game.
    pub fn add_to(&mut self, record: Ref, window: &mut Window, cx: &mut Context<Self>) {
        let (paths, library) = (prompt(cx), self.library.clone());
        cx.spawn_in(window, async move |_, cx| {
            let Some(exe) = picked_file(paths).await else { return };
            library.update(cx, |library, cx| library.add_as(exe, &record, cx));
        })
        .detach();
    }

    /// Opens the trainer's choice for the listed game `id`.
    pub fn trainer(&mut self, id: &GameId, window: &mut Window, cx: &mut Context<Self>) {
        let library = self.library.read(cx);
        let (Some(list), Some(game)) = (library.list(), library.game(id)) else { return };
        let choices = list.trainer_records(game).into_iter().map(|at| Choice::of(&list.catalog, at)).collect();
        let subject = match &game.store {
            Some(store) => format!("{}  {store}", game.name),
            None => game.name.to_string(),
        };
        let purpose = Purpose::Trainer { game: id.clone(), current: game.trainer_link().cloned() };
        let games = list.catalog.clone();
        self.open(purpose, games, choices, subject.into(), window, cx);
    }

    /// The search: every listed game and every other title with a trainer.
    pub fn find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(list) = self.library.read(cx).list() else { return };
        let choices = list.finds().into_iter().map(Choice::found).collect();
        let games = list.catalog.clone();
        self.open(Purpose::Find, games, choices, SharedString::default(), window, cx);
    }

    fn offer(&mut self, found: Found, window: &mut Window, cx: &mut Context<Self>) {
        let Found { exe, games, owners } = found;
        if let [at] = owners[..] {
            return self.library.update(cx, |library, cx| library.add(exe, games, Some(at), cx));
        }
        // Without a catalog the game is its own.
        if games.is_empty() {
            return self.library.update(cx, |library, cx| library.add(exe, games, None, cx));
        }
        let owned = !owners.is_empty();
        let shown = match owned {
            true => owners,
            false => (0..games.len()).filter(|&at| games[at].trainer.is_some()).collect(),
        };
        let mut choices: Vec<Choice> = shown.into_iter().map(|at| Choice::of(&games, at)).collect();
        choices.sort_by(|a, b| by_name(&a.search, &b.search));
        let subject = exe.display().to_string().into();
        self.open(Purpose::Add { exe, owned }, games, choices, subject, window, cx);
    }

    fn open(
        &mut self,
        purpose: Purpose,
        games: Arc<Vec<model::Game>>,
        choices: Vec<Choice>,
        subject: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A late answer (ADD GAME's file lookup) may come while the search is open: it replaces it.
        self.dismiss(window, cx);
        let (filter, relabel) = input(key::PICKER_FILTER, window, cx);
        let typed = cx.subscribe_in(&filter, window, |view, _, event: &InputEvent, window, cx| match event {
            InputEvent::Change => view.refilter(cx),
            InputEvent::PressEnter { .. } => view.choose_selected(window, cx),
            _ => {}
        });
        let (shown, scroll, _typed) = (Vec::new(), ScrollHandle::new(), Subscription::join(typed, relabel));
        self.picker = Some(Picker { purpose, games, choices, shown, selected: 0, scroll, subject, filter: filter.clone(), _typed });
        let (view, closed) = (cx.entity(), cx.weak_entity());
        let list =
            dialog(t(cx, self.title()), move |handle, _, cx| headed(t(cx, view.read(cx).title()), 520., Some(handle), view.clone(), cx))
                .on_close(move |_, cx| {
                    // Whoever waits on it (the overlay's focus) reads `is_open` again.
                    closed.update(cx, |_, cx| cx.notify()).ok();
                });
        self.dialog = show(list, window, cx);
        // After the dialog took the focus for its card.
        filter.update(cx, |filter, cx| filter.focus(window, cx));
        self.refilter(cx);
    }

    /// The rows for the filter's text, the first selected.
    fn refilter(&mut self, cx: &mut Context<Self>) {
        let Some(picker) = self.picker.as_mut() else { return };
        let query = picker.filter.read(cx).value().trim().to_lowercase();
        let choices = &picker.choices;
        picker.shown = match &picker.purpose {
            Purpose::Find => rank(choices, &query, |choice| (&choice.search, choice.row.is_some())),
            // The whole catalog waits for a name.
            Purpose::Add { owned: false, .. } if query.is_empty() => Vec::new(),
            _ => (0..choices.len()).filter(|&at| choices[at].search.contains(&query)).collect(),
        };
        picker.shown.truncate(SHOWN);
        picker.selected = 0;
        picker.scroll.scroll_to_item(0);
        cx.notify();
    }

    fn choose_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let index = self.picker.as_ref().and_then(|picker| picker.shown.get(picker.selected).copied());
        if let Some(index) = index {
            self.choose(index, window, cx);
        }
    }

    /// `index`: into the choices.
    fn choose(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(picker) = self.picker.as_ref().filter(|_| self.is_open(cx)) else { return };
        let (games, at) = (picker.games.clone(), picker.choices[index].at);
        // A list made since may have let it go: its record, if any, is browsed instead.
        let row = picker.choices[index].row.clone().filter(|id| self.library.read(cx).game(id).is_some());
        match (&picker.purpose, row, at) {
            (_, Some(id), _) => self.library.update(cx, |library, cx| library.open(id, cx)),
            (Purpose::Add { exe, .. }, None, Some(at)) => {
                self.library.update(cx, |library, cx| library.add(exe.clone(), games, Some(at), cx))
            }
            (Purpose::Trainer { game, .. }, None, Some(at)) => {
                self.library.update(cx, |library, cx| library.set_trainer(game, listing::Choice::record(&games[at]), cx));
            }
            (Purpose::Find, None, Some(at)) => {
                let record = games[at].id.clone();
                self.library.update(cx, |library, cx| library.browse(record, None, cx));
            }
            (_, None, None) => {}
        }
        self.dismiss(window, cx);
    }

    /// Closes the dialog, as entering the overlay does.
    pub fn dismiss(&self, window: &mut Window, cx: &mut App) {
        self.dialog.close(window, cx);
    }
}

impl Render for GamePicker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(picker) = self.picker.as_ref() else { return div().into_any_element() };
        let tk = tokens(cx);
        let library = self.library.read(cx);
        let rows = picker.shown.iter().enumerate().map(|(row, &index)| {
            let choice = &picker.choices[index];
            let (record, store) = (choice.at.map(|at| &picker.games[at]), &choice.store);
            let offer = record.and_then(|record| record.trainer.as_ref());
            let mods = offer.map(|offer| tf(cx, key::TRAINER_MODS, &[("count", Arg::Num(offer.cheats.into()))]));
            let in_use = matches!(&picker.purpose, Purpose::Trainer { current, .. } if current.as_ref() == record.map(|record| &record.id));
            let in_library = || tf(cx, key::PICKER_IN_LIBRARY, &[("store", Arg::Str(store))]);
            let (tag, mods) = match &picker.purpose {
                // Picking it adds a source to the listed game.
                Purpose::Add { .. } if record.is_some_and(|record| library.row_of(&record.id).is_some()) => (in_library(), None),
                Purpose::Add { .. } => (store.clone(), None),
                Purpose::Trainer { .. } => (store.clone(), mods),
                Purpose::Find if choice.row.is_some() => (in_library(), mods),
                Purpose::Find => (SharedString::default(), mods),
            };
            list_option(("choice", index), choice.name.clone(), row == picker.selected, cx)
                .h(px(32.))
                .flex_none()
                .px(tk.u(2.5))
                .gap(tk.u(3.))
                .justify_between()
                .on_activate(cx.listener(move |view, _, window, cx| view.choose(index, window, cx)))
                .child(clipped(("choice-name", index), Text::Name, choice.name.clone()).text_color(tk.color.text_2).min_w_0())
                .child(
                    h_flex()
                        .flex_none()
                        .gap(tk.u(3.))
                        .when_some(mods, |tags, mods| tags.child(text(Text::Tag, mods, cx).text_color(tk.color.text_3)))
                        .child(text(Text::Tag, tag, cx).text_color(tk.color.text_4))
                        .when(in_use, |tags| tags.child(badge(t(cx, key::PICKER_IN_USE), Role::Accent))),
                )
        });
        let (title, caption) = picker.purpose.words();
        let title = t(cx, title);
        let view = cx.weak_entity();
        let field = drives(
            text_field(&picker.filter, title.clone()),
            picker.shown.len(),
            picker.selected,
            Some(picker.scroll.clone()),
            move |at, _, cx| {
                view.update(cx, |view, cx| {
                    if let Some(picker) = view.picker.as_mut() {
                        picker.selected = at;
                        cx.notify();
                    }
                })
                .ok();
            },
        );
        let list = ListBox::new(
            div().id("choices").max_h(px(320.)).overflow_y_scroll().track_scroll(&picker.scroll).flex().flex_col(),
            title,
            Some(picker.selected),
        )
        .driven()
        .rows(rows);
        v_flex()
            .p(tk.u(4.))
            .gap(tk.u(3.))
            .when(!picker.subject.is_empty(), |body| {
                body.child(clipped("picker-subject", Text::Code, picker.subject.clone()).text_color(tk.color.text_3).min_w_0())
            })
            .child(text(Text::Meta, t(cx, caption), cx).text_color(tk.color.text_3))
            .child(field)
            .child(div().relative().child(list).vertical_scrollbar(&picker.scroll))
            .into_any_element()
    }
}

pub(super) fn prompt(cx: &mut App) -> oneshot::Receiver<Result<Option<Vec<PathBuf>>>> {
    cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: Some(t(cx, key::PICKER_PROMPT)),
        filter: None,
    })
}

/// The file picked, if it is an executable; a shortcut comes as its target.
pub(super) async fn picked_file(paths: oneshot::Receiver<Result<Option<Vec<PathBuf>>>>) -> Option<PathBuf> {
    let exe = match paths.await {
        Ok(Ok(Some(paths))) => paths.into_iter().next()?,
        Ok(Err(e)) => {
            log::warn!("file picker: {e:#}");
            return None;
        }
        _ => return None,
    };
    let is_exe = exe.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("exe"));
    if !is_exe {
        log::warn!("{} is not an .exe", exe.display());
    }
    is_exe.then_some(exe)
}
