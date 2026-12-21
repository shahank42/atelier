//! The room's conversation: user bubbles, plain replies, quotes, handoff links, artifact cards,
//! copy and reply, the composer and its states (context strip, offline), thinking and loading.

use client_core::{Intent, Model};
use rune::{Anim, Color, El, col, el, row};
use rune_kit::Markdown;

use crate::rail::{Signal, room_tile, status_icon};
use crate::{Action, Draft, Host, Theme, Tone, font, glyph, hover, icons, space, styled, tone};

/// Side inset of the conversation column.
pub fn inset(t: &Theme) -> f32 {
    if t.touch() { space::SM } else { space::LG }
}

/// One message: its parts stacked, with half the gap between messages above and below.
pub fn message_column(t: &Theme) -> El {
    col()
        .w_full()
        .min_w(0.0)
        .px(inset(t))
        .py(if t.touch() { 9.0 } else { 11.0 })
        .gap(if t.touch() { 8.0 } else { 10.0 })
}

/// A message a quote just returned to, in the same tint as a cited passage.
pub fn flashed(t: &Theme, item: El) -> El {
    item.fill(t.p.accent.alpha(0.14)).radius(12.0)
}

/// The user's words in a right-aligned bubble.
pub fn user_bubble(t: &Theme, body: String, unsent: bool) -> El {
    let bubble = col()
        .min_w(0.0)
        .max_w(if t.touch() { 300.0 } else { 460.0 })
        .px(14.0)
        .py(10.0)
        .radius(18.0)
        .fill(t.p.selected)
        .child(
            styled(body, font::MESSAGE, t.p.body)
                .wrap()
                .selectable(true),
        );
    let line = col().w_full().min_w(0.0).items_end().child(bubble);
    if unsent {
        line.layer_opacity(0.6)
    } else {
        line
    }
}

/// The assistant's reply: plain markdown, no bubble and no avatar.
pub fn reply_body(t: &Theme, key: String, body: String, streaming: bool) -> El {
    Markdown::new(body)
        .key(key)
        .streaming(streaming)
        .streaming_motion(false)
        .reveal_graphemes(if streaming && crate::motion_on() {
            0.12
        } else {
            0.0
        })
        .windowed(false)
        .selectable(true)
        .scroll_wide(true)
        .build(&t.kit)
        .w_full()
        .min_w(0.0)
}

/// A small line above a user bubble, right-aligned.
fn aside(line: El) -> El {
    row().w_full().min_w(0.0).justify_end().child(line)
}

/// "Changes in <title>" above a message sent with document edits.
pub fn changes_line(t: &Theme, title: &str) -> El {
    aside(
        row()
            .min_w(0.0)
            .gap(6.0)
            .px(space::XS)
            .center_y()
            .child(glyph(t, &icons::FILE, 12.0, Tone::Muted))
            .child(styled("Changes in", font::LABEL, t.p.faint).shrink_by(0.0))
            .child(
                styled(title.to_owned(), font::SECTION, t.p.secondary)
                    .truncate()
                    .shrink()
                    .min_w(0.0),
            ),
    )
}

/// Copy and Reply under a finished message. Always in place, so nothing shifts and touch has them.
pub fn actions<H: Host>(
    t: &Theme,
    model: &Model,
    key: &str,
    copy: String,
    reply: Intent,
    end: bool,
) -> El {
    let copy_key = format!("{key}-Copy");
    let hit = if t.touch() { crate::size::TOUCH } else { 28.0 };
    let button = |name: &'static str, icon: &'static rune::Icon| {
        let tone = if std::ptr::eq(icon, &icons::CHECK) {
            Tone::Secondary
        } else {
            Tone::Fainter
        };
        row()
            .key(format!("{key}-{name}"))
            .size(hit, 28.0)
            .center()
            .radius(7.0)
            .hover(hover(t))
            .focus_ring(2.0, 1.0, t.p.accent)
            .label(name)
            .child(glyph(t, icon, 14.0, tone).animated_changes())
    };
    let bar = row()
        .w_full()
        .gap(2.0)
        .child(
            button("Copy", crate::copy_icon(model, &copy_key))
                .on_press(move |h: &mut H, tx: &mut rune::Tx| h.copy(tx, &copy_key, copy.clone())),
        )
        .child(
            button("Reply", &icons::REPLY).on_press(move |h: &mut H, tx: &mut rune::Tx| {
                h.dispatch(reply.clone());
                tx.focus("composer", false);
            }),
        );
    if end { bar.justify_end() } else { bar }
}

