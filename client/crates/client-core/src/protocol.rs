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
pub struct MessageId(pub(crate) String);

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SubagentId(String);

impl SubagentId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubagentStatus {
    Working,
    Done,
    Failed,
    Pending,
    Blocked,
    NeedsInput,
    Cancelled,
    Unknown,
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
    #[serde(default)]
    pub onboarding: bool,
    pub last_reply: Option<String>,
    pub status: RoomStatus,
    pub created_at: i64,
}

impl Room {
    /// A room the Front Desk has not named yet (made by New room, before the first answer).
    pub fn unnamed(&self) -> bool {
        self.onboarding
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomDraft {
    pub name: String,
    pub purpose: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RoomSetup {
    #[serde(rename = "purpose")]
    Purpose,
    #[serde(untagged)]
    Proposal(RoomDraft),
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    #[serde(default)]
    pub citations: Vec<Citation>,
    #[serde(default)]
    pub failed: bool,
    pub(crate) setup: Option<RoomSetup>,
    pub id: MessageId,
    pub room_id: RoomId,
    pub author: Author,
    pub body: String,
    pub request_id: Option<String>,
    pub reply_to: Option<MessageId>,
    #[serde(default)]
    pub task_ids: Vec<SubagentId>,
    #[serde(default)]
    pub artifact: Option<Artifact>,
    pub document_handoff: Option<String>,
    pub created_at: i64,
}

/// A document attached to a message; a later revision replaces an earlier one.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Artifact {
    pub id: String,
    pub title: String,
    pub body: String,
    pub revision: i64,
}

/// The user's change to an artifact, against the revision they edited.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ArtifactEdit {
    pub id: String,
    pub body: String,
    pub revision: i64,
}

impl Message {
    pub fn room_proposal(&self) -> Option<&RoomDraft> {
        match self.setup.as_ref()? {
            RoomSetup::Purpose => None,
            RoomSetup::Proposal(draft) => Some(draft),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InputKind {
    Approval,
}

impl Subagent {
    pub fn needs_approval(&self) -> bool {
        self.status == SubagentStatus::NeedsInput && self.input_kind == Some(InputKind::Approval)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Subagent {
    pub id: SubagentId,
    pub room_id: RoomId,
    pub name: String,
    pub revision: Option<u64>,
    pub role: String,
    pub task: String,
    pub status: SubagentStatus,
    pub input_kind: Option<InputKind>,
    pub summary: String,
    pub output: String,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiSettings {
    pub provider: String,
    pub model: String,
    pub api_key_configured: bool,
    pub api_key_preview: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "_tag", rename_all_fields = "camelCase")]
pub enum ServerEvent {
    Connected {
        rooms: Vec<Room>,
    },
    RoomCreated {
        room: Room,
    },
    RoomUpdated {
        room: Room,
    },
    RoomDeleted {
        room_id: RoomId,
    },
    RoomStatusChanged {
        room_id: RoomId,
        status: RoomStatus,
    },
    MessageAdded {
        message: Message,
    },
    MessageDelta {
        room_id: RoomId,
        message_id: MessageId,
        delta: String,
        #[serde(default)]
        reply_to: Option<MessageId>,
    },
    SubagentUpdated {
        subagent: Subagent,
    },
}

impl MessageId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
impl SubagentStatus {
    pub fn attention(self) -> bool {
        matches!(self, Self::Failed | Self::NeedsInput | Self::Unknown)
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Failed => "Failed",
            Self::Working => "Working",
            Self::Done => "Done",
            Self::Pending => "Waiting",
            Self::Blocked => "Blocked",
            Self::NeedsInput => "Needs your input",
            Self::Cancelled => "Cancelled",
            Self::Unknown => "Outcome unknown",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DecisionAction {
    Confirm,
    Decline,
    Cancel,
}
impl DecisionAction {
    pub fn label(self) -> &'static str {
        match self {
            Self::Confirm => "Confirm",
            Self::Decline => "Decline",
            Self::Cancel => "Cancel",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Decision {
    pub task_id: SubagentId,
    pub revision: u64,
    pub action: DecisionAction,
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Citation {
    pub source: String,
    pub document: bool,
    pub quote: String,
    pub note: String,
    #[serde(skip)]
    pub marks: Vec<(String, std::ops::Range<usize>, String)>,
    #[serde(skip)]
    pub range: Option<std::ops::Range<usize>>,
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct References {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub citations: Vec<Citation>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply_to: Option<MessageId>,
    pub task_ids: Vec<SubagentId>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Submission {
    pub request_id: String,
    pub body: String,
    #[serde(flatten)]
    pub references: References,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decision: Option<Decision>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub artifact_edit: Option<ArtifactEdit>,
}
