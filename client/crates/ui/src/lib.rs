#![forbid(unsafe_code)]
#![allow(clippy::disallowed_methods)]

use client_core::{Intent, Model, SizeClass};
use rune::{
    Anim, Color, El, Pixels, Shadow, Spring, SurfaceFit, TextEdit, TextStyle, col, el, row, text,
};
use rune_kit::{
    Badge, BadgeVariant, Button, ButtonVariant, Dialog, Kit, SegmentedControl, TextArea, TextInput,
};

pub mod chat;
pub mod citations;
pub mod context;
pub mod icons;
pub mod inbox;
pub mod rail;
pub mod tokens;

use tokens::Tokens;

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
    pub const HEADER: f32 = 56.0;
    /// Sidebar and list rows.
    pub const ROW: f32 = 38.0;
    /// Sidebar room rows: a 40 pt tile with a name and a one-line preview.
    pub const ROOM_ROW: f32 = 56.0;
    /// Default sidebar width.
    pub const RAIL: f32 = 272.0;
    /// Default agents panel width.
    pub const AGENTS: f32 = 310.0;
    /// Width of the collapsed icon rail on desktop/medium windows.
    pub const RAIL_COLLAPSED: f32 = 64.0;
    /// Width cap for the thread and composer, so long lines stay readable.
    pub const READABLE: f32 = 680.0;
    /// The smallest touch target (Compact windows): rows, icon buttons and buttons grow to this.
    pub const TOUCH: f32 = 44.0;
    /// Phone header inset: a 44 pt icon button around a 16 pt icon puts the icon on the 16 pt
    /// content edge the rows, thread and settings share.
    pub const TOUCH_HEADER_INSET: f32 = 2.0;
}

mod font {
    use rune::TextStyle;

    pub const TITLE: TextStyle = TextStyle::new(16.0, 600.0);
    pub const PHONE_TITLE: TextStyle = TextStyle::new(17.0, 600.0);
    pub const DIALOG_TITLE: TextStyle = TextStyle::new(18.0, 600.0);
    pub const AUTHOR: TextStyle = TextStyle::new(14.0, 600.0);
    pub const MESSAGE: TextStyle = TextStyle::new(15.0, 400.0);
    pub const ROW: TextStyle = TextStyle::new(14.0, 600.0);
    pub const BODY: TextStyle = TextStyle::new(13.0, 400.0);
    pub const LINK: TextStyle = TextStyle::new(13.0, 500.0);
    pub const LABEL: TextStyle = TextStyle::new(12.0, 500.0);
    pub const SECTION: TextStyle = TextStyle::new(12.0, 600.0);
}

const ROW_RADIUS: f32 = 12.0;
const PANEL_RADIUS: f32 = 18.0;
const CARD_RADIUS: f32 = 14.0;

pub struct Theme {
    kit: Kit,
    p: Tokens,
    dark: bool,
    size: SizeClass,
    /// System insets in points as [top, right, bottom, left]; only Compact windows pad for them.
    safe: [f32; 4],
}

