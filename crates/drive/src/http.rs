use std::time::Duration;

use fetch::Proxied;
use model::{Failure, FailureKind};
use serde_json::Value;
use ureq::{Agent, Body, config::ConfigBuilder, http::Response, typestate::AgentScope};

/// The most a reply may weigh.
const MAX_BODY: u64 = 64 << 20;
/// A server that stalls ends the call; a slow one that keeps sending is waited for.
const STALL: Duration = Duration::from_secs(30);

pub(crate) type Answer = Response<Body>;

/// Through the same proxy as `fetch`.
static AGENT: Proxied = Proxied::new(config);

fn config() -> ConfigBuilder<AgentScope> {
    Agent::config_builder()
        .http_status_as_error(false)
        // Never followed: the sign-in's token goes to the host asked, no other.
        .max_redirects(0)
        .timeout_resolve(Some(STALL))
        .timeout_connect(Some(STALL))
        .timeout_per_read(Some(STALL))
}

pub(crate) struct Reply {
    pub status: u16,
    pub location: Option<String>,
    pub body: Vec<u8>,
}

pub(crate) fn failed(kind: FailureKind, detail: impl Into<String>) -> Failure {
    Failure { detail: detail.into(), ..Failure::new(kind) }
}

/// Makes a request and reads its answer, whatever the status; only a call that did not get through fails.
pub(crate) fn run(request: impl FnOnce(&Agent) -> Result<Answer, ureq::Error>) -> Result<Reply, Failure> {
    read(send(request)?)
}

/// Makes a request; its body is the caller's to read.
pub(crate) fn send(request: impl FnOnce(&Agent) -> Result<Answer, ureq::Error>) -> Result<Answer, Failure> {
    request(&AGENT.agent()).map_err(unreachable)
}

pub(crate) fn read(mut answer: Answer) -> Result<Reply, Failure> {
    let status = answer.status().as_u16();
    let location = answer.headers().get("location").and_then(|value| value.to_str().ok()).map(str::to_owned);
    let body = answer.body_mut().with_config().limit(MAX_BODY).read_to_vec().map_err(unreachable)?;
    Ok(Reply { status, location, body })
}

fn unreachable(error: ureq::Error) -> Failure {
    failed(FailureKind::Offline, error.to_string())
}

/// What a failed answer says: the kind by its status and reason, the detail only those two (a body may hold a token).
pub(crate) fn failure(status: u16, body: &[u8]) -> Failure {
    let reason = reason(body);
    let kind = match (status, reason.as_str()) {
        (401, _) | (400, "invalid_grant") => FailureKind::SignedOut,
        (403, "storageQuotaExceeded") => FailureKind::Full,
        (404, _) => FailureKind::NotFound,
        _ => FailureKind::Internal,
    };
    failed(kind, format!("HTTP {status} {reason}"))
}

/// Whether to try again after a pause.
pub(crate) fn busy(reply: &Reply) -> bool {
    match reply.status {
        429 | 500 | 502 | 503 | 504 => true,
        403 => matches!(reason(&reply.body).as_str(), "userRateLimitExceeded" | "rateLimitExceeded" | "sharingRateLimitExceeded"),
        _ => false,
    }
}

/// The short code of an error body, Drive's (`error.errors[0].reason`) or OAuth's (`error`); nothing else of it.
fn reason(body: &[u8]) -> String {
    let value: Value = serde_json::from_slice(body).unwrap_or_default();
    let code = value["error"]["errors"][0]["reason"].as_str().or_else(|| value["error"].as_str()).unwrap_or_default();
    code.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').take(40).collect()
}
