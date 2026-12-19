//! The room's conversation: messages, the hover Reply, handoff links, quoted replies, the
//! composer and its states (context strip, offline, unsent), typing and loading rows.

use client_core::Intent;
use rune::{Anim, Color, El, Pixels, col, el, row};
use rune_kit::Markdown;

use crate::rail::{Signal, placeholder_tile, room_tile, status_icon, status_tile};
use crate::{
    Action, Draft, Host, Theme, Tone, font, glyph, hover, icons, space, styled, tone, user_avatar,
};

const AVATAR: f32 = 28.0;
const AVATAR_GAP: f32 = 12.0;
/// Message block inner padding; the hover fill reaches this far around the text.
const BLOCK_PAD: f32 = 8.0;

/// Who speaks: the user, or the room (under the room's own name and tile).
#[derive(Clone, Copy)]
pub enum Speaker<'a> {
    You(Option<&'a Pixels>),
    Room {
        seed: &'a str,
        unnamed: bool,
    },
    /// One of the room's agents, drawn as its status tile.
    Agent(Signal),
}

pub struct ChatMessage<'a> {
    pub key: String,
    pub author_name: &'a str,
    pub timestamp: &'a str,
    pub body: String,
    /// Follows a message from the same sender: no avatar or name.
    pub grouped: bool,
    pub streaming: bool,
    /// Not delivered yet: the text dims.
    pub unsent: bool,
    pub speaker: Speaker<'a>,
}

/// Side inset of the conversation column.
pub fn inset(t: &Theme) -> f32 {
    if t.touch() { space::SM } else { space::LG }
}

/// Left edge of message text, from the column's edge: where handoff links and notes line up.
pub fn text_indent(t: &Theme) -> f32 {
    inset(t) + BLOCK_PAD + AVATAR + AVATAR_GAP
}

fn speaker_avatar(t: &Theme, name: &str, speaker: Speaker<'_>, side: f32) -> El {
    match speaker {
        Speaker::You(pixels) => user_avatar(t, name, pixels, side),
        Speaker::Room { unnamed: true, .. } => placeholder_tile(t, side),
        Speaker::Room { seed, .. } => room_tile(t, name, seed, side),
        Speaker::Agent(signal) => status_tile(t, signal, side),
    }
}

fn message_body(t: &Theme, spec: &ChatMessage<'_>) -> El {
    let body = match spec.speaker {
        Speaker::You(_) => styled(spec.body.clone(), font::MESSAGE, t.p.body).wrap(),
        Speaker::Room { .. } | Speaker::Agent(_) => Markdown::new(spec.body.clone())
            .key(format!("{}-md", spec.key))
            .streaming(spec.streaming)
            .streaming_motion(false)
            .windowed(false)
            .selectable(t.touch())
            .scroll_wide(true)
            .build(&t.kit)
            .w_full()
            .min_w(0.0),
    };
    let body = body.w_full().min_w(0.0);
    if spec.unsent {
        body.layer_opacity(0.5)
    } else {
        body
    }
}

/// One message block: avatar, name and time, text. Grouped messages keep only the text.
pub fn message_block(t: &Theme, spec: ChatMessage<'_>) -> El {
    let body = message_body(t, &spec);
    let leading = if spec.grouped {
        el().w(AVATAR).shrink_by(0.0)
    } else {
        speaker_avatar(t, spec.author_name, spec.speaker, AVATAR).mt(2.0)
    };
    let mut content = col().grow(1.0).shrink().min_w(0.0).gap(3.0);
    if !spec.grouped {
        let mut header =
            row()
                .center_y()
                .gap(space::SM)
                .child(styled(spec.author_name, font::AUTHOR, t.p.text));
        if !spec.timestamp.is_empty() {
            header = header.child(styled(spec.timestamp, font::TIMESTAMP, t.p.fainter));
        }
        content = content.child(header);
    }
    row()
        .key(spec.key)
        .w_full()
        .min_w(0.0)
        .items_start()
        .gap(AVATAR_GAP)
        .px(BLOCK_PAD)
        .py(if spec.grouped { 3.0 } else { 6.0 })
        .child(leading)
        .child(content.child(body))
}

