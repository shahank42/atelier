use crate::{Decision, DecisionAction, References, SubagentId, Submission};
use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::api::ApiError;
use crate::cloud::{CloudCmd, CloudMsg, Computer, Link, Notification, Profile, Session};
use crate::protocol::{
    AiSettings, Author, Message, MessageId, Room, RoomDraft, RoomId, RoomStatus, ServerEvent,
    Subagent, SubagentStatus,
};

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

/// Live in-progress Front Desk reply arriving over SSE before the final message commits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StreamingMessage {
    pub id: MessageId,
    pub body: String,
    /// The message this reply answers, known from the first delta so the quote never pops in later.
    pub reply_to: Option<MessageId>,
}

// shortcut: the server posts a failed reply as an ordinary message, so its exact text is the only
// signal; switch to a message status when the protocol has one.
const UNREACHABLE: &str = "I couldn’t reach the assistant. Check your connection and try again.";

/// Where the selected room's reply stands, as the chat shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplyState {
    /// Nothing to wait for, or the reply is already arriving.
    Idle,
    Pending,
    Slow,
    VerySlow,
    Failed,
}

/// How long a reply has been awaited, reported by the app's timer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Patience {
    Slow,
    VerySlow,
}

/// One awaited reply: the room and the message it answers (none for a greeting).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wait {
    pub room: RoomId,
    pub prompt: Option<MessageId>,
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

/// How far the phone's agents drawer is pulled up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Detent {
    /// About half the screen: what needs the user, the groups folded.
    #[default]
    Half,
    /// Nearly the whole screen, the groups open.
    Full,
}

/// Which full page the window shows. Rooms is the normal shell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RightPanelTab {
    #[default]
    Threads,
    Widgets,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SettingsTab {
    #[default]
    General,
    Profile,
    Assistant,
    Cloud,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Rooms,
    Settings,
    Account,
}

/// Atelier Cloud: whether this computer can reach an account at all, and where the account stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CloudState {
    /// No cloud address is configured: the app is only this computer.
    Unavailable,
    SignedOut,
    SigningIn,
    SignedIn {
        email: String,
    },
    /// The last sign-in attempt failed; the sign-in form shows why.
    Error(String),
}

/// The computer the window is showing: this one, or one of the account's computers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    ThisComputer,
    Remote { node_id: String },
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
    AcceptRoomName(MessageId),
    ToggleTask(SubagentId),
    Reply(MessageId, Option<SubagentId>),
    ClearReply,
    Retry(String),
    Decide(Decision),
    ToggleHistory,
    SetDismissed(SubagentId, bool),
    /// Makes one agent the composer's target (replacing any reply). Its results reach the user
    /// through the room's own messages; there is no separate thread screen.
    TargetTask(SubagentId),
    /// Clears the composer's agent target.
    ClearTarget,
    /// Sends the last message again, after the reply to it failed.
    ResendLast,
    /// Folds or unfolds the Working or Settled group in the agents panel.
    ToggleGroup(TaskGroup),
    /// Pulls the phone's agents drawer to a detent.
    SetDetent(Detent),

    /// Shows or hides the rooms rail.
    ToggleRail,
    OpenSettings,
    CloseSettings,
    SetAppearance(Appearance),
    Zoom(i32),
    /// Sets the rail's width in points (auto-collapses below 130, otherwise clamped to 180..=360).
    ResizeRail(f32),
    /// Sets the right panel's width in points (minimum 200).
    ResizePanel(f32),
    SetRightPanelTab(RightPanelTab),
    SetSettingsTab(SettingsTab),
    SaveProfile {
        name: String,
        avatar_url: String,
    },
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
    OpenAccount,
    /// Goes back to Settings from the account page.
    CloseAccount,
    SignIn {
        email: String,
        password: String,
    },
    SignUp {
        email: String,
        password: String,
    },
    SignOut,
    /// Signs back in with a session saved by an earlier launch.
    RestoreSession(Session),
    /// Shows this computer or one of the account's computers. Offline computers are ignored.
    SwitchTarget(Target),
    /// Saves the OpenRouter API key and/or model in Settings.
    SaveAiSettings {
        api_key: String,
        model: String,
    },
    /// Picks one of the preset free models immediately.
    SelectAiModel(String),
    /// Removes the saved OpenRouter API key from the server.
    ClearAiApiKey,
    /// Dismisses the active notification toast.
    DismissNotice,
}

/// Stream messages carry the generation of the connection that sent them. A switch of computer
/// bumps the model's generation, so anything from the connection left behind is ignored.
#[derive(Clone, Debug, PartialEq)]
pub enum Msg {
    Reconnecting {
        generation: u64,
        attempt: u32,
    },
    Event(u64, ServerEvent),
    StreamDown(u64, ApiError),
    /// An HTTP reply, tagged with the generation that was live when the request went out.
    Reply(u64, Box<Msg>),
    ThreadLoaded(RoomId, Result<Vec<Message>, ApiError>),
    SubagentsLoaded(RoomId, Result<Vec<Subagent>, ApiError>),
    AiSettingsLoaded(Result<AiSettings, ApiError>),
    AiSettingsSaved(Result<AiSettings, ApiError>),
    RoomDrafted(Result<RoomDraft, ApiError>),
    RoomCreated(Result<Room, ApiError>),
    Sent(String, Result<Message, ApiError>),
    Waited(Wait, Patience),
    RoomPinned(Result<Room, ApiError>),
    RoomDeleted(RoomId, Result<(), ApiError>),
    Cloud(CloudMsg),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    LoadThread(RoomId),
    LoadSubagents(RoomId),
    LoadAiSettings,
    SaveAiSettings {
        api_key: Option<String>,
        clear_api_key: bool,
        model: Option<String>,
    },
    DraftRoom(String),
    CreateRoom {
        name: String,
        purpose: String,
    },
    CreateOnboardingRoom,
    ResetNewRoom,
    Send(RoomId, Submission),
    SaveAppearance(Appearance),
    SaveZoom(f32),
    SaveDismissals,
    /// Rail width and right panel width, in points.
    SaveLayout(f32, f32),
    SaveProfile(Profile),
    PinRoom(RoomId, bool),
    DeleteRoom(RoomId),
    Cloud(CloudCmd),
    /// Saves the session for the next launch, or forgets it.
    SaveSession(Option<Session>),
    /// Reads the rooms and threads from another computer, or from this one when `None`.
    /// The generation is the one the new connection must tag its messages with.
    Reconnect(u64, Option<Link>),
    /// Gives the API of the computer on screen a renewed connect token.
    Relink(Link),
}

/// The two foldable groups at the foot of the agents panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskGroup {
    Working,
    Settled,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    pub connection: ConnectionState,
    pub rooms: Vec<Room>,
    pub selected: Option<RoomId>,
    pub threads: HashMap<RoomId, Thread>,
    /// Live and completed subagents per room, newest first.
    pub subagents: HashMap<RoomId, Vec<Subagent>>,
    // Live events can populate a room before its first complete snapshot is requested.
    pub task_snapshots_requested: HashSet<RoomId>,
    /// In-flight streaming Front Desk reply per room.
    pub streaming: HashMap<RoomId, Vec<StreamingMessage>>,
    /// Your messages that arrived while a reply was still streaming; they join the thread after it.
    pub held: HashMap<RoomId, Vec<Message>>,
    /// Replies being timed, at most one per room.
    pub waiting: HashMap<RoomId, (Option<MessageId>, Option<Patience>)>,
    pub drafts: HashMap<RoomId, References>,
    pub sending: HashMap<String, (RoomId, Submission)>,
    pub failed: Vec<(RoomId, Submission)>,
    pub history_open: bool,
    pub dismissed: HashMap<RoomId, HashMap<SubagentId, (Option<u64>, i64)>>,
    pub seen: HashMap<(RoomId, SubagentId), (Option<u64>, SubagentStatus, i64)>,
    pub arriving: HashMap<RoomId, Vec<Message>>,

    /// Server-persisted OpenRouter settings.
    pub ai_settings: Option<AiSettings>,
    pub ai_settings_saving: bool,
    pub ai_settings_notice: Option<String>,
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
    /// Active tab in the right panel (Threads or Widgets).
    pub right_panel_tab: RightPanelTab,
    /// Active section in the Settings dialog.
    pub settings_tab: SettingsTab,
    /// User's display name and profile picture (cached locally and synced to Convex when signed in).
    pub profile: Profile,
    /// Which screen a compact window shows.
    pub screen: Screen,
    /// Whether the agents panel (or sheet, when narrow) is open.
    pub agents_open: bool,
    /// How far the phone's agents drawer is pulled up while open.
    pub detent: Detent,
    /// Folded state of the agents panel groups: [Working, Settled]; `true` is open.
    pub groups_open: [bool; 2],
    /// Rooms with a reply the user has not opened yet.
    pub unread: HashSet<RoomId>,
    pub cloud: CloudState,
    /// The account's computers, while signed in.
    pub computers: Vec<Computer>,
    pub notifications: Vec<Notification>,
    pub target: Target,
    /// The connection generation: bumped on every switch of computer.
    pub generation: u64,
}

impl Default for Model {
    fn default() -> Self {
        Self {
            connection: ConnectionState::Connecting { attempt: 1 },
            rooms: Vec::new(),
            selected: None,
            threads: HashMap::new(),
            subagents: HashMap::new(),
            task_snapshots_requested: HashSet::new(),
            streaming: HashMap::new(),
            held: HashMap::new(),
            waiting: HashMap::new(),
            drafts: HashMap::new(),
            sending: HashMap::new(),
            failed: Vec::new(),
            history_open: false,
            dismissed: HashMap::new(),
            seen: HashMap::new(),
            arriving: HashMap::new(),
            ai_settings: None,
            ai_settings_saving: false,
            ai_settings_notice: None,
            notice: None,
            appearance: Appearance::System,
            page: Page::Rooms,
            zoom: 1.0,
            rail_width: 272.0,
            panel_width: 310.0,
            new_room: NewRoom::Closed,
            menu: None,
            menu_section: None,
            room_menu: None,
            confirm_delete: None,
            rail_open: true,
            right_panel_tab: RightPanelTab::Threads,
            settings_tab: SettingsTab::General,
            profile: Profile::default(),
            screen: Screen::Room,
            agents_open: false,
            detent: Detent::Half,
            groups_open: [true, false],
            unread: HashSet::new(),
            cloud: CloudState::Unavailable,
            computers: Vec::new(),
            notifications: Vec::new(),
            target: Target::ThisComputer,
            generation: 0,
        }
    }
}

impl Model {
    /// Called once at start: with a cloud address the account can be used, without one it cannot.
    pub fn set_cloud_configured(&mut self, configured: bool) {
        self.cloud = if configured {
            CloudState::SignedOut
        } else {
            CloudState::Unavailable
        };
    }

