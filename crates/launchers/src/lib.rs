//! Installed games, found through each launcher's own records.

mod anti_cheat;
mod appinfo;
mod custom;
mod ea;
mod epic;
mod gog;
mod registry;
mod rockstar;
mod shortcut;
mod standalone;
mod start;
mod steam;
mod steam_art;
mod store;
mod ubisoft;
mod vdf;
mod version;
mod xbox;

use std::{
    cmp::Reverse,
    collections::HashMap,
    fs, io,
    path::{Component, Path, PathBuf},
    time::Instant,
};

use model::{Game, Install, Match, Origin, Ref, StoreId};

pub use custom::{install, owners};
pub use shortcut::shortcut;
pub use start::start;
pub use steam::hero as steam_hero;
pub use store::{store_links, store_name};

/// What the launchers record (`discover`).
pub struct Discovery {
    pub installs: Vec<Install>,
    /// Kept for a catalog's probe: one snapshot, so a family is either discovered or probed.
    packages: xbox::Packages,
}

/// Every app the launchers record, with no catalog (blocking: registry and file reads).
pub fn discover() -> Discovery {
    let packages = xbox::Packages::read();
    let installs = [
        timed("steam", steam::apps),
        timed("epic", epic::apps),
        timed("gog", gog::apps),
        timed("ubisoft", ubisoft::apps),
        timed("xbox", || packages.apps(|_, gaming| gaming)),
        timed("rockstar", rockstar::apps),
    ];
    Discovery { installs: installs.into_iter().flatten().collect(), packages }
}

/// The installs only a catalog names (blocking): packages outside Gaming Services it lists, EA folders holding a
/// record's executable, standalone games at a record's locators.
fn probe(found: &Discovery, games: &[Game], by_store_id: &HashMap<String, Vec<&Game>>) -> Vec<Install> {
    let listed = |id: &str, gaming: bool| !gaming && by_store_id.contains_key(&id.to_ascii_lowercase());
    let probed = [
        timed("xbox, listed", || found.packages.apps(listed)),
        timed("ea", || ea::apps(games, &ea::install_folders())),
        timed("standalone", || standalone::apps(games)),
    ];
    probed.into_iter().flatten().collect()
}

/// A launcher's install of `id` at `location`, a game until told otherwise; `None` for an id with no store.
fn found(id: &str, location: PathBuf) -> Option<Install> {
    Some(Install::new(Origin::Launcher(StoreId::parse(id)?), location))
}

/// A launcher's start executable as a path inside the install: relative, never a step up, never a URI (Steam's
/// `steam://open/tools` reads as a plain folder name).
fn inside(exe: &str) -> Option<String> {
    let exe = exe.trim().replace('/', "\\");
    let exe = exe.trim_start_matches(r".\");
    let inner = Path::new(exe).components().all(|part| matches!(part, Component::Normal(_)));
    (!exe.is_empty() && !exe.contains(':') && inner).then(|| exe.to_owned())
}

/// A name as compared: its words of letters and digits, in lower case.
fn words(name: &str) -> Vec<String> {
    name.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).map(str::to_lowercase).collect()
}

/// Whether `record` is one install with `game` under `store_id`: it lists the store id and has the same version file.
pub fn same_install(record: &Game, game: &Game, store_id: &StoreId) -> bool {
    let lists = record.store_ids.iter().any(|id| id.as_str().eq_ignore_ascii_case(store_id.as_str()));
    lists && record.exe.as_deref().zip(game.exe.as_deref()).is_some_and(|(a, b)| a.eq_ignore_ascii_case(b))
}

/// An install, with the catalog's records it is: the first is the one shown; none when no record names it.
#[derive(Clone, Debug)]
pub struct Found {
    pub install: Install,
    pub matches: Vec<Match>,
}

