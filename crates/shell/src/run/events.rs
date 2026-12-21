//! The game can exit before a trainer closes its stream, or a trainer can leave a running game.

use futures::{FutureExt, StreamExt, select_biased, stream::BoxStream};
use model::{Event, Failure};

pub(super) async fn watch(
    mut events: BoxStream<'static, Event>,
    exited: impl Future<Output = ()>,
    mut report: impl FnMut(String, f64),
) -> Option<Failure> {
    let exited = exited.fuse();
    futures::pin_mut!(exited);
    loop {
        // A queued terminal failure still belongs to this trainer if both woke at once.
        let event = select_biased! {
            event = events.next().fuse() => event,
            () = exited => return None,
        };
        match event {
            Some(Event::Log(text)) => log::info!("trainer: {text}"),
            Some(Event::Status(text)) => log::debug!("trainer status: {text}"),
            Some(Event::Value { key, value }) => report(key, value),
            Some(Event::Failed(failure)) => return Some(failure),
            None => return None,
        }
    }
}

/// Always finish cleanup. Once the game has exited, its mods cannot be left on.
pub(super) async fn stop(cleanup: impl Future<Output = Result<(), Failure>>, exited: impl FnOnce() -> bool) -> Result<(), Failure> {
    match cleanup.await {
        Err(error) if exited() => {
            log::warn!("trainer cleanup after game exit: {error}");
            Ok(())
        }
        result => result,
    }
}

#[cfg(test)]
mod tests {
    use futures::{executor::block_on, future, stream};
    use model::FailureKind;

    use super::*;

    #[test]
    fn game_exit_does_not_cancel_a_stop_or_warn_about_leftover_mods() {
        let (done, waiting) = futures::channel::oneshot::channel();
        let cleanup = stop(async { waiting.await.unwrap() }, || true);
        futures::pin_mut!(cleanup);
        assert!(cleanup.as_mut().now_or_never().is_none());
        done.send(Err(Failure::new(FailureKind::TrainerFailed))).unwrap();
        assert!(block_on(cleanup).is_ok());
    }

    #[test]
    fn a_stop_failure_matters_while_the_game_is_running() {
        let failed = future::ready(Err(Failure::new(FailureKind::TrainerFailed)));
        assert_eq!(block_on(stop(failed, || false)).unwrap_err().kind, FailureKind::TrainerFailed);
    }

    #[test]
    fn game_exit_does_not_wait_for_a_silent_trainer() {
        let end = block_on(watch(stream::pending().boxed(), future::ready(()), |_, _| unreachable!()));
        assert!(end.is_none());
    }

    #[test]
    fn a_trainer_can_leave_before_the_game() {
        let end = block_on(watch(stream::empty().boxed(), future::pending(), |_, _| unreachable!()));
        assert!(end.is_none());
    }

    #[test]
    fn one_trainer_can_fail_and_rejoin_before_the_shared_exit() {
        let (signal, exit) = futures::channel::oneshot::channel();
        let exit = exit.map(drop).shared();
        let failed = Event::Failed(Failure::new(FailureKind::TrainerFailed));
        let first = watch(stream::iter([failed]).boxed(), exit.clone(), |_, _| unreachable!());
        let second = watch(stream::pending().boxed(), exit.clone(), |_, _| unreachable!());
        futures::pin_mut!(second);
        assert!(second.as_mut().now_or_never().is_none());
        assert_eq!(block_on(first).unwrap().kind, FailureKind::TrainerFailed);
        assert!(second.as_mut().now_or_never().is_none());
        let again = watch(stream::pending().boxed(), exit, |_, _| unreachable!());
        signal.send(()).unwrap();
        let (second, again) = block_on(futures::future::join(second, again));
        assert!(second.is_none() && again.is_none());
    }

    #[test]
    fn queued_reports_and_failure_survive_simultaneous_exit() {
        let events = [Event::Value { key: "a".into(), value: 2. }, Event::Failed(Failure::new(FailureKind::TrainerFailed))];
        let mut seen = Vec::new();
        let end = block_on(watch(stream::iter(events).boxed(), future::ready(()), |key, value| seen.push((key, value))));
        assert_eq!(seen, [("a".to_string(), 2.)]);
        assert_eq!(end.unwrap().kind, FailureKind::TrainerFailed);
    }
}
