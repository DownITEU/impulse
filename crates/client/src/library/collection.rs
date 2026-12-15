//! One launcher install may contain several independently playable titles.

use std::collections::{BTreeSet, HashMap};

use launchers::Found;
use model::{Origin, Ref};

use super::{GameId, Library, Links, Picked, Selections, executable, picked::Pick, store_ids, title};

/// A proven folder move includes temporarily missing members, not just the files readable today.
pub(super) fn relocate(members: &mut BTreeSet<GameId>, moves: &mut Vec<(GameId, GameId)>) {
    if moves.is_empty() {
        return;
    }
    let mut moved = Vec::new();
    for member in std::mem::take(members) {
        if let Some((_, new)) = moves.iter().find(|(old, _)| member.collection() == Some(old.as_str())) {
            let id = member.at_install(new);
            members.insert(id.clone());
            moved.push((member, id));
        } else {
            members.insert(member);
        }
    }
    moves.extend(moved);
}

/// The scan ranks records best first. Keep that order within each title and for the old install's default.
pub(super) fn split(
    mut found: Found,
    records: &HashMap<&Ref, &model::Game>,
    picks: &mut [Pick],
    moves: &mut Vec<(GameId, GameId)>,
    members: &mut BTreeSet<GameId>,
) -> Vec<(GameId, Found)> {
    let base = GameId::of(&found.install);
    found.matches.retain(|m| records.contains_key(&m.record));
    let mut titles = found.matches.iter().map(|m| title(records[&m.record]));
    let Some(first) = titles.next() else { return vec![(base, found)] };
    if titles.all(|key| key == first) && !members.iter().any(|id| id.collection() == Some(base.as_str())) {
        return vec![(base, found)];
    }

    let mut rows = Vec::new();
    let mut at = HashMap::new();
    for matched in found.matches {
        let key = title(records[&matched.record]);
        let index = *at.entry(key).or_insert_with(|| {
            rows.push((base.member(key), Found { install: found.install.clone(), matches: Vec::new() }));
            rows.len() - 1
        });
        rows[index].1.matches.push(matched);
    }

    let mut default = |from: &GameId| {
        let Some(pick) = picks.iter_mut().find(|pick| pick.key == *from) else { return rows[0].0.clone() };
        if let Some(Origin::Picked(exe)) = pick.found.as_ref().map(|found| &found.install.origin)
            && let Some(file) = executable::member_file(&found.install, &model::normalize_folder(exe))
        {
            let mut named = rows.iter().filter_map(|(id, row)| {
                let matched = row.matches.iter().find(|m| executable::names(records[&m.record], file))?;
                Some((id, records[&matched.record]))
            });
            if let (Some((id, record)), None) = (named.next(), named.next()) {
                pick.rebind(record);
                return id.clone();
            }
        }
        if let Some(record) = pick.record.as_ref().and_then(|id| records.get(id)) {
            return base.member(title(record));
        }
        if pick.record.is_none() {
            pick.rebind(records[&rows[0].1.matches[0].record]);
        }
        rows[0].0.clone()
    };
    members.extend(rows.iter().map(|(id, _)| id.clone()));
    if let Some((old, to)) = moves.iter_mut().find(|(_, to)| *to == base) {
        *to = default(old);
    }
    moves.push((base.clone(), default(&base)));
    rows
}

impl Library {
    /// Move an old install's state once, not once per member. Without a pick, prefer the user's chosen trainer.
    pub fn migrate(&mut self, picked: &mut Picked, links: &mut Links, selections: &mut Selections) {
        for (from, to) in &mut self.installs_moved {
            if let Some(base) = to.collection()
                && from.collection().is_none()
                && !self.picks_moved.contains_key(from)
                && let Some(id) = selections.in_use(from)
                && let Some(record) = self.catalog.iter().find(|record| record.id == id)
                && let Some(lead) = self.games.iter().find(|game| game.id == *to)
                && let Some(base) = GameId::parse(base)
            {
                let member = base.member(title(record));
                let stores = [&lead.install, &lead.other].into_iter().flatten().flat_map(store_ids);
                let releases = self.catalog.iter().filter(|game| title(game) == title(record));
                if self.games.iter().any(|game| game.id == member)
                    || releases
                        .flat_map(|game| &game.store_ids)
                        .any(|id| stores.clone().any(|store| id.as_str().eq_ignore_ascii_case(store.as_str())))
                {
                    *to = member;
                }
            }
        }
        picked.moved(&self.picks_moved);
        let moved = |id: &GameId| self.moved_to(id).cloned();
        links.moved(moved);
        selections.moved(moved);
    }
}
