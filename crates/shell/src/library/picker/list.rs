//! The name list: which catalog game an executable is, a listed game's trainer by its title's other records first then
//! every trainer by likeness of name, and the search: a listed game or a catalog one to open, an action on the open
//! game or a page from above, by name.

use std::{path::PathBuf, sync::Arc};

use gpui_kit::{
    AnyElement, Context, Entity, IntoElement, ScrollHandle, SharedString, Subscription, Window,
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
    widgets::{ListBox, Press, badge, clipped, drives_grouped, icon, list_option, menu_head, text, text_field},
};

use super::{Command, GamePicker, Run, Shown, actions::actions};
use crate::{
    library::{Found, sidebar::order},
    settings::Sort,
    ui::{
        input::input,
        key,
        text::{t, tf},
    },
};
use client::library::{self as listing, Find, GameId, by_name, rank, store_of};

/// Rows shown at once: the filter narrows the rest.
const SHOWN: usize = 50;
/// Recent games before anything is typed.
const RECENT: usize = 5;

pub(super) enum Purpose {
    /// Which of several catalog games the executable is: its trainer is asked next.
    Which(Found),
    /// A catalog game for an executable none matched, by name: added at once.
    Add { exe: PathBuf },
    /// `current`: the record whose trainer the game uses now.
    Trainer { game: GameId, current: Option<Ref> },
    /// A listed game, a title, a command or a page, ranked by name; before anything is typed, `start`'s groups.
    Find { start: Start },
}

/// The search's rows before anything is typed, each group under a head at its first row.
#[derive(Default)]
pub(super) struct Start {
    rows: Vec<usize>,
    heads: Vec<(usize, SharedString)>,
}

impl Start {
    fn group(&mut self, head: SharedString, rows: impl IntoIterator<Item = usize>) {
        let at = self.rows.len();
        self.rows.extend(rows);
        if self.rows.len() > at {
            self.heads.push((at, head));
        }
    }
}

impl Purpose {
    /// The dialog's title and its caption over the filter.
    fn words(&self) -> (Key, Key) {
        match self {
            Purpose::Which(_) => (key::PICKER_TITLE, key::PICKER_OWNED),
            Purpose::Add { .. } => (key::PICKER_TITLE, key::PICKER_UNOWNED),
            Purpose::Trainer { .. } => (key::PICKER_TRAINER_TITLE, key::PICKER_TRAINER),
            Purpose::Find { .. } => (key::PICKER_FIND_TITLE, key::PICKER_FIND),
        }
    }

