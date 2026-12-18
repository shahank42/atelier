#![forbid(unsafe_code)]
#![allow(clippy::disallowed_methods)]

use client_core::{Intent, Model, SizeClass};
use rune::{
    Anim, Color, El, Pixels, Shadow, Spring, SurfaceFit, TextEdit, TextStyle, col, el, row, text,
};
use rune_kit::{
    Badge, BadgeVariant, Button, ButtonVariant, Dialog, Kit, Markdown, SegmentedControl, TextArea,
    TextInput,
};

pub mod context;
pub mod icons;

pub mod space {
    pub const XS: f32 = 4.0;
    pub const SM: f32 = 8.0;
    pub const MD: f32 = 12.0;
    pub const LG: f32 = 16.0;
    pub const XL: f32 = 20.0;
    pub const XXL: f32 = 24.0;
}

/// Shared heights so every column lines up: pane headers, list rows.
pub mod size {
    /// Every pane header (sidebar, room, Agents, Settings) is this tall, so titles share a line.
    pub const HEADER: f32 = 44.0;
    /// Sidebar and list rows.
    pub const ROW: f32 = 38.0;
    /// Width of the collapsed icon rail on desktop/medium windows.
    pub const RAIL_COLLAPSED: f32 = 52.0;
    /// Width cap for the thread and composer, so long lines stay readable.
    pub const READABLE: f32 = 720.0;
    /// The smallest touch target (Compact windows): rows, icon buttons and buttons grow to this.
    pub const TOUCH: f32 = 44.0;
    /// Phone header inset: a 44 pt icon button around a 16 pt icon puts the icon on the 16 pt
    /// content edge the rows, thread and settings share.
    pub const TOUCH_HEADER_INSET: f32 = 2.0;
}

mod font {
    use rune::TextStyle;

    pub const TITLE: TextStyle = TextStyle::new(17.0, 600.0);
    pub const TIMESTAMP: TextStyle = TextStyle::new(11.0, 400.0);
    pub const AUTHOR: TextStyle = TextStyle::new(15.0, 600.0);
    pub const MESSAGE: TextStyle = TextStyle::new(15.0, 400.0);
    pub const BODY: TextStyle = TextStyle::new(13.0, 400.0);
    pub const LABEL: TextStyle = TextStyle::new(12.0, 500.0);
    pub const SECTION: TextStyle = TextStyle::new(12.0, 600.0);
}

const ROW_RADIUS: f32 = 8.0;
const PANEL_RADIUS: f32 = 18.0;
const CARD_RADIUS: f32 = 12.0;

pub struct Theme {
    kit: Kit,
    dark: bool,
    size: SizeClass,
    /// System insets in points as [top, right, bottom, left]; only Compact windows pad for them.
    safe: [f32; 4],
}

impl Theme {
    pub fn new(dark: bool, size: SizeClass) -> Self {
        let mut kit = Kit::neutral(dark);
        let (deep, base, layer, selected) = if dark {
            (
                Color::srgb(0x171513),
                Color::srgb(0x211F1D),
                Color::srgb(0x2D2A27),
                Color::srgb(0x403830),
            )
        } else {
            (
                Color::srgb(0xE4E2DD),
                Color::srgb(0xF6F5F2),
                Color::srgb(0xFFFFFF),
                Color::srgb(0xEAE8E3),
            )
        };
        kit.c.page = deep;
        kit.c.bg_deep = deep;
        kit.c.bg_base = base;
        kit.c.layer_01 = layer;
        kit.c.layer_02 = selected;
        kit.motion = motion();
        Self {
            kit,
            dark,
            size,
            safe: [0.0; 4],
        }
    }

    pub fn dark(&self) -> bool {
        self.dark
    }

    /// Sets the system insets (status bar, navigation bar, keyboard) as [top, right, bottom, left].
    pub fn with_safe_area(mut self, insets: [f32; 4]) -> Self {
        self.safe = insets;
        self
    }

    pub fn size(&self) -> SizeClass {
        self.size
    }

    /// Phones: touch targets are at least 44 points and nothing depends on hover.
    pub fn touch(&self) -> bool {
        self.size == SizeClass::Compact
    }

    /// Height of a sidebar or list row: 28 on desktop, 44 on touch.
    pub fn row_height(&self) -> f32 {
        if self.touch() { size::TOUCH } else { size::ROW }
    }
}

/// Nothing animates: windows, menus, pages, tabs, rooms and hover or press colours all change
/// in the frame they are asked for.
fn motion() -> rune_kit::Motion {
    rune_kit::Motion {
        control: Spring::NONE,
        overlay: Spring::NONE,
        disclosure: Spring::NONE,
        hover: Some((Anim::INSTANT, Anim::INSTANT)),
        press: Some((Anim::INSTANT, Anim::INSTANT)),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Strong,
    Muted,
    Faint,
    Danger,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Ready,
    Working,
    Done,
    Failed,
    Connected,
    Connecting,
    Online,
    Offline,
    Idle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Draft {
    RoomIdea,
    Composer,
    Email,
    Password,
    AiApiKey,
    AiModel,
    ProfileName,
    ProfileAvatar,
}

#[derive(Clone, Debug)]
pub enum Action {
    Dispatch(Intent),
    Submit(Draft, fn(String) -> Intent),
    /// Reads the email and password drafts together; the password draft clears once the intent is issued.
    Form(fn(String, String) -> Intent),
    /// Reads the OpenRouter API key and custom model drafts together; clears the API key draft on submit.
    AiSettings,
    /// Reads the profile display name and avatar URL drafts together and saves them.
    Profile,
}

pub trait Host: 'static {
    fn model(&self) -> &Model;
    fn dispatch(&mut self, intent: Intent) -> bool;
    fn draft(&mut self, draft: Draft) -> &mut TextEdit;
    /// Decoded profile picture pixels for the current user, if loaded.
    fn user_avatar(&self) -> Option<&Pixels> {
        None
    }

    fn perform(&mut self, action: &Action) {
        match action {
            Action::Dispatch(intent) => {
                self.dispatch(intent.clone());
            }
            Action::Submit(draft, to_intent) => {
                let text = self.draft(*draft).text.clone();
                if self.dispatch(to_intent(text)) {
                    *self.draft(*draft) = TextEdit::new("");
                }
            }
            Action::Form(to_intent) => {
                let email = self.draft(Draft::Email).text.clone();
                let password = self.draft(Draft::Password).text.clone();
                if self.dispatch(to_intent(email, password)) {
                    *self.draft(Draft::Password) = TextEdit::new("");
                }
            }
            Action::AiSettings => {
                let api_key = self.draft(Draft::AiApiKey).text.clone();
                let model = self.draft(Draft::AiModel).text.clone();
                if self.dispatch(Intent::SaveAiSettings { api_key, model }) {
                    *self.draft(Draft::AiApiKey) = TextEdit::new("");
                }
            }
            Action::Profile => {
                let name = self.draft(Draft::ProfileName).text.clone();
                let avatar_url = self.draft(Draft::ProfileAvatar).text.clone();
                self.dispatch(Intent::SaveProfile { name, avatar_url });
            }
        }
    }
}

/// Hover colour for rows and buttons. Touch screens have no hover, and a tap must not leave one behind.
fn hover(t: &Theme) -> Color {
    if t.touch() {
        Color::TRANSPARENT
    } else {
        t.kit.c.hover
    }
}

fn tone(t: &Theme, tone: Tone) -> Color {
    match tone {
        Tone::Strong => t.kit.c.text_base,
        Tone::Muted => t.kit.c.text_muted,
        Tone::Faint => t.kit.c.text_faint,
        Tone::Danger => t.kit.c.danger.fg,
    }
}

fn hairline(color: Color) -> Shadow {
    Shadow {
        x: 0.0,
        y: 0.0,
        blur: 0.0,
        spread: 0.5,
        color,
        inset: false,
    }
}

fn styled(label: impl Into<String>, style: TextStyle, color: Color) -> El {
    text(label.into()).font(style).color(color)
}

pub fn title(t: &Theme, label: impl Into<String>) -> El {
    styled(label, font::TITLE, t.kit.c.text_base)
}

pub fn message(t: &Theme, label: impl Into<String>) -> El {
    styled(label, font::MESSAGE, t.kit.c.text_base).wrap()
}

pub fn body(t: &Theme, label: impl Into<String>, emphasis: Tone) -> El {
    styled(label, font::BODY, tone(t, emphasis)).wrap()
}

fn body_text(t: &Theme, label: impl Into<String>) -> El {
    body(t, label, Tone::Muted)
}

pub fn label(t: &Theme, label: impl Into<String>, emphasis: Tone) -> El {
    styled(label, font::LABEL, tone(t, emphasis))
}

pub fn section(t: &Theme, label: impl Into<String>) -> El {
    styled(
        label.into().to_uppercase(),
        font::SECTION,
        t.kit.c.text_muted,
    )
}

pub fn root(t: &Theme, shell: El, layer: Vec<El>) -> El {
    rune_kit::root(
        el().w_full()
            .h_full()
            .fill(if t.touch() {
                t.kit.c.bg_base
            } else {
                t.kit.c.page
            })
            .child(shell),
        layer,
    )
    .motion(Spring::NONE)
    .instant_changes()
    .instant_entrances()
    .hover_motion_within(Anim::INSTANT, Anim::INSTANT)
}

pub fn panel(t: &Theme, content: El) -> El {
    let content = content.fill(t.kit.c.bg_base);
    // Phones run edge to edge: no inset card, no rounded corners against the screen edge.
    if t.touch() {
        content
    } else {
        content
            .radius(PANEL_RADIUS)
            .box_shadow(hairline(t.kit.c.border_muted))
    }
}

/// A pane header: fixed height, centred content, a hairline under it. Callers set the inset.
pub fn panel_header(t: &Theme, content: El) -> El {
    content
        .w_full()
        .h(size::HEADER)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], t.kit.c.border_muted)
}

