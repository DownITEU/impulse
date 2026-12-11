//! A restart as administrator, or a game Impulse hosts, continues a launch: once the game is listed it is opened,
//! and started once its trainer is there. The "game updated" question is not asked again: the user answered it
//! before the restart.

use blocking::unblock;
use client::library::GameId;
use gpui_kit::{Context, Entity, Subscription};

use super::{Pending, Runs};
use crate::{
    library::{Library, LibraryEvent},
    trainer::{TrainerEvent, Trainers},
};

pub(super) struct Resume {
    game: Pending,
    opened: bool,
    _watch: [Subscription; 2],
}

impl Resume {
    pub fn new(game: Pending, library: &Entity<Library>, trainers: &Entity<Trainers>, cx: &mut Context<Runs>) -> Self {
        let listed = cx.subscribe(library, |runs, _, event: &LibraryEvent, cx| match event {
            LibraryEvent::Listed => runs.resume_open(cx),
            LibraryEvent::Opened | LibraryEvent::Switched => runs.resume_start(cx),
            _ => {}
        });
        let installed = cx.subscribe(trainers, |runs, _, event: &TrainerEvent, cx| {
            if matches!(event, TrainerEvent::Installed(_)) {
                runs.resume_start(cx);
            }
        });
        Self { game, opened: false, _watch: [listed, installed] }
    }
}

impl Runs {
    /// Continues a launch: `game` opens once listed and starts once it can.
    pub fn resume(&mut self, game: Pending, cx: &mut Context<Self>) {
        self.resume = Some(Resume::new(game, &self.library, &self.trainers, cx));
        self.resume_open(cx);
    }

    /// RESTART AS ADMINISTRATOR: the new Impulse launches `game`; this one quits once the prompt is accepted.
    pub fn restart_elevated(&mut self, game: GameId, cx: &mut Context<Self>) {
        if self.is_active() {
            return;
        }
        self.handing_over = true;
        cx.notify();
        let restart = self.restart;
        cx.spawn(async move |runs, cx| {
            let restarted = unblock(move || restart(&game)).await;
            runs.update(cx, |runs, cx| match restarted {
                // The new Impulse waits for this one to end before it takes over.
                Ok(true) => cx.quit(),
                declined => {
                    if let Err(e) = declined {
                        log::warn!("restart as administrator: {e:#}");
                    }
                    runs.handing_over = false;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// The game is listed: open it, since startup may have restored another and only the open game's trainer loads.
    pub(super) fn resume_open(&mut self, cx: &mut Context<Self>) {
        let Some(resume) = self.resume.as_mut().filter(|resume| !resume.opened) else { return };
        let library = self.library.read(cx);
        let game = match &resume.game {
            Pending::Game(game) => library.game(game),
            Pending::Exe(exe) => library.game_of(exe),
        };
        let Some(game) = game.map(|game| game.id.clone()) else { return };
        if matches!(resume.game, Pending::Exe(_)) {
            self.hosted = Some(game.clone());
        }
        resume.game = Pending::Game(game.clone());
        resume.opened = true;
        self.library.update(cx, |library, cx| library.open(game, cx));
        self.resume_start(cx);
    }

    /// Starts the game once, when it can. The user opening another game drops the request.
    pub(super) fn resume_start(&mut self, cx: &mut Context<Self>) {
        let Some(Resume { game: Pending::Game(game), opened: true, .. }) = &self.resume else { return };
        let game = game.clone();
        let library = self.library.read(cx);
        if library.open_id() != Some(&game) {
            self.resume = None;
        } else if library.game(&game).is_some_and(|listed| self.can_start(listed, cx)) {
            self.start(game, cx);
        }
    }
}
