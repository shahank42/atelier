#![forbid(unsafe_code)]

use std::borrow::Cow;
use std::rc::Rc;

use client_core::{
    Author, ConnectionState, Intent, Message, MessageId, Model, ReplyState, RoomStatus, SizeClass,
    Thread,
};
use rune::{El, GrowthSpec, ScrollSpec, Spring, TextEdit, col, el, row};
use ui::chat::{
    Context, actions, artifact_card, changes_line, composer_pill, composer_shelf, context_strip,
    failed_note, handoff_link, loading_rows, message_column, offline_strip, reply_body,
    reply_quote, send_button, thinking_row, thread_note, unsent_note, user_bubble,
};
use ui::rail::{Signal, placeholder_tile, room_tile, status_icon};
use ui::{
    Action, ButtonKind, Draft, Host, Theme, Tone, bare_area, body, button, icon_button, icons,
    placeholder_title, scroll_area, size, space, title,
};

fn artifacts_button<H: Host>(t: &Theme) -> El {
    icon_button::<H>(
        t,
        "artifacts-toggle",
        &icons::WIDGETS,
        "Artifacts",
        true,
        Action::Dispatch(Intent::ShowArtifacts),
    )
}

fn header<H: Host>(t: &Theme, model: &Model, class: SizeClass) -> El {
    let Some(room) = model.selected_room() else {
        return el();
    };
    let name = if room.unnamed() {
        placeholder_title(t, "New room")
    } else {
        title(t, room.name.clone())
    };
    if class == SizeClass::Compact {
        let tile = if room.unnamed() {
            placeholder_tile(t, 28.0)
        } else {
            room_tile(t, &room.name, room.id.as_str(), 28.0)
        };
        // The tile opens the sidebar too, for anyone who doesn't swipe.
        let open_rooms = row()
            .key("back-to-rooms")
            .h(size::TOUCH)
            .gap(space::SM)
            .center_y()
            .label("Rooms")
            .child(ui::glyph(t, &icons::MENU, 20.0, Tone::Secondary))
            .child(tile)
            .child(name.truncate().shrink().min_w(0.0))
            .on_press(|h: &mut H| {
                h.dispatch(Intent::ShowRooms);
            });
        return row()
            .key("room-header")
            .w_full()
            .min_w(0.0)
            .h(size::HEADER)
            .pl(space::LG)
            .pr(size::TOUCH_HEADER_INSET)
            .center_y()
            .child(open_rooms.grow(1.0).shrink().min_w(0.0))
            .child(artifacts_button::<H>(t));
    }
    let mut bar = row()
        .key("room-header")
        .w_full()
        .min_w(0.0)
        .h(size::HEADER)
        .px(space::XL)
        .gap(space::SM)
        .center_y()
        .child(name.shrink_by(0.0));
    if !room.purpose.is_empty() {
        bar = bar.child(
            body(t, room.purpose.clone(), Tone::Faint)
                .truncate()
                .shrink()
                .min_w(0.0),
        );
    }
    bar = bar.child(el().grow(1.0));
    if class == SizeClass::Medium {
        bar = bar.child(artifacts_button::<H>(t));
    }
    bar
}

fn empty_workspace<H: Host>(t: &Theme) -> El {
    col()
        .key("front-desk")
        .w_full()
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .center()
        .gap(space::MD)
        .px(space::XL)
        .child(title(t, "Start a new room"))
        .child(body(
            t,
            "Create a room for any project, trip, or topic you want help with.",
            Tone::Faint,
        ))
        .child(button::<H>(
            t,
            "empty-new-room",
            "New room",
            ButtonKind::Primary,
            true,
            Action::Dispatch(Intent::OpenNewRoom),
        ))
}

/// The room's name, or "New room".
fn room_name(model: &Model) -> &str {
    match model.selected_room() {
        Some(room) if room.unnamed() => "New room",
        Some(room) => room.name.as_str(),
        None => "Atelier",
    }
}

/// A centred column no wider than the readable width.
fn readable(content: El) -> El {
    // A column, not a row: rune snaps the frames of a row's children, so the spring below would not run.
    col()
        .w_full()
        .min_w(0.0)
        // align-items: centre, so in a column this centres the list across.
        .center_y()
        .child(
            content
                .w_full()
                .max_w(size::READABLE)
                .min_w(0.0)
                // Centring uses the pane's target width, so spring the column with the rail.
                .animated_changes()
                .frame_motion(ui::RAIL_SPRING),
        )
}

