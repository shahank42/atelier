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
    Drafting,
    Reviewing {
        draft: RoomDraft,
        error: Option<String>,
    },
    Saving {
        draft: RoomDraft,
    },
}

/// Which full page the window shows. Rooms is the normal shell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Rooms,
    Settings,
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
    OpenNewRoom,
    CloseNewRoom,
    DescribeRoom(String),
    BackToDescribe,
    KeepRoom {
        name: String,
        purpose: String,
    },
    Send(String),
    ShowTab(PanelTab),
    OpenSettings,
    CloseSettings,
    SetAppearance(Appearance),
    Zoom(i32),
    /// Which app menu is open (`None` closes it).
    SetMenu(Option<String>),
    /// Which submenu inside the open app menu is open (`None` closes it).
    SetSubmenu(Option<String>),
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
}

#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    LoadThread(RoomId),
    DraftRoom(String),
    CreateRoom { name: String, purpose: String },
    PrefillRoom(RoomDraft),
    ResetNewRoom,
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
    pub page: Page,
    pub zoom: f32,
    pub new_room: NewRoom,
    /// The open app menu, if any.
    pub menu: Option<String>,
    /// The open submenu inside the app menu, if any.
    pub menu_section: Option<String>,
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
            page: Page::Rooms,
            zoom: 1.0,
            new_room: NewRoom::Closed,
            menu: None,
            menu_section: None,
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
            Intent::SelectRoom(id) => self.select(id),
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
            Intent::BackToDescribe => {
                if !matches!(self.new_room, NewRoom::Reviewing { .. }) {
                    return Vec::new();
                }
                self.new_room = NewRoom::Describing { error: None };
                Vec::new()
            }
            Intent::KeepRoom { name, purpose } => {
                let name = name.trim();
                if !matches!(self.new_room, NewRoom::Reviewing { .. })
                    || name.is_empty()
                    || self.connection != ConnectionState::Online
                {
                    return Vec::new();
                }
                let draft = RoomDraft {
                    name: name.to_owned(),
                    purpose: purpose.trim().to_owned(),
                };
                self.new_room = NewRoom::Saving {
                    draft: draft.clone(),
                };
                vec![Cmd::CreateRoom {
                    name: draft.name,
                    purpose: draft.purpose,
                }]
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
            Intent::OpenSettings => {
                self.page = Page::Settings;
                Vec::new()
            }
            Intent::CloseSettings => {
                self.page = Page::Rooms;
                Vec::new()
            }
            Intent::SetMenu(menu) => {
                self.menu = menu;
                self.menu_section = None;
                Vec::new()
            }
            Intent::SetSubmenu(section) => {
                self.menu_section = section;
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
                self.new_room = NewRoom::Reviewing {
                    draft: draft.clone(),
                    error: None,
                };
                vec![Cmd::PrefillRoom(draft)]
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
        let NewRoom::Saving { draft } = std::mem::replace(&mut self.new_room, NewRoom::Closed)
        else {
            return Vec::new();
        };
        match result {
            Ok(room) => {
                let id = room.id.clone();
                self.upsert_room(room);
                self.select(id)
            }
            Err(err) => {
                self.new_room = NewRoom::Reviewing {
                    draft,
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
        assert!(
            model
                .intent(Intent::KeepRoom {
                    name: "Garden".into(),
                    purpose: String::new(),
                })
                .is_empty(),
            "offline blocks creating"
        );
    }

    #[test]
    fn new_room_describe_draft_review_keep() {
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

        let draft = room_draft("Keep Track Of", "Keep track of the garden");
        assert_eq!(
            model.apply(Msg::RoomDrafted(Ok(draft.clone()))),
            vec![Cmd::PrefillRoom(draft.clone())]
        );
        assert_eq!(
            model.new_room,
            NewRoom::Reviewing {
                draft: draft.clone(),
                error: None
            }
        );

        assert!(
            model
                .intent(Intent::KeepRoom {
                    name: "  ".into(),
                    purpose: "anything".into(),
                })
                .is_empty(),
            "a room needs a name"
        );
        assert!(
            matches!(model.new_room, NewRoom::Reviewing { .. }),
            "an unnamed room stays in review"
        );

        assert_eq!(
            model.intent(Intent::KeepRoom {
                name: " Garden ".into(),
                purpose: " Keep track of the garden ".into(),
            }),
            vec![Cmd::CreateRoom {
                name: "Garden".into(),
                purpose: "Keep track of the garden".into(),
            }]
        );
        assert_eq!(
            model.new_room,
            NewRoom::Saving {
                draft: room_draft("Garden", "Keep track of the garden")
            }
        );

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
    fn failed_draft_returns_to_describe_and_back_keeps_the_idea() {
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

        model.intent(Intent::DescribeRoom("Plan a trip".into()));
        assert_eq!(
            model.new_room,
            NewRoom::Drafting,
            "trying again clears the old error"
        );

        let draft = room_draft("Plan A Trip", "Plan a trip");
        model.apply(Msg::RoomDrafted(Ok(draft.clone())));
        assert!(model.intent(Intent::BackToDescribe).is_empty());
        assert_eq!(model.new_room, NewRoom::Describing { error: None });
        assert!(
            model.intent(Intent::BackToDescribe).is_empty(),
            "back only leaves review"
        );
        assert_eq!(model.new_room, NewRoom::Describing { error: None });
    }

    #[test]
    fn failed_create_returns_to_review_with_the_edited_draft() {
        let mut model = online();
        model.intent(Intent::OpenNewRoom);
        model.new_room = NewRoom::Reviewing {
            draft: room_draft("Garden", "Keep track of the garden"),
            error: None,
        };
        model.intent(Intent::KeepRoom {
            name: "Garden".into(),
            purpose: "Keep track of the garden".into(),
        });

        assert!(
            model
                .apply(Msg::RoomCreated(Err(ApiError::Rejected(503))))
                .is_empty()
        );
        assert_eq!(
            model.new_room,
            NewRoom::Reviewing {
                draft: room_draft("Garden", "Keep track of the garden"),
                error: Some("request refused (503)".into()),
            },
            "the edited name and purpose survive a failed save"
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
            "a late draft must not reopen the dialog"
        );
    }

    #[test]
    fn closing_while_saving_creates_nothing_more() {
        let mut model = online();
        model.new_room = NewRoom::Saving {
            draft: room_draft("Garden", ""),
        };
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
    fn late_draft_and_late_create_are_ignored_in_other_states() {
        let mut model = online();
        let draft = room_draft("Plan A Trip", "Plan a trip");
        assert!(
            model.apply(Msg::RoomDrafted(Ok(draft.clone()))).is_empty(),
            "a draft with no dialog open is ignored"
        );
        assert_eq!(model.new_room, NewRoom::Closed);

        model.new_room = NewRoom::Reviewing { draft, error: None };
        assert!(
            model
                .apply(Msg::RoomDrafted(Ok(room_draft("Other", "Other"))))
                .is_empty(),
            "a second draft does not overwrite the review"
        );
        assert!(matches!(model.new_room, NewRoom::Reviewing { .. }));

        let garden =
            room(r#"{"id":"r2","name":"Garden","purpose":"","status":"ready","createdAt":3}"#);
        assert!(
            model.apply(Msg::RoomCreated(Ok(garden))).is_empty(),
            "a save that was never in flight selects nothing"
        );
        assert_eq!(model.rooms.len(), 1);
    }

    #[test]
    fn offline_blocks_describing_and_keeping() {
        let mut model = online();
        model.apply(Msg::StreamDown(ApiError::Unreachable("down".into())));

        model.intent(Intent::OpenNewRoom);
        assert!(
            model
                .intent(Intent::DescribeRoom("Plan a trip".into()))
                .is_empty()
        );
        assert_eq!(model.new_room, NewRoom::Describing { error: None });

        model.new_room = NewRoom::Reviewing {
            draft: room_draft("Garden", "Keep track of the garden"),
            error: None,
        };
        assert!(
            model
                .intent(Intent::KeepRoom {
                    name: "Garden".into(),
                    purpose: "Keep track of the garden".into(),
                })
                .is_empty()
        );
        assert!(
            matches!(model.new_room, NewRoom::Reviewing { .. }),
            "offline keeps the review on screen"
        );
    }
}

#[cfg(test)]
mod menu_tests {
    use super::*;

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
    fn selecting_a_room_leaves_the_menu_alone() {
        let mut model = Model::default();
        model.intent(Intent::SetMenu(Some("app-menu".into())));
        model.intent(Intent::ShowTab(PanelTab::SideThreads));
        assert_eq!(model.menu.as_deref(), Some("app-menu"));
    }
}
