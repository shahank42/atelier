#![forbid(unsafe_code)]

mod api;
pub mod cloud;
mod protocol;
mod state;

pub use api::{ApiError, fetch_bytes};
pub use cloud::{CloudClient, CloudCmd, CloudMsg, Notification, Profile, Session, configured_url};
pub use protocol::{
    AiSettings, Artifact, ArtifactEdit, Author, Citation, Decision, DecisionAction, Message,
    MessageId, References, Room, RoomDraft, RoomId, RoomStatus, ServerEvent, Subagent, SubagentId,
    SubagentStatus, Submission,
};
pub use state::{
    Appearance, CloudState, Cmd, ConnectionState, Detent, Intent, Model, Msg, NewRoom, Page,
    Patience, ReplyState, RightPanelTab, RoomMenu, Screen, SettingsTab, SizeClass,
    StreamingMessage, TaskGroup, Thread, Wait, ZOOM_LEVELS, size_class, step_zoom,
};
