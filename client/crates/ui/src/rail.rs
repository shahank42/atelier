//! The sidebar's pieces: room tiles, room rows, the wordmark header and the user footer, plus the
//! status tiles and icons the chat and agents panel share.

use client_core::Intent;
use rune::{Color, El, Pixels, TextStyle, col, el, row};

use crate::{
    Action, Host, ROW_RADIUS, Theme, Tone, font, hover, icon_button, icons, size, space, styled,
    user_avatar,
};

/// What an agent (or a room) is doing, as the tiles and inline icons draw it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    Working,
    NeedsYou,
    Failed,
    Done,
    /// Stopped or unknown: drawn quiet.
    Idle,
}

impl Signal {
    pub fn of(status: client_core::SubagentStatus) -> Self {
        use client_core::SubagentStatus::*;
        match status {
            Working | Pending | Blocked => Self::Working,
            NeedsInput => Self::NeedsYou,
            Failed | Unknown => Self::Failed,
            Done => Self::Done,
            Cancelled => Self::Idle,
        }
    }
}

fn signal_ink(t: &Theme, signal: Signal) -> (Color, Color, &'static rune::Icon) {
    match signal {
        Signal::Working => (t.p.working, t.p.working_tile, &icons::SPINNER),
        // The tile sits on the accent-tinted row, so it takes a stronger tint of its own.
        Signal::NeedsYou => (t.p.accent_strong, t.p.accent.alpha(0.28), &icons::QUESTION),
        Signal::Failed => (t.p.failed, t.p.failed_tile, &icons::ALERT),
        Signal::Done => (t.p.done, t.p.done_tile, &icons::CHECK),
        Signal::Idle => (t.p.faint, t.p.selected, &icons::MINUS),
    }
}

/// A small inline status icon: amber spinner, green check, orange "!".
pub fn status_icon(t: &Theme, signal: Signal, side: f32) -> El {
    let (ink, _, icon) = signal_ink(t, signal);
    if signal == Signal::Working {
        return spinner(t, side, ink);
    }
    rune::icon(icon, side).color(ink).shrink_by(0.0)
}

/// A turning arc for work in progress. Reduced motion stops it; e2e pauses it.
pub(super) fn spinner(t: &Theme, side: f32, ink: Color) -> El {
    el().size(side, side).shrink_by(0.0).child(
        rune_kit::Loader::new()
            .size(side)
            .color(ink)
            .paused(!crate::motion_on())
            .build(&t.kit),
    )
}

/// A rounded status tile with its icon (agents panel rows, thread headers).
pub fn status_tile(t: &Theme, signal: Signal, side: f32) -> El {
    let (ink, fill, icon) = signal_ink(t, signal);
    row()
        .size(side, side)
        .shrink_by(0.0)
        .center()
        .radius(side * 0.3)
        .fill(fill)
        .child(if signal == Signal::Working {
            spinner(t, side * 0.5, ink)
        } else {
            rune::icon(icon, side * 0.5).color(ink)
        })
}

/// A room's solid colour tile with its first letter in white.
pub fn room_tile(t: &Theme, name: &str, seed: &str, side: f32) -> El {
    let _ = t;
    let letter = name
        .trim()
        .chars()
        .next()
        .unwrap_or('A')
        .to_uppercase()
        .to_string();
    row()
        .size(side, side)
        .shrink_by(0.0)
        .center()
        .radius(if side >= 32.0 {
            side * 0.3
        } else {
            side * 0.32
        })
        .fill(crate::tokens::room_color(seed))
        .child(
            rune::text(letter)
                .font(TextStyle::new((side * 0.42).round(), 700.0))
                .color(Color::WHITE),
        )
}

/// The tile of a room that has no name yet: an empty dashed square.
pub fn placeholder_tile(t: &Theme, side: f32) -> El {
    el().size(side, side)
        .shrink_by(0.0)
        .radius(side * 0.3)
        .border(1.5, t.p.faint)
        .border_dash(4.0, 3.0)
}

pub struct RoomRow<'a> {
    pub key: String,
    pub name: &'a str,
    /// Picks the tile colour; the room id.
    pub seed: &'a str,
    /// The last message, or the purpose; empty draws one line.
    pub preview: &'a str,
    pub selected: bool,
    pub unread: bool,
    pub working: bool,
    /// The room has no name yet.
    pub unnamed: bool,
    /// The collapsed rail: everything but the tile stays laid out, but inert under the slide.
    pub compact: bool,
    pub action: Action,
}