/// The hover area of a message: only the block (not its handoff links) lights up, and a small
/// Reply button floats at its top right. Touch screens reply by swiping instead.
pub fn hover_reply<H: Host>(t: &Theme, block: El, key: &str, reply: Intent) -> El {
    let inset = inset(t);
    let lit = row()
        .w_full()
        .min_w(0.0)
        .radius(8.0)
        .hover_group()
        .hover(if t.touch() {
            Color::TRANSPARENT
        } else {
            t.p.card
        })
        .child(block.shrink().min_w(0.0));
    let lit = if t.touch() {
        lit
    } else {
        let intent = reply.clone();
        let button = row()
            .key(format!("{key}-button"))
            .h(26.0)
            .px(space::SM)
            .gap(4.0)
            .center_y()
            .radius(8.0)
            .fill(t.p.selected_strong)
            .hover(t.p.selected)
            .label("Reply")
            .group_opacity(0.0, 1.0)
            .child(glyph(t, &icons::REPLY, 13.0, Tone::Secondary))
            .child(styled("Reply", font::LABEL, t.p.secondary))
            .on_press(move |h: &mut H, tx: &mut rune::Tx| {
                h.dispatch(intent.clone());
                tx.focus("composer", false);
            });
        lit.child(
            row()
                .absolute(0.0, -10.0)
                .w_full()
                .justify_end()
                .pr(space::SM)
                .child(button),
        )
    };
    crate::swipe_reply::<H>(key, el().w_full().min_w(0.0).px(inset).child(lit), reply)
}

/// One handoff under a room message: ↳, the task name as a link, its status icon, a live line.
pub fn handoff_link<H: Host>(
    t: &Theme,
    key: String,
    name: &str,
    signal: Signal,
    detail: &str,
    open: Intent,
) -> El {
    let mut line = row()
        .key(key)
        .min_w(0.0)
        .max_w(f32::INFINITY)
        .h(if t.touch() { 32.0 } else { 24.0 })
        .gap(6.0)
        .center_y()
        .hover_group()
        .label(format!("Open {name}"))
        .child(glyph(t, &icons::HANDOFF, 13.0, Tone::Fainter))
        .child(
            styled(name, font::LINK, t.p.accent)
                .group_color(t.p.accent_hover)
                .truncate()
                .shrink_by(0.0)
                .max_w(260.0),
        )
        .child(status_icon(t, signal, 13.0));
    if !detail.is_empty() {
        line = line.child(
            styled(detail, font::BODY, t.p.faint)
                .truncate()
                .shrink()
                .min_w(0.0),
        );
    }
    line.on_press(move |h: &mut H| {
        h.dispatch(open.clone());
    })
}

/// The column under a message that holds its handoff links, indented to the text.
pub fn handoffs(t: &Theme, links: Vec<El>) -> El {
    col()
        .w_full()
        .min_w(0.0)
        .pl(text_indent(t))
        .pr(inset(t))
        .pb(space::SM)
        .gap(0.0)
        .children(links)
}

