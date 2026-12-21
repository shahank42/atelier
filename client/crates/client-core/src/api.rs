use std::time::Duration;
use ureq::Agent;

/// Fetches raw bytes from an HTTP(S) URL (capped at 4 MiB), used for profile pictures.
pub fn fetch_bytes(url: &str) -> Option<Vec<u8>> {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return None;
    }
    let agent: Agent = Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .build()
        .into();
    let response = agent.get(url).call().ok()?;
    response
        .into_body()
        .with_config()
        .limit(4 * 1024 * 1024)
        .read_to_vec()
        .ok()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ApiError {
    Unreachable(String),
    Rejected(u16),
    Malformed(String),
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unreachable(reason) => write!(f, "can't reach Atelier: {reason}"),
            Self::Rejected(409) => f.write_str("still working on the last message"),
            Self::Rejected(404) => f.write_str("that room is gone"),
            Self::Rejected(status) => write!(f, "request refused ({status})"),
            Self::Malformed(reason) => write!(f, "unexpected reply: {reason}"),
        }
    }
}
