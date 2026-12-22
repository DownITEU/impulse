//! Stores as the app names them, and a game's page to open in one the user does not have it from.

use model::StoreId;

use crate::{
    gog,
    registry::{self, CLASSES_ROOT, View},
    steam, xbox,
};

/// The store apps' page routes; any other app link is refused: the links come from a remote catalog.
const APP_PAGES: [(&str, &str); 5] = [
    ("steam://store/", "STEAM"),
    ("com.epicgames.launcher://store/", "EPIC"),
    (gog::PAGE, "GOG"),
    (xbox::PAGE, "XBOX"),
    ("msxbox://game/", "XBOX"),
];

/// The stores' web hosts: a page elsewhere would show under a store's name.
const WEB_STORES: [(&str, &str); 13] = [
    ("store.steampowered.com", "STEAM"),
    ("www.epicgames.com", "EPIC"),
    ("store.epicgames.com", "EPIC"),
    ("www.gog.com", "GOG"),
    ("www.microsoft.com", "XBOX"),
    ("apps.microsoft.com", "XBOX"),
    ("www.xbox.com", "XBOX"),
    ("store.ubi.com", "UBISOFT"),
    ("store.ubisoft.com", "UBISOFT"),
    ("www.origin.com", "EA"),
    ("www.ea.com", "EA"),
    ("store.rockstargames.com", "ROCKSTAR"),
    ("shop.battle.net", "BATTLENET"),
];

/// A store id's prefix as the app prints it.
pub fn store_name(store: &str) -> String {
    match store.to_ascii_lowercase().as_str() {
        "uwp" => "XBOX".into(),
        "origin" => "EA".into(),
        "uplay" => "UBISOFT".into(),
        _ => store.to_uppercase(),
    }
}

/// The launcher's name and the URI of the game's page in it, for the stores that have one.
pub fn page(store_id: &StoreId) -> Option<(&'static str, String)> {
    let id = store_id.id();
    Some(match store_id.store() {
        "steam" => ("Steam", steam::page(store_id.steam_app()?)),
        "gog" => ("GOG Galaxy", gog::page(id)?),
        "uwp" => ("Microsoft Store", xbox::page(id)?),
        _ => return None,
    })
}

/// One page per store of `uris`, by the store's name: its app's page when Windows has the app (blocking: the registry),
/// else its web page.
pub fn store_links<'a>(uris: impl IntoIterator<Item = &'a str>) -> Vec<(&'static str, &'a str)> {
    links(uris, handled)
}

fn classify(uri: &str, handled: &impl Fn(&str) -> bool) -> Option<(&'static str, bool)> {
    // A quote or a space would reach the app's command line.
    if !uri.bytes().all(|b| b.is_ascii_graphic() && !br#""<>\^`{|}"#.contains(&b)) {
        return None;
    }
    if let Some((_, store)) = APP_PAGES.iter().find(|(page, _)| uri.starts_with(page)) {
        return uri.split_once("://").is_some_and(|(scheme, _)| handled(scheme)).then_some((*store, true));
    }
    let rest = uri.strip_prefix("https://")?;
    let host = rest.split('/').next().unwrap_or_default();
    WEB_STORES.iter().find(|(known, _)| known.eq_ignore_ascii_case(host)).map(|(_, store)| (*store, false))
}

fn links<'a>(uris: impl IntoIterator<Item = &'a str>, handled: impl Fn(&str) -> bool) -> Vec<(&'static str, &'a str)> {
    let mut kept: Vec<(&'static str, &str, bool)> = Vec::new();
    for uri in uris {
        let Some((store, app)) = classify(uri, &handled) else { continue };
        match kept.iter_mut().find(|(seen, ..)| *seen == store) {
            Some((_, link, was_app)) if app && !*was_app => (*link, *was_app) = (uri, true),
            Some(_) => {}
            None => kept.push((store, uri, app)),
        }
    }
    kept.into_iter().map(|(store, link, _)| (store, link)).collect()
}

/// Windows opens links of `scheme` with an app.
fn handled(scheme: &str) -> bool {
    registry::open(CLASSES_ROOT, scheme, View::Wow64).is_some_and(|key| key.get_string("URL Protocol").is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_store_app_opens_its_page_when_windows_has_it_else_the_web() {
        let steam = ["steam://store/1", "https://store.steampowered.com/app/1"];
        assert_eq!(links(steam, |scheme| scheme == "steam"), [("STEAM", "steam://store/1")]);
        assert_eq!(links(steam, |_| false), [("STEAM", "https://store.steampowered.com/app/1")]);
        assert_eq!(links(["https://Store.SteamPowered.com/app/1"], |_| false), [("STEAM", "https://Store.SteamPowered.com/app/1")]);
        assert!(links(["goggalaxy://openGameView/2"], |_| false).is_empty());
    }

    #[test]
    fn a_link_of_another_kind_or_with_a_quote_never_passes() {
        let odd = [
            "steam://run/1",
            "ms-msdt:/id",
            "file:///c:/x.exe",
            "https://store.steampowered.com/\"x",
            "http://store.steampowered.com/app/1",
            "https://store.steampowered.com.example/app/1",
            "https://elsewhere.example/app/1",
        ];
        assert!(links(odd, |_| true).is_empty());
    }

    #[test]
    fn stores_print_by_the_name_users_know() {
        assert_eq!([store_name("uwp"), store_name("origin"), store_name("uplay"), store_name("gog")], ["XBOX", "EA", "UBISOFT", "GOG"]);
    }

    #[test]
    fn each_store_has_one_page() {
        let mixed =
            ["https://store.steampowered.com/app/1", "https://www.gog.com/game/x", "steam://store/1", "https://www.gog.com/en/game/x"];
        assert_eq!(links(mixed, |scheme| scheme == "steam"), [("STEAM", "steam://store/1"), ("GOG", "https://www.gog.com/game/x")]);
    }
}
