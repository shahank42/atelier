#![forbid(unsafe_code)]

use std::borrow::Cow;
use std::rc::Rc;

use client_core::{
    Author, ConnectionState, Intent, Message, MessageId, Model, ReplyState, RoomStatus, SizeClass,
    Thread,
};
use rune::{El, GrowthSpec, ScrollSpec, Spring, TextEdit, col, el, row};
use ui::chat::{
    ChatMessage, Context, Speaker, composer_pill, composer_shelf, context_strip, failed_note,
    handoff_link, handoffs, hover_reply, loading_rows, message_block, offline_strip, reply_quote,
    send_button, thread_note, typing_row, unsent_note,
};
use ui::rail::{Signal, placeholder_tile, room_tile};
use ui::{
    Action, ButtonKind, Draft, Host, Theme, Tone, bare_area, body, button, icon_button, icons,
    placeholder_title, scroll_area, size, space, title,
};

/// Formats a Unix millisecond timestamp as `HH:MM` (UTC).
pub(crate) fn format_time(ms: i64) -> String {
    if ms <= 0 {
        return String::new();
    }
    let secs = (ms / 1000).rem_euclid(86_400);
    let hours = secs / 3600;
    let mins = (secs % 3600) / 60;
    format!("{hours:02}:{mins:02}")
}

/// The agents button: a tray, with an accent dot when something needs the user.
fn agents_button<H: Host>(t: &Theme, model: &Model) -> El {
    let needs = !model.inbox()[0].is_empty();
    let button = icon_button::<H>(
        t,
        "agents-toggle",
        &icons::INBOX,
        "Agents",
        true,
        Action::Dispatch(Intent::ToggleAgents),
    );
    if !needs {
        return button;
    }
    el().child(button).child(
        row()
            .absolute(0.0, 0.0)
            .w_full()
            .justify_end()
            .pt(if t.touch() { 10.0 } else { 4.0 })
            .pr(if t.touch() { 10.0 } else { 4.0 })
            .inert()
            .child(ui::rail::unread_dot(t)),
    )
}

/// The room header: name and purpose on desktop; tile, name and the agents button on a phone.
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
            .child(agents_button::<H>(t, model));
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
        bar = bar.child(agents_button::<H>(t, model));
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

