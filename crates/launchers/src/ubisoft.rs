use std::path::PathBuf;

use model::Install;

use super::{
    found,
    registry::{self, Key, LOCAL_MACHINE, UNINSTALL, View},
    ubisoft_art,
};

const INSTALLS: &str = r"SOFTWARE\Ubisoft\Launcher\Installs";
pub const LAUNCHER: &str = "UbisoftGameLauncher.exe";

/// Ubisoft Connect's folder, when its game launcher is there.
pub fn launcher() -> Option<PathBuf> {
    let dir = PathBuf::from(registry::value(LOCAL_MACHINE, r"SOFTWARE\Ubisoft\Launcher", "InstallDir", View::Wow32)?);
    dir.join(LAUNCHER).is_file().then_some(dir)
}

pub fn apps() -> Vec<Install> {
    let mut installs: Vec<(u32, Install)> = registry::children(LOCAL_MACHINE, INSTALLS, View::Wow32)
        .into_iter()
        .filter_map(|(id, key)| {
            let location = install_dir(&id, &key)?;
            // Its install record has no name; its uninstall entry does.
            let label = registry::value_any(LOCAL_MACHINE, &format!(r"{UNINSTALL}\Uplay Install {id}"), "DisplayName");
            Some((id.parse().ok()?, Install { label, ..found(&format!("uplay:{id}"), location)? }))
        })
        .collect();
    if !installs.is_empty() {
        let ids: Vec<u32> = installs.iter().map(|(id, _)| *id).collect();
        let mut art = ubisoft_art::read(&ids);
        for (id, install) in &mut installs {
            install.art = art.remove(id).unwrap_or_default();
        }
    }
    installs.into_iter().map(|(_, install)| install).collect()
}

pub fn location(id: &str) -> Option<PathBuf> {
    let key = registry::open(LOCAL_MACHINE, &format!(r"{INSTALLS}\{id}"), View::Wow32)?;
    install_dir(id, &key)
}

// Uninstalled games keep their key; `uplay_install.state` marks a real install.
fn install_dir(id: &str, key: &Key) -> Option<PathBuf> {
    id.parse::<u32>().ok()?;
    let dir = PathBuf::from(registry::string(key, "InstallDir")?.replace('/', "\\"));
    dir.join("uplay_install.state").is_file().then_some(dir)
}