/// Every launcher's installs, with the records of `games` each is (blocking: registry and file reads).
pub fn scan(games: &[Game]) -> Vec<Found> {
    let by_store_id = index_by_store_id(games);
    let found = discover();
    let probed = probe(&found, games, &by_store_id);
    let builds = Instant::now();
    let out = launched(games, &by_store_id, &found.installs, &probed);
    log::debug!("builds: {} installs read in {:?}", out.len(), builds.elapsed());
    out
}

/// One launcher install per record: of its store ids found, the one it lists first. An install whose record's version
/// file gives no build is none: the game is gone or no longer the one the record describes; a package's file that is
/// there but refuses reading is one, its build unknown. A record gives way to one with its version file that the
/// launcher names. Installs at one location are one: the first launcher's, so its id stays. A `probed` one, there only
/// for a catalog, is one only with a record.
fn launched(games: &[Game], by_store_id: &HashMap<String, Vec<&Game>>, discovered: &[Install], probed: &[Install]) -> Vec<Found> {
    let installs: Vec<&Install> = discovered.iter().chain(probed).collect();
    let mut best = HashMap::<&Ref, (usize, usize, Match)>::new();
    for (at, install) in installs.iter().enumerate() {
        // The launcher's own name for the game: which of the records sharing its store id it is.
        let label = install.label.as_deref().map(words).unwrap_or_default();
        let names = |game: &Game| !label.is_empty() && words(&game.name) == label;
        for id in install.origin.store_id().into_iter().chain(&install.aliases) {
            let editions = by_store_id.get(&id.as_str().to_ascii_lowercase()).map_or(&[][..], Vec::as_slice);
            // A collection's games share a store id too: only a record with the same files gives way.
            let renamed = |game: &Game| !names(game) && editions.iter().any(|other| names(other) && same_install(other, game, id));
            for game in editions.iter().filter(|game| !renamed(game)) {
                let rank = game.store_ids.iter().position(|own| own.as_str().eq_ignore_ascii_case(id.as_str())).unwrap_or(usize::MAX);
                if best.get(&game.id).is_some_and(|(had, ..)| *had <= rank) {
                    continue;
                }
                let matched = matched(game, install);
                // A record naming no version file stays: another release of its title may have the trainer.
                let protected = || id.store() == "uwp" && game.exe.as_deref().is_some_and(|exe| present(&install.location.join(exe)));
                if matched.build.is_some() || game.exe.is_none() || protected() {
                    best.insert(&game.id, (rank, at, matched));
                } else {
                    log::debug!("{} {id} @ {}: no build of its version file", game.id, install.location.display());
                }
            }
        }
    }
    let mut first_at = HashMap::new();
    let lead: Vec<usize> = installs
        .iter()
        .enumerate()
        .map(|(at, install)| *first_at.entry(model::normalize_folder(&install.location)).or_insert(at))
        .collect();
    let mut matches: Vec<Vec<(&Game, Match)>> = installs.iter().map(|_| Vec::new()).collect();
    for game in games {
        if let Some((_, at, matched)) = best.remove(&game.id) {
            matches[lead[at]].push((game, matched));
        }
    }
    let shown = |at: usize, matches: &[(&Game, Match)]| !matches.is_empty() || (at < discovered.len() && lead[at] == at);
    let started = Instant::now();
    let out: Vec<Found> = installs
        .iter()
        .zip(matches)
        .enumerate()
        .filter(|(at, (_, matches))| shown(*at, matches))
        .map(|(_, (install, matches))| {
            let exes: Vec<&str> = matches.iter().filter_map(|(game, _)| game.exe.as_deref()).collect();
            Found { install: settled((*install).clone(), &exes), matches: ranked(matches) }
        })
        .collect();
    log::debug!("final paths and anti-cheat: {} installs read in {:?}", out.len(), started.elapsed());
    out
}