/// The next message of a reply sent as several: same author, answering the same message.
fn follows_on(
    messages: &[Message],
    index: usize,
    author: Author,
    reply_to: Option<&MessageId>,
) -> bool {
    author == Author::FrontDesk
        && reply_to.is_some()
        && index > 0
        && messages[index - 1].author == author
        && messages[index - 1].reply_to.as_ref() == reply_to
}

/// The quoted line above the message at `index`. A streaming reply is passed with
/// `index == messages.len()` so it quotes exactly as its final message will.
fn quote_row<H: Host>(
    t: &Theme,
    m: &Model,
    messages: &[Message],
    index: usize,
    id: &MessageId,
    author: Author,
    reply_to: Option<&MessageId>,
) -> Option<El> {
    let target = reply_to?;
    if follows_on(messages, index, author, reply_to) {
        return None;
    }
    // A reply right under the message it answers needs no quote.
    if author == Author::FrontDesk
        && index > 0
        && &messages[index - 1].id == target
        && (index < 2 || messages[index - 2].author != Author::You)
    {
        return None;
    }
    Some(match messages.iter().find(|x| &x.id == target) {
        Some(source) => reply_quote::<H>(
            t,
            format!("quote-{}", id.as_str()),
            excerpt(m, source),
            client_core::Citation {
                source: target.as_str().to_owned(),
                ..Default::default()
            },
            author == Author::You,
        ),
        None => thread_note(t, "Original message unavailable"),
    })
}

fn message_text(message: &Message) -> &str {
    if message.room_proposal().is_some() {
        "How about this?"
    } else {
        &message.body
    }
}

fn message_row<H: Host>(t: &Theme, m: &Model, messages: &[Message], index: usize) -> El {
    let entry = &messages[index];
    let id = entry.id.as_str();
    let mut item = message_column(t).key(format!("msg-{id}"));
    let flash = m.message_highlight.as_ref().filter(|(at, _)| at == id);
    if flash.is_some_and(|(_, quote)| quote.is_empty()) {
        item = ui::chat::flashed(t, item);
    }
    if m.is_failed_reply(entry) {
        let latest = index + 1 == messages.len();
        return item.child(failed_note::<H>(
            t,
            format!("failed-{id}"),
            latest,
            m.can_send(),
        ));
    }
    let mine = entry.author == Author::You;
    let same_group = |other: &Message| other.author == entry.author && !m.is_failed_reply(other);
    if messages[..index].last().is_some_and(same_group) {
        item = item.pt(4.0);
    }
    if let Some(quote) = quote_row::<H>(
        t,
        m,
        messages,
        index,
        &entry.id,
        entry.author,
        entry.reply_to.as_ref(),
    ) {
        item = item.child(quote);
    }
    if mine && let Some(artifact) = &entry.artifact {
        item = item.child(changes_line(t, &artifact.title));
    }
    for (i, citation) in entry.citations.iter().enumerate() {
        item = item.child(
            col()
                .w_full()
                .items_end()
                .gap(4.0)
                .child(reply_quote::<H>(
                    t,
                    format!("cited-{id}-{i}"),
                    citation.quote.clone(),
                    citation.clone(),
                    true,
                ))
                .child(user_bubble(t, citation.note.clone(), false)),
        );
    }
    let proposal = entry.room_proposal();
    let text = message_text(entry);
    if !text.is_empty() {
        let mut content = if mine {
            user_bubble(t, text.to_owned(), false)
        } else {
            reply_body(t, format!("{id}-md"), text.to_owned(), false)
        };
        if let Some((_, quote)) = flash {
            content = ui::citations::highlighted(t, content, quote);
        }
        item = item.child(ui::citations::selectable::<H>(
            content,
            id.to_owned(),
            false,
        ));
    }
    if let Some(draft) = proposal {
        item = item.child(ui::chat::room_proposal::<H>(
            t,
            entry.room_id.as_str(),
            draft,
            m.can_send(),
            m.room_proposal(&entry.id)
                .map(|_| Intent::AcceptRoomName(entry.id.clone())),
        ));
    }
    if let Some(doc) = entry
        .document_handoff
        .as_deref()
        .and_then(|id| m.artifact(id))
    {
        item = item.child(handoff_link::<H>(
            t,
            format!("document-handoff-{id}"),
            &doc.title,
            Signal::Done,
            "",
            Intent::OpenArtifact(doc.id.clone()),
        ));
    }
    for task in m.handoffs(entry) {
        if let Some(a) = m.selected_subagents().iter().find(|a| &a.id == task) {
            item = item.child(handoff_link::<H>(
                t,
                format!("reference-{id}-{}", task.as_str()),
                &a.name,
                Signal::of(a.status),
                if a.summary.is_empty() {
                    a.status.label()
                } else {
                    &a.summary
                },
                Intent::TargetTask(a.id.clone()),
            ));
        }
    }
    if !mine && let Some(artifact) = &entry.artifact {
        let edited = m
            .artifact_draft
            .as_ref()
            .is_some_and(|d| d.id == artifact.id);
        let meta = if edited {
            "Edited"
        } else if artifact.revision > 1 {
            "Updated"
        } else {
            "Document"
        };
        item = item.child(artifact_card::<H>(
            t,
            format!("artifact-{id}"),
            &artifact.title,
            meta,
            edited,
            Intent::OpenArtifact(artifact.id.clone()),
        ));
    }
    if messages.get(index + 1).is_some_and(same_group)
        || (!mine && index + 1 == messages.len() && !m.selected_streaming().is_empty())
    {
        return item.pb(4.0);
    }
    let start = messages[..index]
        .iter()
        .rposition(|other| !same_group(other))
        .map_or(0, |i| i + 1);
    let copy = messages[start..=index]
        .iter()
        .flat_map(|msg| {
            msg.citations
                .iter()
                .map(|c| format!("“{}”\n{}", c.quote, c.note))
                .chain(std::iter::once(message_text(msg).to_owned()))
        })
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n");
    item.child(actions::<H>(
        t,
        m,
        id,
        copy,
        Intent::Reply(entry.id.clone(), None),
        mine,
    ))
}

