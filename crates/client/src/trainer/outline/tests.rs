use std::collections::{BTreeSet, HashSet};

use model::{Args, Cheat, Kind, Shown, Text};

use super::Line;
use crate::{
    profile::TrainerProfile,
    trainer::{
        NOTES, PINNED, Sheet,
        tests::{cheat, sheet_with},
    },
};

/// A toggle in `groups`, the first its section.
fn row(id: &str, groups: &[&str]) -> Cheat {
    let groups = groups.iter().map(|group| ((*group).to_owned(), group.to_uppercase())).collect();
    Cheat { shown: Shown { groups, ..Shown::default() }, ..cheat(id, Kind::Toggle, Args::default()) }
}

fn under(parent: &str, cheat: Cheat) -> Cheat {
    Cheat { parent: Some(parent.into()), ..cheat }
}

fn unsupported(cheat: Cheat) -> Cheat {
    Cheat { kind: Kind::Unknown, shown: Shown { unsupported: Some(Text::Plain("text".into())), ..cheat.shown }, ..cheat }
}

fn action(of: &str, cheat: Cheat) -> Cheat {
    Cheat { shown: Shown { action: Some((of.into(), Text::Plain("Freeze".into()))), ..cheat.shown }, ..cheat }
}

fn sheet(cheats: Vec<Cheat>) -> Sheet {
    sheet_with(cheats, 1, &TrainerProfile::default())
}

/// Each line in short: `s:id rows`, `g:id level rows`, `u:id rows`, `r:index level depth number`.
fn drawn(sheet: &Sheet, shows: Option<&dyn Fn(usize) -> bool>, opened: &[&str]) -> Vec<String> {
    drawn_but(sheet, shows, opened, &[])
}

fn drawn_but(sheet: &Sheet, shows: Option<&dyn Fn(usize) -> bool>, opened: &[&str], hidden: &[&str]) -> Vec<String> {
    let opened: HashSet<String> = opened.iter().map(|id| (*id).to_owned()).collect();
    let hidden: BTreeSet<String> = hidden.iter().map(|id| (*id).to_owned()).collect();
    sheet.listing(shows, &opened, &hidden).lines.into_iter().map(short).collect()
}

fn short(line: Line) -> String {
    match line {
        Line::Section { id, rows, folded, .. } => format!("s:{id} {rows}{}", if folded { " folded" } else { "" }),
        Line::Group { id, level, rows, folded, .. } => format!("g:{id} {level} {rows}{}", if folded { " folded" } else { "" }),
        Line::Unsupported { id, rows, open, .. } => format!("u:{id} {rows:?}{}", if open { " open" } else { "" }),
        Line::Row { index, level, depth, number } => format!("r:{index} {level} {depth} {number}"),
    }
}

#[test]
fn the_whole_outline_ignores_folds_and_keeps_unsupported_rows_in_their_line() {
    let mut sheet = sheet(vec![row("a", &["inv", "items"]), unsupported(row("b", &["inv"])), row("c", &["world"])]);
    sheet.folded = ["inv".to_owned(), "items".to_owned()].into();
    let whole: Vec<String> = sheet.whole().into_iter().map(short).collect();
    assert_eq!(whole, ["s:inv 2", "g:items 1 1", "r:0 1 0 1", "u:inv/unsupported [1]", "s:world 1", "r:2 0 0 3"]);
}

#[test]
fn a_hidden_section_draws_nothing_and_the_numbers_after_it_stay() {
    let mut sheet = sheet(vec![row("a", &["inv"]), row("b", &["world"]), row("c", &["inv"]), row("d", &["skills"])]);
    sheet.pinned = [2].into();
    let sections: Vec<_> = sheet.sections().collect();
    assert_eq!(sections, [("inv", 0, 1), ("world", 1, 1), ("skills", 3, 1)], "Pinned is no section to hide");
    assert_eq!(
        drawn_but(&sheet, None, &[], &["world", PINNED]),
        [format!("s:{PINNED} 1"), "r:2 0 0 1".into(), "s:inv 1".into(), "r:0 0 0 2".into(), "s:skills 1".into(), "r:3 0 0 4".into()]
    );
}

