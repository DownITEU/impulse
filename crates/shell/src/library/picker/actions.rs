//! The open game's actions in the search: an import per kind whose engine is on, a switch to each other engine it
//! shows as a tab; none while a run holds it. A chosen one runs only if still offered: the remote panel may open
//! another game, an engine switch end or a run start while the search shows.

use std::rc::Rc;

use client::library::GameId;
use gpui_kit::{App, Entity, SharedString};
use i18n::Arg;
use model::{EngineId, SourceId};

use super::Command;
use crate::{
    library::{Library, import},
    ui::{
        key,
        text::{text, tf},
    },
};

#[derive(PartialEq)]
enum Act {
    Import(SourceId),
    Switch(EngineId),
}

/// The open game and its actions, each with its caption.
fn offered(library: &Library, cx: &App) -> Option<(GameId, Vec<(Act, SharedString)>)> {
    let game = library.opened().filter(|game| game.installed() && !library.held(&game.id))?;
    let engines = library.engines(cx);
    let on = |engine: &EngineId| engines.enabled().any(|on| on.id == *engine);
    let imports = library.import_kinds().iter().filter(|(_, kind)| on(&kind.engine)).map(|(source, kind)| {
        let name = tf(cx, key::LIBRARY_SOURCE_IMPORT, &[("name", Arg::Str(&text(cx, &kind.name)))]);
        (Act::Import(source.clone()), name)
    });
    let (choices, current) = engines.choices(game).unwrap_or_default();
    let switches = choices.into_iter().enumerate().filter(|&(at, _)| at != current).map(|(_, engine)| {
        let name = tf(cx, key::PICKER_SWITCH, &[("engine", Arg::Str(&text(cx, &engine.name)))]);
        (Act::Switch(engine.id.clone()), name)
    });
    Some((game.id.clone(), imports.chain(switches).collect()))
}

/// The search's rows for the open game's actions.
pub(super) fn actions(library: &Entity<Library>, cx: &App) -> Vec<Command> {
    let Some((game, offered)) = offered(library.read(cx), cx) else { return Vec::new() };
    let command = |(act, name): (Act, SharedString)| {
        let (library, game) = (library.clone(), game.clone());
        Command { name, tag: SharedString::default(), run: Rc::new(move |_, cx| perform(&library, &game, &act, cx)) }
    };
    offered.into_iter().map(command).collect()
}

fn perform(library: &Entity<Library>, game: &GameId, act: &Act, cx: &mut App) {
    let still = offered(library.read(cx), cx).is_some_and(|(open, offered)| open == *game && offered.iter().any(|(on, _)| on == act));
    if !still {
        return;
    }
    match act {
        Act::Import(source) => import(library, Some(game.clone()), source.clone(), None, cx),
        Act::Switch(engine) => library.update(cx, |library, cx| library.activate(game, engine, cx)),
    }
}