impl Theme {
    pub fn new(dark: bool, size: SizeClass) -> Self {
        let mut kit = Kit::neutral(dark);
        let p = if dark {
            Tokens::dark()
        } else {
            Tokens::light()
        };
        let c = &mut kit.c;
        c.page = p.window;
        c.bg_deep = p.window;
        c.bg_base = p.panel;
        c.layer_01 = p.card;
        c.layer_02 = p.selected;
        c.layer_03 = p.selected_strong;
        c.hover = p.raised;
        c.pressed = p.selected_strong;
        c.text_base = p.text;
        c.text_muted = p.muted;
        c.text_faint = p.faint;
        c.text_accent = p.accent;
        c.icon_base = p.text;
        c.icon_muted = p.muted;
        c.icon_faint = p.faint;
        c.border_muted = p.panel_edge;
        c.border_focus = p.accent;
        c.bg_accent = p.accent;
        c.submit_fg = p.on_accent;
        c.submit_icon = p.on_accent;
        c.scrim = p.scrim_dark;
        c.warning.fg = p.working;
        c.danger.fg = p.failed;
        c.success.fg = p.done;
        kit.motion = motion();
        Self {
            kit,
            p,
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

/// Whether interface motion runs. The e2e motion gate sets `ATELIER_NO_MOTION` to judge layout
/// alone; everyone else gets short hover fades and eased drawer and group changes.
pub fn motion_on() -> bool {
    std::env::var_os("ATELIER_NO_MOTION").is_none() && !REDUCED.with(std::cell::Cell::get)
}

thread_local! {
    static REDUCED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The system's reduce-motion preference, set by the app each frame: on, every animation the
/// app asks for lands at once.
pub fn set_reduced_motion(on: bool) {
    REDUCED.with(|cell| cell.set(on));
}

/// A short ease for hover and press colours.
fn fade() -> Anim {
    if motion_on() {
        Anim::from(Spring::new(0.14, 0.0))
    } else {
        Anim::INSTANT
    }
}

/// Strong ease-out tween for things arriving (0.18 s); instant when motion is off.
pub fn enter_anim() -> Anim {
    if motion_on() {
        Anim::new(rune::Curve::tween(
            0.18,
            rune::Easing::cubic(0.23, 1.0, 0.32, 1.0),
        ))
    } else {
        Anim::INSTANT
    }
}

/// Quicker ease-in tween for things leaving (0.14 s); instant when motion is off.
pub fn exit_anim() -> Anim {
    if motion_on() {
        Anim::new(rune::Curve::tween(0.14, rune::Easing::EXIT))
    } else {
        Anim::INSTANT
    }
}

/// A short ease-out (≈180 ms) for strips appearing and leaving; none when motion is off.
pub fn ease_out() -> Spring {
    if motion_on() {
        Spring::new(0.18, 0.0)
    } else {
        Spring::NONE
    }
}

/// Snappy, no-bounce spring for drawers and folding groups; none when motion is off.
pub fn ease() -> Spring {
    if motion_on() {
        Spring::new(0.26, 0.0)
    } else {
        Spring::NONE
    }
}

/// Windows, menus, pages and tabs change in the frame they are asked for; hover and press
/// colours fade briefly.
fn motion() -> rune_kit::Motion {
    rune_kit::Motion {
        control: Spring::NONE,
        overlay: Spring::NONE,
        disclosure: Spring::NONE,
        hover: Some((fade(), fade())),
        press: Some((Anim::INSTANT, fade())),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Strong,
    Body,
    Secondary,
    Muted,
    Faint,
    Fainter,
    Danger,
    Accent,
    AccentStrong,
    Working,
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
    Artifact,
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
    fn cite(&mut self, source: client_core::Citation);
    fn citation_note(&mut self) -> &mut TextEdit;
    fn add_citation(&mut self, tx: &mut rune::Tx);
    /// Return to a cited passage or message and flash it.
    fn visit_citation(&mut self, citation: client_core::Citation, tx: &mut rune::Tx);
    fn model(&self) -> &Model;
    fn dispatch(&mut self, intent: Intent) -> bool;
    fn draft(&mut self, draft: Draft) -> &mut TextEdit;
    /// Copies `text` and shows a check on button `key` for a moment.
    fn copy(&mut self, tx: &mut rune::Tx, key: &str, text: String) {
        tx.copy(text);
        let until = tx.clock() + 1.5;
        self.mark_copied(key.to_owned(), until);
        tx.wake_at(until);
    }
    fn mark_copied(&mut self, _key: String, _until: f64) {}
    fn set_resizing(&mut self, _on: bool) {}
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
        Tone::Strong => t.p.text,
        Tone::Body => t.p.body,
        Tone::Secondary => t.p.secondary,
        Tone::Muted => t.p.muted,
        Tone::Faint => t.p.faint,
        Tone::Fainter => t.p.fainter,
        Tone::Danger => t.p.failed,
        Tone::Accent => t.p.accent,
        Tone::AccentStrong => t.p.accent_strong,
        Tone::Working => t.p.working,
    }
}

fn hairline(color: Color) -> Shadow {
    Shadow {
        x: 0.0,
        y: 0.0,
        blur: 0.0,
        spread: 1.0,
        color,
        inset: false,
    }
}

fn styled(label: impl Into<String>, style: TextStyle, color: Color) -> El {
    text(label.into()).font(style).color(color)
}

pub fn title(t: &Theme, label: impl Into<String>) -> El {
    let style = if t.touch() {
        font::PHONE_TITLE
    } else {
        font::TITLE
    };
    styled(label, style, t.p.text)
}

/// The tinted tray a formatting toolbar sits in.
/// A ghost "‹ name" button for going back a level.
pub fn back_button<H: Host>(t: &Theme, key: &str, name: &str, action: Action) -> El {
    let button = Button::new(name)
        .variant(ButtonVariant::GhostMuted)
        .leading_with(|ink| rune::icon(&icons::CHEVRON_LEFT, 16.0).color(ink))
        .on_press(move |host: &mut H| host.perform(&action))
        .build(&t.kit)
        .key(key.to_owned());
    if t.touch() {
        button.min_h(size::TOUCH)
    } else {
        button
    }
}

/// Keeps a toggle looking held down while its formatting applies.
pub fn pressed_in(t: &Theme, button: El, on: bool) -> El {
    if on {
        button.fill(t.p.selected_strong).radius(7.0)
    } else {
        button
    }
}

/// A "current value ⌄" button that opens a menu of choices; open state is `Model::menu == key`.
#[allow(clippy::type_complexity)]
pub fn dropdown<H: Host>(
    t: &Theme,
    key: &'static str,
    value: &str,
    open: bool,
    choices: Vec<(&'static str, bool, fn(&mut H))>,
    layer: &mut Vec<El>,
) -> El {
    let hit = if t.touch() { 36.0 } else { 28.0 };
    let trigger = row()
        .key(format!("{key}-button"))
        .label(value.to_owned())
        .h(hit)
        .min_w(92.0)
        .px(10.0)
        .gap(space::XS)
        .center_y()
        .radius(7.0)
        .hover(hover(t))
        .press(t.kit.c.pressed)
        .press_motion(Anim::INSTANT, Anim::INSTANT)
        .on_press(move |host: &mut H| {
            host.dispatch(Intent::SetMenu((!open).then(|| key.to_owned())));
        })
        .child(styled(value.to_owned(), font::LABEL, t.p.text).grow(1.0))
        .child(glyph(t, &icons::CHEVRON_DOWN, 12.0, Tone::Faint));
    choices
        .into_iter()
        .fold(
            rune_kit::Menu::new(key).trigger(trigger),
            |menu, (name, checked, pick)| {
                menu.item(
                    rune_kit::MenuItem::new(name)
                        .key(format!("{key}-{name}"))
                        .checked(checked)
                        .on_select(move |host: &mut H| pick(host)),
                )
            },
        )
        .open(open)
        .on_close(|host: &mut H| {
            host.dispatch(Intent::SetMenu(None));
        })
        .min_width(160.0)
        .build(&t.kit, layer)
}

pub fn toolbar_tray(t: &Theme, tools: El) -> El {
    tools.padding(3.0).radius(10.0).fill(t.p.card)
}

/// A document's title, above its text.
pub fn doc_title(t: &Theme, label: impl Into<String>) -> El {
    styled(label, TextStyle::new(24.0, 700.0), t.p.text).wrap()
}

/// A dialog's heading.
pub fn dialog_title(t: &Theme, label: impl Into<String>) -> El {
    styled(label, font::DIALOG_TITLE, t.p.text)
}

/// A pane title that reads as not set yet ("New room").
pub fn placeholder_title(t: &Theme, label: impl Into<String>) -> El {
    let style = if t.touch() {
        font::PHONE_TITLE
    } else {
        font::TITLE
    };
    styled(label, style, t.p.faint)
}

pub fn message(t: &Theme, label: impl Into<String>) -> El {
    styled(label, font::MESSAGE, t.p.body).wrap()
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
    rune_kit::root(el().w_full().h_full().fill(t.p.window).child(shell), layer)
        .motion(Spring::NONE)
        .instant_changes()
        .instant_entrances()
        .hover_motion_within(fade(), fade())
}

/// Always drawn, so adding the first citation or sending the last never remounts the pill.
pub fn citation_tray(t: &Theme, chips: El, pill: El, has: bool) -> El {
    col()
        .key("citation-tray")
        .w_full()
        .min_w(0.0)
        .radius(24.0)
        .fill(if has {
            t.p.shelf
        } else {
            rune::Color::TRANSPARENT
        })
        .animated_changes()
        .frame_motion(ease())
        .child(chips)
        .child(pill)
}

pub fn panel(t: &Theme, content: El) -> El {
    let content = content.fill(t.p.panel);
    // Phones run edge to edge: no inset card, no rounded corners against the screen edge.
    if t.touch() {
        content
    } else {
        // The spec's 1 pt panel edge, rgba(255,255,255,0.05), as a real border.
        content.radius(PANEL_RADIUS).border(1.0, t.p.panel_edge)
    }
}

// Sign-in and settings form pieces.

/// A filled 44 pt form field. `name` is its accessible name, even with an empty placeholder.
#[allow(clippy::too_many_arguments)]
pub fn filled_field<H: Host>(
    t: &Theme,
    key: &str,
    name: &str,
    edit: &TextEdit,
    placeholder: &str,
    draft: Draft,
    on_enter: Action,
    error: bool,
) -> El {
    let input = TextInput::new(edit);
    let input = match draft {
        Draft::Email => input.input_mode(rune::InputMode::Email),
        Draft::Password => {
            let shown = edit.is_revealed();
            let (icon, label) = if shown {
                (&icons::EYE_OFF, "Hide password")
            } else {
                (&icons::EYE, "Show password")
            };
            input.secure().trailing(
                rune_kit::IconButton::new(icon)
                    .label(label)
                    .on_press(|host: &mut H| {
                        let password = host.draft(Draft::Password);
                        password.set_revealed(!password.is_revealed());
                    })
                    .build(&t.kit)
                    .key("password-visibility"),
            )
        }
        Draft::AiApiKey => input.secure(),
        _ => input,
    };
    let field = input
        .label(name.to_owned())
        .placeholder(placeholder)
        .height(size::TOUCH)
        .on_edit(move |host: &mut H| host.draft(draft))
        .on_submit(move |host: &mut H, _| host.perform(&on_enter))
        .build(&t.kit)
        .w_full()
        .min_w(0.0)
        .radius(12.0)
        .fill(t.p.field)
        .key(key.to_owned());
    if error {
        field.border(1.0, t.p.failed)
    } else {
        field
    }
}

/// The accent, 44 pt button of a form. Busy shows a spinner beside its name.
pub fn form_button<H: Host>(
    t: &Theme,
    key: &str,
    name: &str,
    enabled: bool,
    busy: bool,
    action: Action,
) -> El {
    let fill = if busy {
        Color::srgb(tokens::ROOM_COLORS[0])
    } else {
        t.p.accent
    };
    let ink = if busy { Color::WHITE } else { t.p.on_accent };
    let button = row()
        .key(key.to_owned())
        .label(name.to_owned())
        .h(size::TOUCH)
        .px(space::LG)
        .gap(space::SM)
        .center()
        .radius(12.0)
        .fill(fill)
        .opacity(if enabled || busy { 1.0 } else { 0.5 })
        .children(busy.then(|| rail::spinner(t, 14.0, ink)))
        .child(styled(name, font::ROW, ink));
    if enabled {
        button.on_press(move |host: &mut H| host.perform(&action))
    } else {
        button
    }
}

/// An accent text link with a full touch target.
pub fn link<H: Host>(t: &Theme, key: &str, name: &str, action: Action) -> El {
    row()
        .key(key.to_owned())
        .label(name.to_owned())
        .min_h(t.row_height())
        .center_y()
        .child(styled(name, font::ROW, t.p.accent))
        .on_press(move |host: &mut H| host.perform(&action))
}

/// The app logo in a solid accent tile.
pub fn logo_tile(t: &Theme) -> El {
    let _ = t;
    row()
        .w(size::TOUCH)
        .h(size::TOUCH)
        .center()
        .radius(12.0)
        .fill(Color::srgb(tokens::ROOM_COLORS[0]))
        .child(rune::icon(&icons::LOGO, 24.0).color(Color::WHITE))
}

/// The large heading of a full page form.
pub fn page_heading(t: &Theme, text: &str) -> El {
    styled(text, TextStyle::new(22.0, 700.0), t.p.text).wrap()
}

/// A one-of-many mark.
pub fn radio(t: &Theme, on: bool) -> El {
    el().w(18.0).h(18.0).radius(9.0).border(
        if on { 5.0 } else { 1.5 },
        if on { t.p.accent } else { t.p.fainter },
    )
}

/// One of two or three side-by-side choices: tinted when current.
pub fn choice_tile(t: &Theme, icon: &'static rune::Icon, name: &str, detail: &str, on: bool) -> El {
    let (ink, fill, edge) = if on {
        (Tone::Accent, t.p.accent_tint, t.p.accent.alpha(0.25))
    } else {
        (Tone::Faint, t.p.field, Color::TRANSPARENT)
    };
    row()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .gap(10.0)
        .padding(space::MD)
        .center_y()
        .radius(10.0)
        .fill(fill)
        .border(1.0, edge)
        .child(glyph(t, icon, 16.0, ink).shrink_by(0.0))
        .child(
            col()
                .gap(2.0)
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .child(body(t, name, Tone::Strong))
                .child(styled(detail, font::LABEL, tone(t, Tone::Faint)).wrap()),
        )
}

/// A page on the window ground instead of an inset panel.
pub fn plain_page(t: &Theme, content: El) -> El {
    content.fill(t.p.window)
}

/// Phones: a modal page that fills the screen, inside the system insets.
pub fn phone_page<H: Host>(
    t: &Theme,
    key: &str,
    name: &str,
    close: Intent,
    content: El,
    layer: &mut Vec<El>,
) {
    let [top, right, bottom, left] = t.safe;
    let page = col()
        .w_full()
        .h_full()
        .pt(top)
        .pr(right)
        .pb(bottom)
        .pl(left)
        .fill(t.p.window)
        .child(content);
    rune_kit::headless::Dialog::new(key.to_owned())
        .open(true)
        .modal(true)
        .label(name.to_owned())
        .scrim(el().fill(t.p.window))
        .layer_box(col().w_full().h_full())
        .content(page)
        .on_close(move |host: &mut H| {
            host.dispatch(close.clone());
        })
        .build(layer);
}

/// The phone chat panel, at rest or pushed aside by the sidebar: rounded on every corner with the
/// panel edge, so it reads as a card whenever it moves.
pub fn pushed_panel(t: &Theme, content: El) -> El {
    content
        .fill(t.p.panel)
        .radius(PANEL_RADIUS)
        .border(1.0, t.p.panel_edge)
}

/// A pane header: fixed height, centred content, no line. Callers set the inset.
pub fn panel_header(t: &Theme, content: El) -> El {
    let _ = t;
    content.w_full().h(size::HEADER).center_y()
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
fn pane_motion(resizing: bool) -> rune::Anim {
    if resizing {
        rune::Anim::INSTANT
    } else {
        RAIL_SPRING.into()
    }
}

pub fn collapsible_rail(open: bool, width: f32, resizing: bool, content: El) -> El {
    col()
        .key("rail-slot")
        .w(if open { width } else { size::RAIL_COLLAPSED })
        .shrink_by(0.0)
        .h_full()
        .min_h(0.0)
        .clip_x()
        .animated_changes()
        .frame_motion(pane_motion(resizing))
        // Laid out at the full width always, so the slide only clips; text never reflows.
        .child(
            col()
                .w(width)
                .shrink_by(0.0)
                .h_full()
                .min_h(0.0)
                .child(content),
        )
}

/// Center pane slot beside the collapsible sidebar: draws the panel surface directly on the
/// animated frame so its background, border, and clip track the exact width between the left rail
/// and right panel with zero gap or lag at every frame.
pub fn animated_main_slot(t: &Theme, resizing: bool, content: El) -> El {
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
            // Reflow, not just frame: the chat re-wraps to the width drawn each frame, so it
            // slides with the rail instead of snapping to its final width first.
            .reflow_motion(pane_motion(resizing))
            .child(content),
    )
}

/// Rows grouped as one card: each row its own tile, 2 points apart, the outer corners round.
pub fn group(t: &Theme, rows: Vec<El>) -> El {
    let last = rows.len().saturating_sub(1);
    let mut card = col().w_full().gap(2.0);
    for (index, item) in rows.into_iter().enumerate() {
        let (top, bottom) = (
            if index == 0 { CARD_RADIUS } else { 4.0 },
            if index == last { CARD_RADIUS } else { 4.0 },
        );
        card = card.child(
            item.w_full()
                .px(space::LG)
                .py(space::MD)
                .fill(t.p.card)
                .clip_corners([top, top, bottom, bottom]),
        );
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

/// Height changes (folding groups) ease instead of jumping.
pub fn disclosure(t: &Theme, content: El) -> El {
    let _ = t;
    content
        .clip_rounded(0.0)
        .animated_changes()
        .frame_motion(ease())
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
        .fill(t.p.text)
        .box_shadow(hairline(t.kit.c.border_muted))
        .child(
            styled(
                initial,
                TextStyle::new((side * 0.4).round(), 700.0),
                t.p.window,
            )
            .pt(1.0),
        )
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

/// The kit's hover tint is invisible on the light Submit fill, so darken it.
fn darker_states(skin: rune_kit::ButtonSkin) -> rune_kit::ButtonSkin {
    skin.hover(rune::Color::BLACK.alpha(0.10))
        .pressed(rune::Color::BLACK.alpha(0.20))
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
    let discard = matches!(action, Action::Dispatch(Intent::DiscardArtifact));
    let danger = t.p.failed;
    let button = Button::new(name)
        .variant(variant)
        .skin_with(move |skin| {
            if discard {
                return darker_states(skin.fill(danger).ink(Color::WHITE).ring(None));
            }
            if kind == ButtonKind::Primary {
                darker_states(skin)
            } else {
                skin
            }
        })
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
    let input = match draft {
        Draft::Email => input.input_mode(rune::InputMode::Email),
        _ if secure => input.secure(),
        _ => input,
    };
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

/// Left-aligned text tabs for side panels. The active fill cross-fades between tabs; a sliding
/// matched pill drew over the labels mid-flight.
pub fn panel_tabs<H: Host, T: Copy + PartialEq + 'static>(
    t: &Theme,
    key: &'static str,
    tabs: &'static [(T, &'static str)],
    current: T,
    to_intent: fn(T) -> Intent,
) -> El {
    let tab_h = if t.touch() { size::TOUCH } else { 32.0 };
    let mut bar = row().key(key).min_w(0.0).gap(space::XS);
    for (index, (value, name)) in tabs.iter().enumerate() {
        let active = *value == current;
        let ink = if active { t.p.text } else { t.p.secondary };
        let value = *value;
        let tab = el()
            .key(format!("{key}-{index}"))
            .h(tab_h)
            .radius(8.0)
            .fill(if active {
                t.kit.c.layer_02
            } else {
                Color::TRANSPARENT
            })
            .animated_changes()
            .hover(if active { Color::TRANSPARENT } else { hover(t) })
            .press(t.kit.c.pressed)
            .press_motion(Anim::INSTANT, Anim::INSTANT)
            .label((*name).to_owned())
            .on_press(move |host: &mut H| {
                host.dispatch(to_intent(value));
            });
        bar = bar.child(
            tab.child(row().h_full().px(space::MD).center_y().child(styled(
                *name,
                TextStyle::new(13.0, 600.0),
                ink,
            ))),
        );
    }
    bar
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
    /// Bottom sheets: pulled up to nearly the whole screen, over a darker scrim.
    pub expanded: bool,
    /// Bottom sheets: what a tap or a drag on the grabber asks for (the other detent).
    pub grab: Option<Intent>,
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
            let [top, _, bottom, _] = t.safe;
            let mut grabber = row()
                .key(format!("{}-grabber", spec.key))
                .w_full()
                .h(24.0)
                .justify_center()
                .center_y()
                .child(el().w(36.0).h(4.0).radius(2.0).fill(t.p.selected_strong));
            if let Some(intent) = spec.grab.clone() {
                let drag = intent.clone();
                grabber = grabber
                    .label("Resize")
                    .on_press(move |host: &mut H| {
                        host.dispatch(intent.clone());
                    })
                    .on_drag::<H>(move |host, d, _| {
                        let up = matches!(drag, Intent::SetDetent(client_core::Detent::Full));
                        if d.phase == rune::Phase::Up
                            && !d.cancelled()
                            && (if up { d.dy < -40.0 } else { d.dy > 40.0 })
                        {
                            host.dispatch(drag.clone());
                        }
                    });
            }
            let mut card = col()
                .w_full()
                .clip_corners([PANEL_RADIUS, PANEL_RADIUS, 0.0, 0.0])
                .fill(t.p.panel)
                .child(grabber)
                .child(head.pb(space::SM))
                .child(body.pb(space::SM + bottom));
            card = card
                .key(format!("{}-card", spec.key))
                .animated_changes()
                .frame_motion(ease());
            if spec.expanded {
                card = card.grow(1.0).min_h(0.0);
            } else if let Some(height) = spec.height {
                card = card.h(height + bottom);
            }
            let layer_box = col()
                .w_full()
                .h_full()
                .justify_end()
                .pt(top + space::XXL + space::LG);
            (layer_box, card)
        }
        SheetEdge::Right => {
            let panel = col()
                .h_full()
                .w(SIDE_SHEET_W)
                .fill(t.p.panel)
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
        .scrim(
            el().fill(if spec.expanded || spec.edge == SheetEdge::Right {
                t.p.scrim_dark
            } else {
                t.p.scrim_light
            }),
        )
        .layer_box(layer_box)
        .content(panel);
    dialog = dialog.on_close(move |host: &mut H| {
        host.dispatch(close.clone());
    });
    dialog.build(layer);
}

/// − value + in one recessed pill.
pub fn stepper(t: &Theme, minus: El, value: El, plus: El) -> El {
    row()
        .key("stepper")
        .gap(2.0)
        .padding(2.0)
        .center_y()
        .radius(10.0)
        .fill(t.p.recessed)
        .child(minus)
        .child(value)
        .child(plus)
}

/// A two-column dialog (Settings): a recessed nav on the left, a titled page with × on the
/// right. 760×540, radius 20. Phones get the bottom sheet instead.
pub fn split_dialog<H: Host>(
    t: &Theme,
    spec: DialogSpec<'_>,
    nav: El,
    heading: &str,
    page: El,
    layer: &mut Vec<El>,
) {
    if !spec.open {
        return;
    }
    let close = spec.close.clone();
    let nav = col()
        .w(196.0)
        .shrink_by(0.0)
        .h_full()
        .px(space::SM)
        .pt(space::LG)
        .gap(2.0)
        .fill(t.p.nav)
        .child(
            styled(spec.title, font::SECTION, t.p.secondary)
                .px(space::SM)
                .pb(space::SM),
        )
        .child(nav);
    let head = row()
        .w_full()
        .h(size::HEADER)
        .px(space::XL)
        .center_y()
        .child(dialog_title(t, heading).grow(1.0))
        .child(icon_button::<H>(
            t,
            "settings-close",
            &icons::CLOSE,
            "Close",
            true,
            Action::Dispatch(spec.close.clone()),
        ));
    let card = t
        .kit
        .elevation
        .overlay
        .iter()
        .rev()
        .copied()
        .fold(
            row()
                .w(880.0)
                .h(640.0)
                .radius(20.0)
                .clip_rounded(20.0)
                .fill(t.p.panel)
                .box_shadow(hairline(t.p.panel_edge)),
            El::box_shadow,
        )
        .child(nav)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .h_full()
                .min_h(0.0)
                .child(head)
                .child(
                    col()
                        .w_full()
                        .grow(1.0)
                        .min_h(0.0)
                        .px(space::XL)
                        .child(page),
                ),
        );
    rune_kit::headless::Dialog::new(spec.key.to_owned())
        .open(true)
        .modal(true)
        .click_outside(true)
        .label(spec.title.to_owned())
        .scrim(el().fill(t.p.scrim_dark))
        .layer_box(row().w_full().h_full().center())
        .content(card)
        .on_close(move |host: &mut H| {
            host.dispatch(close.clone());
        })
        .build(layer);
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
            expanded: false,
            grab: None,
        };
        sheet::<H>(t, sheet_spec, body.px(space::LG), layer);
        return;
    }
    let close = spec.close;
    let dialog =
        Dialog::new(spec.key, spec.title).close_button(!matches!(close, Intent::CancelDiscard));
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
                host.set_resizing(false);
                return;
            }
            let was_open = host.model().rail_open;
            host.dispatch(to_intent(drag.data + sign * drag.dx));
            // Track the pointer 1:1 while dragging so Markdown reflows in lockstep with the panel;
            // only let RAIL_SPRING run if the drag crossed the auto-collapse/expand threshold.
            let follows = host.model().rail_open == was_open;
            if follows {
                tx.instant();
            }
            host.set_resizing(follows && !matches!(drag.phase, rune::Phase::Up));
            if matches!(drag.phase, rune::Phase::Up) {
                host.dispatch(Intent::SaveLayout);
            }
        })
        .child(line)
}

