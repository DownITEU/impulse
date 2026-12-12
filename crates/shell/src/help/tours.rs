//! The tours and the answers, as data: steps over the views' anchors and the texts the search reads.

use i18n::Key;
use tweak_ui::tour::{Fact, Look, Route, Side, Step, Tour};

use crate::ui::{anchor, key};

/// The page with nothing over it: where HELP's tours start.
pub const MAIN: Route = Route("main");
/// The big map, its menu closed and its sidebar shown: the user is there already.
pub const MAP: Route = Route("map");
/// The open game shows its mods, the first with its caps.
pub const MODS: Fact = Fact("mods");
pub const NO_MODS: Fact = Fact("no-mods");
/// A build without the remote panel.
pub const NO_REMOTE: Fact = Fact("no-remote");
/// The map's `⋯` has no PIN HERE: the trainer does not place the player on it.
pub const NO_PIN_HERE: Fact = Fact("no-pin-here");
/// A source has a catalog: the search finds games the user does not have.
pub const CATALOG: Fact = Fact("catalog");
pub const NO_CATALOG: Fact = Fact("no-catalog");

pub static ONBOARDING: Tour = Tour {
    id: "onboarding",
    start: MAIN,
    look: Look::NONE,
    steps: &[
        Step::show("search", anchor::SEARCH).skip_if(NO_CATALOG),
        Step::show("search-own", anchor::SEARCH).skip_if(CATALOG),
        Step::show("add", anchor::ADD).side(Side::Top),
        // Early: a tour skipped later still showed where Discord and support are.
        Step::show("links", anchor::LINKS).side(Side::Top),
        Step::show("log", anchor::LOG).side(Side::Top),
        Step::show("hotkey", anchor::CAP).skip_if(NO_MODS),
        Step::show("hotkeys", anchor::HOTKEYS).side(Side::Top).skip_if(MODS),
        Step::show("settings", anchor::SETTINGS),
        Step::show("remote", anchor::REMOTE).skip_if(NO_REMOTE),
        Step::show("help", anchor::HELP),
    ],
};

/// The map's, from its first showing and its `⋯`; it ends inside `⋯`, whose rows people miss.
pub static MAP_TOUR: Tour = Tour {
    id: "map",
    start: MAP,
    look: Look::NONE,
    steps: &[
        Step::show("view", anchor::MAP_VIEW).side(Side::Right),
        Step::show("menus", anchor::MAP_TREE).side(Side::Right),
        Step::show("layers", anchor::MAP_LAYERS).side(Side::Left),
        Step::press("more", anchor::MAP_MORE).side(Side::Left).next(),
        Step::show("pin-here", anchor::MAP_PIN_HERE).side(Side::Left).skip_if(NO_PIN_HERE),
        Step::show("packs", anchor::MAP_DATA).side(Side::Left),
        Step::show("again", anchor::MAP_TOUR).side(Side::Left),
    ],
};

/// A tour's title, the words HELP's search finds it by (none: HELP does not list it), a text per step in its order.
pub struct Guided {
    pub tour: &'static Tour,
    pub title: Key,
    pub keywords: Option<Key>,
    pub steps: &'static [Key],
}

pub static TOURS: [Guided; 2] = [
    Guided {
        tour: &ONBOARDING,
        title: key::TOUR_ONBOARDING,
        keywords: Some(key::TOUR_ONBOARDING_KEYWORDS),
        steps: &[
            key::TOUR_ONBOARDING_SEARCH,
            key::TOUR_ONBOARDING_SEARCH_OWN,
            key::TOUR_ONBOARDING_ADD,
            key::TOUR_ONBOARDING_LINKS,
            key::TOUR_ONBOARDING_LOG,
            key::TOUR_ONBOARDING_HOTKEY,
            key::TOUR_ONBOARDING_HOTKEYS,
            key::TOUR_ONBOARDING_SETTINGS,
            key::TOUR_ONBOARDING_REMOTE,
            key::TOUR_ONBOARDING_HELP,
        ],
    },
    Guided {
        tour: &MAP_TOUR,
        title: key::TOUR_MAP,
        keywords: None,
        steps: &[
            key::TOUR_MAP_VIEW,
            key::TOUR_MAP_MENUS,
            key::TOUR_MAP_LAYERS,
            key::TOUR_MAP_MORE,
            key::TOUR_MAP_PIN_HERE,
            key::TOUR_MAP_PACKS,
            key::TOUR_MAP_AGAIN,
        ],
    },
];

pub struct Answer {
    pub title: Key,
    pub body: Key,
    pub keywords: Key,
}

pub static ANSWERS: [Answer; 3] = [
    Answer { title: key::ANSWER_MISSING_GAME, body: key::ANSWER_MISSING_GAME_BODY, keywords: key::ANSWER_MISSING_GAME_KEYWORDS },
    Answer { title: key::ANSWER_HOTKEYS, body: key::ANSWER_HOTKEYS_BODY, keywords: key::ANSWER_HOTKEYS_KEYWORDS },
    Answer { title: key::ANSWER_OVERLAY, body: key::ANSWER_OVERLAY_BODY, keywords: key::ANSWER_OVERLAY_KEYWORDS },
];

fn guided(tour: &str) -> Option<&'static Guided> {
    TOURS.iter().find(|guided| guided.tour.id == tour)
}

pub fn title(tour: &str) -> Option<Key> {
    guided(tour).map(|guided| guided.title)
}

pub fn step(tour: &str, step: &str) -> Option<Key> {
    let guided = guided(tour)?;
    let at = guided.tour.steps.iter().position(|shown| shown.id == step)?;
    guided.steps.get(at).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_step_has_its_text_and_every_text_a_step() {
        for guided in &TOURS {
            let ids: Vec<_> = guided.tour.steps.iter().map(|step| format!("tour-{}-{}", guided.tour.id, step.id)).collect();
            assert_eq!(ids, guided.steps.iter().map(|text| text.0).collect::<Vec<_>>());
        }
    }
}
