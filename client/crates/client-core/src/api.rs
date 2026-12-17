use std::io::{BufRead, BufReader};
use std::sync::{Arc, PoisonError, RwLock};
use std::time::Duration;

use serde::de::DeserializeOwned;
use serde_json::json;
use ureq::typestate::{WithBody, WithoutBody};
use ureq::{Agent, RequestBuilder};

use crate::cloud::Link;
use crate::protocol::{AiSettings, Message, Room, RoomDraft, RoomId, ServerEvent, Subagent};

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

#[derive(Clone)]
pub struct Api {
    /// Shared by every clone, so a relink reaches the copy the event stream holds.
    place: Arc<RwLock<Place>>,
    agent: Agent,
}

#[derive(Clone)]
struct Place {
    base: String,
    /// Sent as a bearer token on every request; set when the base is a remote computer's tunnel.
    token: Option<String>,
}

impl Api {
    pub fn new(base: impl Into<String>) -> Self {
        let agent = Agent::config_builder()
            .http_status_as_error(false)
            .build()
            .into();
        let place = Place {
            base: base.into().trim_end_matches('/').to_owned(),
            token: None,
        };
        Self {
            place: Arc::new(RwLock::new(place)),
            agent,
        }
    }

    pub fn with_token(self, token: Option<String>) -> Self {
        self.place
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .token = token;
        self
    }

    /// Points every clone at a renewed link to the same computer. Base and token change together.
    pub fn relink(&self, link: &Link) {
        let mut place = self.place.write().unwrap_or_else(PoisonError::into_inner);
        place.base = link.base.trim_end_matches('/').to_owned();
        place.token = Some(link.token.clone());
    }

    fn place(&self) -> Place {
        self.place
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn base(&self) -> String {
        self.place().base
    }

    fn get(&self, url: String) -> RequestBuilder<WithoutBody> {
        self.authed(self.agent.get(url))
    }

    fn post(&self, url: String) -> RequestBuilder<WithBody> {
        self.authed(self.agent.post(url))
    }

    fn delete(&self, url: String) -> RequestBuilder<WithoutBody> {
        self.authed(self.agent.delete(url))
    }

    fn authed<B>(&self, request: RequestBuilder<B>) -> RequestBuilder<B> {
        match self.place().token {
            Some(token) => request.header("authorization", format!("Bearer {token}")),
            None => request,
        }
    }

    pub fn messages(&self, room: &RoomId) -> Result<Vec<Message>, ApiError> {
        decode(
            self.get(format!("{}/rooms/{}/messages", self.base(), room.as_str()))
                .call(),
        )
    }

    pub fn subagents(&self, room: &RoomId) -> Result<Vec<Subagent>, ApiError> {
        decode(
            self.get(format!("{}/rooms/{}/subagents", self.base(), room.as_str()))
                .call(),
        )
    }

    pub fn ai_settings(&self) -> Result<AiSettings, ApiError> {
        decode(self.get(format!("{}/settings/ai", self.base())).call())
    }

    pub fn update_ai_settings(
        &self,
        api_key: Option<&str>,
        clear_api_key: bool,
        model: Option<&str>,
    ) -> Result<AiSettings, ApiError> {
        let mut payload = serde_json::Map::new();
        if let Some(key) = api_key {
            payload.insert("apiKey".to_owned(), json!(key));
        }
        if clear_api_key {
            payload.insert("clearApiKey".to_owned(), json!(true));
        }
        if let Some(model) = model {
            payload.insert("model".to_owned(), json!(model));
        }
        decode(
            self.post(format!("{}/settings/ai", self.base()))
                .send_json(serde_json::Value::Object(payload)),
        )
    }

    pub fn create_room(&self, name: &str, purpose: &str) -> Result<Room, ApiError> {
        decode(
            self.post(format!("{}/rooms", self.base()))
                .send_json(json!({ "name": name, "purpose": purpose })),
        )
    }

    pub fn create_onboarding_room(&self) -> Result<Room, ApiError> {
        decode(
            self.post(format!("{}/rooms", self.base()))
                .send_json(json!({ "name": "New room", "purpose": "", "onboarding": true })),
        )
    }

    pub fn pin_room(&self, room: &RoomId, pinned: bool) -> Result<Room, ApiError> {
        decode(
            self.post(format!("{}/rooms/{}/pin", self.base(), room.as_str()))
                .send_json(json!({ "pinned": pinned })),
        )
    }

    pub fn delete_room(&self, room: &RoomId) -> Result<(), ApiError> {
        accepted(
            self.delete(format!("{}/rooms/{}", self.base(), room.as_str()))
                .call(),
        )
    }

    pub fn draft_room(&self, idea: &str) -> Result<RoomDraft, ApiError> {
        decode(
            self.post(format!("{}/rooms/drafts", self.base()))
                .send_json(json!({ "idea": idea })),
        )
    }

    pub fn send(&self, room: &RoomId, body: &str) -> Result<Message, ApiError> {
        decode(
            self.post(format!("{}/rooms/{}/messages", self.base(), room.as_str()))
                .send_json(json!({ "body": body })),
        )
    }

    /// Tells this computer's app where the account is, so other devices can reach it.
    pub fn link_cloud(&self, cloud_url: &str, token: &str) -> Result<(), ApiError> {
        accepted(
            self.quick()
                .post(format!("{}/cloud/link", self.base()))
                .send_json(json!({ "cloudUrl": cloud_url, "token": token })),
        )
    }

    /// Takes this computer back off the account.
    pub fn unlink_cloud(&self) -> Result<(), ApiError> {
        accepted(
            self.quick()
                .post(format!("{}/cloud/unlink", self.base()))
                .send_empty(),
        )
    }

    /// An agent with a timeout, for short calls only: the event stream must stay open.
    fn quick(&self) -> Agent {
        Agent::config_builder()
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(30)))
            .build()
            .into()
    }

    pub fn stream_events(&self, mut on_event: impl FnMut(ServerEvent)) -> ApiError {
        let response = match self.get(format!("{}/events", self.base())).call() {
            Ok(response) if response.status().is_success() => response,
            Ok(response) => return ApiError::Rejected(response.status().as_u16()),
            Err(err) => return ApiError::Unreachable(err.to_string()),
        };
        let reader = BufReader::new(response.into_body().into_reader());
        for line in reader.lines() {
            let line = match line {
                Ok(line) => line,
                Err(err) => return ApiError::Unreachable(err.to_string()),
            };
            let Some(data) = line.strip_prefix("data:") else {
                continue;
            };
            match serde_json::from_str(data.trim_start()) {
                Ok(event) => on_event(event),
                Err(err) => return ApiError::Malformed(err.to_string()),
            }
        }
        ApiError::Unreachable("the connection closed".to_owned())
    }
}

