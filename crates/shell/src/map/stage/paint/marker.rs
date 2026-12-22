//! Pin sprites at their native resolution, anchored by the tip.

use std::sync::Arc;

use client::map::state::{Face, UserPin};
use gpui_kit::{App, Pixels, Point, RenderImage, Window, point, px};
use model::Map;

use crate::map::{
    board::{Board, Marks},
    markers::{Images, Look, Marker, MarkerPalette, TIP},
    stage::{Stage, camera::Pixel},
};

pub(super) type Sprite = (Point<Pixels>, Arc<RenderImage>);

pub(super) struct Sprites<'a> {
    board: &'a Board,
    images: &'a mut Images,
    origin: Point<Pixels>,
    area: Pixel,
    device: f32,
    palette: MarkerPalette,
    cx: &'a App,
}

impl Stage {
    pub(super) fn sprites<'a>(&'a mut self, palette: MarkerPalette, window: &Window, cx: &'a App) -> Sprites<'a> {
        Sprites {
            board: self.board.read(cx),
            area: self.size(),
            images: &mut self.images,
            origin: self.bounds.origin,
            device: window.scale_factor(),
            palette,
            cx,
        }
    }
}

impl Sprites<'_> {
    pub(super) fn pin(&mut self, map: &Map, index: usize, tip: Pixel, found: bool, look: Look) -> Option<Sprite> {
        let corner = corner(tip, look, self.area, self.device)?;
        let (marker, face) = appearance(map, index, found, look);
        self.marker(marker, face.as_ref(), corner)
    }

    pub(super) fn mark(&mut self, marks: &Marks, mark: &UserPin, tip: Pixel, look: Look) -> Option<Sprite> {
        let corner = corner(tip, look, self.area, self.device)?;
        let (fill, face, found) = marks.appearance(mark);
        self.marker(Marker { fill, look, found, level: None }, face, corner)
    }

    fn marker(&mut self, marker: Marker, face: Option<&Face>, corner: Point<Pixels>) -> Option<Sprite> {
        let icon = self.board.icon(face, self.cx);
        let image = self.images.marker(marker, icon, self.device, self.palette, self.cx)?;
        Some((self.origin + corner, image))
    }
}

pub(super) fn appearance(map: &Map, index: usize, found: bool, look: Look) -> (Marker, Option<Face>) {
    let pin = &map.pins[index];
    let category = &map.categories[pin.group.0];
    let face = category.groups.get(pin.group.1).and_then(|group| group.icon.as_ref()).map(|_| Face::Map(pin.group));
    (Marker { fill: category.color, look, found, level: pin.level }, face)
}

/// Cull the snapped raster, not just its tip, before asking for artwork.
pub(super) fn corner(tip: Pixel, look: Look, area: Pixel, device: f32) -> Option<Point<Pixels>> {
    let (width, height) = look.pixels(device);
    let (scale, device) = (look.scale(), f64::from(device));
    let x = ((tip.0 - TIP.0 * scale) * device).round();
    let y = ((tip.1 - TIP.1 * scale) * device).round();
    if x + f64::from(width) <= 0. || y + f64::from(height) <= 0. || x >= area.0 * device || y >= area.1 * device {
        return None;
    }
    Some(point(px((x / device) as f32), px((y / device) as f32)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_visible_part_of_a_larger_pin_needs_artwork() {
        let area = (600., 400.);
        for device in [1., 1.25, 2.] {
            let shows = |at, look| corner(at, look, area, device).is_some();
            assert!(!shows((100., -10.), Look::Plain));
            assert!(!shows((-20., 100.), Look::Selected));
            assert!(!shows((-15., 100.), Look::Plain));
            assert!(shows((-15., 100.), Look::Selected));
            assert!(shows((100., 448.), Look::Selected));
            assert!(!shows((100., 448.), Look::Hovered));
        }
    }
}
