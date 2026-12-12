//! The list's shape the user keeps per trainer (`TrainerProfile`): pins, folds and hidden sections.

use client::{library::GameId, profile::TrainerProfile, trainer::Sheet};
use gpui_kit::Context;

use super::{TrainerEvent, Trainers};

impl Trainers {
    pub fn toggle_pin(&mut self, game: &GameId, index: usize, cx: &mut Context<Self>) {
        if self.edit_sheet(game, |sheet, profile| sheet.toggle_pin(index, profile)) {
            cx.emit(TrainerEvent::Changed(game.clone()));
            cx.notify();
        }
    }

    pub fn toggle_fold(&mut self, game: &GameId, section: &str, cx: &mut Context<Self>) {
        if self.edit_sheet(game, |sheet, profile| sheet.toggle_fold(section, profile)) {
            cx.notify();
        }
    }

    /// Hides or shows a section of `game`'s list; `None` shows them all.
    pub fn toggle_hidden(&mut self, game: &GameId, section: Option<&str>, cx: &mut Context<Self>) {
        let toggled = self.edit_sheet(game, |_, profile| match section {
            Some(section) => {
                if !profile.hidden.remove(section) {
                    profile.hidden.insert(section.to_owned());
                }
            }
            None => profile.hidden.clear(),
        });
        if toggled {
            cx.notify();
        }
    }

    /// Edits the profile of `game`'s trainer through its sheet; every copy of that trainer shows the change.
    fn edit_sheet(&mut self, game: &GameId, change: impl FnOnce(&Sheet, &mut TrainerProfile)) -> bool {
        let Some(sheet) = self.shelf.sheet(game) else { return false };
        let trainer = sheet.trainer.clone();
        self.profiles.edit_trainer(&trainer, |profile| change(sheet, profile));
        self.shelf.restore(&trainer, self.profiles.trainer(&trainer));
        true
    }
}
