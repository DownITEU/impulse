use std::{env, fs, path::PathBuf};

use model::{AppKind, Install, StoreId};
use serde::Deserialize;

use super::{
    found, inside,
    registry::{LOCAL_MACHINE, View, value},
    ubisoft,
};

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Item {
    install_location: String,
    catalog_namespace: String,
    catalog_item_id: String,
    app_name: String,
    #[serde(default)]
    display_name: String,
    app_categories: Vec<String>,
    #[serde(rename = "bIsIncompleteInstall", default)]
    incomplete: bool,
    #[serde(default)]
    launch_executable: String,
    #[serde(default)]
    launch_command: String,
}

pub fn apps() -> Vec<Install> {
    let Some(entries) = manifests_dir() else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("item")))
        .filter_map(|e| serde_json::from_slice::<Item>(&fs::read(e.path()).ok()?).ok())
        .filter(|item| !item.incomplete)
        .filter_map(|item| {
            let redirected = redirect(&item);
            // The Ubisoft folder it points at holds no Epic start executable.
            let exe = if redirected.is_some() { None } else { inside(&item.launch_executable) };
            let location = redirected.unwrap_or_else(|| item.install_location.clone().into());
            let game = item.app_categories.iter().any(|c| c == "games");
            // The catalog lists both the full id and the bare app name.
            let full = format!("epic:{}:{}:{}", item.catalog_namespace, item.catalog_item_id, item.app_name);
            Some(Install {
                aliases: StoreId::parse(&format!("epic:{}", item.app_name)).into_iter().collect(),
                label: Some(item.display_name).filter(|name| !name.is_empty()),
                kind: if game { AppKind::Game } else { AppKind::Extra },
                exe,
                ..found(&full, location)?
            })
        })
        .collect()
}

fn manifests_dir() -> Option<fs::ReadDir> {
    let registered = value(LOCAL_MACHINE, r"SOFTWARE\Epic Games\EpicGamesLauncher", "AppDataPath", View::Wow32).map(PathBuf::from);
    let default = env::var_os("ProgramData").map(|p| PathBuf::from(p).join(r"Epic\EpicGamesLauncher\Data"));
    [registered, default].into_iter().flatten().find_map(|dir| fs::read_dir(dir.join("Manifests")).ok())
}

// Ubisoft games sold on Epic install through Ubisoft Connect, which owns the real folder.
fn redirect(item: &Item) -> Option<PathBuf> {
    if !item.launch_executable.eq_ignore_ascii_case("uplaylaunch.exe") {
        return None;
    }
    let command = item.launch_command.to_ascii_lowercase();
    let id = command.split("-uplayid=").nth(1)?;
    let id: String = id.chars().take_while(char::is_ascii_digit).collect();
    ubisoft::location(&id)
}