/// The quoted message above a reply (Discord): a curved line from the avatar column, then the
/// quoted sender's small tile, name and a one-line snippet. Pressing it scrolls to the original.
pub fn reply_quote<H: Host>(
    t: &Theme,
    key: String,
    author: &str,
    speaker: Speaker<'_>,
    snippet: String,
    target: String,
) -> El {
    let curve_left = inset(t) + BLOCK_PAD + AVATAR * 0.5;
    row()
        .key(key)
        .w_full()
        .min_w(0.0)
        .h(22.0)
        .mt(space::XS)
        .pl(curve_left)
        .pr(inset(t))
        .gap(6.0)
        .center_y()
        .hover_group()
        .label(format!("Show original: {author} · {snippet}"))
        .child(
            el().w(AVATAR * 0.5 + AVATAR_GAP - 6.0)
                .h(10.0)
                .mt(10.0)
                .shrink_by(0.0)
                .radius(6.0)
                .border_sides([1.5, 0.0, 0.0, 1.5], t.p.selected_strong),
        )
        .child(speaker_avatar(t, author, speaker, 16.0))
        .child(styled(author, font::SECTION, t.p.secondary).shrink_by(0.0))
        .child(
            styled(snippet, font::LABEL, t.p.faint)
                .group_color(t.p.secondary)
                .truncate()
                .shrink()
                .min_w(0.0),
        )
        .on_press(move |_: &mut H, tx: &mut rune::Tx| {
            tx.scroll_center_in("thread", target.clone());
            tx.live_only();
        })
}

/// Under an undelivered message: "Not sent · Tap to retry" in orange.
pub fn unsent_note<H: Host>(t: &Theme, key: String, enabled: bool, retry: Intent) -> El {
    let note = row()
        .key(key)
        .h(24.0)
        .gap(6.0)
        .center_y()
        .label("Not sent. Tap to retry")
        .child(glyph(t, &icons::RETRY, 13.0, Tone::Danger))
        .child(styled("Not sent · Tap to retry", font::LABEL, t.p.failed));
    let note = if enabled {
        note.on_press(move |h: &mut H| {
            h.dispatch(retry.clone());
        })
    } else {
        note
    };
    row().w_full().pl(text_indent(t)).pb(space::SM).child(note)
}

/// The room is writing a reply: its tile and three dots.
pub fn typing_row(t: &Theme, name: &str, speaker: Speaker<'_>, detail: String) -> El {
    let dot = || {
        el().size(6.0, 6.0)
            .shrink_by(0.0)
            .radius(3.0)
            .fill(t.p.faint)
    };
    row()
        .key("thread-thinking")
        .w_full()
        .min_w(0.0)
        .px(inset(t) + BLOCK_PAD)
        .py(6.0)
        .gap(AVATAR_GAP)
        .center_y()
        .child(speaker_avatar(t, name, speaker, AVATAR))
        .child(
            row()
                .h(28.0)
                .px(space::MD)
                .gap(4.0)
                .center_y()
                .radius(14.0)
                .fill(t.p.card)
                .child(dot())
                .child(dot())
                .child(dot()),
        )
        .child(styled(detail, font::BODY, t.p.faint).truncate().shrink())
}

/// Placeholder rows while a room's messages load.
pub fn loading_rows(t: &Theme) -> El {
    let bar = |w: f32| el().w(w).h(10.0).radius(5.0).fill(t.p.selected);
    let mut rows = col()
        .key("thread-loading")
        .w_full()
        .gap(space::LG)
        .py(space::LG);
    for widths in [[90.0, 320.0], [70.0, 240.0], [110.0, 380.0]] {
        rows = rows.child(
            row()
                .w_full()
                .px(inset(t) + BLOCK_PAD)
                .gap(AVATAR_GAP)
                .items_start()
                .child(el().size(AVATAR, AVATAR).radius(11.0).fill(t.p.selected))
                .child(
                    col()
                        .gap(space::SM)
                        .pt(4.0)
                        .child(bar(widths[0]))
                        .child(bar(widths[1])),
                ),
        );
    }
    rows.label("Loading messages")
}

/// A quiet line in the conversation (empty room, unavailable message).
pub fn thread_note(t: &Theme, text: &str) -> El {
    row()
        .w_full()
        .px(inset(t) + BLOCK_PAD)
        .py(space::LG)
        .child(styled(text, font::BODY, t.p.faint).wrap())
}