/// The sidebar header: same height as the pane headers, with no line.
pub fn rail_header(content: El) -> El {
    content.w_full().h(size::HEADER).center_y()
}

/// Shared spring curve for sidebar open/close so the rail and center pane slide in lockstep.
pub const RAIL_SPRING: Spring = Spring::new(0.24, 0.0);

/// Snappy, zero-bounce gesture spring for horizontal tab transitions (emil-animations: ~220ms,
/// GPU transform + opacity only, interruptible).
pub const TAB_SPRING: Spring = Spring::new(0.22, 0.0);

/// Animated collapsible sidebar slot: smoothly springs between the full sidebar width and the
/// collapsed icon rail while inner rows grow and shrink fluidly.
pub fn collapsible_rail(open: bool, width: f32, content: El) -> El {
    col()
        .key("rail-slot")
        .w(if open { width } else { size::RAIL_COLLAPSED })
        .shrink_by(0.0)
        .h_full()
        .min_h(0.0)
        .clip_rounded(0.0)
        .animated_changes()
        .frame_motion(RAIL_SPRING)
        .child(col().w_full().min_w(0.0).h_full().min_h(0.0).child(content))
}

/// Subtle centered divider used in place of section labels when the sidebar is collapsed to an icon rail.
pub fn rail_divider(t: &Theme) -> El {
    el().w(20.0).h(1.0).fill(t.kit.c.border_muted)
}

/// Center pane slot beside the collapsible sidebar: draws the panel surface directly on the
/// animated frame so its background, border, and clip track the exact width between the left rail
/// and right panel with zero gap or lag at every frame.
pub fn animated_main_slot(t: &Theme, content: El) -> El {
    panel(
        t,
        col()
            .key("main-slot")
            .grow(1.0)
            .shrink()
            .min_w(0.0)
            .h_full()
            .min_h(0.0)
            .clip_rounded(PANEL_RADIUS)
            .animated_changes()
            .frame_motion(RAIL_SPRING)
            .child(content),
    )
}

/// Rows grouped in one quiet card, separated by hairlines.
pub fn group(t: &Theme, rows: Vec<El>) -> El {
    let last = rows.len().saturating_sub(1);
    let mut card = col()
        .w_full()
        .radius(CARD_RADIUS)
        .fill(t.kit.c.layer_01)
        .box_shadow(hairline(t.kit.c.border_muted));
    for (index, item) in rows.into_iter().enumerate() {
        let item = item.w_full().px(space::LG).py(space::MD);
        card = card.child(if index == last {
            item
        } else {
            item.border_sides([0.0, 0.0, 1.0, 0.0], t.kit.c.border_muted)
        });
    }
    card
}

/// One setting: a name with a faint wrapping line under it on the left, its control on the right.
pub fn setting_row(t: &Theme, name: &str, detail: &str, control: El) -> El {
    row()
        .w_full()
        .min_w(0.0)
        .gap(space::LG)
        .justify_between()
        .center_y()
        .child(
            col()
                .gap(2.0)
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .child(body(t, name, Tone::Strong))
                .child(styled(detail, font::LABEL, tone(t, Tone::Faint)).wrap()),
        )
        .child(control.shrink_by(0.0))
}

pub fn card(t: &Theme, heading: &str, content: El) -> El {
    col()
        .w_full()
        .gap(6.0)
        .px(space::MD)
        .py(10.0)
        .radius(CARD_RADIUS)
        .fill(t.kit.c.layer_01)
        .box_shadow(hairline(t.kit.c.border_muted))
        .child(section(t, heading))
        .child(content)
}

pub fn bubble(t: &Theme, content: El) -> El {
    content
        .px(space::MD)
        .py(space::SM)
        .radius(space::MD)
        .fill(t.kit.c.layer_02)
}

pub fn disclosure(t: &Theme, content: El) -> El {
    if t.touch() {
        content
    } else {
        content
            .animated_changes()
            .frame_motion(Spring::new(0.19, 0.0))
    }
}

pub fn composer(t: &Theme, content: El) -> El {
    content
        .key("composer-surface")
        .clip_rounded(16.0)
        .radius(16.0)
        .fill(t.kit.c.layer_01)
        .box_shadow(hairline(t.kit.c.border_muted))
}

