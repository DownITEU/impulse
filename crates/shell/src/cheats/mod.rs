//! The open game's cheat list: its rows, controls, collections and saved bar. The page and the HUD draw the same
//! list; the collection editor it opens is a dialog of the window's host.

mod collections;
mod controls;
mod heads;
mod keys;
mod list;
mod list_menu;
mod notes;
mod printed;
mod row;
mod shown;
mod table;

use std::{collections::HashSet, sync::Arc};

use client::library::{Game, GameId};
use gpui_kit::{
    App, Context, Entity, EventEmitter, IntoElement, Render, ScrollHandle, Subscription, Task, Window, component::input::InputState,
};

use crate::{
    hotkeys::Hotkeys,
    library::{GamePicker, Library, LibraryEvent},
    run::{ReadLease, Readout, RunEvent, Runs},
    settings::ModsChoices,
    trainer::{TrainerEvent, Trainers},
    ui::{flash::flash, input::filter_with, key, text::Texts},
};
use collections::CollectionEditor;
pub use collections::DEFAULT_ICON;
use printed::Printed;
pub use printed::{kinds_of, section};

/// The open dropdown: a cheat's or a collection's, by its index in the shown trainer, or the list's own; or a cheat's
/// hotkeys, with their list of values to add a key for open or not.
#[derive(Clone, Copy, PartialEq)]
enum Menu {
    Cheat(usize),
    Collection(usize),
    List,
    Keys(usize),
    KeysList(usize),
}

/// The collection editor closed: whoever drew it takes the focus back.
pub struct EditorClosed;

pub struct CheatList {
    library: Entity<Library>,
    trainers: Entity<Trainers>,
    runs: Entity<Runs>,
    hotkeys: Entity<Hotkeys>,
    picker: Entity<GamePicker>,
    printed: Option<Printed>,
    shown: Option<shown::Shown>,
    page_scroll: ScrollHandle,
    dock_scroll: ScrollHandle,
    edition: usize,
    filter: Entity<InputState>,
    menu: Option<Menu>,
    adding: Option<keys::Adding>,
    // The press-only button showing its confirmation.
    flashed: Option<(usize, Task<()>)>,
    editor: Option<Entity<CollectionEditor>>,
    // In the HUD's MODS dock, which frames the list, with what its rows show; on the page, `None`.
    docked: Option<ModsChoices>,
    // The lines of what cannot be set opened this session.
    opened: HashSet<String>,
    /// Show them: only the live run's refused rows, until cleared.
    only_refused: bool,
    /// The live game's values; read only while the page shows its list (not the HUD).
    reading: Option<(Entity<Readout>, Option<ReadLease>, Subscription)>,
}

impl EventEmitter<EditorClosed> for CheatList {}

