//! Pins as the view draws them: the shown ones, grouped where they would overlap.

use std::collections::hash_map::Entry;

use model::{Pin, Point};
use rustc_hash::FxHashMap as HashMap;

use super::{
    camera::{Camera, Pixel},
    markers::{GROUP_CELL as CELL, GROUP_RADIUS, HEAD_ABOVE, HEAD_RADIUS},
};

// Beyond the shape, so a small pin is easy to hit.
const SLOP: f64 = 2.;

#[derive(Clone, Copy)]
pub struct Marker {
    pub at: Point,
    /// Its pin; the first one when it stands for several.
    pub pin: usize,
    pub count: usize,
    /// Every pin it stands for is found, as `markers` saw them: paint reads it; `hit`'s lifted pin, for input, has false.
    pub found: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Grouping {
    Apart,
    Cells(f64),
}

impl Grouping {
    /// Only clusters depend on zoom, in half-level steps.
    pub fn at(span: f64, enabled: bool, deepest: f64) -> Self {
        if !enabled {
            return Self::Apart;
        }
        let span = 2f64.powf((span.log2() * 2.).round() / 2.);
        if span >= deepest * 0.9 { Self::Apart } else { Self::Cells(span) }
    }
}

/// Southern markers come last, so they are drawn over their northern neighbours.
pub fn markers(pins: &[Pin], shown: impl Fn(usize) -> bool, found: impl Fn(usize) -> bool, grouping: Grouping) -> Vec<Marker> {
    let mut cells = HashMap::<_, usize>::default();
    let mut markers = Vec::<Marker>::new();
    for (index, pin) in pins.iter().enumerate().filter(|(index, _)| shown(*index)) {
        if let Grouping::Cells(span) = grouping {
            let cell = ((pin.at.x * span / CELL) as i64, (pin.at.y * span / CELL) as i64);
            match cells.entry(cell) {
                Entry::Occupied(held) => {
                    let marker = &mut markers[*held.get()];
                    marker.count += 1;
                    marker.found = marker.found && found(index);
                    let share = 1. / marker.count as f64;
                    marker.at.x += (pin.at.x - marker.at.x) * share;
                    marker.at.y += (pin.at.y - marker.at.y) * share;
                    continue;
                }
                Entry::Vacant(slot) => {
                    slot.insert(markers.len());
                }
            }
        }
        markers.push(Marker { at: pin.at, pin: index, count: 1, found: found(index) });
    }
    markers.sort_by(|a, b| a.at.y.total_cmp(&b.at.y));
    markers
}

/// Topmost first. A zoom may fold the hovered pin into a cluster without a mouse move.
pub fn lifted(pins: &[Pin], markers: &[Marker], selected: Option<usize>, hovered: Option<usize>) -> [Option<usize>; 2] {
    let hovered = hovered.filter(|&pin| {
        let y = pins[pin].at.y;
        // The stable Y sort keeps pin indices ascending on ties.
        Some(pin) != selected
            && markers.binary_search_by(|m| m.at.y.total_cmp(&y).then(m.pin.cmp(&pin))).is_ok_and(|i| markers[i].count == 1)
    });
    [selected, hovered]
}

/// The topmost marker under `pixel`: a lifted pin, then a group's disc or a pin's head.
pub fn hit(
    markers: &[Marker],
    lifted: impl IntoIterator<Item = (usize, Point, f64)>,
    camera: &Camera,
    size: Pixel,
    pixel: Pixel,
) -> Option<Marker> {
    let on_head = |at, scale| on_head(camera.to_view(at, size), scale, pixel);
    if let Some((pin, at, _)) = lifted.into_iter().find(|&(_, at, scale)| on_head(at, scale)) {
        return Some(Marker { at, pin, count: 1, found: false });
    }
    markers.iter().rev().copied().find(|marker| {
        if marker.count > 1 {
            let (x, y) = camera.to_view(marker.at, size);
            (x - pixel.0).hypot(y - pixel.1) <= GROUP_RADIUS + SLOP
        } else {
            on_head(marker.at, 1.)
        }
    })
}

/// Whether `pixel` is on the head of a marker `scale` times its size with its tip on `tip`.
pub fn on_head(tip: Pixel, scale: f64, pixel: Pixel) -> bool {
    (tip.0 - pixel.0).hypot(tip.1 - HEAD_ABOVE * scale - pixel.1) <= HEAD_RADIUS * scale + SLOP
}

#[cfg(test)]
pub(super) fn pin(x: f64, y: f64) -> Pin {
    Pin {
        id: String::new(),
        at: Point { x, y },
        name: String::new(),
        description: String::new(),
        group: (0, 0),
        image: None,
        video: None,
        position: None,
        level: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn near_pins_share_a_marker_until_the_view_is_close() {
        let pins = [pin(0.5, 0.5), pin(0.501, 0.5), pin(0.9, 0.1), pin(0.502, 0.5)];
        let cells = Grouping::Cells(1024.);
        let far = markers(&pins, |_| true, |_| false, cells);
        let counts: Vec<_> = far.iter().map(|marker| (marker.pin, marker.count)).collect();
        assert_eq!(counts, [(2, 1), (0, 3)]);
        assert_eq!(lifted(&pins, &far, Some(1), Some(0)), [Some(1), None]);
        assert_eq!(lifted(&pins, &far, Some(2), Some(2)), [Some(2), None]);
        assert!((far[1].at.x - 0.501).abs() < 1e-12);
        assert_eq!(markers(&pins, |_| true, |_| false, Grouping::Cells(1024. * 256.)).len(), 4);
        assert_eq!(markers(&pins, |_| true, |_| false, Grouping::Apart).len(), 4);
        assert_eq!(markers(&pins, |index| pins[index].at.x > 0.8, |_| false, cells).len(), 1);
    }

    #[test]
    fn only_grouped_markers_change_keys_across_zoom_steps() {
        let apart = Grouping::at(256., false, 4096.);
        assert_eq!(apart, Grouping::at(2048., false, 4096.));
        assert_eq!(apart, Grouping::at(2048., true, 2048.));
        assert_eq!(apart, Grouping::at(8192., true, 4096.));
        assert_eq!(Grouping::at(2050., true, 4096.), Grouping::Cells(2048.));
        assert_ne!(Grouping::at(1024., true, 4096.), Grouping::at(2048., true, 4096.));
    }

    #[test]
    fn ungrouped_pins_keep_equal_height_order_and_individual_progress() {
        let pins: Vec<_> = (0..5000).map(|_| pin(0.5, 0.5)).collect();
        let points = markers(&pins, |i| i != 1, |i| i % 2 == 0, Grouping::Apart);
        assert_eq!(points.len(), 4999);
        assert_eq!(lifted(&pins, &points, Some(1), Some(4999)), [Some(1), Some(4999)]);
        assert_eq!(lifted(&pins, &points, None, Some(1)), [None, None]);
        for (i, marker) in (0..5000).filter(|i| *i != 1).zip(&points) {
            assert_eq!((marker.pin, marker.count, marker.found), (i, 1, i % 2 == 0));
        }
    }

    #[test]
    fn a_group_is_found_only_when_all_its_pins_are() {
        let pins = [pin(0.5, 0.5), pin(0.501, 0.5), pin(0.9, 0.1)];
        let found = |all: bool| move |index: usize| all || index == 0;
        let group =
            |all| markers(&pins, |_| true, found(all), Grouping::Cells(1024.)).into_iter().find(|marker| marker.count == 2).unwrap();
        assert!(!group(false).found, "one of its two pins is not found");
        assert!(group(true).found);
    }

    #[test]
    fn the_cursor_finds_the_marker_under_it() {
        let pins = [pin(0.5, 0.5), pin(0.6, 0.5)];
        let (camera, size) = (Camera::new(Point { x: 0.5, y: 0.5 }, 1000., 0.), (400., 400.));
        let markers = markers(&pins, |_| true, |_| false, Grouping::Cells(camera.span));
        // The second pin's tip is at (300, 200), its head 19.5 px above.
        assert_eq!(hit(&markers, [], &camera, size, (303., 182.)).map(|marker| marker.pin), Some(1));
        assert!(hit(&markers, [], &camera, size, (300., 215.)).is_none());
        assert!(hit(&markers, [], &camera, size, (250., 200.)).is_none());
        // The selected pin is drawn over its neighbour, so it takes the click.
        assert_eq!(hit(&markers, [(7, pins[1].at, 1.35)], &camera, size, (303., 182.)).map(|marker| marker.pin), Some(7));
    }
}