pub fn reply_card<H: Host>(t: &Theme, excerpt: String, clear: Intent) -> El {
    row()
        .w_full()
        .min_w(0.0)
        .center_y()
        .gap(space::SM)
        .pl(space::SM)
        .pr(space::XS)
        .py(space::XS)
        .radius(10.0)
        .fill(t.kit.c.layer_02)
        .box_shadow(hairline(t.kit.c.border_muted))
        .child(
            el().w(2.5)
                .h(26.0)
                .radius(2.0)
                .fill(t.kit.c.text_muted)
                .shrink_by(0.0),
        )
        .child(
            col()
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .gap(1.0)
                .child(label(t, "Replying to", Tone::Muted))
                .child(body(t, excerpt, Tone::Strong).truncate()),
        )
        .child(icon_button::<H>(
            t,
            "clear-reply",
            &icons::CLOSE,
            "Remove quote",
            true,
            Action::Dispatch(clear),
        ))
}

pub fn status(t: &Theme, status: Status) -> El {
    let (label, variant) = match status {
        Status::Ready => ("Ready", BadgeVariant::Success),
        Status::Working => ("Working on it", BadgeVariant::Warning),
        Status::Done => ("Done", BadgeVariant::Success),
        Status::Failed => ("Failed", BadgeVariant::Danger),
        Status::Connected => ("Connected", BadgeVariant::Success),
        Status::Connecting => ("Connecting…", BadgeVariant::Subtle),
        Status::Online => ("Online", BadgeVariant::Success),
        Status::Offline => ("Offline", BadgeVariant::Danger),
        Status::Idle => ("No room selected", BadgeVariant::Subtle),
    };
    row().child(Badge::new(label).variant(variant).build(&t.kit))
}

pub fn working_dot(t: &Theme) -> El {
    el().size(6.0, 6.0).radius(3.0).fill(t.kit.c.warning.fg)
}

fn status_dot(t: &Theme, status: Status) -> El {
    let fill = match status {
        Status::Working => t.kit.c.warning.fg,
        Status::Done | Status::Ready | Status::Connected | Status::Online => t.kit.c.success.fg,
        Status::Failed | Status::Offline => t.kit.c.danger.fg,
        Status::Connecting | Status::Idle => t.kit.c.text_faint,
    };
    el().size(7.0, 7.0).radius(3.5).fill(fill)
}

/// Circular user profile picture: draws decoded image pixels if available, or a crisp monogram
/// initial from the user's display name.
pub fn user_avatar(t: &Theme, name: &str, pixels: Option<&Pixels>, side: f32) -> El {
    let radius = side * 0.5;
    if let Some(px) = pixels {
        return el()
            .size(side, side)
            .shrink_by(0.0)
            .radius(radius)
            .clip_rounded(radius)
            .pixels_fit(px, SurfaceFit::Fill)
            .box_shadow(hairline(t.kit.c.border_muted));
    }
    let initial = name
        .trim()
        .chars()
        .next()
        .unwrap_or('Y')
        .to_uppercase()
        .to_string();
    row()
        .size(side, side)
        .shrink_by(0.0)
        .center()
        .radius(radius)
        .fill(t.kit.c.layer_02)
        .box_shadow(hairline(t.kit.c.border_muted))
        .child(styled(initial, font::AUTHOR, t.kit.c.text_base).pt(1.0))
}

/// Circular room/agent avatar: renders the room's icon inside a warm circular badge.
pub fn room_avatar(t: &Theme, icon: &'static rune::Icon, side: f32) -> El {
    let radius = side * 0.5;
    row()
        .size(side, side)
        .shrink_by(0.0)
        .center()
        .radius(radius)
        .fill(if t.dark() {
            Color::srgb(0x60422E)
        } else {
            Color::srgb(0xF1DCC5)
        })
        .box_shadow(hairline(t.kit.c.border_muted))
        .child(glyph(t, icon, side * 0.48, Tone::Strong))
}

/// Shared fields for rendering a Discord-style chat message row.
pub struct ChatMessage<'a> {
    pub key: String,
    pub author_name: &'a str,
    pub timestamp: &'a str,
    pub body: String,
    pub grouped: bool,
    pub streaming: bool,
}

const AVATAR_SIZE: f32 = 38.0;
const AVATAR_GAP: f32 = 14.0;

fn discord_row(t: &Theme, key: String, grouped: bool, leading: El, content: El) -> El {
    let inset = if t.touch() { space::LG } else { space::XL };
    row()
        .key(key)
        .w_full()
        .min_w(0.0)
        .items_start()
        .gap(AVATAR_GAP)
        .px(inset)
        .py(if grouped { 3.0 } else { space::SM })
        .mt(if grouped { 0.0 } else { space::XS })
        .child(leading)
        .child(content)
}

fn author_header(t: &Theme, name: &str, timestamp: &str) -> El {
    let mut header =
        row()
            .center_y()
            .gap(space::SM)
            .child(styled(name, font::AUTHOR, t.kit.c.text_base));
    if !timestamp.is_empty() {
        header = header.child(styled(timestamp, font::TIMESTAMP, t.kit.c.text_faint).pt(1.0));
    }
    header
}

fn feed_message(t: &Theme, spec: ChatMessage<'_>, leading: El, body_el: El) -> El {
    if spec.grouped {
        return discord_row(
            t,
            spec.key,
            true,
            el().w(AVATAR_SIZE).shrink_by(0.0),
            body_el.grow(1.0).shrink().min_w(0.0),
        );
    }
    let content = col()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .gap(5.0)
        .child(author_header(t, spec.author_name, spec.timestamp))
        .child(body_el);
    discord_row(t, spec.key, false, leading.mt(1.0), content)
}

/// User message in the Discord-style chat feed: circular user PFP, display name + timestamp,
/// and clean message body (grouped consecutive messages omit the avatar & header).
pub fn user_message(t: &Theme, spec: ChatMessage<'_>, avatar: Option<&Pixels>) -> El {
    let body_el = message(t, spec.body.clone());
    let leading = user_avatar(t, spec.author_name, avatar, AVATAR_SIZE);
    feed_message(t, spec, leading, body_el)
}

/// Agent message in the Discord-style chat feed: circular room icon PFP, room name + timestamp,
/// and full native GPU Markdown body.
pub fn assistant_message(t: &Theme, spec: ChatMessage<'_>, room_icon: &'static rune::Icon) -> El {
    let md = Markdown::new(spec.body.clone())
        .key(format!("{}-md", spec.key))
        .streaming(spec.streaming)
        .streaming_motion(false)
        .windowed(false)
        .selectable(t.touch())
        .scroll_wide(true)
        .build(&t.kit)
        .w_full()
        .min_w(0.0);
    let leading = room_avatar(t, room_icon, AVATAR_SIZE);
    feed_message(t, spec, leading, md)
}

/// Attaches a native overlay scroll bar to a vertical scroll viewport.
pub fn scroll_area(t: &Theme, area: &str, key: &str, viewport: El) -> El {
    rune_kit::scroll_bar(
        &t.kit,
        area,
        key,
        viewport.grow(1.0).shrink().min_w(0.0).min_h(0.0),
    )
    .w_full()
    .min_w(0.0)
    .grow(1.0)
    .shrink()
    .min_h(0.0)
    .instant_changes()
    .motion(Spring::NONE)
}

