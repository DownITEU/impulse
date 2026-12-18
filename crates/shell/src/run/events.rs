//! What a live run's trainer tells by itself: its log, the game's values, why it failed.

use futures::{StreamExt, stream::BoxStream};
use gpui_kit::{AsyncApp, WeakEntity};
use model::{Event, Failure};

use super::Readout;

/// Until the session ends; why it failed, if it says. The trainer's own values go to the run's `readout`.
pub(super) async fn watch(
    mut events: BoxStream<'static, Event>,
    readout: Option<WeakEntity<Readout>>,
    cx: &mut AsyncApp,
) -> Option<Failure> {
    let mut failed = None;
    while let Some(event) = events.next().await {
        match event {
            Event::Log(text) => log::info!("trainer: {text}"),
            Event::Status(text) => log::debug!("trainer status: {text}"),
            Event::Value { key, value } => {
                if let Some(readout) = &readout {
                    readout.update(cx, |readout, cx| readout.reported(key, value, cx)).ok();
                }
            }
            Event::Failed(failure) => failed = Some(failure),
        }
    }
    failed
}