/// `(total, hidden)` of a listing.
fn counted(sheet: &Sheet, shows: Option<&dyn Fn(usize) -> bool>, hidden: &[&str]) -> (usize, usize) {
    let hidden: BTreeSet<String> = hidden.iter().map(|id| (*id).to_owned()).collect();
    let listing = sheet.listing(shows, &HashSet::new(), &hidden);
    (listing.total, listing.hidden)
}

#[test]
fn a_listing_counts_every_row_but_actions_and_the_sections_it_skipped() {
    let mut sheet = sheet(vec![
        row("a", &["inv"]),
        action("a", row("a/freeze", &["inv"])),
        unsupported(row("b", &["inv"])),
        row("c", &["world"]),
        row("d", &["skills"]),
    ]);
    sheet.folded = ["inv".to_owned()].into();
    assert_eq!(counted(&sheet, None, &[]), (4, 0), "folds hide no row from the total");
    assert_eq!(counted(&sheet, None, &["inv", "skills"]), (4, 2), "a skipped section counts once, not its rows");
}

#[test]
fn thousands_of_interleaved_sections_keep_their_first_seen_order() {
    let cheats = (0..4000).map(|i| row(&i.to_string(), &[&format!("s{}", i % 2000)])).collect();
    let sheet = sheet(cheats);
    let listing = sheet.listing(Some(&|_| true), &HashSet::new(), &BTreeSet::new());
    assert_eq!(listing.lines.len(), 6000);
    for (i, section) in listing.lines.as_chunks::<3>().0.iter().enumerate() {
        assert!(matches!(&section[0], Line::Section { first, rows: 2, .. } if *first == i));
        assert!(matches!(section[2], Line::Row { index, number, .. } if index == 2000 + i && number == 2 * i + 2));
    }
}

#[test]
fn a_large_folded_sheet_keeps_its_totals_and_filtering_reveals_the_last_live_row() {
    let cheats = (0..2000)
        .map(|i| {
            let kind = if i % 2 == 0 { Kind::Slider } else { Kind::Number };
            Cheat { category: "values".into(), ..cheat(&i.to_string(), kind, Args::default()) }
        })
        .collect();
    let mut sheet = sheet(cheats);
    let (opened, hidden) = (HashSet::new(), BTreeSet::new());
    let expanded = sheet.listing(None, &opened, &hidden);
    assert_eq!(expanded.lines.len(), 2001);
    sheet.folded.insert("values".into());
    sheet.values[1999] = 7.;
    let folded = sheet.listing(None, &opened, &hidden);
    assert!(matches!(folded.lines.as_slice(), [Line::Section { rows: 2000, live: 1, folded: true, .. }]));
    let found = sheet.listing(Some(&|i| i == 1999), &opened, &hidden);
    assert_eq!(found.total, 2000);
    assert!(matches!(found.lines.as_slice(), [Line::Section { rows: 1, live: 1, .. }, Line::Row { index: 1999, number: 2000, .. }]));
    assert!(matches!(expanded.lines[0], Line::Section { live: 0, .. }));
}

#[test]
fn a_hidden_id_without_a_section_skips_nothing() {
    let sheet = sheet(vec![row("a", &["inv"]), row("b", &["world"])]);
    assert_eq!(counted(&sheet, None, &["gone", "old"]), (2, 0), "ids left from another trainer");
    assert_eq!(counted(&sheet, None, &["gone", "world"]), (2, 1));
}

#[test]
fn with_every_row_pinned_no_section_is_left_to_hide() {
    let mut sheet = sheet(vec![row("a", &["inv"]), row("b", &["world"])]);
    sheet.pinned = [0, 1].into();
    assert_eq!(sheet.sections().count(), 0);
    assert_eq!(counted(&sheet, None, &["inv", "world", PINNED]), (2, 0), "Pinned is never hidden, and the others hold no row");
    assert_eq!(drawn_but(&sheet, None, &[], &["inv", PINNED]), [format!("s:{PINNED} 2"), "r:0 0 0 1".into(), "r:1 0 0 2".into()]);
}