/// Floating dismissible toast notification rendered in the overlay layer for errors and notices.
pub fn toast_notice<H: Host>(t: &Theme, message: &str, dismiss: Intent, layer: &mut Vec<El>) {
    let card = t
        .kit
        .elevation
        .raised
        .iter()
        .rev()
        .copied()
        .fold(
            row()
                .key("notice-toast")
                .max_w(480.0)
                .center_y()
                .gap(space::SM)
                .pl(space::MD)
                .pr(space::XS)
                .py(space::SM)
                .radius(CARD_RADIUS)
                .fill(t.kit.c.layer_01)
                .box_shadow(hairline(t.kit.c.danger.fg)),
            El::box_shadow,
        )
        .child(status_dot(t, Status::Failed))
        .child(body(t, message, Tone::Strong).shrink().min_w(0.0))
        .child(icon_button::<H>(
            t,
            "notice-dismiss",
            &icons::CLOSE,
            "Dismiss",
            true,
            Action::Dispatch(dismiss),
        ));
    let top = space::LG + t.safe[0];
    layer.push(
        row()
            .key("notice-toast-layer")
            .absolute(0.0, top)
            .w_full()
            .justify_center()
            .px(space::LG)
            .child(card),
    );
}

/// Live working indicator in the chat feed before tokens arrive.
pub fn thinking_row(t: &Theme, detail: String) -> El {
    row()
        .key("thread-thinking")
        .pl(if t.touch() { space::LG } else { space::XL } + AVATAR_SIZE + AVATAR_GAP)
        .pr(space::LG)
        .w_full()
        .center_y()
        .gap(space::SM)
        .py(space::XS)
        .child(working_dot(t))
        .child(body(t, detail, Tone::Faint))
}

pub enum TaskPlace {
    Panel { show_status: bool },
    Conversation(String),
    Draft(String),
}

pub fn task_row<H: Host>(
    t: &Theme,
    task: &client_core::Subagent,
    selected: bool,
    place: TaskPlace,
) -> El {
    let panel = matches!(place, TaskPlace::Panel { .. });
    use client_core::SubagentStatus::*;
    let state = match task.status {
        Failed | Unknown | NeedsInput => Status::Failed,
        Working | Pending | Blocked => Status::Working,
        Done => Status::Done,
        Cancelled => Status::Idle,
    };
    let status = task.status.label();
    let action = if selected { "Remove" } else { "Attach" };
    let name = &task.name;
    let draft = matches!(place, TaskPlace::Draft(_));
    let compact = matches!(place, TaskPlace::Panel { show_status: false });
    let mut line = row()
        .w_full()
        .min_w(0.0)
        .center_y()
        .gap(space::SM)
        .min_h(if t.touch() { size::TOUCH } else { 34.0 })
        .px(if panel || draft { space::MD } else { space::SM });
    if !panel {
        line = line.child(status_dot(t, state));
    }
    line = line.child(
        styled(
            name,
            if draft || (panel && !selected) {
                font::BODY
            } else {
                font::AUTHOR
            },
            t.kit.c.text_base,
        )
        .truncate()
        .grow(1.0)
        .min_w(0.0)
        .shrink(),
    );
    if !compact {
        line = line.child(label(t, status, Tone::Muted).shrink_by(0.0));
    }
    let key = match place {
        TaskPlace::Panel { .. } => return line.child(status_dot(t, state)),
        TaskPlace::Draft(key) | TaskPlace::Conversation(key) => key,
    };
    if draft {
        line = line.child(glyph(t, &icons::CLOSE, 14.0, Tone::Muted));
    }
    let id = task.id.clone();
    let row = line
        .key(key)
        .radius(if draft { 10.0 } else { ROW_RADIUS })
        .fill(if draft || selected {
            t.kit.c.layer_02
        } else {
            t.kit.c.layer_01
        })
        .hover(hover(t))
        .press(t.kit.c.pressed)
        .press_motion(Anim::INSTANT, Anim::INSTANT)
        .label(format!("{action} {name}, {status}"))
        .on_press(move |h: &mut H, tx: &mut rune::Tx| {
            h.dispatch(Intent::ToggleTask(id.clone()));
            if !h.model().agents_open {
                tx.focus("composer", false)
            }
        });
    if draft {
        row.box_shadow(hairline(t.kit.c.border_muted))
    } else {
        row
    }
}

pub fn message_details(t: &Theme) -> El {
    let inset = if t.touch() { space::LG } else { space::XL };
    col()
        .w_full()
        .min_w(0.0)
        .items_start()
        .gap(space::XS)
        .pt(space::LG)
        .pl(inset + AVATAR_SIZE * 0.5)
        .pr(inset)
}
pub fn replyable<H: Host>(t: &Theme, content: El, key: &str, intent: Intent) -> El {
    swipe_reply::<H>(
        key,
        row()
            .w_full()
            .min_w(0.0)
            .items_start()
            .hover(hover(t))
            .child(content.shrink().min_w(0.0)),
        intent,
    )
}

#[derive(Clone)]
struct SwipeState {
    offset: rune::Live<[f32; 2]>,
    accum: std::rc::Rc<std::cell::Cell<f32>>,
    fired: std::rc::Rc<std::cell::Cell<bool>>,
}

fn swipe_state(key: &str) -> SwipeState {
    use std::cell::{Cell, RefCell};
    use std::collections::HashMap;
    use std::rc::Rc;
    thread_local! {
        static STATES: RefCell<HashMap<String, SwipeState>> = RefCell::new(HashMap::new());
    }
    STATES.with(|map| {
        let mut map = map.borrow_mut();
        if map.len() > 256 {
            map.clear();
        }
        map.entry(key.to_owned())
            .or_insert_with(|| SwipeState {
                offset: rune::Live::new([0.0_f32, 0.0]),
                accum: Rc::new(Cell::new(0.0)),
                fired: Rc::new(Cell::new(false)),
            })
            .clone()
    })
}

