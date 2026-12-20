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

/// The hover area of a message: only the block (not its handoff links) lights up, and a Reply
/// button floats on its own raised surface just above the block's top-right corner. Touch
/// screens have no hover, so tapping the block focuses it and focus lights the group instead.
pub fn hover_reply<H: Host>(t: &Theme, block: El, key: &str, reply: Intent, replying: bool) -> El {
    let inset = inset(t);
    let lit = row()
        .key(format!("{key}-block"))
        .focusable(t.touch())
        .w_full()
        .min_w(0.0)
        // The fill is its own layer behind the text, not `.hover`, so it moves in the same pass
        // as the text when the column slides; a `.hover` fill trailed it by a frame.
        .child(
            el().absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .radius(8.0)
                .group_fill(if t.touch() {
                    Color::TRANSPARENT
                } else {
                    t.p.card
                }),
        )
        .child(block.shrink().min_w(0.0));
    let lit = el().w_full().min_w(0.0).px(inset).child(lit);
    let button = t
        .kit
        .elevation
        .raised
        .iter()
        .rev()
        .copied()
        .fold(
            row()
                .key(format!("{key}-button"))
                .h(28.0)
                .px(10.0)
                .gap(5.0)
                .center_y()
                .radius(9.0)
                .fill(t.p.selected)
                .box_shadow(crate::hairline(t.p.field_edge)),
            El::box_shadow,
        )
        .hover(t.p.selected_strong)
        .press(t.p.raised)
        .press_motion(Anim::INSTANT, Anim::INSTANT)
        .label("Reply")
        .focus_ring(2.0, 1.0, t.p.accent)
        // The message already being replied to needs no second Reply.
        .group_opacity(0.0, if replying { 0.0 } else { 1.0 })
        .child(glyph(t, &icons::REPLY, 13.0, Tone::Secondary))
        .child(styled("Reply", font::LABEL, t.p.secondary))
        .on_press(move |h: &mut H, tx: &mut rune::Tx| {
            h.dispatch(reply.clone());
            tx.focus("composer", false);
        });
    // The hover group spans the block and the floating button.
    el().w_full().min_w(0.0).hover_group().child(lit).child(
        row()
            .absolute(0.0, -14.0)
            .w_full()
            .justify_end()
            .pr(inset + space::SM)
            .child(button),
    )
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
        .focus_ring(2.0, 2.0, t.p.accent)
        .label(format!("Talk to {name}"))
        .child(glyph(t, &icons::HANDOFF, 13.0, Tone::Fainter))
        .child(
            styled(name, font::LINK, t.p.accent)
                .group_color(t.p.accent_hover)
                .truncate()
                .shrink_by(0.0)
                .max_w(260.0),
        )
        .child(status_icon(t, signal, 13.0));
    // The spinner already says it's working; live progress text beside it only churns.
    if !detail.is_empty() && !matches!(signal, Signal::Working) {
        line = line.child(
            styled(detail, font::BODY, t.p.faint)
                .truncate()
                .shrink()
                .min_w(0.0),
        );
    }
    line.on_press(move |h: &mut H, tx: &mut rune::Tx| {
        h.dispatch(open.clone());
        tx.focus("composer", false);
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

/// Preview the room tile and description before applying the suggestion.
pub fn room_proposal<H: Host>(
    t: &Theme,
    seed: &str,
    draft: &client_core::RoomDraft,
    enabled: bool,
    accept: Option<Intent>,
) -> El {
    let details = row()
        .center_y()
        .gap(space::MD)
        .child(room_tile(t, &draft.name, seed, 44.0))
        .child(
            col()
                .min_w(0.0)
                .shrink()
                .gap(3.0)
                .child(styled(&draft.name, font::AUTHOR, t.p.text).wrap())
                .child(styled(&draft.purpose, font::BODY, t.p.secondary).wrap()),
        );
    let mut card = col()
        .w_full()
        .max_w(400.0)
        .items_start()
        .gap(space::MD)
        .px(space::LG)
        .py(space::LG)
        .radius(16.0)
        .fill(t.p.card)
        .box_shadow(crate::hairline(t.p.field_edge))
        .child(details);
    if let Some(accept) = accept {
        card = card.child(crate::button::<H>(
            t,
            "use-room-name",
            "Use this",
            crate::ButtonKind::Primary,
            enabled,
            Action::Dispatch(accept),
        ));
    }
    col()
        .w_full()
        .pl(text_indent(t))
        .pr(inset(t))
        .pb(space::SM)
        .child(card)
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
    let spacer = AVATAR * 0.5 + AVATAR_GAP - 6.0;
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
        // Spacer keeps the tile where it was; the elbow itself is drawn absolutely.
        .child(el().w(spacer).shrink_by(0.0))
        .child(
            el().absolute(curve_left - 0.75, 10.25)
                .w(spacer + 6.0 - 4.0 + 0.75)
                .h(19.0)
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

/// The room is writing a reply: its tile, three dots and one line of status.
pub fn typing_row(t: &Theme, name: &str, speaker: Speaker<'_>, status: &str) -> El {
    let dot = || {
        el().size(5.0, 5.0)
            .shrink_by(0.0)
            .radius(2.5)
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
                .min_w(0.0)
                .shrink()
                .gap(space::SM)
                .center_y()
                .child(
                    row()
                        .shrink_by(0.0)
                        .gap(4.0)
                        .center_y()
                        .child(dot())
                        .child(dot())
                        .child(dot()),
                )
                .child(styled(status, font::BODY, t.p.faint).truncate().shrink()),
        )
}

/// In place of a failed reply: "Couldn't reply · Retry" in orange. `retry` is absent once the
/// conversation has moved on.
pub fn failed_note<H: Host>(t: &Theme, key: String, retry: Option<Intent>) -> El {
    let text = if retry.is_some() {
        "Couldn't reply · Retry"
    } else {
        "Couldn't reply"
    };
    let note = row()
        .key(key)
        .h(24.0)
        .gap(6.0)
        .center_y()
        .label(text)
        .child(glyph(t, &icons::RETRY, 13.0, Tone::Danger))
        .child(styled(text, font::LABEL, t.p.failed));
    let note = match retry {
        Some(retry) => note.on_press(move |h: &mut H| {
            h.dispatch(retry.clone());
        }),
        None => note,
    };
    row().w_full().pl(text_indent(t)).py(space::SM).child(note)
}

/// Placeholder rows while a room's messages load.
pub fn loading_rows(t: &Theme) -> El {
    let bar = |w: f32| {
        el().w_full()
            .max_w(w)
            .h(10.0)
            .radius(5.0)
            .fill(t.p.selected)
    };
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
                        .grow(1.0)
                        .shrink()
                        .min_w(0.0)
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

/// The context above the composer pill.
pub enum Context<'a> {
    /// Replying to a message: who wrote it and its first line.
    Reply { author: &'a str, text: &'a str },
    /// Talking to one agent.
    Agent { name: &'a str, signal: Signal },
}

/// The one-line strip above the pill: reply arrow or agent status, the words, and ×.
/// `live` false draws a leaving copy: same look, its own keys, no controls that act.
pub fn context_strip<H: Host>(t: &Theme, context: Context<'_>, clear: Intent, live: bool) -> El {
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
        .key(if live {
            "composer-context"
        } else {
            "leaving-strip"
        })
        .w_full()
        .min_w(0.0)
        .h(30.0)
        .pl(space::MD)
        .pr(space::XS)
        .gap(space::SM)
        .center_y()
        .child(leading)
        .child(words.grow(1.0))
        .child(close_button::<H>(
            t,
            if live { "clear-reply" } else { "leaving-x" },
            "Remove",
            clear,
        ))
}

fn close_button<H: Host>(t: &Theme, key: &str, name: &str, intent: Intent) -> El {
    // Touch gets a 44 pt target around the same 24 pt circle.
    let hit = if t.touch() { crate::size::TOUCH } else { 24.0 };
    row()
        .key(key.to_owned())
        .size(hit, hit)
        .shrink_by(0.0)
        .center()
        .focus_ring(2.0, 1.0, t.p.accent)
        .label(name.to_owned())
        .hover_group_pointer()
        .child(
            row()
                .size(24.0, 24.0)
                .center()
                .radius(12.0)
                .group_fill(hover(t))
                .child(glyph(t, &icons::CLOSE, 13.0, Tone::Muted)),
        )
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
    let face = row()
        .size(34.0, 34.0)
        .center()
        .radius(17.0)
        .fill(fill)
        .child(rune::icon(icon, 17.0).color(ink));
    let live = enabled && !queued;
    // Touch gets a 44 pt target around the same 34 pt circle; it overhangs the pill's 5 pt inset.
    let hit = if t.touch() { crate::size::TOUCH } else { 34.0 };
    let button = row()
        .key("send")
        .size(hit, hit)
        .mx(if t.touch() { -5.0 } else { 0.0 })
        .my(if t.touch() { -5.0 } else { 0.0 })
        .shrink_by(0.0)
        .center()
        .focus_ring(2.0, 2.0, t.p.accent)
        .label(if queued {
            "Send when back online"
        } else {
            "Send"
        })
        .hover_group_pointer()
        .child(if live {
            face.group_fill(t.p.accent_hover)
        } else {
            face
        });
    if live {
        button
            .press_motion(Anim::INSTANT, Anim::INSTANT)
            .on_press(move |h: &mut H| h.perform(&Action::Submit(Draft::Composer, submit)))
    } else {
        button
    }
}

/// The composer pill around the text box and send button. The send button sits 5 points in
/// from the pill's top, right and bottom; one line of text sits on the pill's centre line.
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
        .child(
            col()
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .min_h(34.0)
                .justify_center()
                .child(input.w_full().grow(0.0)),
        )
        .child(send)
}

/// The composer. Strips (reply, agent, offline) sit on a shelf over the end of the
/// conversation, so the text box and the message list never move. The shelf keeps its laid-out
/// size; only its contents fade inside a clip: a strong ease-out in
/// (0.18 s), a quicker ease-in out (0.14 s). `shown` false keeps the last strips mounted,
/// invisible and inert, so they can leave.
pub fn composer_shelf(t: &Theme, strips: Vec<El>, shown: bool, pill: El) -> El {
    const STRIP: f32 = 34.0;
    // Room for every strip at once; the clip's bottom edge is the composer's top, so a strip that
    // leaves slides down behind the composer instead of vanishing.
    const ROOM: f32 = 3.0 * STRIP;
    let strips = if shown { strips } else { Vec::new() };
    let lift = strips.len() as f32 * STRIP;
    let has = lift > 0.0;
    let base = col()
        .key("composer-surface")
        .w_full()
        .min_w(0.0)
        .padding(4.0)
        .clip_corners([0.0, 0.0, 26.0, 26.0])
        .fill(if has { t.p.shelf } else { Color::TRANSPARENT })
        .animated_changes()
        .child(pill);
    let backdrop = el()
        .key("composer-strips-backdrop")
        .absolute(0.0, ROOM - lift)
        .w_full()
        .h(lift)
        .clip_corners([26.0, 26.0, 0.0, 0.0])
        .fill(t.p.shelf)
        .animated_changes()
        .frame_motion(crate::ease());
    // The strips' column springs up from behind the composer and back down behind it, with the
    // backdrop; a strip that leaves rides it down, opaque, instead of vanishing. Fixed height, so
    // only its position moves.
    let rows = col()
        .key("composer-strips-inner")
        .absolute(0.0, ROOM - lift)
        .w_full()
        .h(ROOM)
        .px(4.0)
        .pt(4.0)
        .animated_changes()
        .frame_motion(crate::ease())
        .children(strips.into_iter().enumerate().map(|(i, s)| {
            el().key(format!("composer-strip-{i}"))
                .w_full()
                .min_w(0.0)
                .h(STRIP)
                .pb(4.0)
                .transition(rune::Transition::asymmetric(
                    rune::Transition::none(),
                    rune::Transition::offset(0.0, 0.0).fade_last(0.01),
                ))
                .child(s.h(STRIP - 4.0))
        }));
    let shelf = el()
        .key("composer-strips")
        .absolute(0.0, -ROOM)
        .w_full()
        .h(ROOM)
        .clip_rounded(0.0)
        .child(backdrop)
        .child(rows);
    el().w_full().min_w(0.0).child(base).child(shelf)
}

/// A muted inline note in a tone.
pub fn note(t: &Theme, text: impl Into<String>, emphasis: Tone) -> El {
    styled(text, font::BODY, tone(t, emphasis)).wrap()
}