/// A square icon-only button. `name` is its accessible name and hover help.
/// The copy glyph, or a check while `key` was just copied.
pub fn copy_icon(model: &Model, key: &str) -> &'static rune::Icon {
    match &model.copied {
        Some((k, _)) if k == key => &icons::CHECK,
        _ => &icons::COPY,
    }
}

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
    let submit = variant == rune_kit::IconButtonVariant::Submit;
    let button = rune_kit::IconButton::new(icon)
        .variant(variant)
        .skin_with(move |skin| if submit { darker_states(skin) } else { skin })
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

/// A borderless rich-text document. `changed` runs after each edit of the text or its formatting.
pub fn document_editor<H: Host>(
    t: &Theme,
    key: &str,
    edit: &TextEdit,
    draft: Draft,
    changed: fn(&mut H),
    highlight: Option<std::ops::Range<usize>>,
) -> El {
    let field = rune::text_input(edit, font::MESSAGE)
        .text_highlights(highlight.map(|range| {
            rune::TextHighlight::new(range, t.p.accent.alpha(0.4)).key("citation-highlight")
        }))
        .key(key.to_owned())
        .label("Document".to_owned())
        .color(t.p.body)
        .rich_style(rune::edit::RichStyle {
            link: t.p.accent,
            quote_bar: t.p.working,
            ..Default::default()
        })
        .on_edit(move |host: &mut H| host.draft(draft))
        .on_input_change(move |host: &mut H, _| changed(host));
    rune::auto_grow(field, 1, usize::MAX).w_full().min_w(0.0)
}