pub fn swipe_reply<H: Host>(key: &str, content: El, intent: Intent) -> El {
    let st = swipe_state(key);
    let offset = st.offset.clone();
    let wheel_offset = st.offset;
    let wheel_intent = intent.clone();
    let wheel_accum = st.accum;
    let wheel_fired = st.fired;
    let inner = content
        .live_offset(offset.smooth_with(Spring::new(0.18, 0.0)))
        .touch_drag_axis(true)
        .claims_drag_axis(true)
        .drag_threshold(8.0)
        .on_drag::<H>(move |host, d, tx| {
            let right = d.dx > d.dy.abs();
            if d.phase == rune::Phase::Up {
                offset.set([0.0, 0.0]);
                if !d.cancelled() && right && d.dx >= 56.0 {
                    host.dispatch(intent.clone());
                    tx.focus("composer", false);
                } else {
                    tx.live_only();
                }
            } else {
                let x = if right {
                    96.0 * (1.0 - (-d.dx.max(0.0) / 96.0).exp())
                } else {
                    0.0
                };
                offset.snap([x, 0.0]);
                tx.live_only();
            }
        })
        .on_wheel::<H>(move |host, ev, tx| {
            if ev.momentum {
                if wheel_accum.get() > 0.0 || wheel_fired.get() {
                    wheel_accum.set(0.0);
                    wheel_fired.set(false);
                    wheel_offset.set([0.0, 0.0]);
                    tx.live_only();
                }
                return false;
            }
            if ev.phase == rune::GesturePhase::Began {
                wheel_accum.set(0.0);
                wheel_fired.set(false);
            }
            if ev.phase == rune::GesturePhase::Ended || ev.cancelled {
                let acc = wheel_accum.replace(0.0);
                let fired = wheel_fired.replace(false);
                if acc > 0.0 || fired {
                    wheel_offset.set([0.0, 0.0]);
                    if !ev.cancelled && !fired && acc >= 44.0 {
                        host.dispatch(wheel_intent.clone());
                        tx.focus("composer", false);
                    } else {
                        tx.live_only();
                    }
                    return true;
                }
                return false;
            }
            // Once this gesture has already triggered a reply, ignore remaining movement
            // so the row springs smoothly back to 0 without snapping back out.
            if wheel_fired.get() {
                tx.live_only();
                return true;
            }
            // Horizontal trackpad swipe (ignore vertical scrolls so the thread scrolls normally).
            if ev.dx.abs() <= ev.dy.abs() && wheel_accum.get() == 0.0 {
                return false;
            }
            let next = (wheel_accum.get() + ev.dx).max(0.0);
            wheel_accum.set(next);
            if next >= 56.0 {
                wheel_fired.set(true);
                wheel_accum.set(0.0);
                wheel_offset.set([0.0, 0.0]);
                host.dispatch(wheel_intent.clone());
                tx.focus("composer", false);
            } else if next == 0.0 {
                wheel_offset.set([0.0, 0.0]);
                tx.live_only();
            } else {
                let x = 96.0 * (1.0 - (-next / 96.0).exp());
                wheel_offset.snap([x, 0.0]);
                tx.live_only();
            }
            true
        });
    el().w_full().min_w(0.0).clip_rounded(0.0).child(inner)
}

pub fn panel_task<H: Host>(
    t: &Theme,
    a: &client_core::Subagent,
    header: El,
    body: Option<El>,
    selected: bool,
) -> El {
    let id = a.id.clone();
    let body_key = format!("subagent-body-{}", id.as_str());
    let slot = col().key(body_key).w_full().min_w(0.0).clip_rounded(0.0);
    let slot = if let Some(body) = body {
        slot.child(body)
    } else {
        slot.h(0.0)
    };
    col()
        .key(format!("subagent-{}", id.as_str()))
        .w_full()
        .min_w(0.0)
        .label(format!(
            "{} {}, {}",
            if selected { "Remove" } else { "Attach" },
            a.name,
            a.status.label()
        ))
        .hover(hover(t))
        .press(t.kit.c.pressed)
        .on_press(move |h: &mut H| {
            h.dispatch(Intent::ToggleTask(id.clone()));
        })
        .radius(CARD_RADIUS)
        .clip_rounded(CARD_RADIUS)
        .fill(t.kit.c.layer_01)
        .box_shadow(hairline(if selected {
            t.kit.c.border_strong
        } else {
            t.kit.c.border_muted
        }))
        .child(header)
        .child(disclosure(t, slot))
}

pub fn quote_link<H: Host>(
    t: &Theme,
    key: String,
    author: &str,
    text: String,
    target: String,
) -> El {
    row()
        .key(key)
        .w_full()
        .min_w(0.0)
        .gap(space::SM)
        .center_y()
        .radius(ROW_RADIUS)
        .child(
            el().w(AVATAR_SIZE * 0.5 + AVATAR_GAP - space::SM)
                .h(11.0)
                .mt(7.0)
                .border_sides([1.5, 0.0, 0.0, 1.5], t.kit.c.text_faint),
        )
        .hover(hover(t))
        .press(t.kit.c.pressed)
        .press_motion(Anim::INSTANT, Anim::INSTANT)
        .label(format!("Show original: {author} · {text}"))
        .child(
            styled(author, font::LABEL, t.kit.c.text_base)
                .truncate()
                .shrink(),
        )
        .child(label(t, text, Tone::Muted).truncate().shrink())
        .on_press(move |_: &mut H, tx: &mut rune::Tx| {
            tx.scroll_center_in("thread", target.clone());
            tx.live_only();
        })
}
/// Selectable chip for choosing a preset free AI model in Settings.
pub fn model_chip<H: Host>(
    t: &Theme,
    key: &str,
    name: &str,
    selected: bool,
    enabled: bool,
    action: Action,
) -> El {
    let ink = if selected {
        t.kit.c.text_base
    } else {
        t.kit.c.text_muted
    };
    let chip = row()
        .key(key.to_owned())
        .h(if t.touch() { size::TOUCH } else { 30.0 })
        .px(space::MD)
        .center_y()
        .radius(ROW_RADIUS)
        .fill(if selected {
            t.kit.c.layer_02
        } else {
            t.kit.c.bg_base
        })
        .box_shadow(hairline(if selected {
            t.kit.c.text_faint
        } else {
            t.kit.c.border_muted
        }))
        .hover(if enabled {
            hover(t)
        } else {
            Color::TRANSPARENT
        })
        .child(styled(name, font::LABEL, ink));
    if enabled {
        chip.on_press(move |host: &mut H| host.perform(&action))
    } else {
        chip
    }
}

pub fn count_row(t: &Theme, key: &str, name: &str, count: usize) -> El {
    row()
        .key(key.to_owned())
        .w_full()
        .h(t.row_height())
        .px(space::SM)
        .center_y()
        .justify_between()
        .radius(ROW_RADIUS)
        .fill(t.kit.c.layer_02)
        .child(styled(name, font::BODY, t.kit.c.text_base))
        .child(styled(count.to_string(), font::LABEL, t.kit.c.text_faint))
}

pub struct NavRow<'a> {
    pub key: String,
    pub icon: Option<&'static rune::Icon>,
    pub name: &'a str,
    pub selected: bool,
    pub compact: bool,
    pub trailing: Option<El>,
    pub action: Action,
}

