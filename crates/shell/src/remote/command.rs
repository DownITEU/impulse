//! A device's commands: checked, then applied through the owners as the window applies them. A refusal is a note to
//! that device.

use client::{
    api::Command,
    library::GameId,
    profile::Collection,
    trainer::{Sheet, settle},
};
use gpui_kit::{App, Context};
use i18n::Key;
use model::{Cheat, Kind};

use super::{Remote, State, views::listed_open};
use crate::{
    cheats::DEFAULT_ICON,
    run::RunId,
    ui::{
        key::{self, REMOTE_NOTE_CHANGED as CHANGED},
        text::t,
    },
};

impl Remote {
    pub(super) fn command(&mut self, device: u32, command: Command, cx: &mut Context<Self>) {
        // A revoked device's socket may still have sent one.
        if !self.devices.has(device) {
            return;
        }
        if let Err(note) = self.apply(command, cx)
            && let State::On(on) = &self.state
        {
            on.views.note(device, &t(cx, note));
        }
    }

    fn apply(&mut self, command: Command, cx: &mut Context<Self>) -> Result<(), Key> {
        match command {
            // Only the socket can register a watch or name its screen.
            Command::WatchMap { .. } | Command::Map { .. } | Command::MapActive { .. } | Command::MapAction { .. } => return Err(CHANGED),
            Command::ChooseMap { game, map, name } => {
                let game = self.game(game, cx)?;
                if !self.maps.update(cx, |maps, cx| maps.choose_shared(&game, map as usize, &name, cx)) {
                    return Err(CHANGED);
                }
            }
            Command::Open { game } => {
                let game = self.game(game, cx)?;
                self.library.update(cx, |library, cx| library.open(game, cx));
            }
            Command::Favorite { game } => {
                let game = self.game(game, cx)?;
                self.trainers.update(cx, |trainers, cx| trainers.toggle_favorite(&game, cx));
            }
            Command::Engine { sheet, engine } => {
                let game = self.selected(sheet, cx)?;
                let library = self.library.read(cx);
                let id = self.handles.engines.get(engine as usize).ok_or(CHANGED)?;
                let (tabs, _) = library.engines(cx).choices(library.game(&game).ok_or(CHANGED)?).ok_or(CHANGED)?;
                if !tabs.iter().any(|tab| tab.id == *id) {
                    return Err(CHANGED);
                }
                self.library.update(cx, |library, cx| library.activate(&game, id, cx));
            }
            Command::Start { sheet, acknowledged } => {
                let (game, _) = self.sheet(sheet, cx)?;
                let runs = self.runs.read(cx);
                if runs.needs_warning() != acknowledged
                    || !self.library.read(cx).game(&game).is_some_and(|listed| runs.can_start(listed, cx))
                {
                    return Err(key::REMOTE_NOTE_BUSY);
                }
                self.runs.update(cx, |runs, cx| {
                    if acknowledged {
                        runs.acknowledge();
                    }
                    runs.start(game, cx);
                });
            }
            Command::Stop { run } => {
                let State::On(on) = &self.state else { return Err(CHANGED) };
                let id = on.shown.stopping(run, self, cx).ok_or(CHANGED)?;
                self.runs.update(cx, |runs, cx| runs.stop(id, cx));
            }
            Command::Set { sheet, cheat, value } => {
                let (game, index, cheat) = self.cheat(sheet, cheat, cx)?;
                let value = settle(cheat, value).ok_or(CHANGED)?;
                let id = self.live(&game, cx)?;
                self.runs.update(cx, |runs, cx| runs.set(id, index, value, cx));
            }
            Command::Press { sheet, cheat } => {
                let (game, index, cheat) = self.cheat(sheet, cheat, cx)?;
                if cheat.kind != Kind::Button {
                    return Err(CHANGED);
                }
                let id = self.live(&game, cx)?;
                self.runs.update(cx, |runs, cx| runs.press(id, index, cx));
            }
            Command::Write { sheet, cheat, text } => {
                let (game, index, cheat) = self.cheat(sheet, cheat, cx)?;
                if cheat.kind != Kind::Text {
                    return Err(CHANGED);
                }
                let id = self.live(&game, cx)?;
                self.runs.update(cx, |runs, cx| runs.write_text(id, index, text.into(), cx));
            }
            Command::Pin { sheet, cheat } => {
                let (game, sheet) = self.sheet(sheet, cx)?;
                let index = cheat as usize;
                if index >= sheet.cheats().len() || !sheet.panel_pinnable(index) {
                    return Err(CHANGED);
                }
                self.trainers.update(cx, |trainers, cx| trainers.toggle_pin(&game, index, cx));
            }
            Command::Reset { sheet } => {
                let (game, _) = self.sheet(sheet, cx)?;
                self.runs.update(cx, |runs, cx| runs.reset(&game, cx));
            }
            Command::Collect { sheet, name } => {
                let (game, sheet) = self.sheet(sheet, cx)?;
                let mods = sheet.live_values();
                if mods.is_empty() {
                    return Err(key::REMOTE_NOTE_NOTHING_ON);
                }
                let collection = Collection::new(&name, DEFAULT_ICON, mods).ok_or(key::REMOTE_NOTE_NAME)?;
                if !self.trainers.update(cx, |trainers, cx| trainers.keep_collection(&game, None, collection, cx)) {
                    return Err(key::REMOTE_NOTE_FULL);
                }
            }
            Command::Apply { sheet, collection } => {
                let game = self.collection(sheet, collection, cx)?;
                self.live(&game, cx)?;
                self.runs.update(cx, |runs, cx| runs.toggle_collection(&game, collection as usize, cx));
            }
            Command::Forget { sheet, collection } => {
                let game = self.collection(sheet, collection, cx)?;
                self.trainers.update(cx, |trainers, cx| trainers.delete_collection(&game, collection as usize, cx));
            }
        }
        Ok(())
    }

