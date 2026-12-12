//! What the page gives the game list from the slices it cannot name: its rows' marks and their right-click menu.

use std::rc::Rc;

use client::library::Support;
use gpui_kit::{App, Entity};
use tweak_ui::widgets::Item;

use crate::{
    library::{Actions, Library, Marks, Run},
    run::{Ask, Runs, State},
    trainer::Trainers,
    ui::{key, text::t},
};

/// The starred games, those Impulse ran, and the run.
pub(super) fn marks(trainers: Entity<Trainers>, runs: Entity<Runs>) -> impl Fn(&App) -> Marks {
    move |cx| {
        let profiles = trainers.read(cx).profiles();
        let favorites = profiles.favorites().map(|(id, record)| (id.clone(), record)).collect();
        let played = profiles.played().map(|(id, played)| (id.clone(), played)).collect();
        let runs = runs.read(cx);
        let waiting = runs.game().filter(|game| matches!(runs.state(game), State::Starting(_))).cloned();
        Marks { favorites, played, live: runs.live().cloned(), waiting }
    }
}

/// LAUNCH + ATTACH (the game opens: only the open game's trainer loads), the game alone, the star, its folder. A
/// starred game not installed has the star only.
pub(super) fn actions(library: Entity<Library>, trainers: Entity<Trainers>, runs: Entity<Runs>, ask: Entity<Ask>) -> Actions {
    Box::new(move |id, cx| {
        let favorite = trainers.read(cx).game_profile(id).favorite;
        let toggle: Run = {
            let (trainers, id) = (trainers.clone(), id.clone());
            Rc::new(move |_, cx| trainers.update(cx, |trainers, cx| trainers.toggle_favorite(&id, cx)))
        };
        let star = Item::new(t(cx, if favorite { key::PAGE_UNSTAR } else { key::PAGE_STAR }));
        let Some(game) = library.read(cx).game(id) else { return vec![(star, toggle)] };
        let barred = runs.read(cx).barred(game).is_some();
        // The trainer the game would load: an engine's tab chosen with none has nothing to attach.
        let trained = game.offer().is_some() && game.support != Support::NoTrainer;
        let (support, folder) = (game.support, game.location().map(Rc::<std::path::Path>::from));
        let launch: Run = {
            let (ask, id) = (ask.clone(), id.clone());
            Rc::new(move |window, cx| ask.update(cx, |ask, cx| ask.launch(id.clone(), support, window, cx)))
        };
        let start: Run = {
            let (runs, id) = (runs.clone(), id.clone());
            Rc::new(move |_, cx| runs.update(cx, |runs, cx| runs.start_alone(id.clone(), cx)))
        };
        let open = Item::new(t(cx, key::PAGE_FOLDER)).disabled(folder.is_none());
        let reveal: Run = Rc::new(move |_, cx| {
            if let Some(folder) = &folder {
                cx.open_with_system(folder);
            }
        });
        vec![
            (Item::new(t(cx, key::RUN_LAUNCH)).disabled(barred || !trained), launch),
            (Item::new(t(cx, key::RUN_START_GAME)).disabled(barred), start),
            (star.rule(), toggle),
            (open, reveal),
        ]
    })
}