/// The middle of a room that has no name or messages yet.
fn new_room_prompt(t: &Theme) -> El {
    col()
        .key("thread-new-room")
        .w_full()
        .min_w(0.0)
        .grow(1.0)
        .min_h(0.0)
        .center()
        .gap(space::SM)
        .px(space::XL)
        .child(title(t, "What should this room be for?"))
        .child(body(
            t,
            "Tell the assistant in a sentence. It will name the room and remember the context.",
            Tone::Faint,
        ))
}

fn thread_area<H: Host>(t: &Theme, model: &Model, class: SizeClass) -> El {
    let streaming = model.selected_streaming();
    let room_id = model.selected.clone();
    let unsent = model
        .failed
        .iter()
        .filter(|(r, _)| Some(r) == room_id.as_ref())
        .count();

    let (msg_count, last_user_key) = match model.selected_thread() {
        None | Some(Thread::Loading) => {
            let loading = col()
                .key("thread")
                .w_full()
                .scroll(ScrollSpec::stick_bottom())
                .child(readable(loading_rows(t)));
            return scroll_area(t, "thread-area", "thread", loading);
        }
        Some(Thread::Ready(messages))
            if messages.is_empty()
                && streaming.is_empty()
                && model
                    .selected_room()
                    .is_none_or(|r| r.status != RoomStatus::Working)
                && unsent == 0 =>
        {
            let empty = col()
                .key("thread")
                .w_full()
                .scroll(ScrollSpec::stick_bottom())
                .child(readable(thread_note(t, "No messages yet")));
            if model.selected_room().is_some_and(|r| r.unnamed()) {
                return new_room_prompt(t);
            }
            return scroll_area(t, "thread-area", "thread", empty);
        }
        Some(Thread::Ready(messages)) => {
            let last_user = messages
                .iter()
                .rev()
                .find(|m| m.author == Author::You)
                .map(|m| format!("msg-{}", m.id.as_str()));
            (messages.len(), last_user)
        }
    };

    // A room can stay busy while its workers wait for the user.
    let reply_state = model.reply_state();
    let working = matches!(
        reply_state,
        ReplyState::Pending | ReplyState::Slow | ReplyState::VerySlow
    );
    let has_tail = !streaming.is_empty() || working;
    let held = model.selected_held().len();
    let total_rows = msg_count + unsent + streaming.len().max(usize::from(has_tail)) + held;
    let dark = t.dark();
    let artifacts: Vec<_> = match model.selected_thread() {
        Some(Thread::Ready(ms)) => ms
            .iter()
            .filter_map(|m| m.artifact.as_ref())
            .map(|a| (a.id.clone(), a.title.clone(), a.revision))
            .collect(),
        _ => Vec::new(),
    };
    let version = (
        model.selected.clone(),
        artifacts,
        model.artifact_draft.as_ref().map(|d| d.id.clone()),
        model.open_artifact.clone(),
        dark,
        class as u8,
        (msg_count, held),
        (unsent, model.references().and_then(|d| d.reply_to.clone())),
        model.connection == ConnectionState::Online,
        streaming
            .iter()
            .map(|s| (&s.id, &s.body, &s.handoff))
            .collect::<Vec<_>>(),
        reply_state as u8,
        (
            model.active_subagent_count(),
            model
                .selected_subagents()
                .iter()
                .map(|a| (&a.id, a.updated_at, a.status.label()))
                .collect::<Vec<_>>(),
        ),
    );

    let row_theme = Rc::new(Theme::new(dark, class));
    let list = col()
        .key("thread-column")
        .w_full()
        .max_w(size::READABLE)
        .min_w(0.0)
        // Rows of a virtual list always snap, so the list itself springs to its centre with the rail.
        // Its presence stays instant, so switching rooms swaps the list at once.
        .animated_changes()
        .transition(rune::Transition::none())
        .frame_motion(ui::RAIL_SPRING)
        .pt(space::MD)
        .pb(space::XL)
        .gap(0.0)
        .growth(GrowthSpec {
            spring: Spring::NONE,
            ..GrowthSpec::default()
        })
        .virtual_rows::<H>(
            total_rows,
            64.0,
            move |host: &H, index: usize| -> Cow<'_, str> {
                let m = host.model();
                let msgs: &[Message] = match m.selected_thread() {
                    Some(Thread::Ready(msgs)) => msgs,
                    _ => &[],
                };
                if let Some(msg) = msgs.get(index) {
                    return Cow::Owned(format!("msg-{}", msg.id.as_str()));
                }
                let index = index - msgs.len();
                let failed: Vec<_> = m
                    .failed
                    .iter()
                    .filter(|(r, _)| Some(r) == m.selected.as_ref())
                    .collect();
                if let Some((_, s)) = failed.get(index) {
                    return Cow::Owned(format!("unsent-{}", s.request_id));
                }
                let index = index - failed.len();
                let streaming = m.selected_streaming();
                if let Some(live) = streaming.get(index) {
                    return Cow::Owned(format!("msg-{}", live.id.as_str()));
                }
                // Held messages only exist while something streams, so no thinking row sits before them.
                match index
                    .checked_sub(streaming.len().max(1))
                    .and_then(|i| m.selected_held().get(i))
                {
                    Some(held) => Cow::Owned(format!("msg-{}", held.id.as_str())),
                    None => Cow::Borrowed("thread-thinking"),
                }
            },
            move |host: &H, index: usize| {
                let m = host.model();
                let t = &row_theme;
                let msgs: &[Message] = match m.selected_thread() {
                    Some(Thread::Ready(msgs)) => msgs,
                    _ => &[],
                };
                if index < msgs.len() {
                    message_row::<H>(t, m, msgs, index)
                } else {
                    tail_row::<H>(t, m, index - msgs.len())
                }
            },
        )
        .virtual_rows_version(version)
        .whole_rows();

    let mut scroller = col()
        .key("thread")
        .w_full()
        .min_w(0.0)
        .instant_changes()
        // align-items: centre, so in a column this centres the list across.
        .center_y()
        .scroll(ScrollSpec::stick_bottom())
        .scroll_anchor()
        .scroll_edge_fade(16.0)
        .child(list);
    if (working || !streaming.is_empty())
        && let Some(key) = last_user_key
    {
        scroller = scroller.stick_bottom_stop_at(key, 16.0);
    }

    scroll_area(t, "thread-area", "thread", scroller)
}