pub fn nav_row<H: Host>(t: &Theme, spec: NavRow<'_>) -> El {
    let ink = if spec.selected {
        t.kit.c.text_base
    } else {
        t.kit.c.text_muted
    };
    let icon_tone = if spec.selected {
        Tone::Strong
    } else {
        Tone::Muted
    };
    let action = spec.action;
    let mut item = row()
        .key(spec.key)
        .w_full()
        .min_w(0.0)
        .h(t.row_height())
        .pl(if spec.icon.is_some() { 10.0 } else { space::SM })
        .pr(if spec.compact { 10.0 } else { space::SM })
        .center_y()
        .radius(ROW_RADIUS)
        .clip_rounded(ROW_RADIUS)
        .label(spec.name.to_owned())
        .fill(if spec.selected {
            t.kit.c.layer_02
        } else {
            Color::TRANSPARENT
        })
        .hover(hover(t))
        .press(t.kit.c.pressed)
        .press_motion(Anim::INSTANT, Anim::INSTANT)
        .children(
            spec.icon
                .map(|glyph_icon| glyph(t, glyph_icon, 16.0, icon_tone).shrink_by(0.0)),
        )
        .on_press(move |host: &mut H| host.perform(&action));
    if spec.compact && !t.touch() {
        item = item
            .help(spec.name)
            .help_side(rune::Side::Right)
            .help_delay(0.08);
    }
    if !spec.compact {
        item = item
            .gap(space::SM)
            .child(
                styled(spec.name, font::BODY, ink)
                    .pt(1.0)
                    .grow(1.0)
                    .shrink()
                    .min_w(0.0)
                    .truncate(),
            )
            .children(spec.trailing);
    }
    item
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonKind {
    Primary,
    Quiet,
    /// Destructive: the confirm button of a delete.
    Danger,
}

pub fn button<H: Host>(
    t: &Theme,
    key: &str,
    name: &str,
    kind: ButtonKind,
    enabled: bool,
    action: Action,
) -> El {
    let variant = match kind {
        ButtonKind::Primary => ButtonVariant::Submit,
        ButtonKind::Quiet => ButtonVariant::Outline,
        ButtonKind::Danger => ButtonVariant::Danger,
    };
    let button = Button::new(name)
        .variant(variant)
        .disabled(!enabled)
        .on_press(move |host: &mut H| host.perform(&action))
        .build(&t.kit)
        .key(key.to_owned());
    if t.touch() {
        button.min_h(size::TOUCH)
    } else {
        button
    }
}

/// A faint danger line under a form: what went wrong, in plain words.
pub fn error_line(t: &Theme, message: impl Into<String>) -> El {
    body(t, message, Tone::Danger)
}

pub fn field<H: Host>(
    t: &Theme,
    key: &str,
    edit: &TextEdit,
    placeholder: &str,
    draft: Draft,
    submit: fn(String) -> Intent,
) -> El {
    TextInput::new(edit)
        .placeholder(placeholder)
        .on_edit(move |host: &mut H| host.draft(draft))
        .on_submit(move |host: &mut H, _| host.perform(&Action::Submit(draft, submit)))
        .build(&t.kit)
        .key(key.to_owned())
        .label(placeholder.to_owned())
}

/// A field whose Return performs `on_enter` (a form's submit) instead of a single-draft submit.
pub fn form_field<H: Host>(
    t: &Theme,
    key: &str,
    edit: &TextEdit,
    placeholder: &str,
    draft: Draft,
    on_enter: Action,
) -> El {
    input_field::<H>(t, key, edit, placeholder, draft, on_enter, false)
}

/// A form field that draws each typed character as a bullet (a password). Copy and cut are off.
pub fn password_field<H: Host>(
    t: &Theme,
    key: &str,
    edit: &TextEdit,
    placeholder: &str,
    draft: Draft,
    on_enter: Action,
) -> El {
    input_field::<H>(t, key, edit, placeholder, draft, on_enter, true)
}

fn input_field<H: Host>(
    t: &Theme,
    key: &str,
    edit: &TextEdit,
    placeholder: &str,
    draft: Draft,
    on_enter: Action,
    secure: bool,
) -> El {
    let input = TextInput::new(edit);
    let input = if secure { input.secure() } else { input };
    input
        .placeholder(placeholder)
        .on_edit(move |host: &mut H| host.draft(draft))
        .on_submit(move |host: &mut H, _| host.perform(&on_enter))
        .build(&t.kit)
        .w_full()
        .min_w(0.0)
        .key(key.to_owned())
        .label(placeholder.to_owned())
}

/// A multi-line field. Enter adds a line; Ctrl+Enter submits.
pub fn text_area<H: Host>(
    t: &Theme,
    key: &str,
    edit: &TextEdit,
    placeholder: &str,
    draft: Draft,
    submit: fn(String) -> Intent,
) -> El {
    TextArea::new(edit)
        .label(placeholder.to_owned())
        .placeholder(placeholder)
        .width(None)
        .return_inserts_newline(true)
        .on_edit(move |host: &mut H| host.draft(draft))
        .on_submit(move |host: &mut H, _| host.perform(&Action::Submit(draft, submit)))
        .build(&t.kit)
        .key(key.to_owned())
}

/// A borderless text box that grows smoothly with its text up to a cap, then scrolls internally
/// with the caret kept in view. Return submits; Shift+Return adds a line.
pub fn bare_area<H: Host>(
    t: &Theme,
    key: &str,
    edit: &TextEdit,
    placeholder: &str,
    draft: Draft,
    submit: fn(String) -> Intent,
) -> El {
    let field = rune::text_input(edit, font::MESSAGE)
        .key(key.to_owned())
        .label(placeholder.to_owned())
        .placeholder(placeholder, t.kit.c.text_faint)
        .color(t.kit.c.text_base)
        .on_edit(move |host: &mut H| host.draft(draft))
        .on_submit(move |host: &mut H, _| host.perform(&Action::Submit(draft, submit)));
    rune::auto_grow(field, 1, 8)
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .max_h(200.0)
}

/// Compact two-tab switcher bar for side panels (e.g. Threads / Widgets) with an in-place sliding
/// pill animated on `TAB_SPRING` so the pill and `swipe_tabs` content move as one paired unit.
pub fn panel_tabs<H: Host, T: Copy + PartialEq + 'static>(
    t: &Theme,
    key: &'static str,
    tabs: &'static [(T, &'static str, &'static rune::Icon)],
    current: T,
    to_intent: fn(T) -> Intent,
) -> El {
    let tab_h = if t.touch() { size::TOUCH } else { 30.0 };
    let mut bg_row = row()
        .key(format!("{key}-bg"))
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .px(space::XS)
        .py(space::XS)
        .gap(space::XS)
        .animated_changes()
        .inert();
    let mut fg_row = row()
        .key(format!("{key}-fg"))
        .w_full()
        .min_w(0.0)
        .h(tab_h)
        .gap(space::XS);

    for (index, (value, name, icon)) in tabs.iter().enumerate() {
        let active = *value == current;
        let mut slot = el()
            .key(format!("{key}-slot-{index}"))
            .grow(1.0)
            .shrink()
            .min_w(0.0)
            .h_full();
        if active {
            slot = slot.child(
                el().key(format!("{key}-pill-{index}"))
                    .matched(format!("{key}-pill"))
                    .matched_in_place()
                    .animated_changes()
                    .matched_motion(TAB_SPRING)
                    .w_full()
                    .h_full()
                    .radius(ROW_RADIUS)
                    .fill(t.kit.c.layer_02),
            );
        }
        bg_row = bg_row.child(slot);

        let ink = if active {
            t.kit.c.text_base
        } else {
            t.kit.c.text_muted
        };
        let icon_tone = if active { Tone::Strong } else { Tone::Muted };
        let value = *value;
        fg_row = fg_row.child(
            row()
                .key(format!("{key}-{index}"))
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .h_full()
                .px(space::SM)
                .gap(6.0)
                .center()
                .radius(ROW_RADIUS)
                .hover(if active { Color::TRANSPARENT } else { hover(t) })
                .press(t.kit.c.pressed)
                .press_motion(Anim::INSTANT, Anim::INSTANT)
                .label((*name).to_owned())
                .child(glyph(t, icon, 14.0, icon_tone).shrink_by(0.0))
                .child(styled(*name, font::LABEL, ink).pt(1.0).truncate())
                .on_press(move |host: &mut H| {
                    host.dispatch(to_intent(value));
                }),
        );
    }

    col()
        .key(key)
        .w_full()
        .min_w(0.0)
        .px(space::XS)
        .py(space::XS)
        .radius(CARD_RADIUS)
        .clip_rounded(CARD_RADIUS)
        .fill(t.kit.c.layer_01)
        .child(bg_row)
        .child(fg_row)
}