/// A sidebar room: 40 pt tile, name, one-line preview, and an unread dot or working spinner.
pub fn room_row<H: Host>(t: &Theme, spec: RoomRow<'_>) -> El {
    let tile_side = 40.0;
    let tile = if spec.unnamed {
        placeholder_tile(t, tile_side)
    } else {
        room_tile(t, spec.name, spec.seed, tile_side)
    };
    let action = spec.action;
    // The highlight is its own layer so it can shrink to a rounded square around the tile when
    // collapsed, sliding with the rail instead of being cut square by the rail's clip.
    let fill = if spec.selected {
        t.p.selected
    } else {
        Color::TRANSPARENT
    };
    let highlight = el().absolute(0.0, 0.0);
    let highlight = if spec.compact {
        highlight.w(size::ROOM_ROW)
    } else {
        highlight.w_full()
    }
    .h(size::ROOM_ROW)
    .radius(ROW_RADIUS)
    .fill(fill)
    .group_fill(if spec.selected {
        t.p.selected
    } else {
        hover(t)
    })
    .animated_changes()
    .frame_motion(crate::RAIL_SPRING);
    let mut item = row()
        .key(spec.key)
        .w_full()
        .min_w(0.0)
        .h(size::ROOM_ROW)
        .px(space::SM)
        .gap(space::MD)
        .center_y()
        .radius(ROW_RADIUS)
        .label(spec.name.to_owned())
        .hover_group_pointer()
        .focus_ring(2.0, 1.0, t.p.accent)
        .child(highlight)
        .child(tile)
        .on_press(move |host: &mut H| host.perform(&action));
    if spec.compact && !t.touch() {
        item = item
            .help(spec.name)
            .help_side(rune::Side::Right)
            .help_delay(0.08);
    }
    let name_ink = if spec.unnamed { t.p.faint } else { t.p.text };
    let mut text = col()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .gap(2.0)
        .child(styled(spec.name, font::ROW, name_ink).truncate());
    if !spec.preview.is_empty() {
        let ink = if spec.unread {
            t.p.secondary
        } else {
            t.p.muted
        };
        text = text.child(styled(first_line(spec.preview), font::BODY, ink).truncate());
    }
    // Always mounted so the slide only clips it; inert while collapsed.
    item = item.child(inert_if(text, spec.compact));
    if spec.working {
        item = item.child(inert_if(
            status_icon(t, Signal::Working, 14.0),
            spec.compact,
        ));
    } else if spec.unread {
        item = item.child(inert_if(unread_dot(t), spec.compact));
    }
    item
}

/// Collapsed-rail content: faded out with the slide so nothing pokes past the shrinking highlight.
fn inert_if(el: El, inert: bool) -> El {
    let el = el
        .animated_changes()
        .opacity(if inert { 0.0 } else { 1.0 })
        .opacity_motion(crate::TAB_SPRING);
    if inert { el.inert() } else { el }
}

/// The accent dot for something new.
pub fn unread_dot(t: &Theme) -> El {
    el().size(8.0, 8.0)
        .shrink_by(0.0)
        .radius(4.0)
        .fill(t.p.accent)
}

/// The orange dot for something that went wrong (Settings' Cloud when sync failed).
pub fn problem_dot(t: &Theme) -> El {
    el().size(6.0, 6.0)
        .shrink_by(0.0)
        .radius(3.0)
        .fill(t.p.failed)
}

fn first_line(text: &str) -> String {
    text.lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or_default()
        .chars()
        .take(120)
        .collect()
}

/// The sidebar header: the "Atelier" wordmark and a "+" for a new room. Collapsed, only the toggle.
pub fn rail_brand<H: Host>(t: &Theme, compact: bool) -> El {
    let toggle = icon_button::<H>(
        t,
        "rail-toggle",
        &icons::LOGO,
        if compact {
            "Expand sidebar"
        } else {
            "Collapse sidebar"
        },
        true,
        Action::Dispatch(Intent::ToggleRail),
    );
    let header = row()
        .key("rail-header")
        .w_full()
        .min_w(0.0)
        .h(size::HEADER)
        .center_y()
        // Keeps the wordmark past the collapsed width, so none of it peeks out.
        .gap(space::SM)
        .child(icon_slot(toggle));
    // The wordmark and "+" stay mounted so the slide clips them; inert while collapsed.
    header
        .child(inert_if(
            styled("Atelier", font::TITLE, t.p.text)
                .grow(1.0)
                .shrink()
                .min_w(0.0),
            compact,
        ))
        .child(inert_if(
            icon_button::<H>(
                t,
                "new-room",
                &icons::PLUS,
                "New room",
                true,
                Action::Dispatch(Intent::OpenNewRoom),
            ),
            compact,
        ))
}

/// The sidebar foot: the user's picture and name, and the settings gear.
pub fn rail_footer<H: Host>(t: &Theme, name: &str, avatar: Option<&Pixels>, compact: bool) -> El {
    // The avatar holds the icon slot in both states; collapsed, it stands in for the gear.
    let picture = icon_slot(user_avatar(t, name, avatar, 28.0));
    let picture = if compact {
        picture
            .key("avatar-settings")
            .label("Settings")
            .on_press(move |h: &mut H| {
                h.dispatch(Intent::OpenSettings);
            })
    } else {
        picture
    };
    // The name and gear stay mounted so the slide clips them; inert while collapsed, and only the
    // gear keeps one key in both states.
    row()
        .key("rail-footer")
        .w_full()
        .min_w(0.0)
        .h(if t.touch() { size::TOUCH + 8.0 } else { 48.0 })
        .center_y()
        .gap(space::SM)
        .pr(space::SM)
        .child(picture)
        .child(inert_if(
            styled(name, font::LINK, t.p.secondary)
                .truncate()
                .grow(1.0)
                .shrink()
                .min_w(0.0),
            compact,
        ))
        .child(inert_if(
            icon_button::<H>(
                t,
                // A stable key: a changing one remounts the gear and it flies in mid-slide.
                "open-settings",
                &icons::SETTINGS,
                "Settings",
                true,
                Action::Dispatch(Intent::OpenSettings),
            ),
            compact,
        ))
}

/// The rail's icon column: a fixed 56 pt slot (the collapsed rail less its 4 pt insets) that
/// centres its icon on x = 32 in both states, so the width animation only reveals what is right.
fn icon_slot(icon: El) -> El {
    row()
        .w(size::RAIL_COLLAPSED - 2.0 * space::XS)
        .shrink_by(0.0)
        .center()
        .child(icon)
}

/// A muted inline label in a tone, for features that need one word beside a tile.
pub fn caption(t: &Theme, text: impl Into<String>, tone: Tone) -> El {
    styled(text, font::BODY, crate::tone(t, tone)).truncate()
}