/// An install's records, the shown one first: the one whose trainer knows the build, else one with a trainer, else
/// the first in the catalog.
fn ranked(mut matches: Vec<(&Game, Match)>) -> Vec<Match> {
    let rank = |(game, matched): &(&Game, Match)| {
        let offer = game.trainer.as_ref();
        let known =
            offer.zip(matched.build).is_some_and(|(offer, build)| offer.builds.as_ref().is_some_and(|builds| builds.contains(&build)));
        Reverse((known, offer.is_some()))
    };
    matches.sort_by_key(rank);
    matches.into_iter().map(|(_, matched)| matched).collect()
}

/// One launcher's records, timed: a slow disk or a scanning antivirus shows in the log.
fn timed<T>(launcher: &str, apps: impl FnOnce() -> Vec<T>) -> Vec<T> {
    let started = Instant::now();
    let apps = apps();
    log::debug!("{launcher}: {} apps in {:?}", apps.len(), started.elapsed());
    apps
}

/// What `game` reads of `install`: its version file's stamp there (`version::build`), its package's app.
fn matched(game: &Game, install: &Install) -> Match {
    let package = install.origin.store_id().filter(|id| id.store() == "uwp");
    let build = game.exe.as_deref().and_then(|exe| version::build(&install.location, exe, package.is_some()));
    let app = package.and_then(|id| game.package_apps.iter().find(|(of, _)| of.as_str().eq_ignore_ascii_case(id.as_str())));
    Match { record: game.id.clone(), build, app: app.map(|(_, app)| app.clone()) }
}

/// An install's last step: its final path (`with_final_path`) and the anti-cheat its folders show, merged into what the
/// launcher recorded. `record_exes` are the version files of the records it matches (blocking).
fn settled(install: Install, record_exes: &[&str]) -> Install {
    let mut install = with_final_path(install);
    let disk = anti_cheat::read(&install, record_exes);
    install.anti_cheat.extend(disk);
    install.anti_cheat.sort();
    install.anti_cheat.dedup();
    install
}

/// The location's final path is one of its folders too, for the process search: a library behind a junction, a
/// package on a mount.
fn with_final_path(mut install: Install) -> Install {
    let resolved = final_path(&install.location).filter(|resolved| !same_path(resolved, &install.location));
    if let Some(resolved) = resolved.filter(|resolved| !install.alternates.iter().any(|had| same_path(had, resolved))) {
        install.alternates.insert(0, resolved);
    }
    install
}

/// The path once links resolve, written as a process's image path is (blocking).
fn final_path(path: &Path) -> Option<PathBuf> {
    let resolved = fs::canonicalize(path).ok()?;
    let text = resolved.to_str()?;
    Some(match text.strip_prefix(r"\\?\UNC\") {
        Some(share) => format!(r"\\{share}").into(),
        None => text.strip_prefix(r"\\?\").unwrap_or(text).into(),
    })
}

fn index_by_store_id(games: &[Game]) -> HashMap<String, Vec<&Game>> {
    // Several editions can share a store id.
    let mut by_store_id = HashMap::<String, Vec<&Game>>::new();
    for game in games {
        for id in &game.store_ids {
            by_store_id.entry(id.as_str().to_ascii_lowercase()).or_default().push(game);
        }
    }
    by_store_id
}

/// The launcher's name and the URI of the game's page in it, for the stores that have one.
pub fn page(store_id: &StoreId) -> Option<(&'static str, String)> {
    let id = store_id.id();
    // Ids come from local records: only plain ones reach a URI.
    let only = |ok: fn(u8) -> bool| !id.is_empty() && id.bytes().all(ok);
    let digits = only(|b| b.is_ascii_digit());
    match store_id.store() {
        "steam" if digits => Some(("Steam", format!("steam://nav/games/details/{id}"))),
        "gog" if gog::valid_id(id) => Some(("GOG Galaxy", format!("{}{id}", store::GOG_OPEN))),
        "uwp" if only(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)) => {
            Some(("Microsoft Store", format!("{}?PFN={id}", store::STORE_PDP)))
        }
        _ => None,
    }
}

fn same_path(a: &Path, b: &Path) -> bool {
    model::normalize_folder(a) == model::normalize_folder(b)
}

