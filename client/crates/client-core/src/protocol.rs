use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RoomId(String);

impl RoomId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct MessageId(String);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoomStatus {
    Ready,
    Working,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Author {
    You,
    FrontDesk,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Room {
    pub id: RoomId,
    pub name: String,
    #[serde(default)]
    pub purpose: String,
    #[serde(default)]
    pub pinned: bool,
    pub status: RoomStatus,
    pub created_at: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomDraft {
    pub name: String,
    pub purpose: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub id: MessageId,
    pub room_id: RoomId,
    pub author: Author,
    pub body: String,
    pub created_at: i64,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "_tag", rename_all_fields = "camelCase")]
pub enum ServerEvent {
    Connected { rooms: Vec<Room> },
    RoomCreated { room: Room },
    RoomUpdated { room: Room },
    RoomDeleted { room_id: RoomId },
    RoomStatusChanged { room_id: RoomId, status: RoomStatus },
    MessageAdded { message: Message },
}
