use std::sync::atomic::{AtomicBool, Ordering};

use model::{Failure, FailureKind};

use super::started;

#[tokio::test]
async fn a_retired_request_cannot_commit_a_pending_move() {
    let (session, mut fake, _events) = started().await;
    let active = AtomicBool::new(true);
    let valid = || active.load(Ordering::SeqCst);
    let service = async {
        for _ in 0..3 {
            fake.take_value(&[], 0).await;
            active.store(false, Ordering::SeqCst);
        }
    };
    let (moved, ()) = tokio::join!(session.teleport([1., 2., 3.], &valid), service);
    assert_eq!(Failure::from(moved.unwrap_err()).kind, FailureKind::Refused);
    assert!(session.teleport([1., 2., 3.], &valid).await.is_err());
    let (position, _) = tokio::join!(session.position(), fake.take_value(&[("wm_coord_x", 4.), ("wm_coord_get", 1.)], 1));
    assert_eq!(position.unwrap()[0], 4.);
}

#[tokio::test]
async fn teleport_sets_the_axes_then_asks_the_trainer_to_move() {
    let (session, mut fake, _events) = started().await;
    let service = async {
        let mut sent = Vec::new();
        for _ in 0..3 {
            sent.push(fake.take_value(&[], 0).await);
        }
        sent.push(fake.take_value(&[("wm_coord_set", 1.)], 1).await);
        sent
    };
    let (moved, sent) = tokio::join!(session.teleport([7., 8., 9.], &|| true), service);
    moved.unwrap();
    let sent: Vec<_> = sent.iter().map(|(name, value)| (name.as_str(), *value)).collect();
    assert_eq!(sent, [("wm_coord_x", 7.), ("wm_coord_y", 8.), ("wm_coord_z", 9.), ("wm_coord_set", -1.)]);
    let service = async {
        for verdict in [0, 2, 0] {
            fake.take_value(&[], verdict).await;
        }
    };
    let (moved, ()) = tokio::join!(session.teleport([7., 8., 9.], &|| true), service);
    let failure = Failure::from(moved.unwrap_err());
    assert_eq!(failure.kind, FailureKind::Refused);
    assert!(failure.detail.contains("refused"));
}
