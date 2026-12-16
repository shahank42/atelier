#![forbid(unsafe_code)]

mod api;
pub mod cloud;
mod protocol;
mod state;

pub use api::{Api, ApiError};
pub use cloud::{
    CloudClient, CloudCmd, CloudMsg, Computer, Link, Notification, Session, configured_url,
};
pub use protocol::{Author, Message, MessageId, Room, RoomDraft, RoomId, RoomStatus, ServerEvent};
pub use state::{
    Appearance, CloudState, Cmd, ConnectionState, Intent, Model, Msg, NewRoom, Page, RoomMenu,
    Screen, SizeClass, Target, Thread, ZOOM_LEVELS, size_class, step_zoom,
};
