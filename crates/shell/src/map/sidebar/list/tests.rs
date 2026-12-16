use std::path::PathBuf;

use client::{
    map::state::{Layers, Link, PinEdit},
    storage::Paths,
};
use model::{Category, Frame, Group, Point};

use super::*;
use crate::{Load, map::sidebar::marks::Sections};

#[test]
fn totals_cover_every_page_and_only_order_changes_with_a_fix() {
    let frame = Frame { axes: [0, 2, 1], origin: Point { x: 0., y: 0. }, scale: (1., 1.) };
    let group = Group { id: "g".into(), name: String::new(), icon: None };
    let map = Rc::new(Map {
        tile_sets: vec![],
        background: 0,
        categories: vec![Category { id: "c".into(), name: String::new(), color: 0, shown: true, groups: vec![group] }],
        pins: vec![],
        regions: vec![],
        labels: vec![],
        frame: Some(frame),
        teleport: false,
        unfinished: false,
    });
    let mut board = Board::new(Paths::new(PathBuf::new()), PathBuf::new());
    board.map = Load::Ready(map.clone());
    let saved = Rc::make_mut(&mut board.saved);
    let ids: Vec<_> = (0..SHOWN * 2)
        .map(|i| {
            let at = Point { x: i as f64, y: 0. };
            saved.add_pin(at, None, i.to_string(), Some(Link::Map("g".into())))
        })
        .collect();
    let last = ids.last().unwrap();
    saved.set_found_mine(last, true);
    board.layers = Rc::new(Layers::new(&map, saved));
    board.mark = Some(last.clone());
    let mut results = Listed::new(&map, &board);
    assert_eq!((results.places.len(), results.found), (ids.len(), 1));
    assert_eq!(results.selected(&board, SHOWN), None);
    assert_eq!(results.selected(&board, ids.len()), Some(ids.len() - 1));
    board.fixed = true;
    board.player = Some([ids.len() as f64, 0., 0.]);
    results.order(&board, true);
    assert_eq!(results.selected(&board, SHOWN), Some(0));
    assert_eq!(results.found, 1);
    results.order(&board, false);
    assert_eq!(results.selected(&board, SHOWN), None);

    let saved = Rc::make_mut(&mut board.saved);
    saved.view_mut().filters.unfound_only = true;
    saved.edit_pin(&ids[0], PinEdit::Group(None));
    saved.delete_pin(&ids[1]);
    board.layers = Rc::new(Layers::new(&map, saved));
    let filtered = Listed::new(&map, &board);
    assert_eq!((filtered.places.len(), filtered.found), (ids.len() - 3, 0));
    let sections = Sections::new(&map, &board);
    assert_eq!(&*sections.mine, &ids[..1]);
    board.mark = Some(ids[0].clone());
    assert_eq!(sections.selected(&board, &sections.mine), Some(0));
}