    pub fn selected_room(&self) -> Option<&Room> {
        let id = self.selected.as_ref()?;
        self.rooms.iter().find(|room| &room.id == id)
    }

    pub fn room_proposal(&self, id: &MessageId) -> Option<&RoomDraft> {
        let room = self.selected.as_ref()?;
        let last = self.last_message(room)?;
        if last.author != Author::FrontDesk
            || &last.id != id
            || self.sending.values().any(|(target, _)| target == room)
        {
            return None;
        }
        last.room_proposal()
    }

    pub fn selected_thread(&self) -> Option<&Thread> {
        self.threads.get(self.selected.as_ref()?)
    }

    pub fn selected_subagents(&self) -> &[Subagent] {
        self.selected
            .as_ref()
            .and_then(|id| self.subagents.get(id))
            .map_or(&[], Vec::as_slice)
    }

    pub fn selected_streaming(&self) -> &[StreamingMessage] {
        self.selected
            .as_ref()
            .and_then(|r| self.streaming.get(r))
            .map_or(&[], Vec::as_slice)
    }
    pub fn selected_held(&self) -> &[Message] {
        self.selected
            .as_ref()
            .and_then(|r| self.held.get(r))
            .map_or(&[], Vec::as_slice)
    }
    pub fn is_failed_reply(&self, message: &Message) -> bool {
        message.author == Author::FrontDesk && message.body == UNREACHABLE
    }

    pub fn reply_state(&self) -> ReplyState {
        let Some(room) = self.selected_room() else {
            return ReplyState::Idle;
        };
        let Some(Thread::Ready(messages)) = self.selected_thread() else {
            return ReplyState::Idle;
        };
        let last = messages.last();
        if last.is_some_and(|m| self.is_failed_reply(m)) {
            return ReplyState::Failed;
        }
        // Offline, the room's status is stale: the reply may never be heard of on this stream.
        if self.connection != ConnectionState::Online
            || room.status != RoomStatus::Working
            || !self.selected_streaming().is_empty()
            || last.is_some_and(|m| m.author != Author::You)
        {
            return ReplyState::Idle;
        }
        match self.waiting.get(&room.id) {
            Some((prompt, patience)) if prompt.as_ref() == last.map(|m| &m.id) => match patience {
                None => ReplyState::Pending,
                Some(Patience::Slow) => ReplyState::Slow,
                Some(Patience::VerySlow) => ReplyState::VerySlow,
            },
            _ => ReplyState::Pending,
        }
    }

    /// Call after every change. Returns a wait the first time a reply is awaited, to be timed.
    pub fn track_reply(&mut self) -> Option<Wait> {
        let room = self.selected.clone()?;
        match self.reply_state() {
            ReplyState::Idle | ReplyState::Failed => {
                self.waiting.remove(&room);
                None
            }
            ReplyState::Pending | ReplyState::Slow | ReplyState::VerySlow => {
                let prompt = match self.selected_thread() {
                    Some(Thread::Ready(messages)) => messages.last().map(|m| m.id.clone()),
                    _ => None,
                };
                if self.waiting.get(&room).is_some_and(|w| w.0 == prompt) {
                    return None;
                }
                self.waiting.insert(room.clone(), (prompt.clone(), None));
                Some(Wait { room, prompt })
            }
        }
    }

    pub fn references(&self) -> Option<&References> {
        self.selected.as_ref().and_then(|r| self.drafts.get(r))
    }
    pub fn task_selected(&self, id: &SubagentId) -> bool {
        self.references().is_some_and(|d| d.task_ids.contains(id))
    }
    pub fn task_groups(&self) -> [Vec<&Subagent>; 4] {
        use SubagentStatus::*;
        let mut tasks: Vec<_> = self.selected_subagents().iter().collect();
        tasks.sort_by_key(|task| std::cmp::Reverse(task.updated_at));
        let (mut attention, mut working, mut completed, mut history) =
            (vec![], vec![], vec![], vec![]);
        for task in tasks {
            match task.status {
                _ if self.dismissed(task) => history.push(task),
                Failed | NeedsInput | Unknown => attention.push(task),
                Working | Pending | Blocked => working.push(task),
                Done | Cancelled if completed.len() < 5 => completed.push(task),
                Done | Cancelled => history.push(task),
            }
        }
        [attention, working, completed, history]
    }

    /// The agents inbox: what needs the user, what is working, what has settled; newest first.
    pub fn inbox(&self) -> [Vec<&Subagent>; 3] {
        use SubagentStatus::*;
        let mut tasks: Vec<_> = self.selected_subagents().iter().collect();
        tasks.sort_by_key(|task| std::cmp::Reverse(task.updated_at));
        let (mut needs, mut working, mut settled) = (vec![], vec![], vec![]);
        for task in tasks {
            match task.status {
                Failed | NeedsInput | Unknown => needs.push(task),
                Working | Pending | Blocked => working.push(task),
                Done | Cancelled => settled.push(task),
            }
        }
        [needs, working, settled]
    }

    /// The agent the composer is talking to, when there is no reply.
    pub fn target(&self) -> Option<&Subagent> {
        let d = self.references().filter(|d| d.reply_to.is_none())?;
        let id = d.task_ids.first()?;
        self.selected_subagents().iter().find(|a| &a.id == id)
    }