/// One handoff under a room message: ↳, the task name as a link, its status icon, a live line.
pub fn pending_handoff(t: &Theme, name: &str) -> El {
    row()
        .gap(6.0)
        .center_y()
        .h(if t.touch() { 32.0 } else { 24.0 })
        .child(glyph(t, &icons::HANDOFF, 13.0, Tone::Fainter))
        .child(styled(name, font::LINK, t.p.accent).truncate().max_w(260.0))
        .child(status_icon(t, Signal::Working, 13.0))
}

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
        .label(if matches!(open, Intent::OpenArtifact(_)) {
            format!("Open {name}")
        } else {
            format!("Talk to {name}")
        })
        .child(glyph(t, &icons::HANDOFF, 13.0, Tone::Fainter))
        .child(
            styled(name, font::LINK, t.p.accent)
                .group_color(t.p.accent_hover)
                .truncate()
                .shrink_by(0.0)
                .max_w(260.0),
        )
        .child(status_icon(t, signal, 13.0));
    // The icon says working or done; only a question or a failure needs words.
    if !detail.is_empty() && !matches!(signal, Signal::Working | Signal::Done) {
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

/// An artifact the assistant wrote. `edited` marks unsent changes of the user's.
pub fn artifact_card<H: Host>(
    t: &Theme,
    key: String,
    title: &str,
    meta: &str,
    edited: bool,
    open: Intent,
) -> El {
    let card = row()
        .key(key)
        .w_full()
        .min_w(0.0)
        .px(12.0)
        .py(12.0)
        .gap(12.0)
        .center_y()
        .radius(12.0)
        .fill(t.p.card)
        .border(1.0, t.p.field_edge)
        .hover(t.p.selected)
        .hover_border(t.p.accent)
        .focus_ring(2.0, 2.0, t.p.accent)
        .label(format!("Open {title}"))
        .child(
            row()
                .size(40.0, 40.0)
                .shrink_by(0.0)
                .center()
                .radius(8.0)
                .fill(t.p.selected)
                .child(rune::icon(&icons::FILE, 18.0).color(t.p.accent)),
        )
        .child(
            col()
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .gap(2.0)
                .child(styled(title.to_owned(), font::AUTHOR, t.p.text).truncate())
                .child(styled(
                    meta.to_owned(),
                    font::LABEL,
                    if edited { t.p.failed } else { t.p.faint },
                )),
        )
        .child(glyph(t, &icons::CHEVRON_RIGHT, 16.0, Tone::Fainter))
        .on_press(move |h: &mut H| {
            h.dispatch(open.clone());
        });
    let width = if t.touch() { f32::INFINITY } else { 340.0 };
    col()
        .w_full()
        .min_w(0.0)
        .items_start()
        .child(card.max_w(width))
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
    col().w_full().child(card)
}

/// One quoted line above a message. Pressing it returns to the original and flashes it.
pub fn reply_quote<H: Host>(
    t: &Theme,
    key: String,
    snippet: String,
    visit: client_core::Citation,
    end: bool,
) -> El {
    let icon = if visit.quote.is_empty() {
        &icons::REPLY
    } else if visit.document {
        &icons::FILE
    } else {
        &icons::QUOTE
    };
    let line = row()
        .key(key)
        .min_w(0.0)
        .max_w(if t.touch() { 300.0 } else { 460.0 })
        .h(if t.touch() { 32.0 } else { 20.0 })
        .px(space::XS)
        .gap(6.0)
        .center_y()
        .hover_group()
        .focus_ring(2.0, 1.0, t.p.accent)
        .label(format!("Show original: {snippet}"))
        .child(glyph(t, icon, 12.0, Tone::Fainter))
        .child(
            styled(snippet.replace('\n', " "), font::LABEL, t.p.faint)
                .group_color(t.p.secondary)
                .truncate()
                .shrink()
                .min_w(0.0),
        )
        .on_press(move |h: &mut H, tx: &mut rune::Tx| h.visit_citation(visit.clone(), tx));
    if end {
        aside(line)
    } else {
        row().w_full().min_w(0.0).child(line)
    }
}

/// Under an undelivered bubble: "Couldn't send. Try again".
pub fn unsent_note<H: Host>(t: &Theme, key: String, enabled: bool, retry: Intent) -> El {
    let note = row()
        .key(key)
        .h(if t.touch() { 32.0 } else { 24.0 })
        .gap(6.0)
        .center_y()
        .label("Couldn't send. Try again")
        .child(glyph(t, &icons::ALERT, 13.0, Tone::Danger))
        .child(styled("Couldn't send.", font::LABEL, t.p.failed))
        .child(styled("Try again", font::SECTION, t.p.text));
    aside(if enabled {
        note.on_press(move |h: &mut H| {
            h.dispatch(retry.clone());
        })
    } else {
        note
    })
}

/// The assistant is at work: a spinner and one line.
pub fn thinking_row(t: &Theme, status: &str) -> El {
    row()
        .key("thread-thinking")
        .w_full()
        .min_w(0.0)
        .h(22.0)
        .gap(space::SM)
        .center_y()
        .child(status_icon(t, Signal::Working, 12.0))
        .child(
            styled(status.to_owned(), font::BODY, t.p.faint)
                .truncate()
                .shrink(),
        )
}

/// In place of a failed reply. Only the latest reply can be retried.
pub fn failed_note<H: Host>(t: &Theme, key: String, latest: bool, enabled: bool) -> El {
    let mut note = row()
        .key(key)
        .min_h(36.0)
        .min_w(0.0)
        .px(12.0)
        .gap(space::SM)
        .center_y()
        .radius(10.0)
        .fill(t.p.failed_tile)
        .label("Couldn't finish this reply")
        .child(glyph(t, &icons::ALERT, 14.0, Tone::Danger))
        .child(styled(
            "Couldn't finish this reply.",
            font::LABEL,
            t.p.failed,
        ));
    if latest {
        note = note.child(styled(
            "Try again",
            font::SECTION,
            if enabled { t.p.text } else { t.p.faint },
        ));
        if enabled {
            note = note
                .label("Couldn't finish this reply. Try again")
                .hover(t.p.selected_strong)
                .press(t.kit.c.pressed)
                .on_press(|h: &mut H| {
                    h.dispatch(Intent::ResendLast);
                });
        }
    }
    col().w_full().items_start().child(note)
}

/// Placeholders in the shape of the conversation while a room's messages load.
/// Placeholders shaped like list rows (a tile and two lines), for rooms and documents.
pub fn loading_list(t: &Theme, label: &str) -> El {
    let bar = |w: f32, h: f32| el().w_full().max_w(w).h(h).radius(4.0).fill(t.p.selected);
    col()
        .w_full()
        .gap(space::LG)
        .px(space::MD)
        .py(space::MD)
        .children([120.0, 90.0, 150.0, 105.0].map(|title| {
            row()
                .w_full()
                .gap(space::MD)
                .center_y()
                .child(
                    el().size(40.0, 40.0)
                        .shrink_by(0.0)
                        .radius(8.0)
                        .fill(t.p.selected),
                )
                .child(
                    col()
                        .grow(1.0)
                        .shrink()
                        .min_w(0.0)
                        .gap(space::SM)
                        .child(bar(title, 12.0))
                        .child(bar(title + 50.0, 10.0)),
                )
        }))
        .label(label.to_owned())
}

pub fn loading_rows(t: &Theme) -> El {
    let bar = |w: f32, h: f32| el().w_full().max_w(w).h(h).radius(6.0).fill(t.p.selected);
    let mut rows = col()
        .key("thread-loading")
        .w_full()
        .gap(26.0)
        .px(inset(t))
        .py(space::LG);
    for (user, reply) in [
        (320.0, &[560.0, 480.0, 200.0][..]),
        (200.0, &[600.0, 380.0][..]),
    ] {
        rows = rows
            .child(col().w_full().items_end().child(bar(user, 40.0)))
            .child(
                col()
                    .w_full()
                    .gap(space::SM)
                    .children(reply.iter().map(|w| bar(*w, 12.0))),
            );
    }
    rows.label("Loading messages")
}

/// A quiet line in the conversation (empty room, unavailable message).
pub fn thread_note(t: &Theme, text: &str) -> El {
    row()
        .w_full()
        .px(inset(t))
        .py(space::SM)
        .child(styled(text, font::BODY, t.p.faint).wrap())
}

/// The context above the composer pill.
pub enum Context<'a> {
    /// Replying to a message: who wrote it and its first line.
    Reply { author: &'a str, text: &'a str },
    /// Talking to one agent.
    Agent { name: &'a str, signal: Signal },
    /// Unsent edits to a document. × asks before discarding them.
    Changes { title: &'a str },
}

/// The one-line strip above the pill: reply arrow or agent status, the words, and ×.
/// `live` false draws a leaving copy: same look, its own keys, no controls that act.
pub fn context_strip<H: Host>(t: &Theme, context: Context<'_>, clear: Intent, live: bool) -> El {
    let (key, x) = match &context {
        Context::Changes { .. } => ("composer-changes", "clear-changes"),
        Context::Reply { .. } | Context::Agent { .. } => ("composer-context", "clear-reply"),
    };
    let (key, x) = if live {
        (key.to_owned(), x.to_owned())
    } else {
        (format!("leaving-{key}"), format!("leaving-{x}"))
    };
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
        Context::Changes { title } => (
            glyph(t, &icons::FILE, 14.0, Tone::Muted),
            row()
                .gap(6.0)
                .min_w(0.0)
                .shrink()
                .child(styled("Changes in", font::LABEL, t.p.faint).shrink_by(0.0))
                .child(
                    styled(title.to_owned(), font::SECTION, t.p.secondary)
                        .truncate()
                        .shrink()
                        .min_w(0.0),
                ),
        ),
    };
    row()
        .key(key)
        .w_full()
        .min_w(0.0)
        .h(30.0)
        .pl(space::MD)
        .pr(space::XS)
        .gap(space::SM)
        .center_y()
        .child(leading)
        .child(words.grow(1.0))
        .child(close_button::<H>(t, &x, "Remove", clear))
}

pub(crate) fn close_button<H: Host>(t: &Theme, key: &str, name: &str, intent: Intent) -> El {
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
        .child(glyph(t, &icons::WIFI_OFF, 14.0, Tone::Working))
        .child(
            styled("Offline. Sends when you're back.", font::LABEL, t.p.working)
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
        .animated_changes()
        .frame_motion(crate::ease())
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
    let mut base = col()
        .key("composer-surface")
        .w_full()
        .min_w(0.0)
        .padding(4.0)
        .fill(if has { t.p.shelf } else { Color::TRANSPARENT })
        .animated_changes()
        .frame_motion(crate::ease())
        .child(pill);
    // The clip only shapes the shelf fill. Without strips it would cut off quotes fading out.
    if has {
        base = base.clip_corners([0.0, 0.0, 26.0, 26.0]);
    }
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