impl CheatList {
    pub fn new(
        library: Entity<Library>,
        trainers: Entity<Trainers>,
        runs: Entity<Runs>,
        hotkeys: Entity<Hotkeys>,
        picker: Entity<GamePicker>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&library, |_, _, cx| cx.notify()).detach();
        // Folds and hidden sections notify without a TrainerEvent.
        cx.observe(&trainers, |list, _, cx| {
            list.shown = None;
            cx.notify();
        })
        .detach();
        cx.observe(&runs, |list, runs, cx| {
            // Show them lasts while the run has a refusal: a later one, or the next run's, does not filter the list unasked.
            let runs = runs.read(cx);
            if list.only_refused {
                list.shown = None;
                list.only_refused = runs.live().and_then(|game| runs.refusals(game)).is_some();
            }
            list.follow_readout(cx);
            cx.notify();
        })
        .detach();
        cx.observe(&hotkeys, |_, _, cx| cx.notify()).detach();
        cx.subscribe_in(&library, window, |list, _, event: &LibraryEvent, window, cx| {
            if matches!(event, LibraryEvent::Opened | LibraryEvent::Retrained(_)) {
                // Another trainer's names: the old filter would hide them.
                list.filter.update(cx, |filter, cx| filter.set_value("", window, cx));
                list.drop_state(window, cx);
                list.print(cx);
                list.follow_readout(cx);
            }
        })
        .detach();
        cx.subscribe_in(&trainers, window, Self::trainer_changed).detach();
        // Categories are worded in the user's language.
        cx.observe_global::<Texts>(|list, cx| list.print(cx)).detach();
        cx.subscribe(&runs, |list, _, event: &RunEvent, cx| {
            if let RunEvent::Pressed(index) = event
                && list.is_running(cx)
            {
                list.flash(*index, cx);
            }
        })
        .detach();
        let (filter, typed) = filter_with(key::CHEATS_FILTER, window, cx, |list, _, _| list.shown = None);
        typed.detach();
        Self {
            library,
            trainers,
            runs,
            hotkeys,
            picker,
            printed: None,
            shown: None,
            page_scroll: ScrollHandle::new(),
            dock_scroll: ScrollHandle::new(),
            edition: 0,
            filter,
            menu: None,
            adding: None,
            flashed: None,
            editor: None,
            docked: None,
            opened: HashSet::new(),
            only_refused: false,
            reading: None,
        }
    }

    pub fn page_scroll(&self) -> &ScrollHandle {
        &self.page_scroll
    }

    pub fn dock_scroll(&self) -> &ScrollHandle {
        &self.dock_scroll
    }

    pub fn hide_dock(&mut self, cx: &App) {
        self.shown = None;
        if let Some(printed) = &mut self.printed
            && !printed.fields.is_empty()
            && let Some(sheet) = self.trainers.read(cx).sheet(&printed.game)
        {
            printed.recycle(sheet, None, cx);
        }
    }

    pub fn set_docked(&mut self, docked: Option<ModsChoices>, cx: &mut Context<Self>) {
        if self.docked != docked {
            self.docked = docked;
            self.follow_readout(cx);
            cx.notify();
        }
    }

    /// Escape: the editor closes first, then the open menu; `false` when neither was open.
    pub fn close_top(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if let Some(editor) = self.editor.clone() {
            editor.update(cx, |editor, cx| editor.close(window, cx));
            return true;
        }
        if self.menu.take().is_some() {
            cx.notify();
            return true;
        }
        false
    }

    /// Ctrl+F: the filter takes the focus, while the list shows.
    pub fn find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.printed.is_some() {
            self.filter.update(cx, |filter, cx| filter.focus(window, cx));
        }
    }

    /// Closes what belongs to the window it was drawn in.
    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.drop_state(window, cx);
        cx.notify();
    }

    fn game(&self, cx: &App) -> Option<Arc<Game>> {
        self.library.read(cx).opened().cloned()
    }

    /// Follows the live run's readout while this is its game's list; a value redraws the rows. Only the page asks for
    /// reads: the trainer's reports reach the HUD too.
    fn follow_readout(&mut self, cx: &mut Context<Self>) {
        let game = self.library.read(cx).open_id();
        let readout = game.and_then(|game| self.runs.read(cx).readout(game)).cloned();
        let asks = self.docked.is_none();
        let same = |(held, lease, _): &(Entity<Readout>, Option<ReadLease>, _)| Some(held) == readout.as_ref() && lease.is_some() == asks;
        if self.reading.as_ref().map_or(readout.is_none(), same) {
            return;
        }
        self.reading = readout.map(|readout| {
            let lease = asks.then(|| readout.update(cx, |readout, cx| readout.lease(cx)));
            let redraw = cx.observe(&readout, |_, _, cx| cx.notify());
            (readout, lease, redraw)
        });
    }

    fn selected(&self, cx: &App) -> Option<GameId> {
        self.library.read(cx).open_id().cloned()
    }

    fn is_running(&self, cx: &App) -> bool {
        self.library.read(cx).open_id().is_some_and(|game| self.runs.read(cx).is_live(game))
    }

    /// The open game's cheat list as printed, made anew when another game opens or another copy shows.
    fn print(&mut self, cx: &mut Context<Self>) {
        self.shown = None;
        self.edition += 1;
        self.printed = self.selected(cx).and_then(|game| {
            let sheet = self.trainers.read(cx).sheet(&game)?;
            Some(Printed::new(game, sheet, cx))
        });
        cx.notify();
    }

    fn trainer_changed(&mut self, trainers: &Entity<Trainers>, event: &TrainerEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            TrainerEvent::Installed(game) => {
                if self.library.read(cx).open_id() == Some(game) {
                    self.drop_state(window, cx);
                    self.print(cx);
                }
            }
            TrainerEvent::Rebound(game) => {
                if let Some(printed) = self.printed.as_mut().filter(|printed| printed.game == *game)
                    && let Some(sheet) = trainers.read(cx).sheet(game)
                {
                    printed.recap(sheet, cx);
                }
            }
            TrainerEvent::Set { game, index, value } => {
                if let Some(printed) = self.printed.as_mut().filter(|printed| printed.game == *game) {
                    printed.put(*index, *value, window, cx);
                }
            }
            TrainerEvent::Sent { game, index, value } => self.sent(game, *index, *value, window, cx),
            TrainerEvent::HotkeysSwitched(_) => {}
            TrainerEvent::Changed(game) => {
                // A device may have deleted a collection: an open menu's index would mean another.
                if matches!(self.menu, Some(Menu::Collection(_))) {
                    self.menu = None;
                }
                if let Some(printed) = self.printed.as_mut().filter(|printed| printed.game == *game) {
                    trainers.update(cx, |trainers, cx| {
                        if let Some(sheet) = trainers.sheet(game) {
                            printed.refill(&sheet.values, window, cx);
                        }
                    });
                }
            }
        }
    }

    /// The open menu, flash and editor are keyed by index, which means another cheat in another trainer; opened lines by
    /// the trainer's ids.
    fn drop_state(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        (self.menu, self.adding, self.flashed) = (None, None, None);
        self.opened.clear();
        self.shown = None;
        if let Some(editor) = self.editor.take() {
            editor.update(cx, |editor, cx| editor.close(window, cx));
        }
    }

    fn flash(&mut self, index: usize, cx: &mut Context<Self>) {
        let timer = flash(cx, |list: &mut Self| list.flashed = None);
        self.flashed = Some((index, timer));
        cx.notify();
    }

    fn is_flashed(&self, index: usize) -> bool {
        self.flashed.as_ref().is_some_and(|(at, _)| *at == index)
    }
}

impl Render for CheatList {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.prepare(window, cx);
        let game = self.game(cx);
        self.cheats(game.as_deref(), cx)
    }
}