/// "Started from your message": the user's message that started an agent, quoted at the top
/// of its thread.
pub fn started_from(t: &Theme, author: &str, text: &str) -> El {
    col()
        .key("started-from")
        .w_full()
        .min_w(0.0)
        .gap(4.0)
        .px(space::LG)
        .py(space::MD)
        .radius(14.0)
        .fill(t.p.accent_tint)
        .child(
            row()
                .gap(6.0)
                .center_y()
                .child(glyph(t, &icons::REPLY, 13.0, Tone::AccentStrong))
                .child(styled(
                    format!("Started from {author}"),
                    font::LABEL,
                    t.p.accent_strong,
                )),
        )
        .child(styled(text, font::MESSAGE, t.p.body).wrap())
}

/// An agent's working line in its thread: a spinner and what it is doing now.
pub fn working_line(t: &Theme, text: &str) -> El {
    row()
        .key("agent-working")
        .w_full()
        .min_w(0.0)
        .px(inset(t) + BLOCK_PAD)
        .py(space::SM)
        .gap(space::SM)
        .center_y()
        .child(status_icon(t, Signal::Working, 14.0))
        .child(styled(text, font::BODY, t.p.faint).truncate().shrink())
}

/// The header of an agent's thread: back arrow, status tile, name, and "<room> · <status>".
pub fn thread_header<H: Host>(t: &Theme, name: &str, detail: &str, signal: Signal) -> El {
    row()
        .key("agent-thread-header")
        .w_full()
        .min_w(0.0)
        .h(crate::size::HEADER)
        .px(space::MD)
        .gap(space::SM)
        .center_y()
        .child(crate::icon_button::<H>(
            t,
            "agent-thread-back",
            &icons::BACK,
            "Back to the room",
            true,
            Action::Dispatch(Intent::CloseTask),
        ))
        .child(status_tile(t, signal, 28.0))
        .child(
            col()
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .gap(1.0)
                .child(styled(name, font::TITLE, t.p.text).truncate())
                .child(styled(detail, font::LABEL, t.p.faint).truncate()),
        )
}

/// The context above the composer pill.
pub enum Context<'a> {
    /// Replying to a message: who wrote it and its first line.
    Reply { author: &'a str, text: &'a str },
    /// Talking to one agent.
    Agent { name: &'a str, signal: Signal },
}

/// The one-line strip above the pill: reply arrow or agent status, the words, and ×.
pub fn context_strip<H: Host>(t: &Theme, context: Context<'_>, clear: Intent) -> El {
    let (leading, words): (El, El) = match context {
        Context::Reply { author, text } => (
            glyph(t, &icons::REPLY, 14.0, Tone::Muted),
            row()
                .gap(6.0)
                .min_w(0.0)
                .shrink()
                .child(styled(author, font::SECTION, t.p.text).shrink_by(0.0))
                .child(
                    styled(text.to_owned(), font::LABEL, t.p.muted)
                        .truncate()
                        .shrink()
                        .min_w(0.0),
                ),
        ),
        Context::Agent { name, signal } => (
            status_icon(t, signal, 14.0),
            row().min_w(0.0).shrink().child(
                styled(format!("To {name}"), font::SECTION, t.p.text)
                    .truncate()
                    .shrink()
                    .min_w(0.0),
            ),
        ),
    };
    row()
        .key("composer-context")
        .w_full()
        .min_w(0.0)
        .h(30.0)
        .pl(space::MD)
        .pr(space::XS)
        .gap(space::SM)
        .center_y()
        .child(leading)
        .child(words.grow(1.0))
        .child(close_button::<H>(t, "clear-reply", "Remove", clear))
}

fn close_button<H: Host>(t: &Theme, key: &str, name: &str, intent: Intent) -> El {
    row()
        .key(key.to_owned())
        .size(24.0, 24.0)
        .shrink_by(0.0)
        .center()
        .radius(12.0)
        .hover(hover(t))
        .label(name.to_owned())
        .child(glyph(t, &icons::CLOSE, 13.0, Tone::Muted))
        .on_press(move |h: &mut H| {
            h.dispatch(intent.clone());
        })
}