/// Two side-by-side tab panes animated strictly with GPU transform (`offset`) and `opacity` on
/// `TAB_SPRING` (emil-animations: fast 220ms zero-bounce spring, interruptible, inactive pane inert).
pub fn swipe_tabs(key: &str, active_index: usize, first: El, second: El) -> El {
    let first_active = active_index == 0;
    let mut pane_a = col()
        .key(format!("{key}-pane-0"))
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .min_w(0.0)
        .min_h(0.0)
        .animated_changes()
        .offset(if first_active { 0.0 } else { -48.0 }, 0.0)
        .offset_motion(TAB_SPRING)
        .opacity(if first_active { 1.0 } else { 0.0 })
        .opacity_motion(TAB_SPRING)
        .child(first);
    if !first_active {
        pane_a = pane_a.inert();
    }

    let mut pane_b = col()
        .key(format!("{key}-pane-1"))
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .min_w(0.0)
        .min_h(0.0)
        .animated_changes()
        .offset(if first_active { 48.0 } else { 0.0 }, 0.0)
        .offset_motion(TAB_SPRING)
        .opacity(if first_active { 0.0 } else { 1.0 })
        .opacity_motion(TAB_SPRING)
        .child(second);
    if first_active {
        pane_b = pane_b.inert();
    }

    col()
        .key(key.to_owned())
        .w_full()
        .min_w(0.0)
        .grow(1.0)
        .shrink()
        .min_h(0.0)
        .clip_rounded(0.0)
        .child(pane_a)
        .child(pane_b)
}

pub fn segmented<H: Host, T: Copy + PartialEq + 'static>(
    t: &Theme,
    key: &'static str,
    options: &'static [(T, &'static str)],
    current: T,
    to_intent: fn(T) -> Intent,
) -> El {
    let labels: Vec<&str> = options.iter().map(|(_, name)| *name).collect();
    let selected = options.iter().position(|(value, _)| *value == current);
    let control = SegmentedControl::new(&labels, selected);
    let control = if t.touch() {
        control.width(None)
    } else {
        control.fit()
    };
    let control = control
        .on_pick(move |host: &mut H, index, _| {
            if let Some((value, _)) = options.get(index) {
                host.dispatch(to_intent(*value));
            }
        })
        .build(&t.kit);
    if t.touch() {
        row().w_full().min_w(0.0).key(key).child(control)
    } else {
        row().key(key).child(control)
    }
}

pub struct DialogSpec<'a> {
    pub key: &'a str,
    pub title: &'a str,
    pub description: &'a str,
    pub open: bool,
    pub close: Intent,
}

/// Which edge a sheet slides in from: the bottom on phones, the right in a narrow window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SheetEdge {
    Bottom,
    Right,
}

pub struct SheetSpec<'a> {
    pub key: &'a str,
    /// Empty draws no heading.
    pub title: &'a str,
    /// Empty draws no line under the heading.
    pub description: &'a str,
    pub open: bool,
    pub close: Intent,
    pub edge: SheetEdge,
    /// A fixed panel height in points; `None` fits the content.
    pub height: Option<f32>,
}

/// Width of a right-edge sheet.
const SIDE_SHEET_W: f32 = 340.0;

/// A panel over the page that slides from one edge, behind a scrim. A tap on the scrim or Escape
/// dispatches `close`. Nothing animates: it appears in the frame it opens.
pub fn sheet<H: Host>(t: &Theme, spec: SheetSpec<'_>, body: El, layer: &mut Vec<El>) {
    if !spec.open {
        return;
    }
    let close = spec.close.clone();
    let heading = spec.title.to_owned();
    let mut head = col().w_full().px(space::LG).gap(space::XS);
    if !spec.title.is_empty() {
        head = head.child(title(t, spec.title));
    }
    if !spec.description.is_empty() {
        head = head.child(body_text(t, spec.description));
    }
    let body = col().w_full().grow(1.0).min_h(0.0).child(body);
    let (layer_box, panel) = match spec.edge {
        SheetEdge::Bottom => {
            // Rune has no per-corner radius, so the sheet floats a little above the bottom edge.
            let [_, _, bottom, _] = t.safe;
            let grabber = row()
                .w_full()
                .justify_center()
                .pt(space::SM)
                .pb(space::XS)
                .child(el().w(36.0).h(4.0).radius(2.0).fill(t.kit.c.border_strong));
            let mut card = col()
                .w_full()
                .radius(PANEL_RADIUS)
                .fill(t.kit.c.layer_01)
                .child(grabber)
                .child(head.pb(space::SM))
                .child(body.pb(space::LG));
            if let Some(height) = spec.height {
                card = card.h(height);
            }
            let layer_box = col()
                .w_full()
                .h_full()
                .justify_end()
                .px(space::SM)
                .pb(space::SM + bottom);
            (layer_box, card)
        }
        SheetEdge::Right => {
            let panel = col()
                .h_full()
                .w(SIDE_SHEET_W)
                .fill(t.kit.c.layer_01)
                .border_sides([0.0, 0.0, 0.0, 1.0], t.kit.c.border_muted)
                .child(head.pt(space::LG).pb(space::SM))
                .child(body);
            (row().w_full().h_full().justify_end(), panel)
        }
    };
    let mut dialog = rune_kit::headless::Dialog::new(spec.key.to_owned())
        .open(true)
        .modal(true)
        .click_outside(true)
        .label(if heading.is_empty() {
            spec.key.to_owned()
        } else {
            heading
        })
        .scrim(el().fill(t.kit.c.scrim))
        .layer_box(layer_box)
        .content(panel);
    dialog = dialog.on_close(move |host: &mut H| {
        host.dispatch(close.clone());
    });
    dialog.build(layer);
}

pub fn dialog<H: Host>(t: &Theme, spec: DialogSpec<'_>, body: El, layer: &mut Vec<El>) {
    dialog_sized::<H>(t, spec, 520.0, None, body, layer);
}

/// Modal dialog with custom width and optional max height (bottom sheet on phones).
pub fn dialog_sized<H: Host>(
    t: &Theme,
    spec: DialogSpec<'_>,
    width: f32,
    height: Option<f32>,
    body: El,
    layer: &mut Vec<El>,
) {
    if t.touch() {
        let sheet_spec = SheetSpec {
            key: spec.key,
            title: spec.title,
            description: spec.description,
            open: spec.open,
            close: spec.close,
            edge: SheetEdge::Bottom,
            height,
        };
        sheet::<H>(t, sheet_spec, body.px(space::LG), layer);
        return;
    }
    let close = spec.close;
    let dialog = Dialog::new(spec.key, spec.title);
    let dialog = if spec.description.is_empty() {
        dialog
    } else {
        dialog.description(spec.description)
    };
    let dialog = dialog.width(width);
    let dialog = match height {
        Some(h) => dialog.height(h),
        None => dialog.fit(),
    };
    dialog
        .open(spec.open)
        .on_close(move |host: &mut H| {
            host.dispatch(close.clone());
        })
        .child(body.px(space::LG).pb(space::LG))
        .build(&t.kit, layer);
}

