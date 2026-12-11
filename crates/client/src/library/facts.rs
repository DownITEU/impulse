//! What a row shows of its game, each field from the first answer that knows it. The answers in rank: Steam's hero art
//! by app id, the catalog record, the launcher's own name, the folder's name. A plugin's answers rank below a catalog's.

use std::path::Path;

use model::Install;

use crate::media;

/// What one provider knows of a game.
#[derive(Default)]
struct Answer {
    pub name: Option<String>,
    pub hero: Option<String>,
    pub thumbnail: Option<String>,
}

/// What a row shows; no name from anyone is empty.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Facts {
    pub name: String,
    pub hero: Option<String>,
    pub thumbnail: Option<String>,
}

/// `app`: the Steam app of the install or its title (blocking: art known to be missing is a file).
pub(super) fn of(app: Option<u32>, record: Option<&model::Game>, install: Option<&Install>, art_cache: &Path) -> Facts {
    // Not every Steam app has hero art.
    let hero = app.map(media::steam_hero).filter(|url| !media::known_missing(art_cache, url));
    let steam = Answer { hero, ..Answer::default() };
    resolve([steam].into_iter().chain(answers(record, install)))
}

/// The name alone, as `of` ranks it.
pub(super) fn name(record: Option<&model::Game>, install: Option<&Install>) -> String {
    resolve(answers(record, install)).name
}

/// The answers after Steam's art: the record's, then the install's own.
fn answers(record: Option<&model::Game>, install: Option<&Install>) -> impl Iterator<Item = Answer> {
    let record =
        record.map(|record| Answer { name: Some(record.name.clone()), hero: record.cover.clone(), thumbnail: record.thumbnail.clone() });
    record.into_iter().chain(install.into_iter().flat_map(local))
}

/// The launcher's own name, else the folder's.
fn local(install: &Install) -> [Answer; 2] {
    let folder = install.location.file_name().map(|name| name.to_string_lossy().into_owned());
    [install.label.clone(), folder].map(|name| Answer { name: name.filter(|name| !name.trim().is_empty()), ..Answer::default() })
}

fn resolve(answers: impl IntoIterator<Item = Answer>) -> Facts {
    let (mut name, mut facts) = (None, Facts::default());
    for answer in answers {
        name = name.or(answer.name);
        facts.hero = facts.hero.or(answer.hero);
        facts.thumbnail = facts.thumbnail.or(answer.thumbnail);
    }
    Facts { name: name.unwrap_or_default(), ..facts }
}

#[cfg(test)]
mod tests {
    use model::{AppKind, Origin, StoreId};

    use super::*;

    fn install(label: Option<&str>, location: &str) -> Install {
        let origin = Origin::Launcher(StoreId::parse("rockstar:1").unwrap());
        let label = label.map(str::to_owned);
        Install { origin, aliases: Vec::new(), location: location.into(), alternates: Vec::new(), label, kind: AppKind::Game, exe: None }
    }

    const CACHE: &str = "no-art-cache";

    #[test]
    fn a_record_names_the_game_before_the_launcher_and_the_folder_and_steam_art_leads() {
        let mut record = crate::library::tests::record("wand:1", "t", "steam:1", None);
        (record.cover, record.thumbnail) = (Some("cover".into()), Some("thumb".into()));
        let local = install(Some("Launcher's"), r"C:\Games\Folder");
        let facts = of(Some(7), Some(&record), Some(&local), Path::new(CACHE));
        let expected = Facts { name: "Chained Echoes".into(), hero: Some(media::steam_hero(7)), thumbnail: Some("thumb".into()) };
        assert_eq!(facts, expected);
        assert_eq!(of(None, Some(&record), Some(&local), Path::new(CACHE)).hero.as_deref(), Some("cover"));
    }

    #[test]
    fn without_a_record_the_launchers_name_then_the_folders_shows() {
        let name = |label, location| of(None, None, Some(&install(label, location)), Path::new(CACHE)).name;
        assert_eq!(name(Some("Red Dead"), r"C:\Games\RDR2"), "Red Dead");
        assert_eq!(name(Some(" "), r"C:\Games\RDR2\"), "RDR2");
        assert_eq!(of(None, None, Some(&install(None, r"C:\")), Path::new(CACHE)), Facts::default());
    }
}
