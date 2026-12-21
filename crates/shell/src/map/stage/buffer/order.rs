//! A changed pin stays between the same neighbours as in the hit-test order.

use std::{ops::Range, slice};

use gpui_kit::{SpriteBuffer, SpriteCamera, SpriteInstance};

use super::{Frame, HashMap, Place, Sprite, TIP};

// Bound draw calls when a bulk edit changes scattered pins.
const MAX_CUTS: usize = 32;

pub(super) struct Layer {
    pub range: Range<usize>,
    pub places: Vec<Place>,
    index: HashMap<Place, usize>,
    edits: Vec<Place>,
    // Insert edits up to this length before the given absolute stream position.
    cuts: Vec<(usize, usize)>,
    visible: usize,
}

impl Layer {
    pub fn new(start: usize, places: impl Iterator<Item = Place>) -> Self {
        let places: Vec<_> = places.collect();
        let index = places.iter().cloned().enumerate().map(|(i, place)| (place, start + i)).collect();
        Self { range: start..start + places.len(), places, index, edits: Vec::new(), cuts: Vec::new(), visible: 0 }
    }

    pub fn retained(&self) -> bool {
        self.cuts.len() <= MAX_CUTS
    }

    pub fn reconcile<T>(
        &mut self,
        buffer: &mut SpriteBuffer,
        current: impl Iterator<Item = (Place, T)>,
        mut same: impl FnMut(T, &SpriteInstance) -> bool,
    ) {
        self.visible = 0;
        self.edits.clear();
        self.cuts.clear();
        let mut next = self.range.start;
        for (place, item) in current {
            let held = self.index.get(&place).copied().filter(|&i| i >= next && same(item, &buffer.instances()[i]));
            let Some(i) = held else {
                self.edits.push(place);
                match self.cuts.last_mut() {
                    Some((at, end)) if *at == next => *end += 1,
                    _ => self.cuts.push((next, self.edits.len())),
                }
                continue;
            };
            for skipped in next..i {
                buffer.set_visible(skipped, false);
            }
            buffer.set_visible(i, true);
            self.visible += 1;
            next = i + 1;
        }
        for skipped in next..self.range.end {
            buffer.set_visible(skipped, false);
        }
    }

    pub(super) fn runs(&self, range: Range<usize>, mut transient: [Option<usize>; 2], mut draw: impl FnMut(Range<usize>, &[Place])) {
        transient.sort_unstable();
        let mut transient = transient.into_iter().flatten().peekable();
        let (mut start, mut edit) = (range.start, 0);
        for &(at, end) in self.cuts.iter().chain(&[(self.range.end, self.edits.len())]) {
            // An edit can be anchored before a long run of masked points outside the camera band.
            let cut = at.clamp(range.start, range.end);
            while let Some(i) = transient.next_if(|&i| i < cut) {
                if i >= start {
                    draw(start..i, slice::from_ref(&self.places[i - self.range.start]));
                    start = i + 1;
                }
            }
            let mut edits = &self.edits[edit..end];
            // Only built-ins have a Y band. Found changes keep their original positions.
            if range != self.range {
                let first = edits.partition_point(|p| self.index[p] < range.start);
                let last = edits.partition_point(|p| self.index[p] < range.end);
                edits = &edits[first..last];
            }
            draw(start..cut, edits);
            (start, edit) = (cut, end);
        }
    }

    pub fn paint(
        &self,
        buffer: &mut SpriteBuffer,
        frame: &mut Frame,
        range: Range<usize>,
        hidden: [Option<Place>; 2],
        transient: [Option<Place>; 2],
        mut sprite: impl FnMut(&Place) -> Option<Sprite>,
    ) {
        let skipped = |place: &Place| hidden.iter().flatten().any(|other| other == place);
        let index = |place: &Place| self.index.get(place).copied();
        let camera = SpriteCamera {
            center: [frame.camera.center.x as f32, frame.camera.center.y as f32],
            axis: frame.camera.axis(),
            anchor: [TIP.0 as f32, TIP.1 as f32],
            hidden: hidden.each_ref().map(|p| p.as_ref().and_then(index).map(|i| i as u32)),
        };
        let transient = transient.each_ref().map(|p| p.as_ref().filter(|p| !skipped(p)).and_then(index).filter(|&i| buffer.is_visible(i)));
        self.runs(range, transient, |span, edits| {
            if !span.is_empty()
                && self.visible != 0
                && (frame.declined || !frame.window.paint_sprite_buffer(frame.bounds, camera, buffer, span.clone()))
            {
                frame.declined = true;
                let places = span.filter(|&i| buffer.is_visible(i)).map(|i| &self.places[i - self.range.start]);
                frame.window.paint_ordered_sprites(places.filter(|p| !skipped(p)).filter_map(&mut sprite));
            }
            if !edits.is_empty() {
                frame.window.paint_ordered_sprites(edits.iter().filter(|p| !skipped(p)).filter_map(&mut sprite));
            }
        });
    }
}
