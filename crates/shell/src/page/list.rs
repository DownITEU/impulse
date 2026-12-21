//! What the page gives the game list from the slices it cannot name: its rows' marks and their right-click menu.

use std::rc::Rc;

use client::library::{GameId, Support};
use gpui_kit::{App, Entity, SharedString};
use i18n::Key;
use tweak_ui::widgets::Item;

use crate::{
    library::{Actions, Commands, Favorite, Library, Marks, Played},
    run::{Ask, Runs},
    search,
    trainer::Trainers,
    ui::{
        Run,
        assets::Icon,
        key,
        text::{english, t},
    },
};

/// The starred games, those Impulse ran, and the run.
pub(super) fn marks(trainers: Entity<Trainers>, runs: Entity<Runs>) -> impl Fn(&App) -> Marks {
    move |cx| {
        let trainers = trainers.read(cx);
        let favorites = trainers.profiles().favorites().map(|(id, record)| (id.clone(), record)).collect();
        let runs = runs.read(cx);
        let waiting = runs.waiting().cloned();
        Marks { favorites, played: played(trainers), live: runs.live_game().cloned(), waiting }
    }
}

/// Each game Impulse ran, for the search's Recent.
pub(super) fn history(trainers: Entity<Trainers>) -> impl Fn(&App) -> Played {
    move |cx| played(trainers.read(cx))
}

fn played(trainers: &Trainers) -> Played {
    trainers.profiles().played().map(|(id, played)| (id.clone(), played)).collect()
}

/// A command on a game, as its right-click menu and the search offer it; `key` names it.
struct GameCommand {
    key: Key,
    icon: &'static str,
    enabled: bool,
    /// Starts a group.
    apart: bool,
    run: Run,
}

/// The game commands' two faces: a row's right-click menu with its star, and the open game's enabled ones in the
/// search, tagged with its name. The search keeps its rows while open: a pick runs the command as it is then, only
/// while the game is still open and the command still offered (a Star picked after a phone starred it does nothing).
pub(super) fn actions(library: Entity<Library>, trainers: Entity<Trainers>, runs: Entity<Runs>, ask: Entity<Ask>) -> (Actions, Commands) {
    let star: Favorite = {
        let trainers = trainers.clone();
        Rc::new(move |id: &GameId, cx: &mut App| trainers.update(cx, |trainers, cx| trainers.toggle_favorite(id, cx)))
    };
    let commands: Rc<GameCommands> = Rc::new(Box::new(commands(library.clone(), trainers, runs, ask, star.clone())));
    let menu = {
        let commands = commands.clone();
        Box::new(move |id: &GameId, cx: &App| {
            let item = |command: GameCommand| {
                let item = Item::new(t(cx, command.key)).icon(command.icon).disabled(!command.enabled);
                (if command.apart { item.rule() } else { item }, command.run)
            };
            commands(id, cx).into_iter().map(item).collect()
        })
    };
    let search: Commands = Box::new(move |cx| {
        let Some(game) = library.read(cx).opened() else { return Vec::new() };
        let tag = SharedString::from(&game.name);
        let command = |command: GameCommand| {
            let (library, commands, id, key) = (library.clone(), commands.clone(), game.id.clone(), command.key);
            let run: Run = Rc::new(move |window, cx| {
                // A reload keeps the open id while no game is open.
                let still = library.read(cx).opened().is_some_and(|game| game.id == id);
                let live = still.then(|| commands(&id, cx).into_iter().find(|now| now.key == key && now.enabled)).flatten();
                if let Some(live) = live {
                    (live.run)(window, cx);
                }
            });
            search::Item::command(t(cx, command.key), english(cx, command.key), tag.clone(), command.icon, run)
        };
        commands(&game.id, cx).into_iter().filter(|command| command.enabled).map(command).collect()
    });
    (Actions { menu, favorite: star }, search)
}

type GameCommands = Box<dyn Fn(&GameId, &App) -> Vec<GameCommand>>;

/// LAUNCH + ATTACH (the game opens: only the open game's trainer loads), the game alone, the star, its folder. A
/// starred game not installed has the star only.
fn commands(
    library: Entity<Library>,
    trainers: Entity<Trainers>,
    runs: Entity<Runs>,
    ask: Entity<Ask>,
    star: Favorite,
) -> impl Fn(&GameId, &App) -> Vec<GameCommand> {
    move |id, cx| {
        let command = |key, icon, enabled, run| GameCommand { key, icon, enabled, apart: false, run };
        let toggle: Run = {
            let (star, id) = (star.clone(), id.clone());
            Rc::new(move |_, cx| star(&id, cx))
        };
        let star = match trainers.read(cx).game_profile(id).favorite {
            true => command(key::PAGE_UNSTAR, "icons/star-off.svg", true, toggle),
            false => command(key::PAGE_STAR, Icon::Star.path(), true, toggle),
        };
        let star = GameCommand { apart: true, ..star };
        let Some(game) = library.read(cx).game(id) else { return vec![star] };
        let barred = runs.read(cx).barred(game).is_some();
        // The trainer the game would load: an engine's tab chosen with none has nothing to attach.
        let trained = game.offer().is_some() && game.support != Support::NoTrainer;
        let (support, folder) = (game.support, game.location().map(Rc::<std::path::Path>::from));
        let launch: Run = {
            let (ask, id, library, runs) = (ask.clone(), id.clone(), library.clone(), runs.clone());
            let stamp = game.stamp.clone();
            Rc::new(move |window, cx| {
                let Some(game) = library.read(cx).game(&id) else { return };
                if game.stamp == stamp && runs.read(cx).barred(game).is_none() {
                    ask.update(cx, |ask, cx| ask.launch(id.clone(), support, window, cx));
                }
            })
        };
        let start: Run = {
            let (runs, id) = (runs.clone(), id.clone());
            Rc::new(move |_, cx| runs.update(cx, |runs, cx| runs.start_alone(id.clone(), cx)))
        };
        let found = folder.is_some();
        let reveal: Run = Rc::new(move |_, cx| {
            if let Some(folder) = &folder {
                cx.open_with_system(folder);
            }
        });
        vec![
            command(key::RUN_LAUNCH, Icon::Play.path(), !barred && trained, launch),
            command(key::LIBRARY_START_ALONE, Icon::PlayOutline.path(), !barred, start),
            star,
            command(key::PAGE_FOLDER, Icon::Folder.path(), found, reveal),
        ]
    }
}
