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
    AiSettings, Author, Message, MessageId, Room, RoomDraft, RoomId, RoomStatus, ServerEvent,
    Subagent, SubagentId, SubagentStatus,
};
pub use state::{
    Appearance, CloudState, Cmd, ConnectionState, Intent, Model, Msg, NewRoom, Page, RightPanelTab,
    RoomMenu, Screen, SettingsTab, SizeClass, StreamingMessage, Target, Thread, ZOOM_LEVELS,
    size_class, step_zoom,
};
