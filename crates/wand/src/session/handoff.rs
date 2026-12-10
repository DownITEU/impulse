//! Wand's own token, read from its localStorage store and used as it is: never refreshed or revoked here.

use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, anyhow};
use model::{Failure, FailureKind};
use serde_json::Value;

use super::{CLIENT_ID, Session};
use crate::{
    store,
    texts::{NOT_INSTALLED, SIGNED_OUT, text},
};

/// Wand's newest unexpired token from an in-memory snapshot of its localStorage leveldb (blocking).
pub(super) fn read() -> Result<Session> {
    let found: Vec<_> = store::global_stores()?.iter().filter_map(token).collect();
    if found.is_empty() && !store::has_profile() {
        let missing = Failure::new(FailureKind::SignedOut).saying(text(NOT_INSTALLED));
        return Err(anyhow!("Wand has no profile on this PC").context(missing));
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs_f64();
    newest(found, now)
}

pub(super) fn signed_out() -> Failure {
    Failure::new(FailureKind::SignedOut).saying(text(SIGNED_OUT))
}

fn newest(found: Vec<(f64, String)>, now: f64) -> Result<Session> {
    let (expires_at, access_token) =
        found.into_iter().max_by(|a, b| a.0.total_cmp(&b.0)).context("Wand session not found").context(signed_out())?;
    if expires_at <= now {
        return Err(anyhow!("Wand session expired").context(signed_out()));
    }
    // Used to its end: a refused one is read again.
    let expires_at = expires_at as u64;
    Ok(Session { access_token, expires_at, refresh_at: expires_at, client: CLIENT_ID.to_owned(), ..Session::default() })
}

fn token(store: &Value) -> Option<(f64, String)> {
    let token = &store["token"];
    token["expiresAt"].as_f64().zip(token["accessToken"].as_str()).map(|(at, t)| (at, t.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_newest_expiry_and_never_refreshes_it() {
        let found = vec![(100.0, "old".to_owned()), (300.0, "new".to_owned()), (200.0, "mid".to_owned())];
        let session = newest(found, 50.0).unwrap();
        assert_eq!((session.access_token.as_str(), session.expires_at, session.refresh_at), ("new", 300, 300));
        assert_eq!((session.refresh_token, session.client.as_str()), (None, CLIENT_ID));
    }

    #[test]
    fn rejects_expired_and_missing() {
        let expired = Failure::from(newest(vec![(100.0, "old".to_owned())], 100.0).unwrap_err());
        assert_eq!((expired.kind, expired.detail.as_str()), (FailureKind::SignedOut, "SignedOut: Wand session expired"));
        let missing = Failure::from(newest(vec![], 0.0).unwrap_err());
        assert_eq!((missing.kind, missing.detail.as_str()), (FailureKind::SignedOut, "SignedOut: Wand session not found"));
    }
}