fn decode<T: DeserializeOwned>(
    response: Result<ureq::http::Response<ureq::Body>, ureq::Error>,
) -> Result<T, ApiError> {
    let mut response = response.map_err(|err| ApiError::Unreachable(err.to_string()))?;
    if !response.status().is_success() {
        return Err(ApiError::Rejected(response.status().as_u16()));
    }
    response
        .body_mut()
        .read_json()
        .map_err(|err| ApiError::Malformed(err.to_string()))
}

/// Ok when the server answers with a success status; the body is not read.
fn accepted(
    response: Result<ureq::http::Response<ureq::Body>, ureq::Error>,
) -> Result<(), ApiError> {
    let response = response.map_err(|err| ApiError::Unreachable(err.to_string()))?;
    if response.status().is_success() {
        return Ok(());
    }
    Err(ApiError::Rejected(response.status().as_u16()))
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::sync::mpsc::{Receiver, channel};

    use super::*;

    /// Answers one request with 204 and reports its request line and body.
    fn serve_once() -> (String, Receiver<(String, String)>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let base = format!("http://{}", listener.local_addr().expect("address"));
        let (seen, received) = channel();
        std::thread::spawn(move || {
            let (stream, _) = listener.accept().expect("accept");
            let mut reader = BufReader::new(stream);
            let mut line = String::new();
            reader.read_line(&mut line).expect("request line");
            let mut length = 0;
            loop {
                let mut header = String::new();
                reader.read_line(&mut header).expect("header");
                if header.trim().is_empty() {
                    break;
                }
                if let Some(value) = header.to_ascii_lowercase().strip_prefix("content-length:") {
                    length = value.trim().parse().expect("content length");
                }
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).expect("body");
            reader
                .get_mut()
                .write_all(
                    b"HTTP/1.1 204 No Content\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                )
                .expect("reply");
            let body = String::from_utf8(body).expect("utf-8 body");
            let _ = seen.send((line.trim_end().to_owned(), body));
        });
        (base, received)
    }

    #[test]
    fn link_and_unlink_call_this_computers_app() {
        let (base, seen) = serve_once();
        Api::new(base)
            .link_cloud("https://cloud.example", "token-1")
            .expect("link");
        let (line, body) = seen.recv().expect("link request");
        assert_eq!(line, "POST /cloud/link HTTP/1.1");
        let body: serde_json::Value = serde_json::from_str(&body).expect("json body");
        assert_eq!(
            body,
            json!({ "cloudUrl": "https://cloud.example", "token": "token-1" })
        );

        let (base, seen) = serve_once();
        Api::new(base).unlink_cloud().expect("unlink");
        assert_eq!(
            seen.recv().expect("unlink request"),
            ("POST /cloud/unlink HTTP/1.1".to_owned(), String::new())
        );
    }

    #[test]
    fn a_relink_reaches_every_clone() {
        let api = Api::new("http://old.example/");
        let stream_copy = api.clone();
        api.relink(&Link {
            base: "http://new.example/".into(),
            token: "connect-2".into(),
        });
        assert_eq!(stream_copy.base(), "http://new.example");
        assert_eq!(stream_copy.place().token.as_deref(), Some("connect-2"));
    }
}
