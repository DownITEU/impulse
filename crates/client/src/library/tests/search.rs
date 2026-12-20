use super::*;

fn edition(name: &str, store: &str) -> model::Game {
    model::Game { name: name.into(), exe: Some("game.exe".into()), ..record(&format!("s:{name}"), name, store, Some(&[1])) }
}

#[test]
fn the_launchers_edition_name_finds_the_installed_row_without_changing_its_sort_or_record() {
    let mut game = edition("Mafia III", "epic:game");
    game.terms.push("Mafia 3".into());
    let mut install = found(Origin::Launcher(game.store_ids[0].clone()), "c:/games/mafia", &[(&game.id, None)]);
    install.install.label = Some("Mafia III: Definitive Edition".into());
    let all = Arc::new(vec![game]);
    let library = list(&all, vec![install], vec![], vec![], &paths());
    let row = &library.games[0];
    assert!(row.search.contains("definitive edition"));
    assert_eq!(by_name(&row.search, "mafia iii"), std::cmp::Ordering::Equal);
    let finds = library.finds();
    assert_eq!(searched(&finds, "Mafia III: Definitive Edition"), [0]);
    assert_eq!(searched(&finds, "Mafia 3"), [0]);
    assert_eq!(finds[0].row.as_ref(), Some(&row.id));
    assert_eq!(row.record_id(), Some(&all[0].id));
}

#[test]
fn a_pick_keeps_the_launchers_aliases_once_each_in_catalog_order() {
    let mut base = edition("Base", "gog:1");
    base.exe = Some("GAME.exe".into());
    let via = edition("Via", "epic:ns:app");
    let mut both = edition("Both", "gog:1");
    both.store_ids.push(StoreId::parse("epic:ns:app").unwrap());
    let all = Arc::new(vec![base, via, both, edition("Alias", "UWP:family")]);
    let mut install = gog(&[(&all[0].id, None)]);
    install.matches[0].via = StoreId::parse("EPIC:NS:App");
    install.install.aliases = vec![StoreId::parse("uwp:FAMILY").unwrap(), StoreId::parse("gog:1").unwrap()];
    let exe = found(Origin::Picked("c:/custom/game.exe".into()), "c:/custom", &[(&all[0].id, None)]);
    let pick = Pick { key: GameId::of(&install.install), record: None, found: Some(exe), used: true };
    let games = list(&all, vec![install], vec![pick], vec![], &paths());
    let finds = games.finds();
    assert_eq!(finds.len(), 1);
    assert_eq!(finds[0].search, "base\nvia\nboth\nalias");
}

#[test]
fn equal_title_ids_from_different_sources_do_not_share_an_edition() {
    let base = edition("Base", "gog:1");
    let other = model::Game { id: Ref::parse("other:1").unwrap(), ..base.clone() };
    let all = Arc::new(vec![base, other, edition("Deluxe", "gog:1")]);
    let install = gog(&[(&all[0].id, None), (&all[1].id, None)]);
    let finds = list(&all, vec![install], vec![], vec![], &paths()).finds();
    assert_eq!(finds.len(), 3);
    assert_eq!(searched(&finds, "deluxe"), [2]);
    assert_eq!(finds[2].row, None);
}

#[test]
fn a_lone_pick_hides_its_title_and_takes_precedence_over_a_store_match() {
    let picked = edition("Picked", "steam:3");
    let sibling = model::Game { title_id: picked.title_id.clone(), ..edition("Sibling", "steam:4") };
    let all = Arc::new(vec![edition("Base", "gog:1"), picked, sibling, edition("Held", "gog:1")]);
    let exe = found(Origin::Picked("c:/custom/game.exe".into()), "c:/custom", &[(&all[1].id, None), (&all[3].id, None)]);
    let pick = Pick { key: GameId::of(&exe.install), record: None, found: Some(exe), used: true };
    let games = list(&all, vec![gog(&[(&all[0].id, None)])], vec![pick], vec![], &paths());
    let finds = games.finds();
    assert_eq!(finds.len(), 2);
    assert_eq!(finds[0].search, "base");
    assert_eq!(finds[1].search, "picked\nheld");
}