/// The app menu: one hamburger button that opens a menu with a single File submenu. Items dispatch intents, so the menu never reaches into features.
pub fn app_menu<H: Host>(
    t: &Theme,
    open: Option<&str>,
    section: Option<&str>,
    layer: &mut Vec<El>,
) -> El {
    let hit = if t.touch() { size::TOUCH } else { 28.0 };
    let trigger = row()
        .key("app-menu")
        .label("Menu")
        .w(hit)
        .h(hit)
        .px(8.0)
        .center()
        .radius(ROW_RADIUS)
        .hover(hover(t))
        .press(t.kit.c.pressed)
        .press_motion(Anim::INSTANT, Anim::INSTANT)
        .child(glyph(t, &icons::MENU, 16.0, Tone::Muted));

    let file = vec![
        menu_item::<H>(
            "menu-new-room",
            "New room",
            &icons::PLUS,
            "Ctrl+N",
            Intent::OpenNewRoom,
        ),
        menu_item::<H>(
            "menu-settings",
            "Settings",
            &icons::SETTINGS,
            "Ctrl+,",
            Intent::OpenSettings,
        ),
    ];
    let menu = rune_kit::Menu::new("app-menu").item(submenu::<H>(
        "file",
        "File",
        section == Some("file"),
        file,
    ));

    rune_kit::Menubar::new("app-menubar")
        .label("Application menu")
        .compact_trigger(trigger)
        .open(open)
        .on_open_change::<H>(|host, next| {
            host.dispatch(Intent::SetMenu(next.map(str::to_owned)));
        })
        .menu(rune_kit::MenubarMenu::new("Application menu", menu))
        .build(&t.kit, layer)
}

fn menu_item<H: Host>(
    key: &str,
    name: &str,
    icon: &'static rune::Icon,
    shortcut: &str,
    intent: Intent,
) -> rune_kit::MenuEntry {
    let item = rune_kit::MenuItem::new(name)
        .key(key.to_owned())
        .icon(icon)
        .shortcut(shortcut.to_owned());
    rune_kit::MenuEntry::item(item.on_select(move |host: &mut H| {
        host.dispatch(intent.clone());
    }))
}

fn submenu<H: Host>(
    key: &'static str,
    name: &str,
    open: bool,
    entries: Vec<rune_kit::MenuEntry>,
) -> rune_kit::MenuItem {
    rune_kit::MenuItem::new(name)
        .key(key.to_owned())
        .submenu(entries, open)
        .on_submenu(move |host: &mut H, is_open: bool| {
            host.dispatch(Intent::SetSubmenu(is_open.then(|| key.to_owned())));
        })
}

/// An icon in the given tone, sized to sit beside body text.
pub fn glyph(t: &Theme, icon: &'static rune::Icon, size: f32, emphasis: Tone) -> El {
    rune::icon(icon, size).color(tone(t, emphasis))
}

/// A thin strip between two panels that drags one panel's width. It is invisible at rest and shows a
/// 1 point line on hover and during the drag. `sign` is +1 when dragging right grows the panel on
/// the left, and -1 when dragging left grows the panel on the right.
pub fn resize_handle<H: Host>(
    t: &Theme,
    key: &str,
    width: f32,
    sign: f32,
    to_intent: fn(f32) -> Intent,
) -> El {
    let line = el()
        .w(1.0)
        .h_full()
        .fill(t.kit.c.border_strong)
        .group_opacity(0.0, 1.0);
    row()
        .key(key.to_owned())
        .w(6.0)
        .mx(1.0)
        .h_full()
        .justify_center()
        .hover_group()
        .cursor(rune::Cursor::ResizeEw)
        .on_drag::<H>(move |host, drag, tx| {
            // The width when the press lands; later moves are measured from it.
            if matches!(drag.phase, rune::Phase::Down) {
                drag.data = width;
            }
            if drag.cancelled() {
                return;
            }
            let was_open = host.model().rail_open;
            host.dispatch(to_intent(drag.data + sign * drag.dx));
            // Track the pointer 1:1 while dragging so Markdown reflows in lockstep with the panel;
            // only let RAIL_SPRING run if the drag crossed the auto-collapse/expand threshold.
            if host.model().rail_open == was_open {
                tx.instant();
            }
            if matches!(drag.phase, rune::Phase::Up) {
                host.dispatch(Intent::SaveLayout);
            }
        })
        .child(line)
}

/// A square icon-only button. `name` is its accessible name and hover help.
pub fn icon_button<H: Host>(
    t: &Theme,
    key: &str,
    icon: &'static rune::Icon,
    name: &str,
    enabled: bool,
    action: Action,
) -> El {
    let variant = if matches!(action, Action::Submit(Draft::Composer, _)) {
        rune_kit::IconButtonVariant::Submit
    } else {
        rune_kit::IconButtonVariant::Ghost
    };
    let button = rune_kit::IconButton::new(icon)
        .variant(variant)
        .label(name)
        .disabled(!enabled);
    // Touch screens get no hover help: a tap would leave the tooltip up.
    let button = if t.touch() {
        button.side(size::TOUCH)
    } else {
        button.help(name)
    };
    button
        .on_press(move |host: &mut H| host.perform(&action))
        .build(&t.kit)
        .key(key.to_owned())
}

/// A sidebar row with an icon before its label: same height and icon column as the room rows.
pub fn action_row<H: Host>(
    t: &Theme,
    key: &str,
    icon: &'static rune::Icon,
    name: &str,
    compact: bool,
    action: Action,
) -> El {
    let mut item = row()
        .key(key.to_owned())
        .w_full()
        .min_w(0.0)
        .h(t.row_height())
        .pl(10.0)
        .pr(if compact { 10.0 } else { space::SM })
        .center_y()
        .radius(ROW_RADIUS)
        .clip_rounded(ROW_RADIUS)
        .label(name.to_owned())
        .hover(hover(t))
        .press(t.kit.c.pressed)
        .press_motion(Anim::INSTANT, Anim::INSTANT)
        .child(glyph(t, icon, 16.0, Tone::Muted).shrink_by(0.0))
        .on_press(move |host: &mut H| host.perform(&action));
    if compact && !t.touch() {
        item = item
            .help(name)
            .help_side(rune::Side::Right)
            .help_delay(0.08);
    }
    if !compact {
        item = item.gap(space::SM).child(
            styled(name, font::BODY, t.kit.c.text_muted)
                .pt(1.0)
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .truncate(),
        );
    }
    item
}

/// A text button with an icon before its label.
pub fn icon_text_button<H: Host>(
    t: &Theme,
    key: &str,
    icon: &'static rune::Icon,
    name: &str,
    kind: ButtonKind,
    enabled: bool,
    action: Action,
) -> El {
    let variant = match kind {
        ButtonKind::Primary => ButtonVariant::Submit,
        ButtonKind::Quiet => ButtonVariant::Outline,
        ButtonKind::Danger => ButtonVariant::Danger,
    };
    let button = Button::new(name)
        .variant(variant)
        .leading_with(move |ink| rune::icon(icon, 16.0).color(ink))
        .disabled(!enabled)
        .on_press(move |host: &mut H| host.perform(&action))
        .build(&t.kit)
        .key(key.to_owned());
    if t.touch() {
        button.min_h(size::TOUCH)
    } else {
        button
    }
}
