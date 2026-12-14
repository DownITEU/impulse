//! `+ ADD`: a game by its executable, then its trainer when there is a choice (`add`). The name list (`list`) tells
//! which of several catalog games it is, finds one for it by name, chooses a listed game's trainer, and is the search
//! (Ctrl+K), with the open game's actions (`actions`) and the pages given from above.

mod actions;
mod add;
mod list;

use std::{path::PathBuf, rc::Rc};

use gpui_kit::{App, Context, Entity, IntoElement, Render, SharedString, Window, div};
use i18n::Key;
use model::Ref;
use tweak_ui::widgets::{DialogHandle, dialog};

use self::{add::Adding, list::List};
use super::{Library, Played};
use crate::ui::{
    dialog::{Kept, card, headed, show},
    input::{Pick, ask_paths},
    key,
    text::t,
};

/// What the dialog shows.
enum Shown {
    List(List),
    Add(Adding),
}

pub type Run = Rc<dyn Fn(&mut Window, &mut App)>;

/// A row of the search that does something instead of naming a game; found by its name or its tag.
pub struct Command {
    pub name: SharedString,
    pub tag: SharedString,
    pub icon: &'static str,
    /// Runs once the dialog closed.
    pub run: Run,
}

/// Rows the search lists after the games, made each time it opens.
pub type Commands = Box<dyn Fn(&App) -> Vec<Command>>;

/// Each game Impulse ran, for Recent in the library's Last played order.
pub type History = Box<dyn Fn(&App) -> Played>;

/// What the search lists from the slices above, made each time it opens.
pub struct Above {
    /// The open game's commands, as its right-click menu offers them.
    pub game: Commands,
    pub played: History,
    /// Settings' pages.
    pub pages: Commands,
}

pub struct GamePicker {
    library: Entity<Library>,
    above: Above,
    /// What the last dialog showed: it stays for the card's exit, and the next one replaces it.
    shown: Option<Shown>,
    dialog: Option<DialogHandle>,
    /// Moved on by a dismissal: a file asked or looked up before it lands nowhere.
    asked: u64,
}

impl GamePicker {
    pub fn new(library: Entity<Library>, above: Above) -> Self {
        Self { library, above, shown: None, dialog: None, asked: 0 }
    }

    pub fn is_open(&self, cx: &App) -> bool {
        self.dialog.is_open(cx)
    }

    fn title(&self) -> Key {
        match &self.shown {
            Some(Shown::List(list)) => list.title(),
            _ => key::PICKER_TITLE,
        }
    }

    /// Asks for the game's executable, then adds it as `add_exe` does.
    pub fn add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.ask_exe(window, cx, |view, exe, window, cx| view.look_up(exe, None, window, cx));
    }

    /// The file prompt for an executable, then `then` with it, unless the dialog was let go since.
    fn ask_exe(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, PathBuf, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let (exe, asked) = (pick_exe(cx), self.asked);
        cx.spawn_in(window, async move |view, cx| {
            let Some(exe) = exe.await else { return };
            view.update_in(cx, |view, window, cx| {
                if view.asked == asked {
                    then(view, exe, window, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    /// Adds the game whose executable `exe` is: opens it when added before, else asks which game or which trainer
    /// where there is a choice.
    pub fn add_exe(&mut self, exe: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.look_up(exe, None, window, cx);
    }

    fn look_up(&mut self, exe: PathBuf, card: Option<DialogHandle>, window: &mut Window, cx: &mut Context<Self>) {
        let (found, asked) = (self.library.update(cx, |library, cx| library.find(exe, cx)), self.asked);
        cx.spawn_in(window, async move |view, cx| {
            let found = found.await;
            view.update_in(cx, |view, window, cx| {
                // Its card closed since (Cancel, ×, Add): its CHANGE went with it.
                let live = card.as_ref().is_none_or(|card| card.is_open(cx));
                if view.asked == asked && live {
                    view.offer(found, window, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    /// ADD GAME MANUALLY: asks for the executable of the catalog record `record` and adds it as that game.
    pub fn add_to(&mut self, record: Ref, window: &mut Window, cx: &mut Context<Self>) {
        self.ask_exe(window, cx, move |view, exe, _, cx| view.library.update(cx, |library, cx| library.add_as(exe, &record, cx)));
    }

    /// Closes the dialog, as entering the overlay does; a file still asked for or looked up is let go.
    pub fn dismiss(&mut self, window: &mut Window, cx: &mut App) {
        self.asked += 1;
        self.dialog.close(window, cx);
    }

    /// Shows `shown` in a dialog of its own: a late answer (ADD GAME's file lookup) may come while the search is
    /// open, and replaces it.
    fn open(&mut self, shown: Shown, window: &mut Window, cx: &mut Context<Self>) {
        self.dialog.close(window, cx);
        let adding = matches!(shown, Shown::Add(_));
        self.shown = Some(shown);
        let (view, closed) = (cx.entity(), cx.weak_entity());
        let body = view.clone();
        let opened = dialog(t(cx, self.title()), move |handle, _, cx| {
            let title = t(cx, body.read(cx).title());
            match adding {
                true => card(title, Some(handle), body.clone(), cx),
                false => headed(title, 520., Some(handle), body.clone(), cx),
            }
        })
        .on_close(move |_, cx| {
            // Whoever waits on it (the overlay's focus) reads `is_open` again.
            closed.update(cx, |_, cx| cx.notify()).ok();
        });
        let opened = match adding {
            true => opened.on_confirm(move |_, window, cx| view.update(cx, |view, cx| view.confirm_add(window, cx))),
            false => opened,
        };
        self.dialog = show(opened, window, cx);
    }
}

impl Render for GamePicker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match &self.shown {
            Some(Shown::List(list)) => self.list_body(list, cx),
            Some(Shown::Add(adding)) => self.add_body(adding, cx),
            None => div().into_any_element(),
        }
    }
}

/// The file picked, if it is an executable; a shortcut comes as its target.
pub(super) fn pick_exe(cx: &mut App) -> impl Future<Output = Option<PathBuf>> + use<> {
    let picked = ask_paths(Pick::File, key::PICKER_PROMPT, None, cx);
    async move {
        let exe = picked.await.pop()?;
        let is_exe = exe.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("exe"));
        if !is_exe {
            log::warn!("{} is not an .exe", exe.display());
        }
        is_exe.then_some(exe)
    }
}
