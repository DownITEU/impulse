//! `installs.json`: the last scan's launcher installs. The list shows from them at start while the launchers are read
//! again.

use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};

use launchers::Found;
use model::{AppKind, Install, Match, Origin, Ref, StoreId};
use serde::{Deserialize, Serialize};

use super::GameId;
use crate::storage::{Paths, Stored};

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Installs {
    /// `installs` held an older shape: such a file reads as no scan.
    found: Option<Vec<Kept>>,
}

/// A `Found` with its ids as text.
#[derive(PartialEq, Serialize, Deserialize)]
struct Kept {
    store_id: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    aliases: Vec<String>,
    location: PathBuf,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    alternates: Vec<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    label: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    extra: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    exe: Option<String>,
    matches: Vec<KeptMatch>,
}

#[derive(PartialEq, Serialize, Deserialize)]
struct KeptMatch {
    record: String,
    build: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    app: Option<String>,
}

impl Kept {
    fn of(found: &Found) -> Option<Self> {
        let install = &found.install;
        let matches = found.matches.iter().map(|m| KeptMatch { record: m.record.to_string(), build: m.build, app: m.app.clone() });
        Some(Self {
            store_id: install.origin.store_id()?.as_str().to_owned(),
            aliases: install.aliases.iter().map(|id| id.as_str().to_owned()).collect(),
            location: install.location.clone(),
            alternates: install.alternates.clone(),
            label: install.label.clone(),
            extra: install.kind == AppKind::Extra,
            exe: install.exe.clone(),
            matches: matches.collect(),
        })
    }

    fn found(&self) -> Option<Found> {
        let install = Install {
            origin: Origin::Launcher(StoreId::parse(&self.store_id)?),
            aliases: self.aliases.iter().filter_map(|id| StoreId::parse(id)).collect(),
            location: self.location.clone(),
            alternates: self.alternates.clone(),
            label: self.label.clone(),
            kind: if self.extra { AppKind::Extra } else { AppKind::Game },
            exe: self.exe.clone(),
        };
        let matched = |m: &KeptMatch| Some(Match { record: Ref::parse(&m.record)?, build: m.build, app: m.app.clone() });
        Some(Found { install, matches: self.matches.iter().filter_map(matched).collect() })
    }
}

/// The last scan's installs; `None` before a first scan completed (blocking).
pub(super) fn kept(paths: &Paths) -> Option<Vec<Found>> {
    Stored::<Installs>::load(paths.installs()).found.as_ref().map(|list| list.iter().filter_map(Kept::found).collect())
}

/// The last scan's installs gone from their folder, each with the one install of its launcher app new in `now`, its
/// folder there: moved, or installed again elsewhere (blocking: a folder check per install new or gone). A folder whose
/// parent is not there either (a drive or volume unplugged) moves nothing, nor two candidates either way.
pub(super) fn moved(paths: &Paths, now: &[Found]) -> Vec<(GameId, GameId)> {
    let Some(before) = kept(paths) else { return Vec::new() };
    let ids = |list: &[Found]| list.iter().map(|found| GameId::of(&found.install)).collect::<HashSet<_>>();
    let (was, is) = (ids(&before), ids(now));
    let mut new = HashMap::<GameId, &Install>::new();
    for install in now.iter().map(|found| &found.install).filter(|install| !was.contains(&GameId::of(install))) {
        // A launcher may list a folder it no longer has.
        if matches!(install.location.try_exists(), Ok(true)) {
            new.entry(GameId::of(install)).or_insert(install);
        }
    }
    let mut pairs = Vec::new();
    for old in before.iter().map(|found| &found.install) {
        let id = GameId::of(old);
        if is.contains(&id) || !left(&old.location) {
            continue;
        }
        let mut same = new.iter().filter(|(_, install)| install.origin.store_id() == old.origin.store_id());
        if let (Some((to, _)), None) = (same.next(), same.next()) {
            pairs.push((id, to.clone()));
        }
    }
    let taken = |to: &GameId| pairs.iter().filter(|(_, other)| other == to).count();
    pairs.iter().filter(|(_, to)| taken(to) == 1).cloned().collect()
}

/// Whether the folder is gone from a parent that is there; a folder that cannot be read is not gone.
fn left(location: &Path) -> bool {
    let parent = location.parent().filter(|parent| !parent.as_os_str().is_empty());
    matches!(location.try_exists(), Ok(false)) && parent.is_some_and(|parent| matches!(parent.try_exists(), Ok(true)))
}

/// Keeps `found` for the next start; an unchanged list is not written again (blocking).
pub(super) fn keep(paths: &Paths, found: &[Found]) {
    let found: Vec<Kept> = found.iter().filter_map(Kept::of).collect();
    let mut file = Stored::<Installs>::load(paths.installs());
    if file.found.as_ref() != Some(&found) {
        file.edit(|file| file.found = Some(found));
    }
}

#[cfg(test)]
mod tests {
    use std::{env, fs, process};

    use super::*;

    #[test]
    fn the_last_scan_is_kept_for_the_next_start_and_an_older_file_is_none() {
        let dir = env::temp_dir().join(format!("impulse-installs-{}", process::id()));
        let paths = Paths::new(dir.clone());
        assert!(kept(&paths).is_none());
        keep(&paths, &[]);
        assert!(kept(&paths).as_deref().is_some_and(|list| list.is_empty()));
        let install = Install {
            origin: Origin::Launcher(StoreId::parse("epic:ns:item:app").unwrap()),
            aliases: vec![StoreId::parse("epic:app").unwrap()],
            location: r"C:\Games\Enshrouded".into(),
            alternates: vec![r"E:\Library\Enshrouded".into()],
            label: Some("Enshrouded".into()),
            kind: AppKind::Extra,
            exe: Some("enshrouded.exe".into()),
        };
        let matched = |id: &str, build, app: Option<&str>| Match { record: Ref::parse(id).unwrap(), build, app: app.map(str::to_owned) };
        let matches = vec![matched("wand:1", Some(1793791052), Some("NoEAC")), matched("wand:2", None, None)];
        keep(
            &paths,
            &[Found { install: install.clone(), matches: matches.clone() }, Found { install: install.clone(), matches: Vec::new() }],
        );
        let again = kept(&paths).unwrap();
        assert_eq!((&again[0].install, &again[0].matches), (&install, &matches));
        assert!(again[1].matches.is_empty(), "an install no record names is kept too");

        fs::write(paths.installs(), r#"{"version": 2, "installs": [{"game": "wand:1"}]}"#).unwrap();
        assert!(kept(&paths).is_none());
        fs::remove_dir_all(&dir).unwrap();
    }
}