    /// The filter's placeholder: the search finds more than games.
    fn placeholder(&self) -> Key {
        match self {
            Purpose::Find { .. } => key::PICKER_FIND_FILTER,
            _ => key::PICKER_FILTER,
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
    /// The store, or a command's tag.
    store: SharedString,
    /// What it does instead of naming a game (the search), and its glyph.
    run: Option<(Run, &'static str)>,
}

impl Choice {
    fn of(games: &[model::Game], at: usize) -> Self {
        let (name, store) = (games[at].name.clone(), store_of(&games[at]).into());
        Self { at: Some(at), row: None, search: name.to_lowercase(), name: name.into(), store, run: None }
    }

    fn found(find: Find) -> Self {
        Self { at: find.at, row: find.row, name: find.name.into(), search: find.search, store: find.store.into(), run: None }
    }

    fn command(command: Command) -> Self {
        let search = format!("{}\n{}", command.name, command.tag).to_lowercase();
        Self { at: None, row: None, name: command.name, search, store: command.tag, run: Some((command.run, command.icon)) }
    }
}

pub(super) struct List {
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

impl List {
    pub(super) fn title(&self) -> Key {
        self.purpose.words().0
    }
}

impl GamePicker {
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
        self.open_list(purpose, games, choices, subject.into(), window, cx);
    }

    /// The search: every listed game and every other title with a trainer, the open game's commands and actions, the
    /// pages given from above (alone before the list is there). Before anything is typed: the open game's commands,
    /// recent games, Settings.
    pub fn find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let library = self.library.read(cx);
        let list = library.list();
        let games = list.map(|list| list.catalog.clone()).unwrap_or_default();
        let mut choices: Vec<Choice> = list.map(|list| list.finds()).unwrap_or_default().into_iter().map(Choice::found).collect();
        let (found, open) = (choices.len(), library.opened().map(|game| (game.id.clone(), SharedString::from(&game.name))));
        let mut start = Start::default();
        choices.extend((self.above.game)(cx).into_iter().chain(actions(&self.library, cx)).map(Choice::command));
        if let Some((_, name)) = &open {
            start.group(name.clone(), found..choices.len());
        }
        let played = (self.above.played)(cx);
        let ran = |id: &GameId| played.get(id).is_some_and(|&(at, _)| at > 0) && open.as_ref().is_none_or(|(open, _)| open != id);
        // By the listed game's own name, as the sidebar sorts: a choice's search holds aliases too.
        let listed = choices[..found].iter().enumerate().filter_map(|(at, choice)| {
            let game = library.game(choice.row.as_ref()?)?;
            Some((&game.id, game.search.as_str(), at))
        });
        let mut recent: Vec<_> = listed.filter(|(id, ..)| ran(id)).collect();
        recent.sort_by(|a, b| order(Sort::LastPlayed, &played, (a.0, a.1), (b.0, b.1)));
        start.group(t(cx, key::PICKER_RECENT), recent.into_iter().take(RECENT).map(|(.., at)| at).collect::<Vec<_>>());
        let pages = choices.len();
        choices.extend((self.above.pages)(cx).into_iter().map(Choice::command));
        start.group(t(cx, key::SETTINGS), pages..choices.len());
        self.open_list(Purpose::Find { start }, games, choices, SharedString::default(), window, cx);
    }

    /// Which of `found`'s owners the executable is.
    pub(super) fn which(&mut self, found: Found, window: &mut Window, cx: &mut Context<Self>) {
        let mut choices: Vec<Choice> = found.owners.iter().map(|&at| Choice::of(&found.games, at)).collect();
        choices.sort_by(|a, b| by_name(&a.search, &b.search));
        let (games, subject) = (found.games.clone(), found.exe.display().to_string().into());
        self.open_list(Purpose::Which(found), games, choices, subject, window, cx);
    }

    /// Every catalog game with a trainer, by name, for `exe`, which none matched.
    pub(super) fn by_name(&mut self, exe: PathBuf, games: Arc<Vec<model::Game>>, window: &mut Window, cx: &mut Context<Self>) {
        let shown = (0..games.len()).filter(|&at| games[at].trainer.is_some());
        let mut choices: Vec<Choice> = shown.map(|at| Choice::of(&games, at)).collect();
        choices.sort_by(|a, b| by_name(&a.search, &b.search));
        let subject = exe.display().to_string().into();
        self.open_list(Purpose::Add { exe }, games, choices, subject, window, cx);
    }

    fn open_list(
        &mut self,
        purpose: Purpose,
        games: Arc<Vec<model::Game>>,
        choices: Vec<Choice>,
        subject: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (filter, relabel) = input(purpose.placeholder(), window, cx);
        let typed = cx.subscribe_in(&filter, window, |view, _, event: &InputEvent, window, cx| match event {
            InputEvent::Change => view.refilter(cx),
            InputEvent::PressEnter { .. } => view.choose_selected(window, cx),
            _ => {}
        });
        let (shown, scroll, _typed) = (Vec::new(), ScrollHandle::new(), Subscription::join(typed, relabel));
        let list = List { purpose, games, choices, shown, selected: 0, scroll, subject, filter: filter.clone(), _typed };
        self.open(Shown::List(list), window, cx);
        // After the dialog took the focus for its card.
        filter.update(cx, |filter, cx| filter.focus(window, cx));
        self.refilter(cx);
    }

    fn list_mut(&mut self) -> Option<&mut List> {
        match &mut self.shown {
            Some(Shown::List(list)) => Some(list),
            _ => None,
        }
    }

    /// The rows for the filter's text, the first selected.
    fn refilter(&mut self, cx: &mut Context<Self>) {
        let Some(list) = self.list_mut() else { return };
        let query = list.filter.read(cx).value().trim().to_lowercase();
        let choices = &list.choices;
        list.shown = match &list.purpose {
            Purpose::Find { start } if query.is_empty() => start.rows.clone(),
            // Commands rank with the listed games, after them: before the titles not installed.
            Purpose::Find { .. } => rank(choices, &query, |choice| (&choice.search, choice.row.is_some() || choice.run.is_some())),
            // The whole catalog waits for a name.
            Purpose::Add { .. } if query.is_empty() => Vec::new(),
            _ => (0..choices.len()).filter(|&at| choices[at].search.contains(&query)).collect(),
        };
        list.shown.truncate(SHOWN);
        list.selected = 0;
        list.scroll.scroll_to_item(0);
        cx.notify();
    }

    fn choose_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let index = self.list_mut().and_then(|list| list.shown.get(list.selected).copied());
        if let Some(index) = index {
            self.choose(index, window, cx);
        }
    }

    /// `index`: into the choices.
    fn choose(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Shown::List(list)) = self.shown.as_ref().filter(|_| self.is_open(cx)) else { return };
        let (choice, library) = (&list.choices[index], self.library.clone());
        if let Some((run, _)) = choice.run.clone() {
            self.dismiss(window, cx);
            return run(window, cx);
        }
        // A list made since may have let it go: its record, if any, is browsed instead.
        let row = choice.row.clone().filter(|id| library.read(cx).game(id).is_some());
        match (&list.purpose, row, choice.at) {
            // Which game it is goes on to its trainer.
            (Purpose::Which(found), _, Some(at)) => {
                let found = Found { owners: vec![at], ..found.clone() };
                return self.offer(found, window, cx);
            }
            (_, Some(id), _) => library.update(cx, |library, cx| library.open(id, cx)),
            (Purpose::Add { exe }, None, Some(at)) => {
                let (exe, games) = (exe.clone(), list.games.clone());
                library.update(cx, |library, cx| library.add(exe, games, Some(at), cx)).detach();
            }
            (Purpose::Trainer { game, .. }, None, Some(at)) => {
                let (game, trainer) = (game.clone(), listing::Choice::record(&list.games[at]));
                library.update(cx, |library, cx| library.set_trainer(&game, trainer, cx));
            }
            (Purpose::Find { .. }, None, Some(at)) => {
                let record = list.games[at].id.clone();
                library.update(cx, |library, cx| library.browse(record, None, cx));
            }
            (_, None, _) => {}
        }
        self.dismiss(window, cx);
    }