/// The room's speaker: its name (or "New room") and tile.
pub(crate) fn room_speaker(model: &Model) -> (&str, Speaker<'_>) {
    match model.selected_room() {
        Some(room) if room.unnamed() => (
            "New room",
            Speaker::Room {
                seed: room.id.as_str(),
                unnamed: true,
            },
        ),
        Some(room) => (
            room.name.as_str(),
            Speaker::Room {
                seed: room.id.as_str(),
                unnamed: false,
            },
        ),
        None => (
            "Atelier",
            Speaker::Room {
                seed: "",
                unnamed: true,
            },
        ),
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

fn grouped(messages: &[Message], index: usize) -> bool {
    let entry = &messages[index];
    (entry.reply_to.is_none() || follows_on(messages, index, entry.author, entry.reply_to.as_ref()))
        && index > 0
        && messages[index - 1].author == entry.author
        && entry
            .created_at
            .saturating_sub(messages[index - 1].created_at)
            <= 300_000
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

/// The "replying to" block above the message at `index`. A streaming reply is passed with
/// `index == messages.len()` so it quotes exactly as its final message will.
#[allow(clippy::too_many_arguments)]
fn quote_row<H: Host>(
    t: &Theme,
    m: &Model,
    messages: &[Message],
    index: usize,
    avatar: Option<&rune::Pixels>,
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
    let (room_name, room) = room_speaker(m);
    Some(match messages.iter().find(|x| &x.id == target) {
        Some(source) => {
            let (name, who) = match source.author {
                Author::You => (m.display_name(), Speaker::You(avatar)),
                Author::FrontDesk => (room_name, room),
            };
            reply_quote::<H>(
                t,
                format!("quote-{}", id.as_str()),
                name,
                who,
                excerpt(m, source),
                format!("msg-{}", target.as_str()),
            )
        }
        None => thread_note(t, "Original message unavailable"),
    })
}

fn message_row<H: Host>(
    t: &Theme,
    m: &Model,
    messages: &[Message],
    index: usize,
    avatar: Option<&rune::Pixels>,
) -> El {
    let entry = &messages[index];
    if m.is_failed_reply(entry) {
        let latest = index + 1 == messages.len() && m.can_send();
        return col().w_full().min_w(0.0).child(failed_note::<H>(
            t,
            format!("msg-{}", entry.id.as_str()),
            latest.then_some(Intent::ResendLast),
        ));
    }
    let (room_name, room) = room_speaker(m);
    let ts = format_time(entry.created_at);
    let (author, speaker) = match entry.author {
        Author::You => (m.display_name(), Speaker::You(avatar)),
        Author::FrontDesk => (room_name, room),
    };
    let proposal = entry.room_proposal();
    let block = message_block(
        t,
        ChatMessage {
            key: format!("msg-{index}"),
            author_name: author,
            timestamp: &ts,
            body: if proposal.is_some() {
                "How about this?".to_owned()
            } else {
                entry.body.clone()
            },
            grouped: grouped(messages, index),
            streaming: false,
            unsent: false,
            speaker,
        },
    );
    let id = entry.id.as_str();
    let mut item = col().w_full().min_w(0.0).key(format!("msg-{id}"));
    if let Some(quote) = quote_row::<H>(
        t,
        m,
        messages,
        index,
        avatar,
        &entry.id,
        entry.author,
        entry.reply_to.as_ref(),
    ) {
        item = item.child(quote);
    }
    item = item.child(hover_reply::<H>(
        t,
        block,
        &format!("reply-{id}"),
        Intent::Reply(entry.id.clone(), None),
        m.references()
            .is_some_and(|d| d.reply_to.as_ref() == Some(&entry.id)),
    ));
    if let Some(draft) = proposal {
        return item.child(ui::chat::room_proposal::<H>(
            t,
            entry.room_id.as_str(),
            draft,
            m.can_send(),
            m.room_proposal(&entry.id)
                .map(|_| Intent::AcceptRoomName(entry.id.clone())),
        ));
    }
    let linked = m.handoffs(entry);
    if linked.is_empty() {
        return item;
    }
    let links = linked
        .into_iter()
        .filter_map(|task| {
            let key = format!("reference-{id}-{}", task.as_str());
            let a = m.selected_subagents().iter().find(|a| &a.id == task)?;
            Some(handoff_link::<H>(
                t,
                key,
                &a.name,
                Signal::of(a.status),
                if a.summary.is_empty() {
                    a.status.label()
                } else {
                    &a.summary
                },
                Intent::TargetTask(a.id.clone()),
            ))
        })
        .collect();
    item.child(handoffs(t, links))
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
    let room_name = model
        .selected_room()
        .map_or_else(|| "Atelier".to_owned(), |r| r.name.clone());
    let version = (
        model.selected.clone(),
        room_name,
        model.profile.name.clone(),
        model.profile.avatar_url.clone(),
        dark,
        class as u8,
        (msg_count, held),
        (unsent, model.references().and_then(|d| d.reply_to.clone())),
        model.connection == ConnectionState::Online,
        streaming
            .iter()
            .map(|s| (&s.id, s.body.len()))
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
                    message_row::<H>(t, m, msgs, index, host.user_avatar())
                } else {
                    tail_row::<H>(t, m, index - msgs.len(), host.user_avatar())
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

/// Rows after the saved messages: unsent messages, live replies, then the typing row.
fn tail_row<H: Host>(t: &Theme, m: &Model, index: usize, avatar: Option<&rune::Pixels>) -> El {
    let failed: Vec<_> = m
        .failed
        .iter()
        .filter(|(r, _)| Some(r) == m.selected.as_ref())
        .collect();
    let (room_name, room) = room_speaker(m);
    if let Some((_, s)) = failed.get(index) {
        let block = message_block(
            t,
            ChatMessage {
                key: format!("unsent-{}", s.request_id),
                author_name: m.display_name(),
                timestamp: "",
                body: s.body.clone(),
                grouped: false,
                streaming: false,
                unsent: true,
                speaker: Speaker::You(avatar),
            },
        );
        return col()
            .w_full()
            .min_w(0.0)
            .child(el().w_full().px(ui::chat::inset(t)).child(block))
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
        return message_row::<H>(t, m, m.selected_held(), i, avatar);
    }
    if let Some(live) = streaming.get(index) {
        let grouped = matches!(
            m.selected_thread(),
            Some(Thread::Ready(msgs)) if msgs.last().is_some_and(|last| last.author == Author::FrontDesk)
        );
        let block = message_block(
            t,
            ChatMessage {
                key: format!("msg-{}", live.id.as_str()),
                author_name: room_name,
                timestamp: "",
                body: live.body.clone(),
                grouped,
                streaming: true,
                unsent: false,
                speaker: room,
            },
        );
        let mut item = col()
            .w_full()
            .min_w(0.0)
            .key(format!("msg-{}", live.id.as_str()));
        if let Some(Thread::Ready(msgs)) = m.selected_thread()
            && let Some(quote) = quote_row::<H>(
                t,
                m,
                msgs,
                msgs.len(),
                avatar,
                &live.id,
                Author::FrontDesk,
                live.reply_to.as_ref(),
            )
        {
            item = item.child(quote);
        }
        return item.child(el().w_full().px(ui::chat::inset(t)).child(block));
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
    if !active.is_empty() {
        return col()
            .w_full()
            .min_w(0.0)
            .child(typing_row(t, room_name, room, "Working…"))
            .child(handoffs(t, active));
    }
    let wait_note = match m.reply_state() {
        ReplyState::Slow => Some("Still thinking…"),
        ReplyState::VerySlow => Some("Taking longer than usual"),
        ReplyState::Idle | ReplyState::Pending | ReplyState::Failed => None,
    };
    typing_row(t, room_name, room, wait_note.unwrap_or_default())
}

pub(crate) fn excerpt(m: &Model, msg: &Message) -> String {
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
    Agent(String, Signal, client_core::SubagentId),
}

thread_local! {
    static LEAVING: std::cell::RefCell<Vec<Strip>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The composer: context strip (reply or agent) and offline strip in a shelf around the pill.
fn composer<H: Host>(t: &Theme, model: &Model, draft: &TextEdit) -> El {
    let (room_name, _) = room_speaker(model);
    let references = model.references();
    let reply = references.and_then(|d| d.reply_to.as_ref());
    let target = references
        .filter(|d| d.reply_to.is_none())
        .and_then(|d| d.task_ids.first())
        .and_then(|id| model.selected_subagents().iter().find(|a| &a.id == id));
    let placeholder = if target.is_some() {
        "Message this agent".to_owned()
    } else {
        format!("Message {room_name}")
    };
    let mut now = Vec::new();
    if model.connection != ConnectionState::Online {
        now.push(Strip::Offline);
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
    let offline = model.connection != ConnectionState::Online;
    let ready = !draft.text.trim().is_empty() || target.is_some();
    let send = send_button::<H>(t, model.can_send() && ready, offline, Intent::Send);
    composer_shelf(t, strips, shown, composer_pill(t, input, send))
}

pub fn front_desk<H: Host>(t: &Theme, model: &Model, draft: &TextEdit, class: SizeClass) -> El {
    if model.selected_room().is_none() {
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
            .key("composer-slot")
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
