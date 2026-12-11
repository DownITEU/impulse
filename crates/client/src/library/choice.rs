//! The trainer a game uses: its own record's, another record's or an import, one engine at a time.

use std::sync::Arc;

use model::{EngineId, Imported, Offer, Ref};

use super::{Chosen, Game, store_of};

/// The trainer a game uses instead of its own: another record's, or one the user imported.
#[derive(Clone, PartialEq)]
pub struct Choice {
    pub offer: Offer,
    /// What shows of it: the record's store as printed, or the import's name.
    pub name: Arc<str>,
    /// The catalog record it is from; `None` for an import.
    pub record: Option<Ref>,
}

impl Choice {
    /// `record`'s trainer, when it has one.
    pub fn record(record: &model::Game) -> Option<Self> {
        Some(Self { offer: record.trainer.clone()?, name: store_of(record).into(), record: Some(record.id.clone()) })
    }

    pub fn imported(imported: &Imported) -> Self {
        Self { offer: imported.offer.clone(), name: imported.name.as_str().into(), record: None }
    }

    /// Whether it is another trainer than the one of `own`, the game's record.
    pub fn instead_of(&self, own: Option<&Ref>) -> bool {
        self.record.is_none() || self.record.as_ref() != own
    }

    /// What a choice keeps: its record's id, else the import's offer.
    pub fn names(&self) -> &Ref {
        self.record.as_ref().unwrap_or(&self.offer.id)
    }
}

/// What a game has of one engine: the trainer in use there (its own record's when none is chosen), and its others.
#[derive(Clone, PartialEq)]
pub struct Tab {
    pub engine: EngineId,
    pub current: Option<Choice>,
    pub kept: Vec<Choice>,
}

impl Tab {
    pub fn holds(&self, trainer: &Ref) -> bool {
        self.choices().any(|choice| choice.names() == trainer)
    }

    /// The one in use first, then the kept.
    pub fn choices(&self) -> impl Iterator<Item = &Choice> {
        self.current.iter().chain(&self.kept)
    }
}

/// `game`'s engine in use, the trainer it uses there instead of its own, and what it has of each engine. The engine
/// in use is one that is on: the chosen one, else its own trainer's, else the first with a trainer, else the first.
pub(super) fn resolve(
    game: &Game,
    chosen: Chosen,
    on: &[EngineId],
    catalog: &[model::Game],
    imports: &[Imported],
) -> (Option<EngineId>, Option<Choice>, Vec<Tab>) {
    let find = |id: &Ref| choice(catalog, imports, id);
    let mut tabs: Vec<Tab> = chosen
        .engines
        .into_iter()
        .map(|(engine, current, kept)| Tab {
            engine,
            current: current.as_ref().and_then(find),
            kept: kept.iter().filter_map(find).collect(),
        })
        .collect();
    let own = game.record.as_deref().and_then(Choice::record);
    if let Some(own) = &own {
        match tabs.iter_mut().find(|tab| tab.engine == own.offer.engine) {
            Some(tab) => {
                tab.current.get_or_insert_with(|| own.clone());
            }
            None => tabs.push(Tab { engine: own.offer.engine.clone(), current: Some(own.clone()), kept: Vec::new() }),
        }
    }
    tabs.retain(|tab| tab.current.is_some() || !tab.kept.is_empty());
    let is_on = |engine: &EngineId| on.contains(engine);
    let first = || tabs.iter().find(|tab| tab.current.is_some() && is_on(&tab.engine)).map(|tab| tab.engine.clone());
    let engine = chosen
        .active
        .filter(is_on)
        .or_else(|| own.map(|own| own.offer.engine).filter(is_on))
        .or_else(first)
        .or_else(|| on.first().cloned());
    let from = tabs.iter().find(|tab| Some(&tab.engine) == engine.as_ref()).and_then(|tab| tab.current.clone());
    (engine, from.filter(|from| from.instead_of(game.record_id())), tabs)
}

/// The trainer `id` names (`Choice::names`): a catalog record's, else an import's.
pub(super) fn choice(catalog: &[model::Game], imports: &[Imported], id: &Ref) -> Option<Choice> {
    let record = catalog.iter().find(|record| record.id == *id && record.trainer.is_some());
    record.map_or_else(|| imports.iter().find(|imported| imported.offer.id == *id).map(Choice::imported), Choice::record)
}
