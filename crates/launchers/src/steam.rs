use std::{
    collections::HashSet,
    env, fs,
    path::{Path, PathBuf},
};

use model::{Install, StoreId};

use super::{
    appinfo, found,
    registry::{CURRENT_USER, LOCAL_MACHINE, View, value},
    same_path,
    vdf::{self, Node},
};

const FULLY_INSTALLED: u32 = 4;
pub const CLIENT: &str = "steam.exe";

pub fn apps() -> Vec<Install> {
    let Some(root) = install_dir() else {
        return Vec::new();
    };
    let mut installs: Vec<Install> = libraries(&root).iter().flat_map(|lib| manifests(lib)).collect();
    let app = |install: &Install| install.origin.store_id().and_then(StoreId::steam_app);
    let described = appinfo::describe(&root, &installs.iter().filter_map(app).collect::<HashSet<_>>());
    // Two libraries may hold the same app.
    for install in &mut installs {
        if let Some(about) = app(install).and_then(|app| described.get(&app)) {
            (install.kind, install.exe) = (about.kind, about.exe.clone());
        }
    }
    installs
}

fn registered_dirs() -> [Option<PathBuf>; 2] {
    [
        value(LOCAL_MACHINE, r"SOFTWARE\Valve\Steam", "InstallPath", View::Wow32).map(PathBuf::from),
        value(CURRENT_USER, r"Software\Valve\Steam", "SteamPath", View::Wow64).map(PathBuf::from),
    ]
}

/// Steam's folder from its registry entries, when `steam.exe` is there.
pub(crate) fn launcher() -> Option<PathBuf> {
    registered_dirs().into_iter().flatten().find(|p| p.join(CLIENT).is_file())
}

pub(crate) fn install_dir() -> Option<PathBuf> {
    // Proton's prefix holds a stub Steam; the real one is where Steam says it is, a Linux path.
    let proton = env::var("STEAM_COMPAT_CLIENT_INSTALL_PATH").ok().map(|p| from_unix(&p));
    let program_files = env::var_os("ProgramFiles(x86)").map(|p| Path::new(&p).join("Steam"));
    [proton].into_iter().chain(registered_dirs()).chain([program_files]).flatten().find(|p| p.is_dir())
}

/// A Linux path as Wine sees it, under its `Z:` drive; a Windows path stays.
fn from_unix(path: &str) -> PathBuf {
    match path.strip_prefix('/') {
        Some(rest) => PathBuf::from(format!(r"Z:\{}", rest.replace('/', r"\"))),
        None => PathBuf::from(path),
    }
}

fn libraries(root: &Path) -> Vec<PathBuf> {
    let mut libs = vec![root.to_path_buf()];
    let launched = env::var("STEAM_COMPAT_LIBRARY_PATHS").unwrap_or_default();
    for path in listed(root).into_iter().chain(compat_libraries(&launched)) {
        if path.is_dir() && !libs.iter().any(|lib| same_path(lib, &path)) {
            libs.push(path);
        }
    }
    libs
}

/// The libraries Steam's own file lists.
fn listed(root: &Path) -> Vec<PathBuf> {
    [r"steamapps\libraryfolders.vdf", r"config\libraryfolders.vdf"]
        .into_iter()
        .find_map(|rel| {
            let text = fs::read_to_string(root.join(rel)).ok()?;
            let file = vdf::parse(&text)?;
            // Numbered entries only; old files also hold stats keys. Old entries are bare paths.
            let folders = file.get("libraryfolders")?.entries().iter().filter(|(key, _)| key.bytes().all(|b| b.is_ascii_digit()));
            Some(
                folders
                    .filter_map(|(_, folder)| match folder {
                        Node::Str(path) => Some(path.as_str()),
                        Node::Map(_) => folder.str("path"),
                    })
                    .map(from_unix)
                    .collect(),
            )
        })
        .unwrap_or_default()
}

/// `STEAM_COMPAT_LIBRARY_PATHS`: the libraries of the game Steam launched, set even when its files do not list them.
fn compat_libraries(list: &str) -> impl Iterator<Item = PathBuf> {
    list.split(':').filter(|path| !path.is_empty()).map(from_unix)
}

fn manifests(lib: &Path) -> Vec<Install> {
    let apps = lib.join("steamapps");
    let Ok(dir) = fs::read_dir(&apps) else {
        return Vec::new();
    };
    dir.flatten()
        .filter(|entry| {
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            name.starts_with("appmanifest_") && name.ends_with(".acf")
        })
        .filter_map(|entry| manifest(&apps, &entry.path()))
        .collect()
}

fn manifest(apps: &Path, file: &Path) -> Option<Install> {
    let root = vdf::parse(&fs::read_to_string(file).ok()?)?;
    let state = root.get("AppState")?;
    let flags: u32 = state.str("StateFlags")?.parse().ok()?;
    if flags & FULLY_INSTALLED == 0 {
        return None;
    }
    let id: u32 = state.str("appid")?.parse().ok()?;
    // `installdir` is usually relative to steamapps\common; join keeps an absolute one.
    let install = found(&format!("steam:{id}"), apps.join("common").join(state.str("installdir")?))?;
    Some(Install { label: state.str("name").filter(|name| !name.is_empty()).map(str::to_owned), ..install })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_linux_path_goes_under_the_z_drive() {
        assert_eq!(from_unix("/var/home/me/.steam"), PathBuf::from(r"Z:\var\home\me\.steam"));
        assert_eq!(from_unix(r"D:\Games\Steam"), PathBuf::from(r"D:\Games\Steam"));
    }

    #[test]
    fn the_libraries_steam_launched_with_are_read_as_z_drive_paths() {
        let libs: Vec<_> = compat_libraries("/run/media/me/Games::/home/me/.local/share/Steam").collect();
        assert_eq!(libs, [PathBuf::from(r"Z:\run\media\me\Games"), PathBuf::from(r"Z:\home\me\.local\share\Steam")]);
        assert_eq!(compat_libraries("").count(), 0);
    }

    #[test]
    fn libraries_fall_back_to_config_libraryfolders() {
        let root = std::env::temp_dir().join(format!("impulse-steam-libs-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let second = root.join("second");
        fs::create_dir_all(root.join("config")).unwrap();
        fs::create_dir_all(&second).unwrap();
        let vdf = format!(r#""libraryfolders" {{ "1" {{ "path" "{}" }} }}"#, second.display().to_string().replace('\\', "\\\\"));
        fs::write(root.join(r"config\libraryfolders.vdf"), vdf).unwrap();
        let libs = libraries(&root);
        assert_eq!(libs.len(), 2);
        assert!(same_path(&libs[1], &second));
        fs::remove_dir_all(&root).unwrap();
    }
}