#[test]
fn a_filter_leaves_the_total_and_the_hidden_count_alone() {
    let mut sheet = sheet(vec![row("a", &["inv"]), row("b", &["inv"]), row("c", &["world"]), row("d", &["skills"])]);
    sheet.pinned = [3].into();
    let shows = |index: usize| index == 1;
    assert_eq!(counted(&sheet, Some(&shows), &["world"]), (4, 1));
    let none = |_: usize| false;
    assert_eq!(counted(&sheet, Some(&none), &["world", "inv"]), (4, 2), "a section is skipped though no row would show in it");
    let listing = sheet.listing(Some(&shows), &HashSet::new(), &BTreeSet::new());
    assert_eq!(listing.lines.iter().filter(|line| matches!(line, Line::Row { .. })).count(), 1);
}

#[test]
fn deeper_groups_are_sub_headers_and_a_row_nests_under_its_parent() {
    let sheet = sheet(vec![
        row("hook", &["inv"]),
        under("hook", row("ammo", &["inv"])),
        row("potion", &["inv", "items"]),
        row("arrow", &["inv", "items", "ammo"]),
        row("gold", &["world"]),
    ]);
    assert_eq!(
        drawn(&sheet, None, &[]),
        ["s:inv 4", "r:0 0 0 1", "r:1 0 1 2", "g:items 1 2", "r:2 1 0 3", "g:ammo 2 1", "r:3 2 0 4", "s:world 1", "r:4 0 0 5"]
    );
}

#[test]
fn a_pin_takes_a_top_row_with_what_nests_under_it_and_their_actions() {
    let mut sheet = sheet(vec![
        row("hook", &["inv"]),
        under("hook", row("gold", &["inv"])),
        action("gold", under("hook", row("gold/freeze", &["inv"]))),
        row("wood", &["inv"]),
    ]);
    assert_eq!(drawn(&sheet, None, &[]), ["s:inv 3", "r:0 0 0 1", "r:1 0 1 2", "r:3 0 0 3"]);
    assert!(sheet.pinnable(0) && !sheet.pinnable(1) && !sheet.pinnable(2), "a child and an action move with their row");
    let mut profile = TrainerProfile { pinned: Some(["gold".to_owned()].into()), ..TrainerProfile::default() };
    sheet.restore(&profile);
    assert!(sheet.pinned.is_empty(), "a pin kept from before on a child shows nothing");
    sheet.toggle_pin(2, &mut profile);
    assert_eq!(profile.pinned, Some(["gold".to_owned()].into()), "an action takes no pin");
    sheet.toggle_pin(0, &mut profile);
    sheet.restore(&profile);
    assert_eq!(
        drawn(&sheet, None, &[]),
        [format!("s:{PINNED} 2"), "r:0 0 0 1".into(), "r:1 0 1 2".into(), "s:inv 1".into(), "r:3 0 0 3".into()]
    );
    assert_eq!(sheet.actions(1).collect::<Vec<_>>(), [2], "its actions go with it");
}

#[test]
fn rows_without_groups_go_by_category_after_the_pins() {
    let of = |id, category: &str| Cheat { category: category.into(), ..cheat(id, Kind::Toggle, Args::default()) };
    let mut sheet = sheet(vec![of("a", "world"), of("b", "player"), of("c", "world")]);
    sheet.pinned = [1].into();
    assert_eq!(
        drawn(&sheet, None, &[]),
        [format!("s:{PINNED} 1"), "r:1 0 0 1".into(), "s:world 2".into(), "r:0 0 0 2".into(), "r:2 0 0 3".into()]
    );
}

