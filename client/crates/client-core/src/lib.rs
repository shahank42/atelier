#![forbid(unsafe_code)]

mod api;
pub mod cloud;
mod protocol;
mod state;

pub use api::{Api, ApiError, fetch_bytes};
pub use cloud::{
    CloudClient, CloudCmd, CloudMsg, Computer, Link, Notification, Profile, Session, configured_url,
};
pub use protocol::{
    AiSettings, Author, Decision, DecisionAction, Message, MessageId, References, Room, RoomDraft,
    RoomId, RoomStatus, ServerEvent, Subagent, SubagentId, SubagentStatus, Submission,
};
pub use state::{
    Appearance, CloudState, Cmd, ConnectionState, Detent, Intent, Model, Msg, NewRoom, Page,
    Patience, ReplyState, RightPanelTab, RoomMenu, Screen, SettingsTab, SizeClass,
    StreamingMessage, Target, TaskGroup, Thread, Wait, ZOOM_LEVELS, size_class, step_zoom,
};
