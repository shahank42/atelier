use std::io::{BufRead, BufReader};

use serde::de::DeserializeOwned;
use serde_json::json;
use ureq::Agent;

use crate::protocol::{Message, Room, RoomDraft, RoomId, ServerEvent};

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
    base: String,
    agent: Agent,
}

impl Api {
    pub fn new(base: impl Into<String>) -> Self {
        let agent = Agent::config_builder()
            .http_status_as_error(false)
            .build()
            .into();
        Self {
            base: base.into().trim_end_matches('/').to_owned(),
            agent,
        }
    }

    pub fn base(&self) -> &str {
        &self.base
    }

    pub fn messages(&self, room: &RoomId) -> Result<Vec<Message>, ApiError> {
        decode(
            self.agent
                .get(format!("{}/rooms/{}/messages", self.base, room.as_str()))
                .call(),
        )
    }

    pub fn create_room(&self, name: &str, purpose: &str) -> Result<Room, ApiError> {
        decode(
            self.agent
                .post(format!("{}/rooms", self.base))
                .send_json(json!({ "name": name, "purpose": purpose })),
        )
    }

    pub fn pin_room(&self, room: &RoomId, pinned: bool) -> Result<Room, ApiError> {
        decode(
            self.agent
                .post(format!("{}/rooms/{}/pin", self.base, room.as_str()))
                .send_json(json!({ "pinned": pinned })),
        )
    }

    pub fn delete_room(&self, room: &RoomId) -> Result<(), ApiError> {
        let response = self
            .agent
            .delete(format!("{}/rooms/{}", self.base, room.as_str()))
            .call()
            .map_err(|err| ApiError::Unreachable(err.to_string()))?;
        match response.status().is_success() {
            true => Ok(()),
            false => Err(ApiError::Rejected(response.status().as_u16())),
        }
    }

    pub fn draft_room(&self, idea: &str) -> Result<RoomDraft, ApiError> {
        decode(
            self.agent
                .post(format!("{}/rooms/drafts", self.base))
                .send_json(json!({ "idea": idea })),
        )
    }

    pub fn send(&self, room: &RoomId, body: &str) -> Result<Message, ApiError> {
        decode(
            self.agent
                .post(format!("{}/rooms/{}/messages", self.base, room.as_str()))
                .send_json(json!({ "body": body })),
        )
    }

    pub fn stream_events(&self, mut on_event: impl FnMut(ServerEvent)) -> ApiError {
        let response = match self.agent.get(format!("{}/events", self.base)).call() {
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