    /// The tasks `entry` handed off: links show where the Front Desk first delegates, not on
    /// every later message about the same task.
    pub fn handoffs<'a>(&self, entry: &'a Message) -> Vec<&'a SubagentId> {
        if entry.author != Author::FrontDesk {
            return vec![];
        }
        let earlier = match self.threads.get(&entry.room_id) {
            Some(Thread::Ready(messages)) => messages.as_slice(),
            _ => &[],
        };
        let earlier = earlier
            .iter()
            .take_while(|m| m.id != entry.id)
            .filter(|m| m.author == Author::FrontDesk);
        entry
            .task_ids
            .iter()
            .filter(|task| !earlier.clone().any(|m| m.task_ids.contains(task)))
            .collect()
    }

    /// The room message that reported this agent's work.
    pub fn report(&self, task: &SubagentId) -> Option<&Message> {
        match self.selected_thread()? {
            Thread::Ready(messages) => messages.iter().rev().find(|m| m.task_ids.contains(task)),
            Thread::Loading => None,
        }
    }

    /// The room's newest message, for the sidebar preview.
    pub fn last_message(&self, room: &RoomId) -> Option<&Message> {
        match self.threads.get(room)? {
            Thread::Ready(messages) => messages.last(),
            Thread::Loading => None,
        }
    }

    pub fn dismissed(&self, task: &Subagent) -> bool {
        matches!(
            task.status,
            SubagentStatus::Failed | SubagentStatus::Done | SubagentStatus::Cancelled
        ) && self
            .dismissed
            .get(&task.room_id)
            .and_then(|rows| rows.get(&task.id))
            == Some(&(task.revision, task.updated_at))
    }

    fn attention_stamp(&self, task: &Subagent) -> Option<(Option<u64>, SubagentStatus, i64)> {
        (task.status.attention() && !self.dismissed(task)).then_some((
            task.revision,
            task.status,
            task.updated_at,
        ))
    }

    pub fn unseen(&self) -> bool {
        self.selected_subagents().iter().any(|a| {
            self.attention_stamp(a).is_some_and(|stamp| {
                self.seen.get(&(a.room_id.clone(), a.id.clone())) != Some(&stamp)
            })
        })
    }
    pub fn mark_seen(&mut self) {
        if self.right_panel_tab == RightPanelTab::Threads
            && let Some(room) = &self.selected
            && let Some(tasks) = self.subagents.get(room)
        {
            for a in tasks {
                if let Some(stamp) = self.attention_stamp(a) {
                    self.seen.insert((room.clone(), a.id.clone()), stamp);
                }
            }
        }
    }
    fn submit(&mut self, room: RoomId, submission: Submission) -> Vec<Cmd> {
        self.sending.insert(
            submission.request_id.clone(),
            (room.clone(), submission.clone()),
        );
        vec![Cmd::Send(room, submission)]
    }
    fn accepted(&mut self, msg: &Message) {
        if msg.author == Author::You
            && let Some(id) = &msg.request_id
        {
            self.sending.remove(id);
            self.failed.retain(|(_, s)| &s.request_id != id);
        }
        if let Some(streams) = self.streaming.get_mut(&msg.room_id) {
            // A reply's "-partial" message takes over the words streamed so far under the reply's id.
            let early = msg.id.as_str().strip_suffix("-partial");
            streams.retain(|m| m.id != msg.id && Some(m.id.as_str()) != early);
        }
    }
    pub fn active_subagent_count(&self) -> usize {
        self.selected_subagents()
            .iter()
            .filter(|subagent| subagent.status == SubagentStatus::Working)
            .count()
    }

    pub fn can_send(&self) -> bool {
        self.connection == ConnectionState::Online && self.selected_room().is_some()
    }
    /// The user's display name in chat: saved profile name, or email local part when signed in,
    /// falling back to "You".
    pub fn display_name(&self) -> &str {
        let name = self.profile.name.trim();
        if !name.is_empty() {
            return name;
        }
        if let CloudState::SignedIn { email } = &self.cloud
            && let Some((local, _)) = email.split_once('@')
            && !local.is_empty()
        {
            return local;
        }
        "You"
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
                self.new_room = NewRoom::Closed;
                self.notice = None;
                self.screen = Screen::Room;
                self.select(id)
            }
            Intent::OpenNewRoom => {
                if self.connection != ConnectionState::Online
                    || matches!(self.new_room, NewRoom::Saving)
                {
                    return Vec::new();
                }
                self.page = Page::Rooms;
                self.new_room = NewRoom::Saving;
                vec![Cmd::CreateOnboardingRoom]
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

            Intent::SetDismissed(id, dismiss) => {
                let Some(task) = self.selected_subagents().iter().find(|a| {
                    a.id == id
                        && matches!(
                            a.status,
                            SubagentStatus::Failed
                                | SubagentStatus::Done
                                | SubagentStatus::Cancelled
                        )
                }) else {
                    return Vec::new();
                };
                let room = task.room_id.clone();
                let stamp = (task.revision, task.updated_at);
                if dismiss {
                    self.dismissed
                        .entry(room.clone())
                        .or_default()
                        .insert(id.clone(), stamp);
                } else if let Some(rows) = self.dismissed.get_mut(&room) {
                    rows.remove(&id);
                }
                vec![Cmd::SaveDismissals]
            }
            Intent::ToggleHistory => {
                self.history_open = !self.history_open;
                Vec::new()
            }
            // The reply's own tasks go with it: clearing a reply never leaves an agent target.
            Intent::ClearReply => {
                if let Some(d) = self.selected.as_ref().and_then(|r| self.drafts.get_mut(r))
                    && d.reply_to.take().is_some()
                {
                    d.task_ids.clear();
                }
                Vec::new()
            }
            // The composer talks to one agent at a time, and a target replaces a reply.
            Intent::ToggleTask(id) => {
                if let Some(room) = self.selected.clone() {
                    let valid = self.selected_subagents().iter().any(|t| t.id == id);
                    let d = self.drafts.entry(room).or_default();
                    if d.reply_to.is_none() && d.task_ids == [id.clone()] {
                        d.task_ids.clear()
                    } else if valid {
                        d.reply_to = None;
                        d.task_ids = vec![id]
                    }
                }
                Vec::new()
            }
            Intent::TargetTask(id) => {
                let Some(room) = self.selected.clone() else {
                    return Vec::new();
                };
                if !self.selected_subagents().iter().any(|t| t.id == id) {
                    return Vec::new();
                }
                let d = self.drafts.entry(room).or_default();
                d.reply_to = None;
                d.task_ids = vec![id];
                Vec::new()
            }
            Intent::ClearTarget => {
                if let Some(d) = self.selected.as_ref().and_then(|r| self.drafts.get_mut(r))
                    && d.reply_to.is_none()
                {
                    d.task_ids.clear();
                }
                Vec::new()
            }
            Intent::ToggleGroup(group) => {
                let i = match group {
                    TaskGroup::Working => 0,
                    TaskGroup::Settled => 1,
                };
                self.groups_open[i] = !self.groups_open[i];
                Vec::new()
            }
            Intent::SetDetent(detent) => {
                self.detent = detent;
                Vec::new()
            }
            Intent::Reply(id, section) => {
                if let Some(room) = self.selected.clone()
                    && let Some(Thread::Ready(messages)) = self.selected_thread()
                    && let Some(msg) = messages.iter().find(|m| m.id == id)
                {
                    let tasks = msg.task_ids.clone();
                    let d = self.drafts.entry(room).or_default();
                    // A reply replaces any agent target; it carries only the message's own tasks.
                    d.task_ids.clear();
                    d.reply_to = Some(id);
                    for task in tasks {
                        if section.as_ref().is_none_or(|s| s == &task)
                            && !d.task_ids.contains(&task)
                        {
                            d.task_ids.push(task)
                        }
                    }
                }
                Vec::new()
            }
            Intent::Retry(id) => {
                if self.can_send()
                    && let Some(i) = self
                        .failed
                        .iter()
                        .position(|(r, s)| Some(r) == self.selected.as_ref() && s.request_id == id)
                {
                    let (room, s) = self.failed.remove(i);
                    return self.submit(room, s);
                }
                Vec::new()
            }
            Intent::ResendLast => {
                if self.can_send()
                    && self.reply_state() == ReplyState::Failed
                    && let Some(room) = self.selected.clone()
                    && !self.sending.values().any(|(r, _)| r == &room)
                    && let Some(Thread::Ready(messages)) = self.threads.get(&room)
                    && let Some(last) = messages.iter().rev().find(|m| m.author == Author::You)
                {
                    let submission = Submission {
                        body: last.body.clone(),
                        request_id: uuid::Uuid::new_v4().to_string(),
                        references: References {
                            reply_to: last.reply_to.clone(),
                            task_ids: last.task_ids.clone(),
                        },
                        decision: None,
                    };
                    return self.submit(room, submission);
                }
                Vec::new()
            }
            Intent::Decide(decision) => {
                if self.can_send()
                    && let Some(room) = self.selected.clone()
                    && self.selected_subagents().iter().any(|a| {
                        a.id == decision.task_id
                            && a.revision == Some(decision.revision)
                            && match decision.action {
                                DecisionAction::Cancel => matches!(
                                    a.status,
                                    SubagentStatus::Working
                                        | SubagentStatus::Pending
                                        | SubagentStatus::Blocked
                                ),
                                _ => a.needs_approval(),
                            }
                    })
                    && !self
                        .sending
                        .values()
                        .chain(&self.failed)
                        .any(|(r, s)| r == &room && s.decision.as_ref() == Some(&decision))
                {
                    return self.submit(
                        room,
                        Submission {
                            body: decision.action.label().into(),
                            request_id: uuid::Uuid::new_v4().to_string(),
                            references: References {
                                task_ids: vec![decision.task_id.clone()],
                                reply_to: None,
                            },
                            decision: Some(decision),
                        },
                    );
                }
                Vec::new()
            }
            Intent::AcceptRoomName(id) => {
                if self.can_send()
                    && self.room_proposal(&id).is_some()
                    && let Some(room) = self.selected.clone()
                {
                    return self.submit(
                        room,
                        Submission {
                            body: "Yes".into(),
                            request_id: uuid::Uuid::new_v4().to_string(),
                            references: References {
                                reply_to: Some(id),
                                task_ids: Vec::new(),
                            },
                            decision: None,
                        },
                    );
                }
                Vec::new()
            }
            Intent::Send(body) => {
                let body = body.trim();
                if self.can_send()
                    && let Some(room) = self.selected.clone()
                    && (!body.is_empty()
                        || self.references().is_some_and(|d| !d.task_ids.is_empty()))
                {
                    let references = self.drafts.remove(&room).unwrap_or_default();
                    return self.submit(
                        room,
                        Submission {
                            body: body.to_owned(),
                            request_id: uuid::Uuid::new_v4().to_string(),
                            references,
                            decision: None,
                        },
                    );
                }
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
                self.detent = Detent::Half;
                Vec::new()
            }
            Intent::OpenAccount => {
                self.page = Page::Account;
                Vec::new()
            }
            Intent::CloseAccount => {
                self.page = Page::Settings;
                Vec::new()
            }
            Intent::SignIn { email, password } => self.start_sign_in(email, password, false),
            Intent::SignUp { email, password } => self.start_sign_in(email, password, true),
            Intent::RestoreSession(session) => {
                if self.cloud != CloudState::SignedOut {
                    return Vec::new();
                }
                self.cloud = CloudState::SigningIn;
                vec![Cmd::Cloud(CloudCmd::Restore(session))]
            }
            Intent::SignOut => {
                if !matches!(self.cloud, CloudState::SignedIn { .. }) {
                    return Vec::new();
                }
                self.sign_out()
            }
            Intent::SwitchTarget(target) => {
                if self.target == target {
                    return Vec::new();
                }
                match target {
                    Target::ThisComputer => self.reconnect(Target::ThisComputer, None),
                    Target::Remote { node_id } => {
                        let online = self
                            .computers
                            .iter()
                            .any(|computer| computer.id == node_id && computer.online);
                        if !online || !matches!(self.cloud, CloudState::SignedIn { .. }) {
                            return Vec::new();
                        }
                        vec![Cmd::Cloud(CloudCmd::ConnectTo(node_id))]
                    }
                }
            }
            Intent::SetSubmenu(section) => {
                self.menu_section = section;
                Vec::new()
            }
            // Dragging only moves the edge; the widths are written once, when the drag ends.
            Intent::SaveLayout => vec![Cmd::SaveLayout(self.rail_width, self.panel_width)],
            Intent::ResizeRail(width) => {
                if width < 130.0 {
                    self.rail_open = false;
                    return Vec::new();
                }
                self.rail_open = true;
                let width = width.clamp(180.0, 360.0);
                if (width - self.rail_width).abs() < f32::EPSILON {
                    return Vec::new();
                }
                self.rail_width = width;
                Vec::new()
            }
            Intent::ResizePanel(width) => {
                let width = width.max(200.0);
                if (width - self.panel_width).abs() < f32::EPSILON {
                    return Vec::new();
                }
                self.panel_width = width;
                Vec::new()
            }
            Intent::SetRightPanelTab(tab) => {
                self.right_panel_tab = tab;
                self.mark_seen();
                Vec::new()
            }
            Intent::SetSettingsTab(tab) => {
                self.settings_tab = tab;
                Vec::new()
            }
            Intent::SaveProfile { name, avatar_url } => {
                let profile = Profile {
                    name: name.trim().to_owned(),
                    avatar_url: avatar_url.trim().to_owned(),
                };
                self.profile = profile.clone();
                let mut cmds = vec![Cmd::SaveProfile(profile.clone())];
                if matches!(self.cloud, CloudState::SignedIn { .. }) {
                    cmds.push(Cmd::Cloud(CloudCmd::UpdateProfile {
                        name: profile.name,
                        avatar_url: profile.avatar_url,
                    }));
                }
                cmds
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
            Intent::SaveAiSettings { api_key, model } => {
                if self.connection != ConnectionState::Online || self.ai_settings_saving {
                    return Vec::new();
                }
                let api_key = api_key.trim().to_owned();
                let model = model.trim().to_owned();
                if api_key.is_empty() && model.is_empty() {
                    return Vec::new();
                }
                self.ai_settings_saving = true;
                self.ai_settings_notice = None;
                vec![Cmd::SaveAiSettings {
                    api_key: (!api_key.is_empty()).then_some(api_key),
                    clear_api_key: false,
                    model: (!model.is_empty()).then_some(model),
                }]
            }
            Intent::SelectAiModel(model) => {
                let model = model.trim().to_owned();
                if self.connection != ConnectionState::Online
                    || self.ai_settings_saving
                    || model.is_empty()
                    || self
                        .ai_settings
                        .as_ref()
                        .is_some_and(|current| current.model == model)
                {
                    return Vec::new();
                }
                self.ai_settings_saving = true;
                self.ai_settings_notice = None;
                vec![Cmd::SaveAiSettings {
                    api_key: None,
                    clear_api_key: false,
                    model: Some(model),
                }]
            }
            Intent::ClearAiApiKey => {
                if self.connection != ConnectionState::Online || self.ai_settings_saving {
                    return Vec::new();
                }
                self.ai_settings_saving = true;
                self.ai_settings_notice = None;
                vec![Cmd::SaveAiSettings {
                    api_key: None,
                    clear_api_key: true,
                    model: None,
                }]
            }
            Intent::DismissNotice => {
                self.notice = None;
                Vec::new()
            }
        }
    }

    pub fn apply(&mut self, msg: Msg) -> Vec<Cmd> {
        match msg {
            Msg::Reconnecting {
                generation,
                attempt,
            } if generation == self.generation => {
                self.connection = ConnectionState::Connecting { attempt };
                Vec::new()
            }
            Msg::StreamDown(generation, err) if generation == self.generation => {
                self.connection = ConnectionState::Offline {
                    reason: err.to_string(),
                };
                Vec::new()
            }
            Msg::Event(generation, event) if generation == self.generation => self.on_event(event),
            // A connection the window has left behind cannot change what it shows.
            Msg::Reply(generation, reply) if generation == self.generation => self.apply(*reply),
            Msg::Reconnecting { .. } | Msg::StreamDown(..) | Msg::Event(..) | Msg::Reply(..) => {
                Vec::new()
            }
            Msg::ThreadLoaded(room, Ok(messages)) => {
                if self.room_exists(&room)
                    || matches!(self.connection, ConnectionState::Connecting { .. })
                {
                    for m in &messages {
                        self.accepted(m);
                    }
                    if let Some(Thread::Ready(previous)) =
                        self.threads.insert(room.clone(), Thread::Ready(messages))
                    {
                        for msg in previous {
                            self.append(msg);
                        }
                    }
                    for msg in self.arriving.remove(&room).unwrap_or_default() {
                        self.append(msg);
                    }
                }
                Vec::new()
            }
            Msg::ThreadLoaded(room, Err(_)) => {
                if matches!(self.threads.get(&room), Some(Thread::Loading)) {
                    self.threads.remove(&room);
                    self.notice = Some("Couldn’t load messages. Reopen the room to retry.".into());
                }
                Vec::new()
            }
            Msg::SubagentsLoaded(room, Ok(subagents)) => {
                if self.room_exists(&room) {
                    for a in subagents.into_iter().rev() {
                        self.upsert_subagent(a)
                    }
                }
                Vec::new()
            }
            Msg::SubagentsLoaded(room, Err(_)) => {
                self.task_snapshots_requested.remove(&room);
                Vec::new()
            }
            Msg::AiSettingsLoaded(Ok(settings)) => {
                self.ai_settings = Some(settings);
                Vec::new()
            }
            Msg::AiSettingsLoaded(Err(_)) => Vec::new(),
            Msg::AiSettingsSaved(Ok(settings)) => {
                self.ai_settings_saving = false;
                self.ai_settings_notice = None;
                self.ai_settings = Some(settings);
                Vec::new()
            }
            Msg::AiSettingsSaved(Err(err)) => {
                self.ai_settings_saving = false;
                self.ai_settings_notice = Some(err.to_string());
                Vec::new()
            }
            Msg::Sent(id, Ok(message)) => {
                self.sending.remove(&id);
                self.accepted(&message);
                self.push_message(message);
                Vec::new()
            }
            Msg::Sent(id, Err(_)) => {
                if let Some(copy) = self.sending.remove(&id) {
                    self.failed.push(copy)
                }
                Vec::new()
            }
            Msg::Waited(wait, patience) => {
                if let Some(current) = self.waiting.get_mut(&wait.room)
                    && current.0 == wait.prompt
                {
                    current.1 = Some(patience);
                }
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
            Msg::Cloud(msg) => self.on_cloud(msg),
        }
    }

    fn start_sign_in(&mut self, email: String, password: String, create: bool) -> Vec<Cmd> {
        if matches!(
            self.cloud,
            CloudState::Unavailable | CloudState::SigningIn | CloudState::SignedIn { .. }
        ) {
            return Vec::new();
        }
        let email = email.trim().to_owned();
        if email.is_empty() || password.is_empty() {
            self.cloud = CloudState::Error("Enter an email and a password.".to_owned());
            return Vec::new();
        }
        self.cloud = CloudState::SigningIn;
        vec![Cmd::Cloud(CloudCmd::SignIn {
            email,
            password,
            create,
        })]
    }

    fn on_cloud(&mut self, msg: CloudMsg) -> Vec<Cmd> {
        match msg {
            CloudMsg::SignedIn(session) => {
                self.cloud = CloudState::SignedIn {
                    email: session.email.clone(),
                };
                vec![Cmd::SaveSession(Some(session))]
            }
            CloudMsg::SignInFailed(reason) => {
                self.cloud = CloudState::Error(reason);
                Vec::new()
            }
            CloudMsg::RestoreFailed => {
                self.cloud = CloudState::SignedOut;
                vec![Cmd::SaveSession(None)]
            }
            CloudMsg::Renewed(refresh_token) => match &self.cloud {
                CloudState::SignedIn { email } => vec![Cmd::SaveSession(Some(Session {
                    email: email.clone(),
                    refresh_token,
                }))],
                _ => Vec::new(),
            },
            CloudMsg::SessionExpired => {
                if !matches!(self.cloud, CloudState::SignedIn { .. }) {
                    return Vec::new();
                }
                self.notice = Some(
                    "Your Atelier Cloud sign-in has ended. Sign in again to see your computers."
                        .to_owned(),
                );
                self.sign_out()
            }
            // Lists that arrive after sign-out are dropped.
            CloudMsg::Computers(computers) => {
                if matches!(self.cloud, CloudState::SignedIn { .. }) {
                    self.computers = computers;
                }
                Vec::new()
            }
            CloudMsg::Notifications(notifications) => {
                if matches!(self.cloud, CloudState::SignedIn { .. }) {
                    self.notifications = notifications;
                }
                Vec::new()
            }
            CloudMsg::Profile(profile) => {
                if matches!(self.cloud, CloudState::SignedIn { .. }) {
                    if !profile.name.trim().is_empty() {
                        self.profile.name = profile.name.trim().to_owned();
                    }
                    if !profile.avatar_url.trim().is_empty() {
                        self.profile.avatar_url = profile.avatar_url.trim().to_owned();
                    }
                    return vec![Cmd::SaveProfile(self.profile.clone())];
                }
                Vec::new()
            }
            CloudMsg::Connected { node_id, link } => {
                if !matches!(self.cloud, CloudState::SignedIn { .. }) {
                    return Vec::new();
                }
                self.reconnect(Target::Remote { node_id }, Some(link))
            }
            // A renewal for a computer that is no longer on screen is dropped.
            CloudMsg::Refreshed { generation, link } => {
                let remote = matches!(self.target, Target::Remote { .. });
                let signed_in = matches!(self.cloud, CloudState::SignedIn { .. });
                if signed_in && remote && generation == self.generation {
                    vec![Cmd::Relink(link)]
                } else {
                    Vec::new()
                }
            }
            CloudMsg::Problem(reason) => {
                self.notice = Some(reason);
                Vec::new()
            }
        }
    }

    /// Drops the account's state and, when a remote computer was showing, goes back to this one.
    fn sign_out(&mut self) -> Vec<Cmd> {
        self.cloud = CloudState::SignedOut;
        self.computers.clear();
        self.notifications.clear();
        let mut cmds = vec![Cmd::Cloud(CloudCmd::SignOut), Cmd::SaveSession(None)];
        if self.target != Target::ThisComputer {
            cmds.extend(self.reconnect(Target::ThisComputer, None));
        }
        cmds
    }

    /// Points the window at another computer: the rooms and threads of the last one are dropped.
    /// Starts a new generation, so the stream of the computer left behind goes quiet.
    fn reconnect(&mut self, target: Target, link: Option<Link>) -> Vec<Cmd> {
        self.generation += 1;
        // Only a remote computer's connect token expires, so only that one is kept fresh.
        let keep = match &target {
            Target::Remote { node_id } => Some((node_id.clone(), self.generation)),
            Target::ThisComputer => None,
        };
        self.target = target;
        self.rooms.clear();
        self.threads.clear();
        self.subagents.clear();
        self.task_snapshots_requested.clear();
        self.streaming.clear();
        self.held.clear();
        self.drafts.clear();
        self.sending.clear();
        self.failed.clear();
        self.seen.clear();
        self.arriving.clear();
        self.ai_settings = None;
        self.ai_settings_saving = false;
        self.ai_settings_notice = None;
        self.selected = None;
        self.room_menu = None;
        self.confirm_delete = None;
        self.connection = ConnectionState::Connecting { attempt: 1 };
        vec![
            Cmd::Reconnect(self.generation, link),
            Cmd::Cloud(CloudCmd::KeepFresh(keep)),
        ]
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
                self.notice = Some(err.to_string());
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
                self.drop_stale_room_ui();
                self.threads.clear();
                self.subagents.clear();
                self.task_snapshots_requested.clear();
                // Threads reload from the server, which already has these in order.
                self.held.clear();
                self.streaming.retain(|id, _| {
                    self.rooms
                        .iter()
                        .any(|r| &r.id == id && r.status == RoomStatus::Working)
                });
                self.arriving.clear();
                self.drafts
                    .retain(|id, _| self.rooms.iter().any(|r| &r.id == id));
                self.failed
                    .retain(|(id, _)| self.rooms.iter().any(|r| &r.id == id));
                self.sending
                    .retain(|_, (id, _)| self.rooms.iter().any(|r| r.id == *id));
                self.seen
                    .retain(|(id, _), _| self.rooms.iter().any(|r| &r.id == id));
                let mut cmds = vec![Cmd::LoadAiSettings];
                let keep = self
                    .selected
                    .take()
                    .filter(|id| self.rooms.iter().any(|room| &room.id == id));
                if let Some(id) =
                    keep.or_else(|| self.ordered_rooms().first().map(|room| room.id.clone()))
                {
                    cmds.extend(self.select(id));
                }
                cmds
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
                if status == RoomStatus::Ready {
                    self.streaming.remove(&room_id);
                    self.release_held(&room_id);
                }
                Vec::new()
            }
            ServerEvent::MessageAdded { message } => {
                if message.author == Author::FrontDesk
                    && self.selected.as_ref() != Some(&message.room_id)
                {
                    self.unread.insert(message.room_id.clone());
                }
                self.accepted(&message);
                self.push_message(message);
                Vec::new()
            }
            ServerEvent::MessageDelta {
                room_id,
                message_id,
                delta,
                reply_to,
            } => {
                if self.room_exists(&room_id)
                    && !matches!(self.threads.get(&room_id),Some(Thread::Ready(ms)) if ms.iter().any(|m|m.id==message_id))
                {
                    let streams = self.streaming.entry(room_id).or_default();
                    if let Some(s) = streams.iter_mut().find(|s| s.id == message_id) {
                        s.body.push_str(&delta)
                    } else {
                        streams.push(StreamingMessage {
                            id: message_id,
                            body: delta,
                            reply_to,
                        })
                    }
                }
                Vec::new()
            }
            ServerEvent::SubagentUpdated { subagent } => {
                self.upsert_subagent(subagent);
                Vec::new()
            }
            ServerEvent::AiSettingsUpdated { settings } => {
                self.ai_settings = Some(settings);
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
        self.subagents.remove(id);
        self.task_snapshots_requested.remove(id);
        self.streaming.remove(id);
        self.held.remove(id);
        self.drafts.remove(id);
        self.failed.retain(|(r, _)| r != id);
        self.sending.retain(|_, (r, _)| r != id);
        self.seen.retain(|(r, _), _| r != id);
        self.arriving.remove(id);
        self.unread.remove(id);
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
        self.unread.remove(&id);
        self.selected = Some(id.clone());
        let mut cmds = Vec::new();
        if !self.threads.contains_key(&id) {
            self.threads.insert(id.clone(), Thread::Loading);
            cmds.push(Cmd::LoadThread(id.clone()));
        }
        if self.task_snapshots_requested.insert(id.clone()) {
            cmds.push(Cmd::LoadSubagents(id));
        }
        cmds
    }

    fn upsert_subagent(&mut self, subagent: Subagent) {
        fn settled(status: SubagentStatus) -> bool {
            use SubagentStatus::*;
            match status {
                Pending | Working | Blocked => false,
                Done | Failed | Cancelled | NeedsInput | Unknown => true,
            }
        }
        if !self.room_exists(&subagent.room_id) {
            return;
        }
        let list = self.subagents.entry(subagent.room_id.clone()).or_default();
        match list.iter_mut().find(|existing| existing.id == subagent.id) {
            // A snapshot and a live event can share a millisecond. A finished
            // revision can only start running again under a new revision.
            Some(existing)
                if (
                    existing.revision,
                    existing.updated_at,
                    settled(existing.status),
                ) > (
                    subagent.revision,
                    subagent.updated_at,
                    settled(subagent.status),
                ) => {}
            Some(existing) => *existing = subagent,
            None => list.insert(0, subagent),
        }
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
        let room = message.room_id.clone();
        let streaming = self.streaming.get(&room).is_some_and(|s| !s.is_empty());
        if message.author == Author::You && streaming {
            let held = self.held.entry(room).or_default();
            if !held.iter().any(|m| m.id == message.id) {
                held.push(message);
            }
            return;
        }
        self.append(message);
        if !streaming {
            self.release_held(&room);
        }
    }
    fn release_held(&mut self, room: &RoomId) {
        for message in self.held.remove(room).unwrap_or_default() {
            self.append(message);
        }
    }
    fn append(&mut self, message: Message) {
        if matches!(self.threads.get(&message.room_id), Some(Thread::Loading)) {
            self.arriving
                .entry(message.room_id.clone())
                .or_default()
                .push(message);
            return;
        }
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
        model.apply(Msg::Event(0, event(
            r#"{"_tag":"Connected","rooms":[{"id":"r1","name":"Travel","status":"ready","createdAt":1}]}"#,
        )));
        model
    }

    #[test]
    fn a_reply_goes_pending_slow_failed_and_cleared() {
        let mut m = online();
        let room = m.selected.clone().unwrap();
        let message = |id: &str, author: &str, body: &str| {
            event(&format!(
                r#"{{"_tag":"MessageAdded","message":{{"id":"{id}","roomId":"r1","author":"{author}","body":"{body}","createdAt":1}}}}"#
            ))
        };
        let status = |s: &str| {
            event(&format!(
                r#"{{"_tag":"RoomStatusChanged","roomId":"r1","status":"{s}"}}"#
            ))
        };
        m.apply(Msg::ThreadLoaded(room.clone(), Ok(vec![])));
        assert_eq!(m.reply_state(), ReplyState::Idle);

        m.apply(Msg::Event(0, message("u1", "you", "Hi")));
        m.apply(Msg::Event(0, status("working")));
        let wait = m.track_reply().expect("a new wait");
        assert_eq!(m.track_reply(), None);
        assert_eq!(m.reply_state(), ReplyState::Pending);
        m.apply(Msg::Waited(wait.clone(), Patience::Slow));
        assert_eq!(m.reply_state(), ReplyState::Slow);
        m.apply(Msg::Waited(wait.clone(), Patience::VerySlow));
        assert_eq!(m.reply_state(), ReplyState::VerySlow);

        m.apply(Msg::StreamDown(0, ApiError::Unreachable("gone".into())));
        assert_eq!(m.reply_state(), ReplyState::Idle);
        m.connection = ConnectionState::Online;

        m.apply(Msg::Event(0, message("f1", "front_desk", UNREACHABLE)));
        assert_eq!(m.reply_state(), ReplyState::Failed);
        assert_eq!(m.track_reply(), None);
        let sent = m.intent(Intent::ResendLast);
        assert!(matches!(sent.as_slice(), [Cmd::Send(_, s)] if s.body == "Hi"));
        assert!(m.intent(Intent::ResendLast).is_empty());

        // A late timer for an answered prompt changes nothing.
        m.apply(Msg::Event(0, message("u2", "you", "Hi")));
        assert!(m.track_reply().is_some());
        m.apply(Msg::Waited(wait, Patience::VerySlow));
        assert_eq!(m.reply_state(), ReplyState::Pending);
        m.apply(Msg::Event(0, message("f2", "front_desk", "Done")));
        assert_eq!(m.reply_state(), ReplyState::Idle);
        m.apply(Msg::Event(0, status("ready")));
        assert_eq!(m.track_reply(), None);
        assert!(m.waiting.is_empty());
    }

    #[test]
    fn a_streaming_reply_carries_its_quote_before_completion() {
        let mut m = online();
        let room = m.selected.clone().unwrap();
        m.apply(Msg::ThreadLoaded(room, Ok(vec![])));
        m.apply(Msg::Event(
            0,
            event(r#"{"_tag":"MessageDelta","roomId":"r1","messageId":"A","delta":"Hi","replyTo":"Q"}"#),
        ));
        m.apply(Msg::Event(
            0,
            event(r#"{"_tag":"MessageDelta","roomId":"r1","messageId":"A","delta":" there"}"#),
        ));
        let live = &m.selected_streaming()[0];
        assert_eq!(live.body, "Hi there");
        assert_eq!(live.reply_to.as_ref().map(|r| r.as_str()), Some("Q"));
    }

    #[test]
    fn a_message_sent_during_a_stream_waits_below_it() {
        let mut m = online();
        let room = m.selected.clone().unwrap();
        m.apply(Msg::ThreadLoaded(room.clone(), Ok(vec![])));
        m.apply(Msg::Event(
            0,
            event(r#"{"_tag":"MessageDelta","roomId":"r1","messageId":"A","delta":"Here"}"#),
        ));
        m.apply(Msg::Event(0, event(
            r#"{"_tag":"MessageAdded","message":{"id":"B","roomId":"r1","author":"you","body":"And?","createdAt":3}}"#,
        )));
        assert!(matches!(m.selected_thread(), Some(Thread::Ready(rows)) if rows.is_empty()));
        assert_eq!(m.selected_held().len(), 1);
        m.apply(Msg::Event(0, event(
            r#"{"_tag":"MessageAdded","message":{"id":"A","roomId":"r1","author":"front_desk","body":"Here it is","createdAt":2}}"#,
        )));
        assert!(m.selected_held().is_empty());
        let order: Vec<_> = match m.selected_thread() {
            Some(Thread::Ready(rows)) => rows.iter().map(|r| r.id.as_str().to_owned()).collect(),
            _ => vec![],
        };
        assert_eq!(order, ["A", "B"]);
    }

    #[test]
    fn a_partial_message_takes_over_its_replys_stream() {
        let mut m = online();
        let room = m.selected.clone().unwrap();
        m.apply(Msg::ThreadLoaded(room, Ok(vec![])));
        m.apply(Msg::Event(
            0,
            event(r#"{"_tag":"MessageDelta","roomId":"r1","messageId":"A","delta":"On it"}"#),
        ));
        m.apply(Msg::Event(
            0,
            event(r#"{"_tag":"MessageDelta","roomId":"r1","messageId":"B","delta":"Hi"}"#),
        ));
        m.apply(Msg::Event(0, event(
            r#"{"_tag":"MessageAdded","message":{"id":"A-partial","roomId":"r1","author":"front_desk","body":"On it","createdAt":2}}"#,
        )));
        assert_eq!(m.selected_streaming().len(), 1);
        assert_eq!(m.selected_streaming()[0].body, "Hi");
    }

    #[test]
    fn interleaved_streams_close_independently_across_reconnect() {
        let mut m = online();
        let rooms = r#"{"_tag":"Connected","rooms":[{"id":"r0","name":"First","status":"ready","createdAt":0},{"id":"r1","name":"Travel","status":"working","createdAt":1}]}"#;
        let room = m.selected.clone().unwrap();
        m.apply(Msg::ThreadLoaded(room.clone(), Ok(vec![])));
        let delta = |id: &str| {
            event(&format!(
                r#"{{"_tag":"MessageDelta","roomId":"r1","messageId":"{id}","delta":"{id}"}}"#
            ))
        };
        for id in ["A", "B", "A"] {
            m.apply(Msg::Event(0, delta(id)));
        }
        assert_eq!(m.selected_streaming().len(), 2);
        let b = event(
            r#"{"_tag":"MessageAdded","message":{"id":"B","roomId":"r1","author":"front_desk","body":"B","createdAt":2}}"#,
        );
        m.apply(Msg::Event(0, b.clone()));
        m.apply(Msg::Event(0, delta("B")));
        assert_eq!(m.selected_streaming().len(), 1);
        m.apply(Msg::Event(0, event(rooms)));
        m.apply(Msg::Event(0, b));
        m.apply(Msg::ThreadLoaded(room.clone(), Ok(vec![])));
        assert_eq!(m.selected, Some(room));
        assert_eq!(m.selected_streaming()[0].body, "AA");
        assert!(matches!(m.selected_thread(),Some(Thread::Ready(rows)) if rows.len()==1));
    }

    #[test]
    fn reply_and_agent_target_replace_each_other() {
        let mut m = online();
        let room = m.selected.clone().unwrap();
        let msg: Message = serde_json::from_str(
            r#"{"id":"m","roomId":"r1","author":"front_desk","body":"Places","createdAt":2}"#,
        )
        .unwrap();
        let task: Subagent = serde_json::from_str(r#"{"id":"a","roomId":"r1","name":"Prices","revision":1,"role":"","task":"","status":"working","inputKind":null,"summary":"","output":"","createdAt":1,"updatedAt":1}"#).unwrap();
        m.apply(Msg::ThreadLoaded(room.clone(), Ok(vec![msg.clone()])));
        m.apply(Msg::SubagentsLoaded(room, Ok(vec![task.clone()])));
        m.intent(Intent::ToggleTask(task.id.clone()));
        assert_eq!(m.references().unwrap().task_ids, vec![task.id.clone()]);
        m.intent(Intent::Reply(msg.id.clone(), None));
        let d = m.references().unwrap();
        assert!(
            d.reply_to.is_some() && d.task_ids.is_empty(),
            "reply replaces target"
        );
        m.intent(Intent::TargetTask(task.id.clone()));
        let d = m.references().unwrap();
        assert!(
            d.reply_to.is_none() && d.task_ids == [task.id.clone()],
            "target replaces reply"
        );
        assert_eq!(m.target().map(|a| &a.id), Some(&task.id));
        m.intent(Intent::ClearTarget);
        assert!(m.target().is_none(), "× clears the target");
    }

    #[test]
    fn a_task_links_only_where_the_front_desk_first_hands_it_off() {
        let mut m = online();
        let room = m.selected.clone().unwrap();
        let rows: Vec<Message> = serde_json::from_str(
            r#"[{"id":"1","roomId":"r1","author":"front_desk","body":"I'll start","taskIds":["a"],"createdAt":1},
                {"id":"2","roomId":"r1","author":"you","body":"spill it","taskIds":["a"],"createdAt":2},
                {"id":"3","roomId":"r1","author":"front_desk","body":"Result","taskIds":["a","b"],"createdAt":3}]"#,
        )
        .unwrap();
        m.apply(Msg::ThreadLoaded(room, Ok(rows.clone())));
        let linked = |i: usize| m.handoffs(&rows[i]).len();
        assert_eq!((linked(0), linked(1), linked(2)), (1, 0, 1));
        assert_eq!(m.handoffs(&rows[2]), [&rows[2].task_ids[1]]);
    }

    #[test]
    fn reply_in_another_room_marks_it_unread_until_opened() {
        let mut m = online();
        let other = r#"{"_tag":"RoomCreated","room":{"id":"r9","name":"Other","status":"ready","createdAt":9}}"#;
        m.apply(Msg::Event(0, serde_json::from_str(other).unwrap()));
        let added = r#"{"_tag":"MessageAdded","message":{"id":"x","roomId":"r9","author":"front_desk","body":"hi","createdAt":10}}"#;
        m.apply(Msg::Event(0, serde_json::from_str(added).unwrap()));
        let r9: RoomId = serde_json::from_str("\"r9\"").unwrap();
        assert!(m.unread.contains(&r9));
        m.intent(Intent::SelectRoom(r9.clone()));
        assert!(!m.unread.contains(&r9));
    }

    #[test]
    fn reference_only_retry_keeps_id_and_newer_selection() {
        let mut m = online();
        let room = m.selected.clone().unwrap();
        let msg:Message=serde_json::from_str(r#"{"id":"m","roomId":"r1","author":"front_desk","body":"Places","taskIds":["a","b","a"],"createdAt":2}"#).unwrap();
        let id = msg.id.clone();
        let a = msg.task_ids[0].clone();
        m.apply(Msg::ThreadLoaded(room.clone(), Ok(vec![msg])));
        m.intent(Intent::Reply(id.clone(), Some(a.clone())));
        assert_eq!(m.references().unwrap().task_ids.len(), 1);
        m.intent(Intent::Reply(id.clone(), None));
        let sent = m.intent(Intent::Send(String::new()));
        let [Cmd::Send(_, s)] = sent.as_slice() else {
            panic!("send expected")
        };
        assert_eq!(s.references.task_ids.len(), 2);
        assert_eq!(serde_json::to_value(s).unwrap()["replyTo"], "m");
        m.intent(Intent::Reply(id, Some(a.clone())));
        m.apply(Msg::Sent(
            s.request_id.clone(),
            Err(ApiError::Unreachable("offline".into())),
        ));
        assert_eq!(m.intent(Intent::Retry(s.request_id.clone())), sent);
        assert!(m.intent(Intent::Retry(s.request_id.clone())).is_empty());
        assert_eq!(m.references().unwrap().task_ids, vec![a]);
        let mut receipt: Message = serde_json::from_str(
            r#"{"id":"u","roomId":"r1","author":"you","body":"","createdAt":3}"#,
        )
        .unwrap();
        receipt.request_id = Some(s.request_id.clone());
        m.apply(Msg::Event(
            0,
            ServerEvent::MessageAdded { message: receipt },
        ));
        m.apply(Msg::Sent(
            s.request_id.clone(),
            Err(ApiError::Rejected(400)),
        ));
        assert!(m.failed.is_empty() && m.sending.is_empty());
    }

    #[test]
    fn attention_is_distinct_from_resolution_and_revisions_are_guarded() {
        let mut m = online();
        m.intent(Intent::SetRightPanelTab(RightPanelTab::Widgets));
        let mut task:Subagent=serde_json::from_str(r#"{"id":"t","roomId":"r1","name":"Travel","role":"","task":"","status":"needs_input","revision":1,"summary":"Which day?","output":"","createdAt":0,"updatedAt":1}"#).unwrap();
        m.upsert_subagent(task.clone());
        assert!(m.unseen());
        m.intent(Intent::SetRightPanelTab(RightPanelTab::Threads));
        assert!(!m.unseen());
        assert_eq!(m.selected_subagents()[0].status, SubagentStatus::NeedsInput);
        m.intent(Intent::SetRightPanelTab(RightPanelTab::Widgets));
        let stale = task.clone();
        task.revision = Some(2);
        m.upsert_subagent(task.clone());
        m.upsert_subagent(stale);
        assert!(m.unseen());
        let decide = |revision| {
            Intent::Decide(Decision {
                task_id: task.id.clone(),
                revision,
                action: DecisionAction::Confirm,
            })
        };
        assert!(m.intent(decide(1)).is_empty());
        assert!(m.intent(decide(2)).is_empty());
        task.input_kind = Some(crate::protocol::InputKind::Approval);
        task.updated_at += 1;
        m.upsert_subagent(task.clone());
        assert_eq!(m.intent(decide(2)).len(), 1);
        assert!(m.intent(decide(2)).is_empty());
    }

    #[test]
    fn only_the_current_room_proposal_can_be_accepted_once() {
        let mut model = Model::default();
        model.apply(Msg::Event(0, event(
            r#"{"_tag":"Connected","rooms":[{"id":"r1","name":"New room","status":"ready","createdAt":1}]}"#,
        )));
        let room = model.selected.clone().unwrap();
        model.apply(Msg::ThreadLoaded(room.clone(), Ok(Vec::new())));
        model.apply(Msg::Event(0, event(r#"{"_tag":"MessageAdded","message":{"id":"m1","roomId":"r1","author":"front_desk","body":"Describe it","setup":"purpose","createdAt":2}}"#)));
        let initial = model.last_message(&room).unwrap().id.clone();
        assert!(model.room_proposal(&initial).is_none());
        model.apply(Msg::Event(0, event(r#"{"_tag":"MessageAdded","message":{"id":"m2","roomId":"r1","author":"front_desk","body":"Suggestion","setup":{"name":"Garden","purpose":"Plan planting"},"createdAt":3}}"#)));
        let id = model.last_message(&room).unwrap().id.clone();
        assert_eq!(
            model.room_proposal(&id),
            Some(&room_draft("Garden", "Plan planting"))
        );
        assert!(model.intent(Intent::AcceptRoomName(initial)).is_empty());
        let accept = Intent::AcceptRoomName(id.clone());
        assert!(
            matches!(model.intent(accept.clone()).as_slice(), [Cmd::Send(r,s)] if r == &room && s.body == "Yes" && s.references.reply_to.as_ref() == Some(&id))
        );
        assert!(model.intent(accept).is_empty());
        model.apply(Msg::Event(0, event(r#"{"_tag":"RoomUpdated","room":{"id":"r1","name":"Garden","purpose":"Plan planting","status":"ready","createdAt":1}}"#)));
        assert_eq!(model.selected_room().unwrap().name, "Garden");
    }

    #[test]
    fn connect_select_send_and_dedupe_round_trip() {
        let mut model = Model::default();
        let cmds = model.apply(Msg::Event(0, event(
            r#"{"_tag":"Connected","rooms":[{"id":"r1","name":"Travel","status":"ready","createdAt":1}]}"#,
        )));
        assert_eq!(model.connection, ConnectionState::Online);
        let room = model.selected.clone().expect("first room selected");
        assert_eq!(
            cmds,
            vec![
                Cmd::LoadAiSettings,
                Cmd::LoadThread(room.clone()),
                Cmd::LoadSubagents(room.clone()),
            ]
        );
        assert!(
            matches!(model.intent(Intent::Send("hi".into())).as_slice(),[Cmd::Send(r,s)] if r==&room&&s.body=="hi")
        );
        model.apply(Msg::ThreadLoaded(room.clone(), Ok(Vec::new())));
        let added = r#"{"_tag":"MessageAdded","message":{"id":"m1","roomId":"r1","author":"you","body":"hi","createdAt":2}}"#;
        model.apply(Msg::Event(0, event(added)));
        model.apply(Msg::Event(0, event(added)));
        model.apply(Msg::Event(
            0,
            event(r#"{"_tag":"RoomStatusChanged","roomId":"r1","status":"working"}"#),
        ));
        assert!(
            matches!(model.selected_thread(), Some(Thread::Ready(messages)) if messages.len() == 1)
        );
        assert!(
            !model.intent(Intent::Send("again".into())).is_empty(),
            "busy room accepts sending"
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

        model.apply(Msg::StreamDown(0, ApiError::Unreachable("down".into())));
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
    fn new_room_creates_onboarding_room_and_selects_it() {
        let mut model = online();
        assert_eq!(
            model.intent(Intent::OpenNewRoom),
            vec![Cmd::CreateOnboardingRoom]
        );
        assert_eq!(model.new_room, NewRoom::Saving);
        assert!(
            model.intent(Intent::OpenNewRoom).is_empty(),
            "clicking new room twice while saving sends nothing more"
        );

        let garden =
            room(r#"{"id":"r2","name":"New room","purpose":"","status":"ready","createdAt":3}"#);
        assert_eq!(
            model.apply(Msg::RoomCreated(Ok(garden.clone()))),
            vec![
                Cmd::LoadThread(garden.id.clone()),
                Cmd::LoadSubagents(garden.id.clone()),
            ]
        );
        assert_eq!(model.new_room, NewRoom::Closed);
        assert_eq!(model.selected, Some(garden.id));
        assert!(model.rooms.iter().any(|room| room.name == "New room"));
    }

    #[test]
    fn failed_create_shows_notice_and_adds_no_room() {
        let mut model = online();
        model.intent(Intent::OpenNewRoom);
        assert_eq!(model.new_room, NewRoom::Saving);

        assert!(
            model
                .apply(Msg::RoomCreated(Err(ApiError::Rejected(503))))
                .is_empty()
        );
        assert_eq!(model.new_room, NewRoom::Closed);
        assert_eq!(model.notice.as_deref(), Some("request refused (503)"));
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
    fn offline_blocks_creating_a_new_room() {
        let mut model = online();
        model.apply(Msg::StreamDown(0, ApiError::Unreachable("down".into())));

        assert!(model.intent(Intent::OpenNewRoom).is_empty());
        assert_eq!(model.new_room, NewRoom::Closed);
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
            model.intent(Intent::ResizeRail(150.0)).is_empty(),
            "a drag move writes nothing to disk"
        );
        assert!(model.intent(Intent::ResizePanel(900.0)).is_empty());
        assert_eq!((model.rail_width, model.panel_width), (180.0, 900.0));
        assert!(model.rail_open);
        assert_eq!(
            model.intent(Intent::SaveLayout),
            vec![Cmd::SaveLayout(180.0, 900.0)]
        );
        // Dragging the rail below the auto-collapse threshold closes it while preserving width.
        assert!(model.intent(Intent::ResizeRail(100.0)).is_empty());
        assert!(!model.rail_open);
        assert_eq!(model.rail_width, 180.0);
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
        model.apply(Msg::Event(0, event(
            r#"{"_tag":"Connected","rooms":[{"id":"a","name":"Alpha","status":"ready","createdAt":1},{"id":"b","name":"Beta","status":"ready","createdAt":2}]}"#,
        )));
        model
    }

    #[test]
    fn dismissal_survives_restart_but_never_hides_new_work_or_a_decision() {
        let mut model = two_rooms();
        let mut task: Subagent = serde_json::from_value(serde_json::json!({
            "id":"x","name":"Plan","roomId":"a","role":"","task":"","status":"failed",
            "revision":1,"summary":"","output":"","createdAt":0,"updatedAt":1
        }))
        .unwrap();
        model.upsert_subagent(task.clone());
        model.intent(Intent::ToggleTask(task.id.clone()));
        assert!(model.unseen());
        assert_eq!(
            model.intent(Intent::SetDismissed(task.id.clone(), true)),
            vec![Cmd::SaveDismissals]
        );
        assert!(model.task_selected(&task.id));
        assert!(!model.unseen());
        let mut restarted = two_rooms();
        restarted.dismissed =
            serde_json::from_value(serde_json::to_value(model.dismissed).unwrap()).unwrap();
        restarted.upsert_subagent(task.clone());
        assert_eq!(restarted.task_groups()[3], vec![&task]);
        restarted.intent(Intent::SetDismissed(task.id.clone(), false));
        assert_eq!(restarted.task_groups()[0], vec![&task]);
        restarted.intent(Intent::SetDismissed(task.id.clone(), true));
        task.revision = Some(2);
        restarted.upsert_subagent(task.clone());
        assert!(restarted.unseen());
        for status in [
            SubagentStatus::Working,
            SubagentStatus::NeedsInput,
            SubagentStatus::Unknown,
        ] {
            task.status = status;
            task.updated_at += 1;
            restarted.upsert_subagent(task.clone());
            assert!(
                restarted
                    .intent(Intent::SetDismissed(task.id.clone(), true))
                    .is_empty()
            );
            assert!(restarted.task_groups()[3].is_empty());
        }
    }

    #[test]
    fn reconnect_recovers_missed_tasks_even_after_a_live_update_in_another_room() {
        let mut model = two_rooms();
        model.intent(Intent::SetRightPanelTab(RightPanelTab::Widgets));
        model.apply(Msg::StreamDown(0, ApiError::Unreachable("offline".into())));
        let cmds = model.apply(Msg::Event(
            0,
            ServerEvent::Connected {
                rooms: model.rooms.clone(),
            },
        ));
        assert!(cmds.contains(&Cmd::LoadSubagents(id("a"))));
        let task = |name: &str, status: &str| -> Subagent {
            serde_json::from_value(serde_json::json!({
                "id":name,"name":name,"roomId":"b","role":"","task":"","status":status,
                "revision":1,"summary":"","output":"","createdAt":0,"updatedAt":1
            }))
            .unwrap()
        };
        let live = task("one", "done");
        model.apply(Msg::Event(
            0,
            ServerEvent::SubagentUpdated {
                subagent: live.clone(),
            },
        ));
        let select = model.intent(Intent::SelectRoom(id("b")));
        assert!(select.contains(&Cmd::LoadSubagents(id("b"))));
        model.apply(Msg::SubagentsLoaded(
            id("b"),
            Ok(vec![
                task("one", "working"),
                task("two", "done"),
                task("three", "done"),
                task("four", "needs_input"),
                task("five", "failed"),
            ]),
        ));
        let tasks = model.selected_subagents();
        assert_eq!(tasks.len(), 5);
        assert!(tasks.contains(&live));
        assert_eq!(
            tasks
                .iter()
                .filter(|t| t.status == SubagentStatus::Done)
                .count(),
            3
        );
        assert!(tasks.iter().any(|t| t.status == SubagentStatus::NeedsInput));
        assert!(tasks.iter().any(|t| t.status == SubagentStatus::Failed));
        assert!(model.unseen());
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

        model.apply(Msg::Event(0, event(
            r#"{"_tag":"RoomUpdated","room":{"id":"b","name":"Beta","status":"ready","createdAt":2,"pinned":false}}"#,
        )));
        assert!(!is_pinned(&model, "b"), "an unpin event unpins the room");
        assert_eq!(ordered_ids(&model), vec!["a", "b"]);

        model.apply(Msg::Event(0, event(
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
        model.apply(Msg::Event(
            0,
            event(r#"{"_tag":"RoomDeleted","roomId":"b"}"#),
        ));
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
        model.apply(Msg::Event(0, event(
            r#"{"_tag":"RoomCreated","room":{"id":"c","name":"Gamma","status":"ready","createdAt":3,"pinned":true}}"#,
        )));
        model.intent(Intent::SelectRoom(id("b")));

        let cmds = model.apply(Msg::Event(
            0,
            event(r#"{"_tag":"RoomDeleted","roomId":"b"}"#),
        ));
        assert_eq!(model.selected, Some(id("c")), "the pinned room comes first");
        assert_eq!(
            cmds,
            vec![Cmd::LoadThread(id("c")), Cmd::LoadSubagents(id("c"))]
        );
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
        model.apply(Msg::Event(
            0,
            event(r#"{"_tag":"RoomDeleted","roomId":"a"}"#),
        ));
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
        model.apply(Msg::Event(
            0,
            event(r#"{"_tag":"RoomDeleted","roomId":"b"}"#),
        ));
        assert_eq!(model.confirm_delete, None);
        assert!(model.intent(Intent::ConfirmDeleteRoom).is_empty());
    }

    #[test]
    fn reconnect_drops_menu_and_dialog_for_rooms_that_are_gone() {
        let mut model = two_rooms();
        model.intent(Intent::AskDeleteRoom(id("b")));
        model.intent(Intent::OpenRoomMenu(id("a"), 1.0, 2.0));

        model.apply(Msg::Event(0, event(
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
        model.apply(Msg::StreamDown(0, ApiError::Unreachable("down".into())));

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
        model.apply(Msg::Event(0, event(
            r#"{"_tag":"RoomCreated","room":{"id":"c","name":"Gamma","status":"ready","createdAt":0}}"#,
        )));
        model.apply(Msg::Event(0, event(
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
        model.apply(Msg::Event(0,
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
            vec![Cmd::LoadThread(id("b")), Cmd::LoadSubagents(id("b"))]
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
        model.apply(Msg::Event(0,
            serde_json::from_str(
                r#"{"_tag":"Connected","rooms":[{"id":"a","name":"Alpha","status":"ready","createdAt":1}]}"#,
            )
            .expect("server event json"),
        ));
        assert_eq!(model.selected, Some(id("a")));
        assert_eq!(model.screen, Screen::Rooms);
    }
}

#[cfg(test)]
mod cloud_tests {
    use super::*;

    fn session(email: &str) -> Session {
        Session {
            email: email.to_owned(),
            refresh_token: "refresh-1".to_owned(),
        }
    }

    fn computer(id: &str, online: bool) -> Computer {
        Computer {
            id: id.to_owned(),
            name: format!("Desk {id}"),
            online,
            active_tasks: 0,
        }
    }

    fn configured() -> Model {
        let mut model = Model::default();
        model.set_cloud_configured(true);
        model
    }

    fn signed_in() -> Model {
        let mut model = configured();
        model.apply(Msg::Cloud(CloudMsg::SignedIn(session("a@example.com"))));
        model.apply(Msg::Cloud(CloudMsg::Computers(vec![
            computer("n1", true),
            computer("n2", false),
        ])));
        model
    }

    fn link() -> Link {
        Link {
            base: "https://tunnel.example".to_owned(),
            token: "connect-1".to_owned(),
        }
    }

    #[test]
    fn without_a_cloud_address_nothing_signs_in_or_reaches_the_network() {
        let mut model = Model::default();
        assert_eq!(model.cloud, CloudState::Unavailable);
        assert!(
            model
                .intent(Intent::SignIn {
                    email: "a@example.com".into(),
                    password: "pw".into(),
                })
                .is_empty()
        );
        assert!(
            model
                .intent(Intent::RestoreSession(session("a@example.com")))
                .is_empty()
        );
        assert_eq!(model.cloud, CloudState::Unavailable);
    }

    #[test]
    fn sign_in_needs_an_email_and_a_password() {
        let mut model = configured();
        assert!(
            model
                .intent(Intent::SignIn {
                    email: "  ".into(),
                    password: "pw".into(),
                })
                .is_empty()
        );
        assert_eq!(
            model.cloud,
            CloudState::Error("Enter an email and a password.".into())
        );
        assert!(
            model
                .intent(Intent::SignUp {
                    email: "a@example.com".into(),
                    password: String::new(),
                })
                .is_empty()
        );
    }

    #[test]
    fn sign_in_trims_the_email_and_waits_for_the_answer() {
        let mut model = configured();
        assert_eq!(
            model.intent(Intent::SignIn {
                email: " a@example.com ".into(),
                password: "pw".into(),
            }),
            vec![Cmd::Cloud(CloudCmd::SignIn {
                email: "a@example.com".into(),
                password: "pw".into(),
                create: false,
            })]
        );
        assert_eq!(model.cloud, CloudState::SigningIn);
        assert!(
            model
                .intent(Intent::SignIn {
                    email: "a@example.com".into(),
                    password: "pw".into(),
                })
                .is_empty(),
            "a second sign-in while one is out sends nothing"
        );
    }

    #[test]
    fn create_account_uses_the_sign_up_flow() {
        let mut model = configured();
        assert_eq!(
            model.intent(Intent::SignUp {
                email: "new@example.com".into(),
                password: "pw".into(),
            }),
            vec![Cmd::Cloud(CloudCmd::SignIn {
                email: "new@example.com".into(),
                password: "pw".into(),
                create: true,
            })]
        );
    }

    #[test]
    fn a_good_sign_in_saves_the_session_and_a_refused_one_says_why() {
        let mut model = configured();
        model.intent(Intent::SignIn {
            email: "a@example.com".into(),
            password: "pw".into(),
        });
        model.apply(Msg::Cloud(CloudMsg::SignInFailed(
            "Couldn't sign in. Check your email and password.".into(),
        )));
        assert_eq!(
            model.cloud,
            CloudState::Error("Couldn't sign in. Check your email and password.".into())
        );

        model.intent(Intent::SignIn {
            email: "a@example.com".into(),
            password: "pw".into(),
        });
        assert_eq!(
            model.apply(Msg::Cloud(CloudMsg::SignedIn(session("a@example.com")))),
            vec![Cmd::SaveSession(Some(session("a@example.com")))]
        );
        assert_eq!(
            model.cloud,
            CloudState::SignedIn {
                email: "a@example.com".into()
            }
        );
    }

    #[test]
    fn a_refused_saved_session_is_forgotten_and_an_unreachable_one_is_kept() {
        let mut model = configured();
        assert_eq!(
            model.intent(Intent::RestoreSession(session("a@example.com"))),
            vec![Cmd::Cloud(CloudCmd::Restore(session("a@example.com")))]
        );
        assert_eq!(
            model.apply(Msg::Cloud(CloudMsg::RestoreFailed)),
            vec![Cmd::SaveSession(None)]
        );
        assert_eq!(model.cloud, CloudState::SignedOut);

        model.intent(Intent::RestoreSession(session("a@example.com")));
        assert!(
            model
                .apply(Msg::Cloud(CloudMsg::SignInFailed(
                    "Couldn't reach Atelier Cloud.".into()
                )))
                .is_empty(),
            "an unreachable server does not forget the session"
        );
        assert!(matches!(model.cloud, CloudState::Error(_)));
    }

    #[test]
    fn computer_lists_are_kept_only_while_signed_in() {
        let mut model = configured();
        model.apply(Msg::Cloud(CloudMsg::Computers(vec![computer("n1", true)])));
        assert!(
            model.computers.is_empty(),
            "a late list after sign-out is dropped"
        );

        let model = signed_in();
        assert_eq!(model.computers.len(), 2);
    }

    #[test]
    fn switching_to_an_online_computer_connects_and_then_points_the_window_there() {
        let mut model = signed_in();
        assert!(
            model
                .intent(Intent::SwitchTarget(Target::Remote {
                    node_id: "n2".into()
                }))
                .is_empty(),
            "an offline computer cannot be opened"
        );
        assert_eq!(
            model.intent(Intent::SwitchTarget(Target::Remote {
                node_id: "n1".into()
            })),
            vec![Cmd::Cloud(CloudCmd::ConnectTo("n1".into()))]
        );
        assert_eq!(
            model.target,
            Target::ThisComputer,
            "the switch waits for the link"
        );

        assert_eq!(
            model.apply(Msg::Cloud(CloudMsg::Connected {
                node_id: "n1".into(),
                link: link(),
            })),
            vec![
                Cmd::Reconnect(1, Some(link())),
                Cmd::Cloud(CloudCmd::KeepFresh(Some(("n1".into(), 1)))),
            ]
        );
        assert_eq!(
            model.target,
            Target::Remote {
                node_id: "n1".into()
            }
        );
        assert!(model.rooms.is_empty(), "this computer's rooms are dropped");
        assert_eq!(model.connection, ConnectionState::Connecting { attempt: 1 });

        assert_eq!(
            model.intent(Intent::SwitchTarget(Target::ThisComputer)),
            vec![
                Cmd::Reconnect(2, None),
                Cmd::Cloud(CloudCmd::KeepFresh(None)),
            ]
        );
        assert_eq!(model.target, Target::ThisComputer);
    }

    /// A stream from the computer left behind must not touch what the window shows now.
    #[test]
    fn events_from_a_connection_left_behind_are_ignored_after_a_switch() {
        let mut model = signed_in();
        let before = model.generation;
        model.apply(Msg::Cloud(CloudMsg::Connected {
            node_id: "n1".into(),
            link: link(),
        }));
        let after = model.generation;
        assert_ne!(before, after, "a switch starts a new generation");

        let room = serde_json::from_str::<ServerEvent>(
            r#"{"_tag":"Connected","rooms":[{"id":"r1","name":"Travel","status":"ready","createdAt":1}]}"#,
        )
        .expect("a room event");
        assert!(model.apply(Msg::Event(before, room.clone())).is_empty());
        assert!(model.rooms.is_empty(), "the old stream's room is dropped");
        assert!(
            model
                .apply(Msg::StreamDown(
                    before,
                    ApiError::Unreachable("down".into())
                ))
                .is_empty()
        );
        assert_eq!(
            model.connection,
            ConnectionState::Connecting { attempt: 1 },
            "the old stream's drop does not mark the new computer offline"
        );

        model.apply(Msg::Reconnecting {
            generation: before,
            attempt: 7,
        });
        assert_eq!(model.connection, ConnectionState::Connecting { attempt: 1 });

        model.apply(Msg::Event(after, room));
        assert_eq!(model.rooms.len(), 1, "the new stream's room is shown");
    }

    /// A slow reply from the computer left behind must not land in the new computer's rooms.
    #[test]
    fn http_replies_from_a_connection_left_behind_are_ignored_after_a_switch() {
        let mut model = signed_in();
        let before = model.generation;
        model.apply(Msg::Cloud(CloudMsg::Connected {
            node_id: "n1".into(),
            link: link(),
        }));
        let after = model.generation;
        let loaded = || {
            Box::new(Msg::ThreadLoaded(
                serde_json::from_str("\"g\"").expect("room id"),
                Ok(Vec::new()),
            ))
        };

        assert!(model.apply(Msg::Reply(before, loaded())).is_empty());
        assert!(
            model.threads.is_empty(),
            "the old computer's reply is dropped"
        );

        model.apply(Msg::Reply(after, loaded()));
        assert_eq!(model.threads.len(), 1, "the new computer's reply is shown");
    }

    #[test]
    fn a_renewed_token_is_saved_and_a_failed_renewal_signs_out_with_a_notice() {
        let mut model = signed_in();
        assert_eq!(
            model.apply(Msg::Cloud(CloudMsg::Renewed("refresh-2".into()))),
            vec![Cmd::SaveSession(Some(Session {
                email: "a@example.com".into(),
                refresh_token: "refresh-2".into(),
            }))]
        );
        assert!(matches!(model.cloud, CloudState::SignedIn { .. }));

        model.apply(Msg::Cloud(CloudMsg::Connected {
            node_id: "n1".into(),
            link: link(),
        }));
        let cmds = model.apply(Msg::Cloud(CloudMsg::SessionExpired));
        assert_eq!(
            cmds,
            vec![
                Cmd::Cloud(CloudCmd::SignOut),
                Cmd::SaveSession(None),
                Cmd::Reconnect(2, None),
                Cmd::Cloud(CloudCmd::KeepFresh(None)),
            ]
        );
        assert_eq!(model.cloud, CloudState::SignedOut);
        assert_eq!(model.target, Target::ThisComputer);
        assert!(model.computers.is_empty());
        assert!(model.notice.is_some(), "the user is told why");

        assert!(
            model
                .apply(Msg::Cloud(CloudMsg::Renewed("refresh-3".into())))
                .is_empty(),
            "a late renewal cannot bring the session back"
        );
        assert!(
            model.apply(Msg::Cloud(CloudMsg::SessionExpired)).is_empty(),
            "an expiry after sign-out does nothing"
        );
        assert_eq!(model.cloud, CloudState::SignedOut);
    }

    #[test]
    fn signing_out_while_on_a_remote_computer_goes_back_to_this_one() {
        let mut model = signed_in();
        model.apply(Msg::Cloud(CloudMsg::Connected {
            node_id: "n1".into(),
            link: link(),
        }));
        let cmds = model.intent(Intent::SignOut);
        assert_eq!(
            cmds,
            vec![
                Cmd::Cloud(CloudCmd::SignOut),
                Cmd::SaveSession(None),
                Cmd::Reconnect(2, None),
                Cmd::Cloud(CloudCmd::KeepFresh(None)),
            ]
        );
        assert_eq!(model.cloud, CloudState::SignedOut);
        assert_eq!(model.target, Target::ThisComputer);
        assert!(model.computers.is_empty());
        assert!(
            model.intent(Intent::SignOut).is_empty(),
            "signing out twice does nothing"
        );
    }

    #[test]
    fn a_renewed_link_for_the_computer_on_screen_relinks_and_changes_nothing_else() {
        let mut model = signed_in();
        model.apply(Msg::Cloud(CloudMsg::Connected {
            node_id: "n1".into(),
            link: link(),
        }));
        model.apply(Msg::Event(
            model.generation,
            serde_json::from_str::<ServerEvent>(
                r#"{"_tag":"Connected","rooms":[{"id":"r1","name":"Travel","status":"ready","createdAt":1}]}"#,
            )
            .expect("a room event"),
        ));
        let (rooms, selected, generation) = (
            model.rooms.clone(),
            model.selected.clone(),
            model.generation,
        );

        let renewed = Link {
            base: "https://tunnel.example".to_owned(),
            token: "connect-2".to_owned(),
        };
        assert_eq!(
            model.apply(Msg::Cloud(CloudMsg::Refreshed {
                generation,
                link: renewed.clone(),
            })),
            vec![Cmd::Relink(renewed)]
        );
        assert_eq!(model.rooms, rooms);
        assert_eq!(model.selected, selected);
        assert_eq!(model.generation, generation);
    }

    #[test]
    fn a_renewed_link_for_a_computer_left_behind_is_ignored() {
        let mut model = signed_in();
        model.apply(Msg::Cloud(CloudMsg::Connected {
            node_id: "n1".into(),
            link: link(),
        }));
        let first = model.generation;
        model.apply(Msg::Cloud(CloudMsg::Connected {
            node_id: "n2".into(),
            link: link(),
        }));
        assert!(
            model
                .apply(Msg::Cloud(CloudMsg::Refreshed {
                    generation: first,
                    link: link(),
                }))
                .is_empty(),
            "a computer switched away from cannot be relinked"
        );

        model.intent(Intent::SwitchTarget(Target::ThisComputer));
        assert!(
            model
                .apply(Msg::Cloud(CloudMsg::Refreshed {
                    generation: model.generation,
                    link: link(),
                }))
                .is_empty(),
            "a renewal while this computer is on screen does nothing"
        );
        assert_eq!(model.target, Target::ThisComputer);
    }

    #[test]
    fn problems_show_as_notices_and_the_account_page_opens_and_closes() {
        let mut model = configured();
        model.apply(Msg::Cloud(CloudMsg::Problem(
            "Couldn't load your computers.".into(),
        )));
        assert_eq!(
            model.notice.as_deref(),
            Some("Couldn't load your computers.")
        );

        model.intent(Intent::OpenAccount);
        assert_eq!(model.page, Page::Account);
        model.intent(Intent::CloseAccount);
        assert_eq!(
            model.page,
            Page::Settings,
            "back from the account goes to settings"
        );
    }
}
