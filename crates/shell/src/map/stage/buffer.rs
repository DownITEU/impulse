//! The unclustered projection owns its instance buffer, including on the minimap.

use std::{ops::Range, rc::Rc, sync::Arc};

use gpui_kit::{App, DevicePixels, RenderImage, SpriteBuffer, SpriteCamera, SpriteInstance, Window, size};
use model::Map;

use super::{
    HashMap, MarkerPalette, Stage,
    camera::{Camera, Pixel},
    marker::{appearance, corner},
    pins::{Grouping, Marker},
};
use crate::map::markers::{GroupIcon, Look, SIZE, TIP};

pub(super) struct Projection {
    pub grouping: Grouping,
    pub markers: Rc<Vec<Marker>>,
    raster: Option<Raster>,
}

struct Raster {
    device: f32,
    palette: MarkerPalette,
    // None after a declined upload: don't retry every frame of a drag.
    batch: Option<Batch>,
}

struct Batch {
    buffer: SpriteBuffer,
    pending: Vec<Slot>,
}

struct Slot {
    id: u32,
    left: f64,
    right: f64,
    // Indices in the Y-sorted projection. Released as soon as the image is final.
    indices: Vec<usize>,
}

impl Projection {
    pub(super) fn new(grouping: Grouping, markers: Rc<Vec<Marker>>) -> Self {
        Self { grouping, markers, raster: None }
    }

    fn raster(&mut self, map: &Map, palette: MarkerPalette, device: f32) -> &mut Raster {
        if self.raster.as_ref().is_some_and(|r| r.device != device || r.palette != palette) {
            self.raster = None;
        }
        self.raster.get_or_insert_with(|| Raster { device, palette, batch: Batch::new(&self.markers, map, device) })
    }
}

impl Batch {
    fn new(markers: &[Marker], map: &Map, device: f32) -> Option<Self> {
        let mut slots = HashMap::default();
        let mut pending = Vec::new();
        let mut points = Vec::with_capacity(markers.len());
        for (index, marker) in markers.iter().enumerate() {
            let key = appearance(map, marker.pin, marker.found, Look::Plain);
            let x = marker.at.x;
            let slot = *slots.entry(key).or_insert_with(|| {
                let slot = pending.len();
                pending.push(Slot { id: slot as u32, left: x, right: x, indices: Vec::new() });
                slot
            });
            let cell = &mut pending[slot];
            cell.indices.push(index);
            cell.left = cell.left.min(x);
            cell.right = cell.right.max(x);
            points.push(SpriteInstance { position: [x as f32, marker.at.y as f32], slot: cell.id, id: marker.pin as u32 });
        }
        let (w, h) = Look::Plain.pixels(device);
        let buffer = SpriteBuffer::new(points, size(DevicePixels(w as i32), DevicePixels(h as i32)), pending.len())?;
        Some(Self { buffer, pending })
    }

    /// The Y band stays contiguous under rotation. Only unresolved styles need an exact visibility test.
    fn fill(
        &mut self,
        markers: &[Marker],
        camera: Camera,
        area: Pixel,
        device: f32,
        mut image: impl FnMut(Marker) -> Option<(Arc<RenderImage>, bool)>,
    ) -> Option<Range<usize>> {
        // One extra device pixel per edge covers differences between CPU f64 and shader f32 rounding.
        let pad = 2. / f64::from(device);
        let area = (area.0 + pad, area.1 + pad);
        let (dx, dy) = camera.reach((area.0 + SIZE.0 * 2., area.1 + SIZE.1 * 2.));
        let start = markers.partition_point(|m| m.at.y < camera.center.y - dy);
        let end = markers.partition_point(|m| m.at.y <= camera.center.y + dy);
        if start == end {
            return Some(start..end);
        }
        let mut valid = true;
        self.pending.retain(|slot| {
            if slot.left > camera.center.x + dx || slot.right < camera.center.x - dx {
                return true;
            }
            let first = slot.indices.partition_point(|&i| i < start);
            let visible = slot.indices[first..].iter().take_while(|&&i| i < end).map(|&i| markers[i]).find(|m| {
                (m.at.x - camera.center.x).abs() <= dx && corner(camera.to_view(m.at, area), Look::Plain, area, device).is_some()
            });
            let Some(m) = visible else { return true };
            let Some((image, loading)) = image(m) else { return false };
            valid &= self.buffer.set_image(slot.id, image);
            loading
        });
        valid.then_some(start..end)
    }
}

impl Stage {
    pub(super) fn buffered(
        &mut self,
        map: &Map,
        camera: Camera,
        palette: MarkerPalette,
        lifted: [Option<usize>; 2],
        window: &mut Window,
        cx: &App,
    ) -> bool {
        let (area, device) = (self.size(), window.scale_factor());
        let Some(projection) = &mut self.shown.markers else { return false };
        // Bound the stream to 1 MiB. At extreme zoom keep f64 for subpixel precision.
        if projection.grouping != Grouping::Apart
            || !(256..=65_536).contains(&projection.markers.len())
            || camera.span * f64::from(device) > 2_097_152.
        {
            return false;
        }
        let markers = projection.markers.clone();
        let raster = projection.raster(map, palette, device);
        let Some(batch) = &mut raster.batch else { return false };
        let board = self.board.read(cx);
        let range = batch.fill(&markers, camera, area, device, |m| {
            let (style, face) = appearance(map, m.pin, m.found, Look::Plain);
            let icon = board.icon(face.as_ref(), cx);
            let image = self.images.marker(style, icon, device, palette, cx)?;
            Some((image, matches!(icon, GroupIcon::Pending)))
        });
        let view = SpriteCamera {
            center: [camera.center.x as f32, camera.center.y as f32],
            axis: camera.axis(),
            anchor: [TIP.0 as f32, TIP.1 as f32],
            hidden: lifted.map(|pin| pin.map(|i| i as u32)),
        };
        if range.is_some_and(|range| window.paint_sprite_buffer(self.bounds, view, &mut batch.buffer, range)) {
            return true;
        }
        raster.batch = None;
        false
    }
}

