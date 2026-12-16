#![forbid(unsafe_code)]
#![allow(clippy::disallowed_methods)]

use client_core::{Intent, SizeClass};
use rune::{Anim, Color, El, Shadow, Spring, TextEdit, TextStyle, col, el, row, text};
use rune_kit::{
    Badge, BadgeVariant, Button, ButtonVariant, Dialog, Kit, SegmentedControl, TextArea, TextInput,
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
    pub const ROW: f32 = 28.0;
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

    pub const TITLE: TextStyle = TextStyle::new(15.0, 600.0);
    pub const MESSAGE: TextStyle = TextStyle::new(14.0, 400.0);
    pub const BODY: TextStyle = TextStyle::new(13.0, 400.0);
    pub const LABEL: TextStyle = TextStyle::new(12.0, 500.0);
    pub const SECTION: TextStyle = TextStyle::new(11.0, 500.0);
}

const ROW_RADIUS: f32 = 6.0;
const PANEL_RADIUS: f32 = 12.0;
const CARD_RADIUS: f32 = 10.0;

pub struct Theme {
    kit: Kit,
    size: SizeClass,
    /// System insets in points as [top, right, bottom, left]; only Compact windows pad for them.
    safe: [f32; 4],
}

impl Theme {
    pub fn new(dark: bool, size: SizeClass) -> Self {
        let mut kit = Kit::neutral(dark);
        let (deep, base, layer, selected) = if dark {
            (
                Color::srgb(0x080808),
                Color::srgb(0x161616),
                Color::srgb(0x202020),
                kit.c.layer_02,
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
            size,
            safe: [0.0; 4],
        }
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
}

#[derive(Clone, Debug)]
pub enum Action {
    Dispatch(Intent),
    Submit(Draft, fn(String) -> Intent),
    /// Reads the email and password drafts together; the password draft clears once the intent is issued.
    Form(fn(String, String) -> Intent),
}

pub trait Host: 'static {
    fn dispatch(&mut self, intent: Intent) -> bool;
    fn draft(&mut self, draft: Draft) -> &mut TextEdit;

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
        t.kit.c.text_faint,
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

/// One setting: a name with a faint line under it on the left, its control on the right.
pub fn setting_row(t: &Theme, name: &str, detail: &str, control: El) -> El {
    row()
        .gap(space::LG)
        .justify_between()
        .center_y()
        .child(
            col()
                .gap(2.0)
                .shrink()
                .child(body(t, name, Tone::Strong))
                .child(label(t, detail, Tone::Faint)),
        )
        .child(control)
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

pub fn composer(t: &Theme, content: El) -> El {
    t.kit
        .elevation
        .raised
        .iter()
        .rev()
        .copied()
        .fold(content.radius(14.0).fill(t.kit.c.layer_01), El::box_shadow)
}

pub fn status(t: &Theme, status: Status) -> El {
    let (label, variant) = match status {
        Status::Ready => ("Ready", BadgeVariant::Success),
        Status::Working => ("Working on it", BadgeVariant::Warning),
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

pub fn nav_row<H: Host>(
    t: &Theme,
    key: String,
    name: &str,
    selected: bool,
    trailing: Option<El>,
    action: Action,
) -> El {
    let ink = if selected {
        t.kit.c.text_base
    } else {
        t.kit.c.text_muted
    };
    row()
        .key(key)
        .h(t.row_height())
        .px(space::SM)
        .gap(space::SM)
        .center_y()
        .radius(ROW_RADIUS)
        .label(name.to_owned())
        .fill(if selected {
            t.kit.c.layer_02
        } else {
            Color::TRANSPARENT
        })
        .hover(hover(t))
        .press(t.kit.c.pressed)
        .press_motion(Anim::INSTANT, Anim::INSTANT)
        .child(styled(name, font::BODY, ink).grow(1.0).truncate())
        .children(trailing)
        .on_press(move |host: &mut H| host.perform(&action))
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
        ButtonKind::Quiet => ButtonVariant::Ghost,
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

/// A borderless text box that grows with its text up to a cap, then scrolls. Return submits;
/// Shift+Return adds a line.
pub fn bare_area<H: Host>(
    t: &Theme,
    key: &str,
    edit: &TextEdit,
    placeholder: &str,
    draft: Draft,
    submit: fn(String) -> Intent,
) -> El {
    rune::text_input(edit, font::MESSAGE)
        .key(key.to_owned())
        .label(placeholder.to_owned())
        .placeholder(placeholder, t.kit.c.text_faint)
        .color(t.kit.c.text_base)
        .max_h(200.0)
        .on_edit(move |host: &mut H| host.draft(draft))
        .on_submit(move |host: &mut H, _| host.perform(&Action::Submit(draft, submit)))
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
    let control = SegmentedControl::new(&labels, selected)
        .fit()
        .on_pick(move |host: &mut H, index, _| {
            if let Some((value, _)) = options.get(index) {
                host.dispatch(to_intent(*value));
            }
        })
        .build(&t.kit);
    row().key(key).child(control)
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
    if t.touch() {
        // Phones: the same content, as a bottom sheet.
        let sheet_spec = SheetSpec {
            key: spec.key,
            title: spec.title,
            description: spec.description,
            open: spec.open,
            close: spec.close,
            edge: SheetEdge::Bottom,
            height: None,
        };
        // the sheet already pads its foot
        sheet::<H>(t, sheet_spec, body.px(space::LG), layer);
        return;
    }
    let close = spec.close;
    let dialog = Dialog::new(spec.key, spec.title);
    // an empty description draws nothing rather than a blank line
    let dialog = if spec.description.is_empty() {
        dialog
    } else {
        dialog.description(spec.description)
    };
    dialog
        .width(520.0)
        .fit()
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
        .on_drag::<H>(move |host, drag, _tx| {
            // The width when the press lands; later moves are measured from it.
            if matches!(drag.phase, rune::Phase::Down) {
                drag.data = width;
            }
            if drag.cancelled() {
                return;
            }
            host.dispatch(to_intent(drag.data + sign * drag.dx));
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
    let button = rune_kit::IconButton::new(icon)
        .variant(rune_kit::IconButtonVariant::Ghost)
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

/// A sidebar row with an icon before its label: same height and inset as the room rows.
pub fn action_row<H: Host>(
    t: &Theme,
    key: &str,
    icon: &'static rune::Icon,
    name: &str,
    action: Action,
) -> El {
    row()
        .key(key.to_owned())
        .w_full()
        .h(t.row_height())
        .px(space::SM)
        .gap(space::SM)
        .center_y()
        .radius(ROW_RADIUS)
        .label(name.to_owned())
        .hover(hover(t))
        .press(t.kit.c.pressed)
        .press_motion(Anim::INSTANT, Anim::INSTANT)
        .child(glyph(t, icon, 16.0, Tone::Muted))
        .child(styled(name, font::BODY, t.kit.c.text_muted))
        .on_press(move |host: &mut H| host.perform(&action))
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
        ButtonKind::Quiet => ButtonVariant::Ghost,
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
