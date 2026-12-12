//! The starred games the list does not hold: catalog records, shown as not installed.

use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Weak},
};

use client::library::GameId;
use gpui_kit::{App, SharedString};
use model::{Image, Ref};

use super::Sidebar;

/// A starred catalog game not installed.
pub(super) struct Away {
    pub(super) id: GameId,
    pub(super) record: Ref,
    pub(super) name: SharedString,
    /// Its name and `Not installed`, made with the marks.
    pub(super) label: SharedString,
    /// Lower case, for the filter.
    pub(super) search: String,
    pub(super) thumbnail: Option<Image>,
}

impl Sidebar {
    /// Makes `away` again when the starred games the list does not hold, or the catalog, changed.
    pub(super) fn refresh_away(&mut self, cx: &App) {
        let library = self.library.read(cx);
        let catalog = library.list().map_or_else(Weak::new, |list| Arc::downgrade(&list.catalog));
        let mut ids: Vec<(GameId, Ref)> = self
            .marks
            .favorites
            .iter()
            .filter(|(id, _)| library.game(id).is_none())
            .filter_map(|(id, record)| Some((id.clone(), record.clone()?)))
            .collect();
        ids.sort_by(|a, b| a.0.cmp(&b.0));
        if catalog.ptr_eq(&self.away_of.0) && ids == self.away_of.1 {
            return;
        }
        let wanted: HashSet<&Ref> = ids.iter().map(|(_, record)| record).collect();
        let records: HashMap<&Ref, &model::Game> = library
            .list()
            .map(|list| list.catalog.iter().filter(|record| wanted.contains(&record.id)).map(|record| (&record.id, record)).collect())
            .unwrap_or_default();
        self.away = ids
            .iter()
            .filter_map(|(id, record)| Some((id, *records.get(record)?)))
            .map(|(id, record)| Away {
                id: id.clone(),
                record: record.id.clone(),
                name: record.name.clone().into(),
                label: SharedString::default(),
                search: record.name.to_lowercase(),
                thumbnail: record.thumbnail.clone().map(Image::Url),
            })
            .collect();
        self.away_of = (catalog, ids);
    }
}
