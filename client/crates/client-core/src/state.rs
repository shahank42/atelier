use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::api::ApiError;
use crate::protocol::{Message, Room, RoomDraft, RoomId, RoomStatus, ServerEvent};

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

#[derive(Clone, Debug, Default, PartialEq)]
pub enum NewRoom {
    #[default]
    Closed,
    Describing {
        error: Option<String>,
    },
    /// The server is turning the idea into a name and purpose.
    Drafting,
    /// The room is being created with the draft; the dialog closes on success.
    Saving,
}

/// Which full page the window shows. Rooms is the normal shell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Rooms,
    Settings,
}

/// The window's width class. Derived from the window size each frame; never stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SizeClass {
    /// Phones: one screen at a time.
    Compact,
    /// Narrow windows: the rail and the room, no agents panel.
    Medium,
    /// Desktop: rail, room and agents panel.
    Expanded,
}

/// Maps a window width in points to its size class.
pub fn size_class(width_pt: f32) -> SizeClass {
    if width_pt < 600.0 {
        SizeClass::Compact
    } else if width_pt < 1000.0 {
        SizeClass::Medium
    } else {
        SizeClass::Expanded
    }
}

/// Which screen a compact window shows: the room list or one room.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Rooms,
    Room,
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

/// The open room context menu: which room, and where it was opened.
#[derive(Clone, Debug, PartialEq)]
pub struct RoomMenu {
    pub room: RoomId,
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Intent {
    SelectRoom(RoomId),
    OpenNewRoom,
    CloseNewRoom,
    DescribeRoom(String),
    Send(String),
    /// Shows or hides the rooms rail.
    ToggleRail,
    OpenSettings,
    CloseSettings,
    SetAppearance(Appearance),
    Zoom(i32),
    /// Sets the rail's width in points (clamped to 180..=360).
    ResizeRail(f32),
    /// Sets the right panel's width in points (clamped to 240..=480).
    ResizePanel(f32),
    /// Saves both widths, at the end of a drag.
    SaveLayout,
    /// Which app menu is open (`None` closes it).
    SetMenu(Option<String>),
    /// Which submenu inside the open app menu is open (`None` closes it).
    SetSubmenu(Option<String>),
    /// Opens the room context menu at a window point. Unknown rooms are ignored.
    OpenRoomMenu(RoomId, f32, f32),
    CloseRoomMenu,
    PinRoom(RoomId, bool),
    AskDeleteRoom(RoomId),
    ConfirmDeleteRoom,
    CancelDeleteRoom,
    /// Goes back to the room list (compact) and closes the agents sheet and room menu.
    ShowRooms,
    /// Opens or closes the agents panel (sheet in medium and compact).
    ToggleAgents,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Msg {
    Reconnecting { attempt: u32 },
    Event(ServerEvent),
    StreamDown(ApiError),
    ThreadLoaded(RoomId, Result<Vec<Message>, ApiError>),
    RoomDrafted(Result<RoomDraft, ApiError>),
    RoomCreated(Result<Room, ApiError>),
    Sent(Result<Message, ApiError>),
    RoomPinned(Result<Room, ApiError>),
    RoomDeleted(RoomId, Result<(), ApiError>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    LoadThread(RoomId),
    DraftRoom(String),
    CreateRoom {
        name: String,
        purpose: String,
    },
    ResetNewRoom,
    Send(RoomId, String),
    SaveAppearance(Appearance),
    SaveZoom(f32),
    /// Rail width and right panel width, in points.
    SaveLayout(f32, f32),
    PinRoom(RoomId, bool),
    DeleteRoom(RoomId),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    pub connection: ConnectionState,
    pub rooms: Vec<Room>,
    pub selected: Option<RoomId>,
    pub threads: HashMap<RoomId, Thread>,
    pub notice: Option<String>,
    pub appearance: Appearance,
    pub page: Page,
    pub zoom: f32,
    /// Width of the room rail in points.
    pub rail_width: f32,
    /// Width of the right panel in points.
    pub panel_width: f32,
    pub new_room: NewRoom,
    /// The open app menu, if any.
    pub menu: Option<String>,
    /// The open submenu inside the app menu, if any.
    pub menu_section: Option<String>,
    /// The open room context menu, if any.
    pub room_menu: Option<RoomMenu>,
    /// The room waiting for delete confirmation, if any.
    pub confirm_delete: Option<RoomId>,
    /// Whether the rooms rail is shown beside the front desk.
    pub rail_open: bool,
    /// Which screen a compact window shows.
    pub screen: Screen,
    /// Whether the agents panel (or sheet, when narrow) is open.
    pub agents_open: bool,
}

impl Default for Model {
    fn default() -> Self {
        Self {
            connection: ConnectionState::Connecting { attempt: 1 },
            rooms: Vec::new(),
            selected: None,
            threads: HashMap::new(),
            notice: None,
            appearance: Appearance::System,
            page: Page::Rooms,
            zoom: 1.0,
            rail_width: 232.0,
            panel_width: 300.0,
            new_room: NewRoom::Closed,
            menu: None,
            menu_section: None,
            room_menu: None,
            confirm_delete: None,
            rail_open: true,
            screen: Screen::Room,
            agents_open: false,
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
        // Any intent that acts (not just opens a menu) closes the app menu.
        if matches!(
            intent,
            Intent::OpenNewRoom | Intent::OpenSettings | Intent::Zoom(_) | Intent::SetAppearance(_)
        ) {
            self.menu = None;
            self.menu_section = None;
        }
        match intent {
            Intent::SelectRoom(id) => {
                self.screen = Screen::Room;
                self.select(id)
            }
            Intent::OpenNewRoom => {
                self.new_room = NewRoom::Describing { error: None };
                vec![Cmd::ResetNewRoom]
            }
            Intent::CloseNewRoom => {
                self.new_room = NewRoom::Closed;
                Vec::new()
            }
            Intent::DescribeRoom(idea) => {
                let idea = idea.trim();
                if !matches!(self.new_room, NewRoom::Describing { .. })
                    || idea.is_empty()
                    || self.connection != ConnectionState::Online
                {
                    return Vec::new();
                }
                self.new_room = NewRoom::Drafting;
                vec![Cmd::DraftRoom(idea.to_owned())]
            }
            Intent::Send(body) => {
                let body = body.trim();
                match (&self.selected, self.can_send() && !body.is_empty()) {
                    (Some(room), true) => vec![Cmd::Send(room.clone(), body.to_owned())],
                    _ => Vec::new(),
                }
            }
            Intent::OpenSettings => {
                self.page = Page::Settings;
                Vec::new()
            }
            Intent::CloseSettings => {
                self.page = Page::Rooms;
                Vec::new()
            }
            Intent::OpenRoomMenu(room, x, y) => {
                if self.room_exists(&room) {
                    self.room_menu = Some(RoomMenu { room, x, y });
                }
                Vec::new()
            }
            Intent::CloseRoomMenu => {
                self.room_menu = None;
                Vec::new()
            }
            Intent::PinRoom(room, pinned) => {
                self.room_menu = None;
                let changes = self
                    .rooms
                    .iter()
                    .any(|existing| existing.id == room && existing.pinned != pinned);
                if !changes || self.connection != ConnectionState::Online {
                    return Vec::new();
                }
                vec![Cmd::PinRoom(room, pinned)]
            }
            Intent::AskDeleteRoom(room) => {
                self.room_menu = None;
                if self.room_exists(&room) {
                    self.confirm_delete = Some(room);
                }
                Vec::new()
            }
            Intent::CancelDeleteRoom => {
                self.confirm_delete = None;
                Vec::new()
            }
            Intent::ConfirmDeleteRoom => {
                let Some(room) = self.confirm_delete.clone() else {
                    return Vec::new();
                };
                if !self.room_exists(&room) {
                    self.confirm_delete = None;
                    return Vec::new();
                }
                if self.connection != ConnectionState::Online {
                    return Vec::new();
                }
                self.confirm_delete = None;
                vec![Cmd::DeleteRoom(room)]
            }
            Intent::SetMenu(menu) => {
                self.menu = menu;
                self.menu_section = None;
                Vec::new()
            }
            Intent::ToggleRail => {
                self.rail_open = !self.rail_open;
                Vec::new()
            }
            Intent::ShowRooms => {
                self.screen = Screen::Rooms;
                self.agents_open = false;
                self.room_menu = None;
                Vec::new()
            }
            Intent::ToggleAgents => {
                self.agents_open = !self.agents_open;
                Vec::new()
            }
            Intent::SetSubmenu(section) => {
                self.menu_section = section;
                Vec::new()
            }
            // Dragging only moves the edge; the widths are written once, when the drag ends.
            Intent::SaveLayout => vec![Cmd::SaveLayout(self.rail_width, self.panel_width)],
            Intent::ResizeRail(width) => {
                let width = width.clamp(180.0, 360.0);
                if (width - self.rail_width).abs() < f32::EPSILON {
                    return Vec::new();
                }
                self.rail_width = width;
                Vec::new()
            }
            Intent::ResizePanel(width) => {
                let width = width.clamp(240.0, 480.0);
                if (width - self.panel_width).abs() < f32::EPSILON {
                    return Vec::new();
                }
                self.panel_width = width;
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
            Msg::Sent(Ok(message)) => {
                self.notice = None;
                self.push_message(message);
                Vec::new()
            }
            Msg::Sent(Err(err)) => {
                self.notice = Some(err.to_string());
                Vec::new()
            }
            Msg::RoomPinned(Ok(room)) => {
                // A late reply for a room that is gone must not bring it back.
                if self.room_exists(&room.id) {
                    self.upsert_room(room);
                }
                Vec::new()
            }
            Msg::RoomPinned(Err(err)) => {
                self.notice = Some(err.to_string());
                Vec::new()
            }
            Msg::RoomDeleted(room, Ok(())) => self.remove_room(&room),
            Msg::RoomDeleted(_, Err(err)) => {
                self.notice = Some(err.to_string());
                Vec::new()
            }
            Msg::RoomDrafted(result) => self.on_room_drafted(result),
            Msg::RoomCreated(result) => self.on_room_created(result),
        }
    }

    /// A draft only matters while the dialog waits for it; a late one is dropped.
    fn on_room_drafted(&mut self, result: Result<RoomDraft, ApiError>) -> Vec<Cmd> {
        if !matches!(self.new_room, NewRoom::Drafting) {
            return Vec::new();
        }
        match result {
            Ok(draft) => {
                self.new_room = NewRoom::Saving;
                // the server never sends an empty name, but the field it fills is required
                let name = match draft.name.trim() {
                    "" => "New room".to_owned(),
                    name => name.to_owned(),
                };
                vec![Cmd::CreateRoom {
                    name,
                    purpose: draft.purpose,
                }]
            }
            Err(err) => {
                self.new_room = NewRoom::Describing {
                    error: Some(err.to_string()),
                };
                Vec::new()
            }
        }
    }

    /// Only a save in flight may close the dialog or select a room.
    fn on_room_created(&mut self, result: Result<Room, ApiError>) -> Vec<Cmd> {
        if !matches!(self.new_room, NewRoom::Saving) {
            return Vec::new();
        }
        self.new_room = NewRoom::Closed;
        match result {
            Ok(room) => {
                let id = room.id.clone();
                self.upsert_room(room);
                // A room the user just made opens on its thread, at any size.
                self.screen = Screen::Room;
                self.select(id)
            }
            Err(err) => {
                self.new_room = NewRoom::Describing {
                    error: Some(err.to_string()),
                };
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
                self.drop_stale_room_ui();
                self.threads.clear();
                let keep = self
                    .selected
                    .clone()
                    .filter(|id| self.rooms.iter().any(|room| &room.id == id));
                match keep.or_else(|| self.ordered_rooms().first().map(|room| room.id.clone())) {
                    Some(id) => self.select(id),
                    None => Vec::new(),
                }
            }
            ServerEvent::RoomCreated { room } => {
                self.upsert_room(room);
                Vec::new()
            }
            ServerEvent::RoomUpdated { room } => {
                if self.room_exists(&room.id) {
                    self.upsert_room(room);
                }
                Vec::new()
            }
            ServerEvent::RoomDeleted { room_id } => self.remove_room(&room_id),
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

    /// Pinned rooms first, then the rest; each group oldest first.
    pub fn ordered_rooms(&self) -> Vec<&Room> {
        let mut rooms: Vec<&Room> = self.rooms.iter().collect();
        rooms.sort_by_key(|room| (!room.pinned, room.created_at));
        rooms
    }

    fn room_exists(&self, id: &RoomId) -> bool {
        self.rooms.iter().any(|room| &room.id == id)
    }

    fn drop_stale_room_ui(&mut self) {
        let rooms = &self.rooms;
        let gone = |id: &RoomId| !rooms.iter().any(|room| &room.id == id);
        if self.room_menu.as_ref().is_some_and(|menu| gone(&menu.room)) {
            self.room_menu = None;
        }
        if self.confirm_delete.as_ref().is_some_and(gone) {
            self.confirm_delete = None;
        }
    }

    /// Removes a room everywhere it is held. If it was selected, the first
    /// room in list order is selected next.
    fn remove_room(&mut self, id: &RoomId) -> Vec<Cmd> {
        self.rooms.retain(|room| &room.id != id);
        self.threads.remove(id);
        if self.confirm_delete.as_ref() == Some(id) {
            self.confirm_delete = None;
        }
        if self.room_menu.as_ref().is_some_and(|menu| &menu.room == id) {
            self.room_menu = None;
        }
        if self.selected.as_ref() != Some(id) {
            return Vec::new();
        }
        self.selected = None;
        let next = self.ordered_rooms().first().map(|room| room.id.clone());
        match next {
            Some(next) => self.select(next),
            None => Vec::new(),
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

    fn room(json: &str) -> Room {
        serde_json::from_str(json).expect("room json")
    }

    fn room_draft(name: &str, purpose: &str) -> RoomDraft {
        RoomDraft {
            name: name.to_owned(),
            purpose: purpose.to_owned(),
        }
    }

    fn online() -> Model {
        let mut model = Model::default();
        model.apply(Msg::Event(event(
            r#"{"_tag":"Connected","rooms":[{"id":"r1","name":"Travel","status":"ready","createdAt":1}]}"#,
        )));
        model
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

        assert!(model.intent(Intent::OpenSettings).is_empty() && model.page == Page::Settings);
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
        assert_eq!(model.page, Page::Rooms);

        assert_eq!(
            model.selected_room().map(|room| room.purpose.as_str()),
            Some(""),
            "a room without a purpose still reads"
        );

        model.apply(Msg::StreamDown(ApiError::Unreachable("down".into())));
        assert!(matches!(model.connection, ConnectionState::Offline { .. }));
        model.intent(Intent::OpenNewRoom);
        assert!(
            model
                .intent(Intent::DescribeRoom("Plan a garden".into()))
                .is_empty(),
            "offline blocks creating"
        );
    }

    #[test]
    fn new_room_describe_draft_then_create_selects_it() {
        let mut model = online();
        assert_eq!(model.intent(Intent::OpenNewRoom), vec![Cmd::ResetNewRoom]);
        assert_eq!(model.new_room, NewRoom::Describing { error: None });

        assert!(
            model.intent(Intent::DescribeRoom("   ".into())).is_empty(),
            "an empty idea asks for nothing"
        );
        assert_eq!(
            model.new_room,
            NewRoom::Describing { error: None },
            "an empty idea stays on describe"
        );

        assert_eq!(
            model.intent(Intent::DescribeRoom("  Keep track of the garden ".into())),
            vec![Cmd::DraftRoom("Keep track of the garden".into())]
        );
        assert_eq!(model.new_room, NewRoom::Drafting);
        assert!(
            model
                .intent(Intent::DescribeRoom("again".into()))
                .is_empty(),
            "describing twice sends nothing while a draft is out"
        );

        assert_eq!(
            model.apply(Msg::RoomDrafted(Ok(room_draft(
                "Garden",
                "Keep track of the garden"
            )))),
            vec![Cmd::CreateRoom {
                name: "Garden".into(),
                purpose: "Keep track of the garden".into(),
            }],
            "the draft is saved straight away, with no review step"
        );
        assert_eq!(model.new_room, NewRoom::Saving);

        let garden = room(
            r#"{"id":"r2","name":"Garden","purpose":"Keep track of the garden","status":"ready","createdAt":3}"#,
        );
        assert_eq!(
            model.apply(Msg::RoomCreated(Ok(garden.clone()))),
            vec![Cmd::LoadThread(garden.id.clone())]
        );
        assert_eq!(model.new_room, NewRoom::Closed);
        assert_eq!(model.selected, Some(garden.id));
        assert!(model.rooms.iter().any(|room| room.name == "Garden"));
    }

    #[test]
    fn failed_draft_returns_to_describe_and_trying_again_clears_the_error() {
        let mut model = online();
        model.intent(Intent::OpenNewRoom);
        model.intent(Intent::DescribeRoom("Plan a trip".into()));

        assert!(
            model
                .apply(Msg::RoomDrafted(Err(ApiError::Unreachable("down".into()))))
                .is_empty()
        );
        assert_eq!(
            model.new_room,
            NewRoom::Describing {
                error: Some("can't reach Atelier: down".into())
            }
        );
        assert_eq!(model.rooms.len(), 1, "a failed draft adds no room");

        model.intent(Intent::DescribeRoom("Plan a trip".into()));
        assert_eq!(
            model.new_room,
            NewRoom::Drafting,
            "trying again clears the old error"
        );
    }

    #[test]
    fn failed_create_returns_to_describe_with_the_error() {
        let mut model = online();
        model.intent(Intent::OpenNewRoom);
        model.intent(Intent::DescribeRoom("Keep track of the garden".into()));
        model.apply(Msg::RoomDrafted(Ok(room_draft(
            "Garden",
            "Keep track of the garden",
        ))));
        assert_eq!(model.new_room, NewRoom::Saving);

        assert!(
            model
                .apply(Msg::RoomCreated(Err(ApiError::Rejected(503))))
                .is_empty()
        );
        assert_eq!(
            model.new_room,
            NewRoom::Describing {
                error: Some("request refused (503)".into()),
            },
            "a failed save goes back to describe so the idea can be sent again"
        );
        assert_eq!(model.rooms.len(), 1, "a failed save adds no room");
    }

    #[test]
    fn closing_while_drafting_drops_the_late_draft() {
        let mut model = online();
        model.intent(Intent::OpenNewRoom);
        model.intent(Intent::DescribeRoom("Plan a trip".into()));
        assert!(model.intent(Intent::CloseNewRoom).is_empty());
        assert_eq!(model.new_room, NewRoom::Closed);

        assert!(
            model
                .apply(Msg::RoomDrafted(Ok(room_draft(
                    "Plan A Trip",
                    "Plan a trip"
                ))))
                .is_empty()
        );
        assert_eq!(
            model.new_room,
            NewRoom::Closed,
            "a late draft must not reopen the dialog or start a save"
        );
    }

    #[test]
    fn closing_while_saving_creates_nothing_more() {
        let mut model = online();
        model.new_room = NewRoom::Saving;
        let selected = model.selected.clone();
        model.intent(Intent::CloseNewRoom);

        let garden =
            room(r#"{"id":"r2","name":"Garden","purpose":"","status":"ready","createdAt":3}"#);
        assert!(model.apply(Msg::RoomCreated(Ok(garden))).is_empty());
        assert_eq!(model.new_room, NewRoom::Closed);
        assert_eq!(model.selected, selected, "a late save selects nothing");
        assert_eq!(model.rooms.len(), 1);
    }

    #[test]
    fn late_save_error_after_close_does_not_reopen_the_dialog() {
        let mut model = online();
        model.new_room = NewRoom::Saving;
        model.intent(Intent::CloseNewRoom);

        assert!(
            model
                .apply(Msg::RoomCreated(Err(ApiError::Rejected(503))))
                .is_empty()
        );
        assert_eq!(model.new_room, NewRoom::Closed);
    }

    #[test]
    fn late_draft_and_late_create_are_ignored_in_other_states() {
        let mut model = online();
        let draft = room_draft("Plan A Trip", "Plan a trip");
        assert!(
            model.apply(Msg::RoomDrafted(Ok(draft.clone()))).is_empty(),
            "a draft with no dialog open is ignored"
        );
        assert_eq!(model.new_room, NewRoom::Closed);

        model.new_room = NewRoom::Saving;
        assert!(
            model
                .apply(Msg::RoomDrafted(Ok(room_draft("Other", "Other"))))
                .is_empty(),
            "a second draft does not start a second save"
        );
        assert_eq!(model.new_room, NewRoom::Saving);

        model.new_room = NewRoom::Describing { error: None };
        let garden =
            room(r#"{"id":"r2","name":"Garden","purpose":"","status":"ready","createdAt":3}"#);
        assert!(
            model.apply(Msg::RoomCreated(Ok(garden))).is_empty(),
            "a save that was never in flight selects nothing"
        );
        assert_eq!(model.new_room, NewRoom::Describing { error: None });
        assert_eq!(model.rooms.len(), 1);
    }

    #[test]
    fn offline_blocks_describing() {
        let mut model = online();
        model.apply(Msg::StreamDown(ApiError::Unreachable("down".into())));

        model.intent(Intent::OpenNewRoom);
        assert!(
            model
                .intent(Intent::DescribeRoom("Plan a trip".into()))
                .is_empty()
        );
        assert_eq!(model.new_room, NewRoom::Describing { error: None });
    }
}

#[cfg(test)]
mod menu_tests {
    use super::*;

    #[test]
    fn toggle_rail_flips_visibility_and_starts_open() {
        let mut model = Model::default();
        assert!(model.rail_open);
        assert!(model.intent(Intent::ToggleRail).is_empty());
        assert!(!model.rail_open);
        model.intent(Intent::ToggleRail);
        assert!(model.rail_open);
    }

    #[test]
    fn app_menu_opens_and_acting_intents_close_it() {
        let mut model = Model::default();
        assert!(
            model
                .intent(Intent::SetMenu(Some("app-menu".into())))
                .is_empty()
        );
        assert_eq!(model.menu.as_deref(), Some("app-menu"));

        model.intent(Intent::SetSubmenu(Some("file".into())));
        assert_eq!(model.menu_section.as_deref(), Some("file"));

        model.intent(Intent::SetMenu(None));
        assert_eq!(model.menu, None);
        assert_eq!(model.menu_section, None);
    }

    #[test]
    fn acting_intents_close_the_app_menu() {
        let acting = [
            Intent::OpenNewRoom,
            Intent::OpenSettings,
            Intent::Zoom(1),
            Intent::SetAppearance(Appearance::Dark),
        ];
        for intent in acting {
            let mut model = Model::default();
            model.intent(Intent::SetMenu(Some("app-menu".into())));
            model.intent(Intent::SetSubmenu(Some("view".into())));
            model.intent(intent.clone());
            assert_eq!(model.menu, None, "{intent:?} should close the menu");
            assert_eq!(model.menu_section, None, "{intent:?} should close submenus");
        }
    }

    #[test]
    fn panel_resizes_clamp_and_save_once_at_the_end() {
        let mut model = Model::default();
        assert!(
            model.intent(Intent::ResizeRail(50.0)).is_empty(),
            "a drag move writes nothing to disk"
        );
        assert!(model.intent(Intent::ResizePanel(900.0)).is_empty());
        assert_eq!((model.rail_width, model.panel_width), (180.0, 480.0));
        assert_eq!(
            model.intent(Intent::SaveLayout),
            vec![Cmd::SaveLayout(180.0, 480.0)]
        );
    }

    #[test]
    fn selecting_a_room_leaves_the_menu_alone() {
        let mut model = Model::default();
        model.intent(Intent::SetMenu(Some("app-menu".into())));
        model.intent(Intent::SelectRoom(
            serde_json::from_str("\"room-1\"").unwrap(),
        ));
        assert_eq!(model.menu.as_deref(), Some("app-menu"));
    }
}

#[cfg(test)]
mod room_tests {
    use super::*;

    fn event(json: &str) -> ServerEvent {
        serde_json::from_str(json).expect("server event json")
    }

    fn room(json: &str) -> Room {
        serde_json::from_str(json).expect("room json")
    }

    fn id(value: &str) -> RoomId {
        serde_json::from_str(&format!("\"{value}\"")).expect("room id")
    }

    /// Rooms "a" (created 1) and "b" (created 2), with "a" selected.
    fn two_rooms() -> Model {
        let mut model = Model::default();
        model.apply(Msg::Event(event(
            r#"{"_tag":"Connected","rooms":[{"id":"a","name":"Alpha","status":"ready","createdAt":1},{"id":"b","name":"Beta","status":"ready","createdAt":2}]}"#,
        )));
        model
    }

    fn room_ids(model: &Model) -> Vec<String> {
        model
            .rooms
            .iter()
            .map(|room| room.id.as_str().to_owned())
            .collect()
    }

    fn ordered_ids(model: &Model) -> Vec<String> {
        model
            .ordered_rooms()
            .into_iter()
            .map(|room| room.id.as_str().to_owned())
            .collect()
    }

    fn is_pinned(model: &Model, room: &str) -> bool {
        model
            .rooms
            .iter()
            .any(|existing| existing.id == id(room) && existing.pinned)
    }

    #[test]
    fn pin_then_unpin_from_the_server_event() {
        let mut model = two_rooms();
        assert!(
            model
                .intent(Intent::OpenRoomMenu(id("b"), 10.0, 20.0))
                .is_empty()
        );
        assert_eq!(
            model.room_menu,
            Some(RoomMenu {
                room: id("b"),
                x: 10.0,
                y: 20.0
            })
        );

        assert_eq!(
            model.intent(Intent::PinRoom(id("b"), true)),
            vec![Cmd::PinRoom(id("b"), true)]
        );
        assert_eq!(model.room_menu, None, "pinning closes the menu");

        assert!(
            model
                .apply(Msg::RoomPinned(Ok(room(
                    r#"{"id":"b","name":"Beta","status":"ready","createdAt":2,"pinned":true}"#
                ))))
                .is_empty()
        );
        assert!(is_pinned(&model, "b"));
        assert!(
            model.intent(Intent::PinRoom(id("b"), true)).is_empty(),
            "pinning an already pinned room sends nothing"
        );
        assert_eq!(
            ordered_ids(&model),
            vec!["b", "a"],
            "pinned rooms come first"
        );

        model.apply(Msg::Event(event(
            r#"{"_tag":"RoomUpdated","room":{"id":"b","name":"Beta","status":"ready","createdAt":2,"pinned":false}}"#,
        )));
        assert!(!is_pinned(&model, "b"), "an unpin event unpins the room");
        assert_eq!(ordered_ids(&model), vec!["a", "b"]);

        model.apply(Msg::Event(event(
            r#"{"_tag":"RoomUpdated","room":{"id":"zz","name":"Ghost","status":"ready","createdAt":9,"pinned":true}}"#,
        )));
        assert_eq!(
            room_ids(&model),
            vec!["a", "b"],
            "an update for an unknown room adds nothing"
        );
    }

    #[test]
    fn unknown_rooms_cannot_open_a_menu_or_a_dialog() {
        let mut model = two_rooms();
        model.intent(Intent::OpenRoomMenu(id("zz"), 1.0, 2.0));
        assert_eq!(model.room_menu, None);
        model.intent(Intent::AskDeleteRoom(id("zz")));
        assert_eq!(model.confirm_delete, None);
    }

    #[test]
    fn a_late_pin_result_cannot_bring_back_a_deleted_room() {
        let mut model = two_rooms();
        model.apply(Msg::Event(event(r#"{"_tag":"RoomDeleted","roomId":"b"}"#)));
        assert!(
            model
                .apply(Msg::RoomPinned(Ok(room(
                    r#"{"id":"b","name":"Beta","status":"ready","createdAt":2,"pinned":true}"#
                ))))
                .is_empty()
        );
        assert_eq!(room_ids(&model), vec!["a"]);

        model.apply(Msg::RoomPinned(Err(ApiError::Rejected(404))));
        assert_eq!(model.notice.as_deref(), Some("that room is gone"));
    }

    #[test]
    fn deleting_the_selected_room_selects_the_first_remaining_one() {
        let mut model = two_rooms();
        assert_eq!(model.selected, Some(id("a")));
        model.intent(Intent::SelectRoom(id("b")));
        assert_eq!(model.selected, Some(id("b")));

        let cmds = model.apply(Msg::RoomDeleted(id("b"), Ok(())));
        assert_eq!(room_ids(&model), vec!["a"]);
        assert_eq!(model.selected, Some(id("a")));
        assert!(cmds.is_empty(), "a's thread is already loading");
        assert!(model.threads.contains_key(&id("a")));
        assert!(
            !model.threads.contains_key(&id("b")),
            "the deleted room's thread is dropped"
        );
    }

    #[test]
    fn reselection_follows_pinned_order_and_loads_the_thread() {
        let mut model = two_rooms();
        model.apply(Msg::Event(event(
            r#"{"_tag":"RoomCreated","room":{"id":"c","name":"Gamma","status":"ready","createdAt":3,"pinned":true}}"#,
        )));
        model.intent(Intent::SelectRoom(id("b")));

        let cmds = model.apply(Msg::Event(event(r#"{"_tag":"RoomDeleted","roomId":"b"}"#)));
        assert_eq!(model.selected, Some(id("c")), "the pinned room comes first");
        assert_eq!(cmds, vec![Cmd::LoadThread(id("c"))]);
    }

    #[test]
    fn deleting_an_unselected_room_keeps_the_selection() {
        let mut model = two_rooms();
        let cmds = model.apply(Msg::RoomDeleted(id("b"), Ok(())));
        assert!(cmds.is_empty());
        assert_eq!(model.selected, Some(id("a")));
        assert_eq!(room_ids(&model), vec!["a"]);
    }

    #[test]
    fn deleting_the_last_room_leaves_nothing_selected() {
        let mut model = two_rooms();
        model.apply(Msg::RoomDeleted(id("b"), Ok(())));
        model.apply(Msg::Event(event(r#"{"_tag":"RoomDeleted","roomId":"a"}"#)));
        assert!(model.rooms.is_empty());
        assert_eq!(model.selected, None);
        assert!(model.threads.is_empty());
    }

    #[test]
    fn delete_asks_then_confirms_and_keeps_the_room_until_the_server_agrees() {
        let mut model = two_rooms();
        model.intent(Intent::OpenRoomMenu(id("b"), 1.0, 2.0));
        assert!(model.intent(Intent::AskDeleteRoom(id("b"))).is_empty());
        assert_eq!(model.confirm_delete, Some(id("b")));
        assert_eq!(model.room_menu, None, "asking closes the menu");

        model.intent(Intent::CancelDeleteRoom);
        assert_eq!(model.confirm_delete, None);
        assert!(
            model.intent(Intent::ConfirmDeleteRoom).is_empty(),
            "nothing to confirm after cancel"
        );

        model.intent(Intent::AskDeleteRoom(id("b")));
        assert_eq!(
            model.intent(Intent::ConfirmDeleteRoom),
            vec![Cmd::DeleteRoom(id("b"))]
        );
        assert_eq!(model.confirm_delete, None);
        assert_eq!(room_ids(&model), vec!["a", "b"]);

        model.apply(Msg::RoomDeleted(id("b"), Err(ApiError::Rejected(409))));
        assert_eq!(
            room_ids(&model),
            vec!["a", "b"],
            "a refused delete keeps the room"
        );
        assert_eq!(
            model.notice.as_deref(),
            Some("still working on the last message")
        );

        model.apply(Msg::RoomDeleted(id("b"), Ok(())));
        assert_eq!(room_ids(&model), vec!["a"]);
    }

    #[test]
    fn a_delete_from_the_server_closes_a_dialog_for_that_room() {
        let mut model = two_rooms();
        model.intent(Intent::AskDeleteRoom(id("b")));
        model.apply(Msg::Event(event(r#"{"_tag":"RoomDeleted","roomId":"b"}"#)));
        assert_eq!(model.confirm_delete, None);
        assert!(model.intent(Intent::ConfirmDeleteRoom).is_empty());
    }

    #[test]
    fn reconnect_drops_menu_and_dialog_for_rooms_that_are_gone() {
        let mut model = two_rooms();
        model.intent(Intent::AskDeleteRoom(id("b")));
        model.intent(Intent::OpenRoomMenu(id("a"), 1.0, 2.0));

        model.apply(Msg::Event(event(
            r#"{"_tag":"Connected","rooms":[{"id":"a","name":"Alpha","status":"ready","createdAt":1}]}"#,
        )));
        assert_eq!(model.confirm_delete, None, "the dialog's room is gone");
        assert_eq!(
            model.room_menu.as_ref().map(|menu| menu.room.clone()),
            Some(id("a")),
            "the menu's room is still there"
        );
    }

    #[test]
    fn offline_blocks_pin_and_delete() {
        let mut model = two_rooms();
        model.apply(Msg::StreamDown(ApiError::Unreachable("down".into())));

        assert!(model.intent(Intent::PinRoom(id("a"), true)).is_empty());
        assert!(!is_pinned(&model, "a"));

        model.intent(Intent::AskDeleteRoom(id("a")));
        assert!(model.intent(Intent::ConfirmDeleteRoom).is_empty());
        assert_eq!(
            model.confirm_delete,
            Some(id("a")),
            "the dialog waits for a connection"
        );
        assert_eq!(room_ids(&model), vec!["a", "b"]);
    }

    #[test]
    fn ordered_rooms_puts_pinned_first_then_by_creation() {
        let mut model = two_rooms();
        model.apply(Msg::Event(event(
            r#"{"_tag":"RoomCreated","room":{"id":"c","name":"Gamma","status":"ready","createdAt":0}}"#,
        )));
        model.apply(Msg::Event(event(
            r#"{"_tag":"RoomUpdated","room":{"id":"b","name":"Beta","status":"ready","createdAt":2,"pinned":true}}"#,
        )));
        assert_eq!(ordered_ids(&model), vec!["b", "c", "a"]);
    }
}

#[cfg(test)]
mod layout_tests {
    use super::*;

    fn id(value: &str) -> RoomId {
        serde_json::from_str(&format!("\"{value}\"")).expect("room id")
    }

    /// Rooms "a" and "b", online, with "a" selected.
    fn online() -> Model {
        let mut model = Model::default();
        model.apply(Msg::Event(
            serde_json::from_str(
                r#"{"_tag":"Connected","rooms":[{"id":"a","name":"Alpha","status":"ready","createdAt":1},{"id":"b","name":"Beta","status":"ready","createdAt":2}]}"#,
            )
            .expect("server event json"),
        ));
        model
    }

    #[test]
    fn size_class_breakpoints() {
        assert_eq!(size_class(0.0), SizeClass::Compact);
        assert_eq!(size_class(390.0), SizeClass::Compact);
        assert_eq!(size_class(599.9), SizeClass::Compact);
        assert_eq!(size_class(600.0), SizeClass::Medium);
        assert_eq!(size_class(800.0), SizeClass::Medium);
        assert_eq!(size_class(999.9), SizeClass::Medium);
        assert_eq!(size_class(1000.0), SizeClass::Expanded);
        assert_eq!(size_class(1120.0), SizeClass::Expanded);
    }

    #[test]
    fn a_fresh_model_starts_on_a_room_with_agents_closed() {
        let model = Model::default();
        assert_eq!(model.screen, Screen::Room);
        assert!(!model.agents_open);
    }

    #[test]
    fn selecting_a_room_always_shows_the_room() {
        let mut model = online();
        model.intent(Intent::ShowRooms);
        assert_eq!(model.screen, Screen::Rooms);
        assert_eq!(
            model.intent(Intent::SelectRoom(id("b"))),
            vec![Cmd::LoadThread(id("b"))]
        );
        assert_eq!(model.screen, Screen::Room);
        assert_eq!(model.selected, Some(id("b")));
    }

    #[test]
    fn show_rooms_goes_back_to_the_list_and_closes_agents_and_the_room_menu() {
        let mut model = online();
        model.intent(Intent::ToggleAgents);
        model.intent(Intent::OpenRoomMenu(id("a"), 1.0, 2.0));
        assert!(model.intent(Intent::ShowRooms).is_empty());
        assert_eq!(model.screen, Screen::Rooms);
        assert!(!model.agents_open);
        assert_eq!(model.room_menu, None);
        assert_eq!(
            model.selected,
            Some(id("a")),
            "going back keeps the selection"
        );
    }

    #[test]
    fn toggle_agents_flips_and_leaves_the_screen_alone() {
        let mut model = online();
        assert!(model.intent(Intent::ToggleAgents).is_empty());
        assert!(model.agents_open);
        model.intent(Intent::ShowRooms);
        assert!(!model.agents_open, "showing the list closes agents");
        model.intent(Intent::ToggleAgents);
        assert!(model.agents_open);
        assert_eq!(
            model.screen,
            Screen::Rooms,
            "agents do not change the screen"
        );
    }

    #[test]
    fn a_created_room_opens_its_thread_screen() {
        let mut model = online();
        model.intent(Intent::ShowRooms);
        model.new_room = NewRoom::Saving;
        model.apply(Msg::RoomCreated(Ok(serde_json::from_str(
            r#"{"id":"c","name":"Garden","purpose":"","status":"ready","createdAt":3}"#,
        )
        .expect("room json"))));
        assert_eq!(model.screen, Screen::Room);
        assert_eq!(model.selected, Some(id("c")));
    }

    #[test]
    fn a_server_selection_on_connect_does_not_change_the_screen() {
        let mut model = Model::default();
        model.intent(Intent::ShowRooms);
        model.apply(Msg::Event(
            serde_json::from_str(
                r#"{"_tag":"Connected","rooms":[{"id":"a","name":"Alpha","status":"ready","createdAt":1}]}"#,
            )
            .expect("server event json"),
        ));
        assert_eq!(model.selected, Some(id("a")));
        assert_eq!(model.screen, Screen::Rooms);
    }
}