/// Rows after the saved messages: unsent messages, live replies, then the thinking row.
fn tail_row<H: Host>(t: &Theme, m: &Model, index: usize) -> El {
    let failed: Vec<_> = m
        .failed
        .iter()
        .filter(|(r, _)| Some(r) == m.selected.as_ref())
        .collect();
    if let Some((_, s)) = failed.get(index) {
        return message_column(t)
            .children(
                s.references
                    .citations
                    .iter()
                    .map(|c| user_bubble(t, c.note.clone(), true)),
            )
            .children((!s.body.is_empty()).then(|| user_bubble(t, s.body.clone(), true)))
            .child(unsent_note::<H>(
                t,
                format!("retry-{}", s.request_id),
                m.can_send(),
                Intent::Retry(s.request_id.clone()),
            ));
    }
    let index = index - failed.len();
    let streaming = m.selected_streaming();
    if let Some(i) = index.checked_sub(streaming.len().max(1))
        && i < m.selected_held().len()
    {
        return message_row::<H>(t, m, m.selected_held(), i);
    }
    if let Some(live) = streaming.get(index) {
        let id = live.id.as_str();
        let mut item = message_column(t).key(format!("msg-{id}"));
        if index == 0
            && let Some(Thread::Ready(msgs)) = m.selected_thread()
            && let Some(quote) = quote_row::<H>(
                t,
                m,
                msgs,
                msgs.len(),
                &live.id,
                Author::FrontDesk,
                live.reply_to.as_ref(),
            )
        {
            item = item.child(quote);
        }
        item = item.child(reply_body(t, format!("{id}-md"), live.body.clone(), true));
        if let Some(name) = &live.handoff {
            item = item.child(ui::chat::pending_handoff(t, name));
        } else if index + 1 == streaming.len() {
            item = item.child(
                row()
                    .key("reply-progress")
                    .h(28.0)
                    .center_y()
                    .label("Reply in progress")
                    .child(status_icon(t, Signal::Working, 12.0)),
            );
        }
        return item;
    }
    let active: Vec<_> = m
        .selected_subagents()
        .iter()
        .filter(|task| task.status == client_core::SubagentStatus::Working)
        .map(|task| {
            handoff_link::<H>(
                t,
                format!("working-{}", task.id.as_str()),
                &task.name,
                Signal::of(task.status),
                &task.task,
                Intent::TargetTask(task.id.clone()),
            )
        })
        .collect();
    let status = match m.reply_state() {
        _ if !active.is_empty() => "Working…",
        ReplyState::Slow => "Still thinking…",
        ReplyState::VerySlow => "Taking longer than usual",
        ReplyState::Idle | ReplyState::Pending | ReplyState::Failed => "Thinking…",
    };
    message_column(t)
        .child(thinking_row(t, status))
        .children(active)
}