    fn game(&self, handle: u32, cx: &App) -> Result<GameId, Key> {
        let game = self.handles.game(handle).filter(|game| self.library.read(cx).game(game).is_some());
        game.cloned().ok_or(CHANGED)
    }

    fn selected(&self, sheet: u32, cx: &App) -> Result<GameId, Key> {
        let State::On(on) = &self.state else { return Err(CHANGED) };
        if !on.shown.matches(sheet, self, cx) {
            return Err(CHANGED);
        }
        listed_open(self.library.read(cx)).map(|game| game.id.clone()).ok_or(CHANGED)
    }

    fn sheet<'a>(&self, sheet: u32, cx: &'a App) -> Result<(GameId, &'a Sheet), Key> {
        let game = self.selected(sheet, cx)?;
        let sheet = self.trainers.read(cx).sheet(&game).ok_or(CHANGED)?;
        Ok((game, sheet))
    }

    pub(super) fn cheat<'a>(&self, sheet: u32, cheat: u32, cx: &'a App) -> Result<(GameId, usize, &'a Cheat), Key> {
        let (game, sheet) = self.sheet(sheet, cx)?;
        let index = cheat as usize;
        Ok((game, index, sheet.cheats().get(index).ok_or(CHANGED)?))
    }

    /// The open game, when it still has the collection.
    fn collection(&self, sheet: u32, collection: u32, cx: &App) -> Result<GameId, Key> {
        let (game, _) = self.sheet(sheet, cx)?;
        // Deleting a collection shifts indices before the next view gets published.
        if matches!(&self.state, State::On(on) if on.dirty.has(super::views::Dirty::TRAINER)) {
            return Err(CHANGED);
        }
        let kept = self.trainers.read(cx).trainer_profile(&game).collections.len();
        ((collection as usize) < kept).then_some(game).ok_or(CHANGED)
    }

    fn live(&self, game: &GameId, cx: &App) -> Result<RunId, Key> {
        self.runs.read(cx).live_id(game, cx).ok_or(key::REMOTE_NOTE_NOT_LIVE)
    }
}