#[test]
fn a_child_shows_in_its_parents_section_and_groups_whatever_its_own() {
    let sheet = sheet(vec![
        row("hook", &["inv"]),
        under("hook", row("value", &["inv", "b"])),
        under("value", row("deeper", &["other"])),
        row("gold", &["inv"]),
    ]);
    assert_eq!(drawn(&sheet, None, &[]), ["s:inv 4", "r:0 0 0 1", "r:1 0 1 2", "r:2 0 2 3", "r:3 0 0 4"]);
}

#[test]
fn what_cannot_be_set_folds_into_one_line_at_its_groups_end_with_what_waits_on_it() {
    let sheet = sheet(vec![
        unsupported(row("lua", &["inv"])),
        under("lua", row("its value", &["inv"])),
        row("gold", &["inv"]),
        unsupported(row("name", &["inv", "player"])),
    ]);
    assert_eq!(drawn(&sheet, None, &[]), ["s:inv 4", "r:2 0 0 1", "g:player 1 1", "u:player/unsupported [3]", "u:inv/unsupported [0, 1]"]);
    assert_eq!(
        drawn(&sheet, None, &["inv/unsupported"]),
        ["s:inv 4", "r:2 0 0 1", "g:player 1 1", "u:player/unsupported [3]", "u:inv/unsupported [0, 1] open", "r:0 0 0 3", "r:1 0 1 4"]
    );
}

#[test]
fn a_folded_group_makes_no_rows_and_keeps_its_count_and_the_numbers_after_it() {
    let mut sheet = sheet(vec![row("a", &["inv", "items"]), row("b", &["inv", "items"]), row("c", &["inv"]), row("d", &["world"])]);
    sheet.folded = ["items".to_owned(), "world".to_owned()].into();
    assert_eq!(drawn(&sheet, None, &[]), ["s:inv 3", "g:items 1 2 folded", "r:2 0 0 3", "s:world 1 folded"]);
}

#[test]
fn a_filter_opens_what_matches_and_leaves_out_what_holds_none() {
    let mut sheet =
        sheet(vec![row("a", &["inv", "items"]), row("b", &["inv", "tools"]), unsupported(row("c", &["inv"])), row("d", &["world"])]);
    sheet.folded = ["inv".to_owned()].into();
    let shows = |index: usize| index != 0 && index != 3;
    assert_eq!(drawn(&sheet, Some(&shows), &[]), ["s:inv 2", "g:tools 1 1", "r:1 1 0 2", "u:inv/unsupported [2] open", "r:2 0 0 3"]);
}

#[test]
fn a_big_trainer_opens_with_its_first_section_until_the_user_folds_one() {
    let cheats = |count: usize| (0..count).map(|at| row(&at.to_string(), &[["a", "b", "c"][at % 3]])).collect::<Vec<_>>();
    assert!(sheet(cheats(50)).folded.is_empty(), "a small one opens whole");
    let mut profile = TrainerProfile::default();
    let mut sheet = sheet_with(cheats(51), 1, &profile);
    assert_eq!(sheet.folded, ["b".to_owned(), "c".to_owned()].into());
    sheet.toggle_fold(NOTES, &mut profile);
    sheet.restore(&profile);
    assert!(!profile.folds_chosen, "the notes' fold is no choice about the list");
    assert_eq!(sheet.folded, ["b", "c", NOTES].map(str::to_owned).into());
    sheet.toggle_fold("b", &mut profile);
    sheet.restore(&profile);
    assert!(profile.folds_chosen);
    assert_eq!(sheet.folded, ["c", NOTES].map(str::to_owned).into(), "the folds in effect stay, the one pressed flips");
    sheet.toggle_fold("c", &mut profile);
    sheet.restore(&profile);
    assert_eq!(sheet.folded, [NOTES.to_owned()].into(), "all open is a choice too");
}

#[test]
fn counts_fold_a_row_under_an_unsupported_one_into_unsupported() {
    let sheet = sheet(vec![row("a", &["s"]), unsupported(row("b", &["s"])), under("b", row("c", &["s"])), under("a", row("d", &["s"]))]);
    let counts = sheet.counts();
    assert_eq!((counts.work, counts.wait, counts.unsupported), (1, 1, 2));
}