    pub(super) fn list_body(&self, list: &List, cx: &mut Context<Self>) -> AnyElement {
        let tk = tokens(cx);
        let library = self.library.read(cx);
        let blank = list.filter.read(cx).value().trim().is_empty();
        let heads: &[(usize, SharedString)] = match &list.purpose {
            Purpose::Find { start } if blank => &start.heads,
            _ => &[],
        };
        // Under a head, a command's tag repeats it.
        let grouped = !heads.is_empty();
        let rows: Vec<_> = list
            .shown
            .iter()
            .enumerate()
            .map(|(row, &index)| {
                let choice = &list.choices[index];
                let (record, store) = (choice.at.map(|at| &list.games[at]), &choice.store);
                let offer = record.and_then(|record| record.trainer.as_ref());
                let mods = offer.map(|offer| tf(cx, key::TRAINER_MODS, &[("count", Arg::Num(offer.cheats.into()))]));
                let in_use =
                    matches!(&list.purpose, Purpose::Trainer { current, .. } if current.as_ref() == record.map(|record| &record.id));
                let in_library = || tf(cx, key::PICKER_IN_LIBRARY, &[("store", Arg::Str(store))]);
                let (tag, mods) = match &list.purpose {
                    // Picking it adds a source to the listed game.
                    Purpose::Which(_) | Purpose::Add { .. } if record.is_some_and(|record| library.row_of(&record.id).is_some()) => {
                        (in_library(), None)
                    }
                    Purpose::Which(_) | Purpose::Add { .. } => (store.clone(), None),
                    Purpose::Trainer { .. } => (store.clone(), mods),
                    Purpose::Find { .. } if choice.run.is_some() && grouped => (SharedString::default(), None),
                    Purpose::Find { .. } if choice.run.is_some() => (store.clone(), None),
                    Purpose::Find { .. } if choice.row.is_some() => (in_library(), mods),
                    Purpose::Find { .. } => (SharedString::default(), mods),
                };
                let glyph = choice.run.as_ref().map(|&(_, glyph)| glyph);
                let name = h_flex()
                    .min_w_0()
                    .gap(tk.u(2.5))
                    .when_some(glyph, |name, glyph| name.child(icon(glyph, 14., tk.color.text_3)))
                    .child(clipped(("choice-name", index), Text::Name, choice.name.clone()).text_color(tk.color.text_2).min_w_0());
                list_option(("choice", index), choice.name.clone(), row == list.selected, cx)
                    .h(px(32.))
                    .flex_none()
                    .px(tk.u(2.5))
                    .gap(tk.u(3.))
                    .justify_between()
                    .on_activate(cx.listener(move |view, _, window, cx| view.choose(index, window, cx)))
                    .child(name)
                    .child(
                        h_flex()
                            .flex_none()
                            .gap(tk.u(3.))
                            .when_some(mods, |tags, mods| tags.child(text(Text::Tag, mods, cx).text_color(tk.color.text_3)))
                            .child(text(Text::Tag, tag, cx).text_color(tk.color.text_4))
                            .when(in_use, |tags| tags.child(badge(t(cx, key::PICKER_IN_USE), Role::Accent))),
                    )
            })
            .collect();
        let (title, caption) = list.purpose.words();
        let title = t(cx, title);
        let view = cx.weak_entity();
        let field = drives_grouped(
            text_field(&list.filter, title.clone()),
            list.shown.len(),
            list.selected,
            Some(list.scroll.clone()),
            heads.iter().map(|&(at, _)| at).collect(),
            move |at, _, cx| {
                view.update(cx, |view, cx| {
                    if let Some(list) = view.list_mut() {
                        list.selected = at;
                        cx.notify();
                    }
                })
                .ok();
            },
        );
        let area = div().id("choices").max_h(px(320.)).overflow_y_scroll().track_scroll(&list.scroll).flex().flex_col();
        let mut choices = ListBox::new(area, title, Some(list.selected)).driven();
        let mut heads = heads.iter().peekable();
        for (at, row) in rows.into_iter().enumerate() {
            if let Some((_, head)) = heads.next_if(|(first, _)| *first == at) {
                choices = choices.child(menu_head(head.clone(), None, cx));
            }
            choices = choices.rows([row]);
        }
        let none = list.shown.is_empty() && !blank;
        v_flex()
            .p(tk.u(4.))
            .gap(tk.u(3.))
            .when(!list.subject.is_empty(), |body| {
                body.child(clipped("picker-subject", Text::Code, list.subject.clone()).text_color(tk.color.text_3).min_w_0())
            })
            .child(text(Text::Meta, t(cx, caption), cx).text_color(tk.color.text_3))
            .child(field)
            .when(none, |body| body.child(text(Text::Meta, t(cx, key::PICKER_NONE), cx).text_color(tk.color.text_3)))
            .when(!none, |body| body.child(div().relative().child(choices).vertical_scrollbar(&list.scroll)))
            .into_any_element()
    }
}
