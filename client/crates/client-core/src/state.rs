use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::api::ApiError;
use crate::protocol::{Message, Room, RoomId, RoomStatus, ServerEvent};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConnectionState {
    Connecting { attempt: u32 },
    Online,
    Offline { reason: String },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Thread {
    Loading,
    Ready(Vec<Message>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelTab {
    Status,
    SideThreads,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Appearance {
    Light,
    Dark,
    #[default]
    System,
}

pub const ZOOM_LEVELS: [f32; 11] = [0.5, 0.67, 0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0];

pub fn step_zoom(zoom: f32, dir: i32) -> f32 {
    match dir.signum() {
        0 => 1.0,
        1 => ZOOM_LEVELS
            .into_iter()
            .find(|level| *level > zoom + 0.01)
            .unwrap_or(ZOOM_LEVELS[ZOOM_LEVELS.len() - 1]),
        _ => ZOOM_LEVELS
            .into_iter()
            .rev()
            .find(|level| *level < zoom - 0.01)
            .unwrap_or(ZOOM_LEVELS[0]),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Intent {
    SelectRoom(RoomId),
    CreateRoom(String),
    Send(String),
    ShowTab(PanelTab),
    ToggleSettings,
    CloseSettings,
    SetAppearance(Appearance),
    Zoom(i32),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Msg {
    Reconnecting { attempt: u32 },
    Event(ServerEvent),
    StreamDown(ApiError),
    ThreadLoaded(RoomId, Result<Vec<Message>, ApiError>),
    RoomCreated(Result<Room, ApiError>),
    Sent(Result<Message, ApiError>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    LoadThread(RoomId),
    CreateRoom(String),
    Send(RoomId, String),
    SaveAppearance(Appearance),
    SaveZoom(f32),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    pub connection: ConnectionState,
    pub rooms: Vec<Room>,
    pub selected: Option<RoomId>,
    pub threads: HashMap<RoomId, Thread>,
    pub tab: PanelTab,
    pub notice: Option<String>,
    pub appearance: Appearance,
    pub settings_open: bool,
    pub zoom: f32,
}

impl Default for Model {
    fn default() -> Self {
        Self {
            connection: ConnectionState::Connecting { attempt: 1 },
            rooms: Vec::new(),
            selected: None,
            threads: HashMap::new(),
            tab: PanelTab::Status,
            notice: None,
            appearance: Appearance::System,
            settings_open: false,
            zoom: 1.0,
        }
    }
}

impl Model {
    pub fn selected_room(&self) -> Option<&Room> {
        let id = self.selected.as_ref()?;
        self.rooms.iter().find(|room| &room.id == id)
    }

    pub fn selected_thread(&self) -> Option<&Thread> {
        self.threads.get(self.selected.as_ref()?)
    }

    pub fn can_send(&self) -> bool {
        self.connection == ConnectionState::Online
            && self
                .selected_room()
                .is_some_and(|room| room.status == RoomStatus::Ready)
    }

    pub fn intent(&mut self, intent: Intent) -> Vec<Cmd> {
        match intent {
            Intent::SelectRoom(id) => self.select(id),
            Intent::CreateRoom(name) => {
                let name = name.trim();
                if name.is_empty() || self.connection != ConnectionState::Online {
                    return Vec::new();
                }
                vec![Cmd::CreateRoom(name.to_owned())]
            }
            Intent::Send(body) => {
                let body = body.trim();
                match (&self.selected, self.can_send() && !body.is_empty()) {
                    (Some(room), true) => vec![Cmd::Send(room.clone(), body.to_owned())],
                    _ => Vec::new(),
                }
            }
            Intent::ShowTab(tab) => {
                self.tab = tab;
                Vec::new()
            }
            Intent::ToggleSettings => {
                self.settings_open = !self.settings_open;
                Vec::new()
            }
            Intent::CloseSettings => {
                self.settings_open = false;
                Vec::new()
            }
            Intent::Zoom(dir) => {
                let zoom = step_zoom(self.zoom, dir);
                if (zoom - self.zoom).abs() < f32::EPSILON {
                    return Vec::new();
                }
                self.zoom = zoom;
                vec![Cmd::SaveZoom(zoom)]
            }
            Intent::SetAppearance(appearance) => {
                if self.appearance == appearance {
                    return Vec::new();
                }
                self.appearance = appearance;
                vec![Cmd::SaveAppearance(appearance)]
            }
        }
    }

    pub fn apply(&mut self, msg: Msg) -> Vec<Cmd> {
        match msg {
            Msg::Reconnecting { attempt } => {
                self.connection = ConnectionState::Connecting { attempt };
                Vec::new()
            }
            Msg::StreamDown(err) => {
                self.connection = ConnectionState::Offline {
                    reason: err.to_string(),
                };
                Vec::new()
            }
            Msg::Event(event) => self.on_event(event),
            Msg::ThreadLoaded(room, Ok(messages)) => {
                self.threads.insert(room, Thread::Ready(messages));
                Vec::new()
            }
            Msg::ThreadLoaded(room, Err(err)) => {
                self.threads.remove(&room);
                self.notice = Some(err.to_string());
                Vec::new()
            }
            Msg::RoomCreated(Ok(room)) => {
                let id = room.id.clone();
                self.upsert_room(room);
                self.select(id)
            }
            Msg::Sent(Ok(message)) => {
                self.notice = None;
                self.push_message(message);
                Vec::new()
            }
            Msg::RoomCreated(Err(err)) | Msg::Sent(Err(err)) => {
                self.notice = Some(err.to_string());
                Vec::new()
            }
        }
    }

    fn on_event(&mut self, event: ServerEvent) -> Vec<Cmd> {
        match event {
            ServerEvent::Connected { rooms } => {
                self.connection = ConnectionState::Online;
                self.notice = None;
                self.rooms = rooms;
                self.threads.clear();
                let keep = self
                    .selected
                    .clone()
                    .filter(|id| self.rooms.iter().any(|room| &room.id == id));
                match keep.or_else(|| self.rooms.first().map(|room| room.id.clone())) {
                    Some(id) => self.select(id),
                    None => Vec::new(),
                }
            }
            ServerEvent::RoomCreated { room } => {
                self.upsert_room(room);
                Vec::new()
            }
            ServerEvent::RoomStatusChanged { room_id, status } => {
                if let Some(room) = self.rooms.iter_mut().find(|room| room.id == room_id) {
                    room.status = status;
                }
                Vec::new()
            }
            ServerEvent::MessageAdded { message } => {
                self.push_message(message);
                Vec::new()
            }
        }
    }

    fn select(&mut self, id: RoomId) -> Vec<Cmd> {
        self.selected = Some(id.clone());
        if self.threads.contains_key(&id) {
            return Vec::new();
        }
        self.threads.insert(id.clone(), Thread::Loading);
        vec![Cmd::LoadThread(id)]
    }

    fn upsert_room(&mut self, room: Room) {
        match self
            .rooms
            .iter_mut()
            .find(|existing| existing.id == room.id)
        {
            Some(existing) => *existing = room,
            None => self.rooms.push(room),
        }
    }

    fn push_message(&mut self, message: Message) {
        if let Some(Thread::Ready(messages)) = self.threads.get_mut(&message.room_id)
            && !messages.iter().any(|existing| existing.id == message.id)
        {
            messages.push(message);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(json: &str) -> ServerEvent {
        serde_json::from_str(json).expect("server event json")
    }

    #[test]
    fn connect_select_send_and_dedupe_round_trip() {
        let mut model = Model::default();
        let cmds = model.apply(Msg::Event(event(
            r#"{"_tag":"Connected","rooms":[{"id":"r1","name":"Travel","status":"ready","createdAt":1}]}"#,
        )));
        assert_eq!(model.connection, ConnectionState::Online);
        let room = model.selected.clone().expect("first room selected");
        assert_eq!(cmds, vec![Cmd::LoadThread(room.clone())]);
        assert_eq!(
            model.intent(Intent::Send("hi".into())),
            vec![Cmd::Send(room.clone(), "hi".into())]
        );

        model.apply(Msg::ThreadLoaded(room.clone(), Ok(Vec::new())));
        let added = r#"{"_tag":"MessageAdded","message":{"id":"m1","roomId":"r1","author":"you","body":"hi","createdAt":2}}"#;
        model.apply(Msg::Event(event(added)));
        model.apply(Msg::Event(event(added)));
        model.apply(Msg::Event(event(
            r#"{"_tag":"RoomStatusChanged","roomId":"r1","status":"working"}"#,
        )));
        assert!(
            matches!(model.selected_thread(), Some(Thread::Ready(messages)) if messages.len() == 1)
        );
        assert!(
            model.intent(Intent::Send("again".into())).is_empty(),
            "busy room blocks sending"
        );

        assert!(model.intent(Intent::ToggleSettings).is_empty() && model.settings_open);
        assert_eq!(
            model.intent(Intent::SetAppearance(Appearance::Dark)),
            vec![Cmd::SaveAppearance(Appearance::Dark)]
        );
        assert!(
            model
                .intent(Intent::SetAppearance(Appearance::Dark))
                .is_empty(),
            "same choice saves nothing"
        );
        assert_eq!(model.intent(Intent::Zoom(1)), vec![Cmd::SaveZoom(1.1)]);
        assert_eq!(model.intent(Intent::Zoom(0)), vec![Cmd::SaveZoom(1.0)]);
        assert_eq!(step_zoom(2.0, 1), 2.0);
        assert_eq!(step_zoom(0.5, -1), 0.5);
        assert_eq!(
            step_zoom(1.2, -1),
            1.1,
            "a pinch between levels steps to the nearest level"
        );
        model.intent(Intent::CloseSettings);
        assert!(!model.settings_open);

        model.apply(Msg::StreamDown(ApiError::Unreachable("down".into())));
        assert!(matches!(model.connection, ConnectionState::Offline { .. }));
        assert!(
            model.intent(Intent::CreateRoom("Garden".into())).is_empty(),
            "offline blocks creating"
        );
    }
}