/// A file that is there, one that refuses even its attributes too: a store package's protected executable does.
fn present(path: &Path) -> bool {
    fs::metadata(path).map_or_else(|e| e.kind() == io::ErrorKind::PermissionDenied, |meta| meta.is_file())
}

#[cfg(test)]
pub(crate) mod tests {
    use model::{AntiCheat, SourceId};

    use super::*;

    /// A catalog game of source `t`.
    pub(crate) fn game(id: &str, exe: Option<&str>, store_ids: &[&str]) -> Game {
        Game {
            id: Ref::new(&SourceId::new("t").unwrap(), id),
            title_id: String::new(),
            name: String::new(),
            terms: Vec::new(),
            store_ids: store_ids.iter().filter_map(|id| StoreId::parse(id)).collect(),
            exe: exe.map(str::to_owned),
            purchase: Vec::new(),
            standalone: Vec::new(),
            package_apps: Vec::new(),
            cover: None,
            thumbnail: None,
            maps: Vec::new(),
            trainer: None,
        }
    }

    #[test]
    fn a_game_found_by_several_launchers_takes_the_store_its_record_lists_first() {
        let base = std::env::temp_dir().join(format!("impulse-launched-{}", std::process::id()));
        // An archive as the version file: its first entry date is the build.
        for store in ["steam_5", "steam_6", "gog_7", "gog_8"] {
            fs::create_dir_all(base.join(store)).unwrap();
            fs::write(base.join(store).join("v.jar"), b"PK\x03\x04\0\0\0\0\0\0\0\0\x84\x52").unwrap();
        }
        fs::create_dir_all(base.join("steam_9")).unwrap();
        let versioned = |id, ids| game(id, Some("v.jar"), ids);
        let games = [
            versioned("1", &["gog:7", "steam:5"]),
            versioned("2", &["steam:6"]),
            // No build where its record lists first: the other store's install is the one.
            versioned("3", &["steam:9", "gog:8"]),
            // No version file named: listed, for another release's trainer.
            game("4", None, &["steam:5"]),
            versioned("5", &["steam:9"]),
        ];
        let by_store_id = index_by_store_id(&games);
        let app = |id: &str| found(id, base.join(id.replace(':', "_"))).unwrap();
        let apps = ["steam:5", "steam:6", "gog:7", "steam:9", "gog:8"].map(app);
        let found = launched(&games, &by_store_id, &apps, &[]);
        let expected = ["steam:5 4", "steam:6 2", "gog:7 1", "steam:9 ", "gog:8 3"];
        assert_eq!(records(&found), expected, "a game whose version file is missing is not the record's");
        let found = launched(&games, &by_store_id, &[], &apps);
        assert_eq!(records(&found), ["steam:5 4", "steam:6 2", "gog:7 1", "gog:8 3"], "a probed install is one only with a record");
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn an_app_is_the_record_its_launcher_names_a_title_one_game_and_a_collections_own_files_stay() {
        let base = std::env::temp_dir().join(format!("impulse-editions-{}", std::process::id()));
        let dir = base.join("steam_1");
        fs::create_dir_all(&dir).unwrap();
        for exe in ["v.jar", "dlc.jar"] {
            fs::write(dir.join(exe), b"PK\x03\x04\0\0\0\0\0\0\0\0\x84\x52").unwrap();
        }
        let record =
            |id, title: &str, name: &str, exe| Game { title_id: title.into(), name: name.into(), ..game(id, Some(exe), &["steam:1"]) };
        let mut games = [
            record("1", "a", "Mafia III", "v.jar"),
            record("2", "a", "Mafia III", "v.jar"),
            record("3", "b", "Mafia III: Definitive Edition", "v.jar"),
            record("4", "c", "Mafia III: Faster, Baby!", "dlc.jar"),
        ];
        let builds = version::build(&dir, "v.jar", false).into_iter().collect();
        games[1].trainer = Some(model::Offer {
            id: games[1].id.clone(),
            engine: model::EngineId::new("e").unwrap(),
            cheats: 1,
            builds: Some(builds),
            revision: None,
        });
        let by_store_id = index_by_store_id(&games);
        let matched = |name: Option<&str>| {
            let app = Install { label: name.map(str::to_owned), ..found("steam:1", dir.clone()).unwrap() };
            let found = launched(&games, &by_store_id, &[app], &[]);
            found[0].matches.iter().map(|matched| matched.record.id().to_owned()).collect::<Vec<_>>()
        };
        assert_eq!(matched(Some("MAFIA III - Definitive Edition™")), ["3", "4"]);
        assert_eq!(matched(Some("Mafia III")), ["2", "1", "4"], "the record whose trainer knows the build first");
        assert_eq!(matched(None), ["2", "1", "3", "4"]);
        assert_eq!(matched(Some("Mafia III: Deluxe")), ["2", "1", "3", "4"], "only a whole name names a record");
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn a_location_behind_a_junction_also_counts_as_its_final_path() {
        let base = std::env::temp_dir().join(format!("impulse-junction-{}", std::process::id()));
        let (real, link) = (base.join("real"), base.join("link"));
        fs::create_dir_all(&real).unwrap();
        let made = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(&link).arg(&real).output().unwrap();
        assert!(made.status.success(), "{made:?}");

        let install = with_final_path(found("steam:1", link.clone()).unwrap());
        let final_real = final_path(&real).unwrap();
        assert!(!final_real.to_string_lossy().starts_with(r"\\?\"), "{final_real:?}");
        assert!(install.alternates.iter().any(|folder| same_path(folder, &final_real)), "{:?}", install.alternates);
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn a_settled_install_merges_the_disks_anti_cheat_into_the_launchers_sorted() {
        let base = std::env::temp_dir().join(format!("impulse-settled-{}", std::process::id()));
        fs::create_dir_all(base.join("EasyAntiCheat")).unwrap();
        fs::write(base.join("BEService.exe"), []).unwrap();
        let recorded = Install { anti_cheat: vec![AntiCheat::Vac, AntiCheat::BattlEye], ..found("steam:1", base.clone()).unwrap() };
        let settled = settled(recorded, &[]);
        fs::remove_dir_all(&base).unwrap();
        assert_eq!(settled.anti_cheat, [AntiCheat::EasyAntiCheat, AntiCheat::BattlEye, AntiCheat::Vac]);
    }

    #[test]
    fn a_package_whose_file_refuses_reading_is_installed_without_a_build() {
        let base = std::env::temp_dir().join(format!("impulse-protected-{}", std::process::id()));
        let exe = base.join("Game.exe");
        fs::create_dir_all(&base).unwrap();
        fs::write(&exe, b"MZ").unwrap();
        // Everyone is denied the folder's list and the file's attributes, as on a store package's protected folder.
        let icacls = |path: &Path, args: &[&str]| {
            let done = std::process::Command::new("icacls").arg(path).args(args).output().unwrap();
            assert!(done.status.success(), "{done:?}");
        };
        icacls(&exe, &["/deny", "*S-1-1-0:(RA,R)"]);
        icacls(&base, &["/deny", "*S-1-1-0:(RD)"]);
        let games = [game("1", Some("Game.exe"), &["uwp:Game_8w"]), game("2", Some("Gone.exe"), &["uwp:Game_8w"])];
        let by_store_id = index_by_store_id(&games);
        let app = found("uwp:Game_8w", base.clone()).unwrap();
        let found = launched(&games, &by_store_id, &[app], &[]);
        let picked = install(Some(&games[0]), &exe).map(|found| found.matches[0].build);
        icacls(&base, &["/remove:d", "*S-1-1-0"]);
        icacls(&exe, &["/remove:d", "*S-1-1-0"]);
        fs::remove_dir_all(&base).unwrap();
        let found: Vec<_> = found[0].matches.iter().map(|matched| (matched.record.id(), matched.build)).collect();
        assert_eq!(found, [("1", None)], "a missing file is no install");
        assert_eq!(picked, Some(None), "a picked one that refuses reading is there");
    }

    #[test]
    fn a_package_takes_the_application_its_game_names_for_it() {
        let mut halo = game("1", None, &["uwp:Halo_8w", "uwp:Other_8w"]);
        halo.package_apps = vec![(StoreId::parse("uwp:Halo_8w").unwrap(), "NoEAC".into())];
        let install = |id: &str| matched(&halo, &found(id, "C:\\nowhere".into()).unwrap()).app;
        assert_eq!((install("uwp:halo_8w").as_deref(), install("uwp:Other_8w")), (Some("NoEAC"), None));
    }

    #[test]
    fn a_start_executable_stays_inside_its_install() {
        assert_eq!(inside("./Bin/Game.exe").as_deref(), Some(r"Bin\Game.exe"));
        assert_eq!(inside(" game.exe ").as_deref(), Some("game.exe"));
        for outside in ["", r"..\x.exe", r"C:\x.exe", "C:x.exe", r"\x.exe", r"a\..\x.exe", "steam://open/tools", "x.exe:alt"] {
            assert_eq!(inside(outside), None, "{outside}");
        }
    }

    #[test]
    fn an_install_matches_by_its_aliases_too() {
        let titled = |id, store_id, title: &str| Game { title_id: title.into(), ..game(id, None, &[store_id]) };
        let games = [titled("1", "epic:app", "a"), titled("2", "epic:ns:item:app", "b")];
        let by_store_id = index_by_store_id(&games);
        let epic =
            Install { aliases: vec![StoreId::parse("epic:app").unwrap()], ..found("epic:ns:item:app", "C:\\nowhere".into()).unwrap() };
        assert_eq!(records(&launched(&games, &by_store_id, &[epic], &[])), ["epic:ns:item:app 1 2"]);
    }

    #[test]
    fn installs_at_one_location_are_the_first_launchers() {
        let games = [game("1", None, &["uplay:5"]), game("2", None, &["epic:x"])];
        let by_store_id = index_by_store_id(&games);
        let (epic, ubisoft) = (found("epic:x", "C:\\Games\\G".into()).unwrap(), found("uplay:5", "c:/games/g/".into()).unwrap());
        assert_eq!(records(&launched(&games, &by_store_id, &[epic, ubisoft], &[])), ["epic:x 1 2"]);
    }

    /// Each install as its store id, then its records' ids.
    fn records(found: &[Found]) -> Vec<String> {
        let records = |found: &Found| found.matches.iter().map(|matched| matched.record.id().to_owned()).collect::<Vec<_>>().join(" ");
        found.iter().map(|found| format!("{} {}", found.install.origin.store_id().unwrap().as_str(), records(found))).collect()
    }

    /// Needs launchers installed: prints what this machine's discovery finds, and its time.
    #[test]
    #[ignore]
    fn this_machines_discovery() {
        let started = Instant::now();
        let found = discover();
        let took = started.elapsed();
        for install in &found.installs {
            println!("{:?} {:?} {:?} {:?} @ {}", install.origin, install.label, install.kind, install.exe, install.location.display());
        }
        println!("{} installs in {took:?}", found.installs.len());
    }

    #[test]
    fn pages_only_for_plain_ids_of_known_launchers() {
        let page = |id: &str| page(&StoreId::parse(id).unwrap());
        assert_eq!(page("steam:1203620").unwrap().1, "steam://nav/games/details/1203620");
        assert_eq!(page("uwp:Game.Name_8wekyb3d8bbwe").unwrap().0, "Microsoft Store");
        for id in ["steam:", "steam:12&x", "gog:1 2", "uwp:a/b", "epic:Fortnite"] {
            assert!(page(id).is_none(), "{id}");
        }
    }
}
