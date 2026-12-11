//! The minimap's side of `Maps`: whether it and the Nearby toast are wanted, the live run it follows, its zoom.

use gpui_kit::Context;

use super::{LiveRun, Maps};

impl Maps {
    /// The live map follows the live run while the minimap, the nearby toast or the tracking strip is wanted.
    pub fn set_wanted(&mut self, minimap: bool, nearby: bool, tracking: bool, cx: &mut Context<Self>) {
        self.wanted = minimap || nearby || tracking;
        self.live_map.update(cx, |live, cx| live.set_nearby(nearby, cx));
        self.follow_minimap(cx);
    }

    /// The minimap's zoom: closer for more `levels`, further for fewer. With no live map there is nothing to zoom.
    pub fn zoom_minimap(&self, levels: f64, cx: &mut Context<Self>) {
        if self.live_map.read(cx).ready(cx) {
            self.live_map.update(cx, |live, cx| live.zoom_by(levels, cx));
        }
    }

    /// Only a trainer that can place the player has a run to follow.
    pub(super) fn follow_minimap(&mut self, cx: &mut Context<Self>) {
        let live = self.runs.read(cx).live_run().filter(|(_, run)| self.wanted && run.tracker.is_some());
        let run = live.and_then(|(game, run)| {
            let offers = self.library.read(cx).game(game)?.maps().to_vec();
            Some(LiveRun { offers, run: run.clone() })
        });
        self.live_map.update(cx, |live, cx| live.set_run(run, cx));
    }
}