/// The orange strip inside the composer while offline: the draft stays and sends later.
pub fn offline_strip<H: Host>(t: &Theme, retry: Option<Intent>) -> El {
    let mut strip = row()
        .key("composer-offline")
        .w_full()
        .min_w(0.0)
        .min_h(36.0)
        .pl(space::MD)
        .pr(space::XS)
        .gap(space::SM)
        .center_y()
        .radius(18.0)
        .fill(t.p.offline_strip)
        .child(glyph(t, &icons::WIFI_OFF, 14.0, Tone::Danger))
        .child(
            styled(
                "Offline. Your message will send when you're back.",
                font::LABEL,
                t.p.failed,
            )
            .wrap()
            .grow(1.0)
            .shrink()
            .min_w(0.0),
        );
    if let Some(intent) = retry {
        strip = strip.child(
            row()
                .key("retry-now")
                .h(26.0)
                .px(space::MD)
                .center_y()
                .radius(13.0)
                .fill(t.p.failed_tile)
                .hover(t.p.selected_strong)
                .label("Retry now")
                .child(styled("Retry now", font::LABEL, t.p.failed))
                .on_press(move |h: &mut H| {
                    h.dispatch(intent.clone());
                }),
        );
    }
    strip
}

/// The circular send button: accent when there is something to send, grey when empty, and a
/// clock while offline (the message will queue).
pub fn send_button<H: Host>(
    t: &Theme,
    enabled: bool,
    queued: bool,
    submit: fn(String) -> Intent,
) -> El {
    let (fill, ink, icon) = if queued {
        (t.p.send_disabled, t.p.muted, &icons::CLOCK)
    } else if enabled {
        (t.p.accent, t.p.on_accent, &icons::SEND)
    } else {
        (t.p.send_disabled, t.p.faint, &icons::SEND)
    };
    let button = row()
        .key("send")
        .size(34.0, 34.0)
        .shrink_by(0.0)
        .center()
        .radius(17.0)
        .fill(fill)
        .label(if queued {
            "Send when back online"
        } else {
            "Send"
        })
        .child(rune::icon(icon, 17.0).color(ink));
    if enabled && !queued {
        button
            .hover(t.p.accent_hover)
            .press_motion(Anim::INSTANT, Anim::INSTANT)
            .on_press(move |h: &mut H| h.perform(&Action::Submit(Draft::Composer, submit)))
    } else {
        button
    }
}

/// The composer pill around the text box and send button.
pub fn composer_pill(t: &Theme, input: El, send: El) -> El {
    row()
        .key("composer-card")
        .w_full()
        .min_w(0.0)
        .items_end()
        .gap(space::SM)
        .pl(space::LG)
        .pr(5.0)
        .py(5.0)
        .radius(22.0)
        .fill(t.p.field)
        .box_shadow(crate::hairline(t.p.field_edge))
        .child(input.py(6.0))
        .child(send)
}

/// The composer: the pill alone, or wrapped in a darker shelf with strips above it.
pub fn composer_shelf(t: &Theme, strips: Vec<El>, pill: El) -> El {
    if strips.is_empty() {
        return col()
            .key("composer-surface")
            .w_full()
            .min_w(0.0)
            .child(pill);
    }
    col()
        .key("composer-surface")
        .w_full()
        .min_w(0.0)
        .padding(4.0)
        .gap(4.0)
        .radius(26.0)
        .fill(t.p.shelf)
        .children(strips)
        .child(pill)
}

/// A muted inline note in a tone.
pub fn note(t: &Theme, text: impl Into<String>, emphasis: Tone) -> El {
    styled(text, font::BODY, tone(t, emphasis)).wrap()
}