#[cfg(test)]
mod tests {
    use super::super::pins::{markers, pin};
    use super::*;
    use image::{Frame, RgbaImage};
    use model::{Category, Group, Level, Point};

    fn image() -> Arc<RenderImage> {
        Arc::new(RenderImage::new([Frame::new(RgbaImage::new(26, 38))]))
    }

    fn map(count: usize) -> Map {
        let groups = (0..2).map(|i| Group { id: i.to_string(), name: String::new(), icon: None }).collect();
        Map {
            categories: vec![Category { id: String::new(), name: String::new(), color: 0, shown: true, groups }],
            pins: (0..count).map(|_| pin(0.5, 0.5)).collect(),
            tile_sets: vec![],
            background: 0,
            regions: vec![],
            labels: vec![],
            frame: None,
            teleport: false,
            unfinished: false,
        }
    }

    #[test]
    fn movement_keeps_the_stream_and_resolves_only_newly_visible_styles() {
        let mut map = map(5000);
        map.pins[0].at.y = 0.9;
        map.pins[0].level = Some(Level::Above);
        map.pins[1].at.y = 0.49;
        map.pins[1].group.1 = 1;
        let markers = markers(&map.pins, |_| true, |i| i == 2, Grouping::Apart);
        let area = (600., 400.);
        let mut batch = Batch::new(&markers, &map, 1.).unwrap();
        let stream = batch.buffer.instances().as_ptr();
        assert_eq!(batch.buffer.instances().len(), 5000);
        assert_eq!(batch.buffer.instances()[0].id, 1);
        assert_eq!(batch.buffer.instances()[4999].id, 0);
        let mut built = Vec::new();
        for step in 0..20 {
            let camera = Camera::new(Point { x: 0.5, y: 0.5 }, 2000. + step as f64, step as f64 * 0.1);
            let range = batch.fill(&markers, camera, area, 1., |m| {
                built.push(m.pin);
                Some((image(), false))
            });
            assert_eq!(range, Some(0..4999));
        }
        assert_eq!(built, [1, 2]);
        let camera = Camera::new(map.pins[0].at, 2000., 0.4);
        let range = batch.fill(&markers, camera, area, 1., |m| {
            assert_eq!(m.pin, 0);
            Some((image(), true))
        });
        assert_eq!(range, Some(4999..5000));
        assert_eq!(batch.pending.len(), 1);
        let ready = image();
        assert!(batch.fill(&markers, camera, area, 1., |_| Some((ready.clone(), false))).is_some());
        assert!(batch.pending.is_empty());
        assert_eq!(batch.buffer.images()[2].as_ref().unwrap().id, ready.id);
        assert_eq!(batch.buffer.instances().as_ptr(), stream);
    }

    #[test]
    fn offscreen_styles_wait_and_a_bad_icon_leaves_only_its_own_cell_empty() {
        let mut map = map(3);
        map.pins[0].at.x = 0.9;
        map.pins[0].level = Some(Level::Below);
        let markers = markers(&map.pins, |_| true, |i| i == 2, Grouping::Apart);
        let mut batch = Batch::new(&markers, &map, 1.).unwrap();
        let area = (600., 400.);
        let mut camera = Camera::new(Point { x: 0.5, y: 0.1 }, 2000., 0.);
        assert_eq!(batch.fill(&markers, camera, area, 1., |_| unreachable!()), Some(0..0));
        camera.center.y = 0.5;
        let range = batch.fill(&markers, camera, area, 1., |m| {
            assert_ne!(m.pin, 0);
            m.found.then(|| (image(), false))
        });
        assert_eq!(range, Some(0..3));
        assert_eq!(batch.pending.len(), 1);
        assert_eq!(batch.pending[0].id, 0);
        assert!(batch.buffer.images()[1].is_none());
        assert!(batch.buffer.images()[2].is_some());
    }

    #[test]
    fn a_declined_projection_retries_only_on_raster_changes() {
        let map = map(1);
        let markers = markers(&map.pins, |_| true, |_| false, Grouping::Apart);
        let mut held = Projection::new(Grouping::Apart, Rc::new(markers));
        let palette = MarkerPalette { dark: 0, light: 1, accent: 2 };
        held.raster(&map, palette, 1.).batch = None;
        assert!(held.raster(&map, palette, 1.).batch.is_none());
        let scaled = held.raster(&map, palette, 1.5);
        assert_eq!(scaled.batch.as_ref().unwrap().buffer.cell_size().width.0, 39);
        scaled.batch = None;
        assert!(held.raster(&map, MarkerPalette { accent: 3, ..palette }, 1.5).batch.is_some());
    }
}
