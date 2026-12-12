use std::path::{Path, PathBuf};

use model::{AppKind, Art, Image, Install};

use super::{
    found, inside,
    registry::{self, LOCAL_MACHINE, View},
};

pub const CLIENT: &str = "GalaxyClient.exe";

pub fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit())
}

/// GOG Galaxy's folder from its registry entry, when its client is there.
pub fn launcher() -> Option<PathBuf> {
    let dir = PathBuf::from(registry::value(LOCAL_MACHINE, r"SOFTWARE\GOG.com\GalaxyClient\paths", "client", View::Wow32)?);
    dir.join(CLIENT).is_file().then_some(dir)
}

// Galaxy and offline installers both register here, so the Galaxy client is not required.
pub fn apps() -> Vec<Install> {
    registry::children(LOCAL_MACHINE, r"SOFTWARE\GOG.com\Games", View::Wow32)
        .into_iter()
        .filter_map(|(_, key)| {
            let id: u64 = registry::string(&key, "gameID")?.parse().ok()?;
            let location = PathBuf::from(registry::string(&key, "path")?);
            let exe = registry::string(&key, "exe").and_then(|exe| inside(Path::new(&exe).strip_prefix(&location).ok()?.to_str()?));
            // A DLC names the game it belongs to.
            let dlc = registry::string(&key, "dependsOn").is_some();
            let icon = location.join(format!("goggame-{id}.ico"));
            Some(Install {
                label: registry::string(&key, "gameName"),
                kind: if dlc { AppKind::Extra } else { AppKind::Game },
                exe,
                art: Art { icon: icon.is_file().then_some(Image::File(icon)), ..Art::default() },
                ..found(&format!("gog:{id}"), location)?
            })
        })
        .collect()
}
