//! The user's own pins on the stage: their order, look and drawing over the map's.

use std::rc::Rc;

use client::map::state::UserPin;
use gpui_kit::App;
use model::Point;

use super::buffer::{Batch, Frame};
use crate::map::{
    board::{Marks, plane},
    markers::Look,
    stage::{
        Stage,
        camera::{Camera, Pixel},
        input::{Grip, Moving},
    },
};

impl Stage {
    pub(super) fn paint_marks(
        &mut self,
        marks: &Marks,
        open: Option<&Rc<str>>,
        moving: Option<&Held>,
        batch: Option<&mut Batch>,
        frame: &mut Frame,
        cx: &App,
    ) {
        let board = self.board.read(cx);
        let (camera, area) = (frame.camera, frame.area);
        let hovered = self.shown.hovered_mark.clone();
        let mut sprites = self.sprites(frame.palette, frame.window, cx);
        let mut sprite = |mark: &UserPin| {
            let tip = camera.to_view(drawn_at(mark, moving), area);
            let look = Look::of(&mark.id, open, hovered.as_ref());
            sprites.mark(marks, mark, tip, look)
        };
        if let Some(batch) = batch.filter(|b| b.retains_marks()) {
            let transient = [hovered.clone(), moving.map(|m| m.0.clone())];
            batch.draw_marks(frame, open.cloned(), transient, |id| sprite(board.saved.pin(id)?));
            if let Some(pin) = open.and_then(|id| board.saved.pin(id)) {
                frame.window.paint_ordered_sprites(sprite(pin));
            }
        } else {
            frame.window.paint_ordered_sprites(marks.order(open.map(AsRef::as_ref)).filter_map(sprite));
        }
    }

    /// The user's pin on its way, and where it is now.
    pub(in crate::map::stage) fn moving(&self, camera: &Camera) -> Option<Held> {
        let Grip::Pin(moving) = &self.drag.as_ref()?.grip else { return None };
        Some((moving.id.clone(), camera.to_plane(self.tip(moving), self.size())))
    }

    pub(in crate::map::stage) fn tip(&self, moving: &Moving) -> Pixel {
        let cursor = self.pixel(moving.cursor);
        (cursor.0 + moving.grab.0, cursor.1 + moving.grab.1)
    }
}

pub(in crate::map::stage) type Held = (Rc<str>, Point);

/// Where `mark` is drawn: under the cursor while it moves.
pub(in crate::map::stage) fn drawn_at(mark: &UserPin, moving: Option<&Held>) -> Point {
    match moving {
        Some((id, at)) if *id == mark.id => *at,
        _ => plane(mark.at),
    }
}

#[cfg(test)]
mod tests {
    use super::{super::off_stage, *};

    #[test]
    fn a_drag_can_bring_a_culled_mark_back_and_a_selected_head_can_straddle_the_edge() {
        let area = (600., 400.);
        let mark = UserPin { id: "a".into(), at: (-500., 20.), ..Default::default() };
        let moving = (mark.id.clone(), Point { x: 100., y: 448. });
        assert!(off_stage(mark.at, area));
        let tip = drawn_at(&mark, Some(&moving));
        assert!(!off_stage((tip.x, tip.y), area));
        assert!(off_stage((tip.x, 460.), area));
    }
}
