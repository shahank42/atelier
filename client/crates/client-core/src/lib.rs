#![forbid(unsafe_code)]

mod api;
mod protocol;
mod state;

pub use api::{Api, ApiError};
pub use protocol::{Author, Message, MessageId, Room, RoomDraft, RoomId, RoomStatus, ServerEvent};
pub use state::{
    Appearance, Cmd, ConnectionState, Intent, Model, Msg, NewRoom, Page, RoomMenu, Thread,
    ZOOM_LEVELS, step_zoom,
};