fn excerpt(m: &Model, msg: &Message) -> String {
    if msg.body.is_empty()
        && let Some(c) = msg.citations.first()
    {
        return c.note.chars().take(100).collect();
    }
    if msg.body.is_empty()
        && let Some(artifact) = &msg.artifact
    {
        return artifact.title.clone();
    }
    if let Some(draft) = msg.room_proposal() {
        return draft.name.clone();
    }
    if !msg.body.is_empty() {
        return msg
            .body
            .lines()
            .next()
            .unwrap_or_default()
            .chars()
            .filter(|c| !matches!(c, '*' | '_' | '`' | '#'))
            .take(100)
            .collect();
    }
    let names = msg
        .task_ids
        .iter()
        .filter_map(|id| {
            m.selected_subagents()
                .iter()
                .find(|a| &a.id == id)
                .map(|a| a.name.as_str())
        })
        .collect::<Vec<_>>()
        .join(", ");
    if names.is_empty() {
        "Original selection".into()
    } else {
        names
    }
}

/// One strip above the composer, as data, so the last ones can be drawn again while leaving.
#[derive(Clone, PartialEq)]
enum Strip {
    Offline,
    Reply(String, String),
    Changes(String),
    Agent(String, Signal, client_core::SubagentId),
}

thread_local! {
    static LEAVING: std::cell::RefCell<Vec<Strip>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn visible_draft(model: &Model) -> Option<&client_core::Artifact> {
    model
        .artifact_draft
        .as_ref()
        .filter(|d| model.open_artifact.as_ref() == Some(&d.id))
}

/// The composer: context strip (reply or agent) and offline strip in a shelf around the pill.
fn composer<H: Host>(t: &Theme, model: &Model, draft: &TextEdit) -> El {
    let room_name = room_name(model);
    let references = model.references();
    let reply = references.and_then(|d| d.reply_to.as_ref());
    let target = references
        .filter(|d| d.reply_to.is_none())
        .and_then(|d| d.task_ids.first())
        .and_then(|id| model.selected_subagents().iter().find(|a| &a.id == id));
    // The chip shows exactly when Send would carry the edit: its document is the open one.
    let changes = visible_draft(model);
    let new_room = model.selected_room().is_some_and(|r| r.unnamed())
        && matches!(model.selected_thread(), Some(Thread::Ready(ms)) if ms.is_empty());
    let placeholder = if target.is_some() {
        "Message this agent".to_owned()
    } else if changes.is_some() {
        format!("Tell {room_name} about your changes")
    } else if new_room {
        "e.g. Planning the garden this spring".to_owned()
    } else {
        format!("Message {room_name}")
    };
    let mut now = Vec::new();
    // Still on the first connect is loading, not offline.
    let offline = model.connection != ConnectionState::Online && !model.loading();
    if offline {
        now.push(Strip::Offline);
    }
    if let Some(artifact) = changes {
        now.push(Strip::Changes(artifact.title.clone()));
    }
    if let Some(id) = reply {
        let source = match model.selected_thread() {
            Some(Thread::Ready(ms)) => ms.iter().find(|msg| &msg.id == id),
            _ => None,
        };
        let author = match source.map(|s| s.author) {
            Some(Author::You) => model.display_name(),
            _ => room_name,
        };
        let text = source.map_or_else(|| "Message unavailable".to_owned(), |s| excerpt(model, s));
        now.push(Strip::Reply(author.to_owned(), text));
    } else if let Some(agent) = target {
        now.push(Strip::Agent(
            agent.name.clone(),
            Signal::of(agent.status),
            agent.id.clone(),
        ));
    }
    // The strips last shown stay drawn, invisible, so they can fade out after they go.
    let shown = !now.is_empty();
    let drawn = LEAVING.with(|last| {
        let mut last = last.borrow_mut();
        if shown {
            last.clone_from(&now);
        }
        last.clone()
    });
    let strips = drawn
        .iter()
        .map(|strip| match strip {
            Strip::Offline => offline_strip::<H>(t, None),
            Strip::Changes(title) => {
                context_strip::<H>(t, Context::Changes { title }, Intent::RequestDiscard, shown)
            }
            Strip::Reply(author, text) => context_strip::<H>(
                t,
                Context::Reply { author, text },
                Intent::ClearReply,
                shown,
            ),
            Strip::Agent(name, signal, id) => context_strip::<H>(
                t,
                Context::Agent {
                    name,
                    signal: *signal,
                },
                Intent::ToggleTask(id.clone()),
                shown,
            ),
        })
        .collect();
    let input = bare_area::<H>(
        t,
        "composer",
        draft,
        &placeholder,
        Draft::Composer,
        Intent::Send,
    );
    let citations = references.map_or(&[][..], |r| r.citations.as_slice());
    let ready = !citations.is_empty()
        || !draft.text.trim().is_empty()
        || target.is_some()
        || changes.is_some();
    let send = send_button::<H>(t, model.can_send() && ready, offline, Intent::Send);
    let pill = composer_pill(t, input, send);
    let content = ui::citation_tray(
        t,
        ui::citations::chips::<H>(t, citations),
        pill,
        !citations.is_empty(),
    );
    composer_shelf(t, strips, shown, content)
}

pub fn front_desk<H: Host>(t: &Theme, model: &Model, draft: &TextEdit, class: SizeClass) -> El {
    if model.selected_room().is_none() && !model.loading() {
        return empty_workspace::<H>(t);
    }
    let pane = col()
        .key("front-desk")
        .on_key_preview(|host: &mut H, ev: &rune::KeyEvent, _: &mut rune::Tx| {
            if ev.key != rune::Key::Escape {
                return false;
            }
            // Esc clears the reply, else the agent target; focus stays in the composer.
            let m = host.model();
            if m.references().is_some_and(|d| d.reply_to.is_some()) {
                host.dispatch(Intent::ClearReply);
                return true;
            }
            if m.target().is_some() {
                host.dispatch(Intent::ClearTarget);
                return true;
            }
            if visible_draft(m).is_some() {
                host.dispatch(Intent::RequestDiscard);
                return true;
            }
            false
        })
        .w_full()
        .min_w(0.0)
        .h_full()
        .min_h(0.0);
    let pane = pane
        .child(header::<H>(t, model, class))
        .child(thread_area::<H>(t, model, class));
    pane.child(
        readable(composer::<H>(t, model, draft))
            .layer_opacity(match model.selected_thread() {
                None | Some(Thread::Loading) => 0.6,
                Some(Thread::Ready(_)) => 1.0,
            })
            .key("composer-slot")
            .animated_changes()
            .frame_motion(ui::ease())
            .px(if t.touch() { space::SM } else { space::LG })
            .pb(if t.touch() { space::SM } else { space::LG })
            .pt(space::XS),
    )
    .grow(1.0)
    .shrink()
    .min_w(0.0)
    .h_full()
    .min_h(0.0)
}
