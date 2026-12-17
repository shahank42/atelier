#![forbid(unsafe_code)]

use std::borrow::Cow;
use std::rc::Rc;

use client_core::{Author, Intent, Model, RoomStatus, SizeClass, Thread};
use rune::{El, GrowthSpec, ScrollSpec, Spring, TextEdit, col, el, row};
use ui::{
    Action, ButtonKind, ChatMessage, Draft, Host, Theme, Tone, assistant_message, bare_area, body,
    button, composer, icon_button, icons, scroll_area, size, space, thinking_row, title,
    user_message,
};

/// Formats a Unix millisecond timestamp as `HH:MM` (UTC).
fn format_time(ms: i64) -> String {
    if ms <= 0 {
        return String::new();
    }
    let secs = (ms / 1000).rem_euclid(86_400);
    let hours = secs / 3600;
    let mins = (secs % 3600) / 60;
    format!("{hours:02}:{mins:02}")
}

/// Side inset of the thread and composer: comfortable margin while staying full width.
fn inset(class: SizeClass) -> f32 {
    if matches!(class, SizeClass::Compact) {
        space::LG
    } else {
        space::XL
    }
}

/// Minimal inline navigation controls only when needed (phones or medium windows without the
/// persistent right panel). Desktop expanded layout renders no top bar at all — the sidebar toggle
/// lives directly in the rail itself.
fn chrome<H: Host>(t: &Theme, name: String, class: SizeClass) -> Option<El> {
    let agents = icon_button::<H>(
        t,
        "agents-toggle",
        &icons::AGENT,
        "Agents",
        true,
        Action::Dispatch(Intent::ToggleAgents),
    );
    if matches!(class, SizeClass::Compact) {
        return Some(
            row()
                .w_full()
                .h(size::HEADER)
                .center_y()
                .px(size::TOUCH_HEADER_INSET)
                .gap(space::XS)
                .child(icon_button::<H>(
                    t,
                    "back-to-rooms",
                    &icons::BACK,
                    "Rooms",
                    true,
                    Action::Dispatch(Intent::ShowRooms),
                ))
                .child(title(t, name))
                .child(el().grow(1.0))
                .child(agents),
        );
    }
    if !matches!(class, SizeClass::Medium) {
        return None;
    }
    Some(
        row()
            .w_full()
            .h(size::HEADER)
            .center_y()
            .px(space::MD)
            .gap(space::SM)
            .child(el().grow(1.0))
            .child(agents),
    )
}

fn empty_workspace<H: Host>(t: &Theme, class: SizeClass) -> El {
    let mut pane = col()
        .key("front-desk")
        .w_full()
        .min_w(0.0)
        .h_full()
        .min_h(0.0);
    if let Some(bar) = chrome::<H>(t, "Atelier".to_owned(), class) {
        pane = pane.child(bar);
    }
    pane = pane.child(
        col()
            .key("empty-workspace")
            .w_full()
            .min_w(0.0)
            .grow(1.0)
            .center()
            .gap(space::MD)
            .px(inset(class))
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
            )),
    );
    pane.grow(1.0).shrink().min_w(0.0).h_full().min_h(0.0)
}

fn thread_area<H: Host>(t: &Theme, model: &Model, class: SizeClass) -> El {
    let working = model
        .selected_room()
        .is_some_and(|room| room.status == RoomStatus::Working);
    let streaming = model.selected_streaming();
    let pad = inset(class);

    let (msg_count, last_user_key) = match model.selected_thread() {
        None | Some(Thread::Loading) => {
            let loading = col()
                .key("thread")
                .w_full()
                .px(pad)
                .py(space::XL)
                .scroll(ScrollSpec::stick_bottom())
                .child(body(t, "Loading…", Tone::Faint));
            return scroll_area(t, "thread-area", "thread", loading);
        }
        Some(Thread::Ready(messages)) if messages.is_empty() && streaming.is_none() && !working => {
            let empty = col()
                .key("thread")
                .w_full()
                .px(pad)
                .py(space::XL)
                .scroll(ScrollSpec::stick_bottom())
                .child(body(t, "No messages yet", Tone::Faint));
            return scroll_area(t, "thread-area", "thread", empty);
        }
        Some(Thread::Ready(messages)) => {
            let last_user = messages
                .iter()
                .enumerate()
                .rev()
                .find(|(_, m)| m.author == Author::You)
                .map(|(i, _)| format!("msg-{i}"));
            (messages.len(), last_user)
        }
    };

    let has_tail = streaming.is_some() || working;
    let total_rows = msg_count + usize::from(has_tail);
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
        msg_count,
        streaming.map_or(0usize, |s| s.body.len()),
        working,
        model.active_subagent_count(),
    );

    let row_theme = Rc::new(Theme::new(dark, class));
    let list = col()
        .key("thread-column")
        .w_full()
        .min_w(0.0)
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
                let count = match m.selected_thread() {
                    Some(Thread::Ready(msgs)) => msgs.len(),
                    _ => 0,
                };
                if index < count {
                    Cow::Owned(format!("msg-{index}"))
                } else if m.selected_streaming().is_some() {
                    Cow::Borrowed("msg-streaming")
                } else {
                    Cow::Borrowed("thread-thinking")
                }
            },
            move |host: &H, index: usize| {
                let m = host.model();
                let room_name = m
                    .selected_room()
                    .map_or("Atelier", |room| room.name.as_str());
                if let Some(Thread::Ready(messages)) = m.selected_thread()
                    && let Some(entry) = messages.get(index)
                {
                    let grouped = index > 0
                        && messages.get(index - 1).is_some_and(|prev| {
                            prev.author == entry.author
                                && entry.created_at.saturating_sub(prev.created_at) <= 300_000
                        });
                    let ts = format_time(entry.created_at);
                    let key = format!("msg-{index}");
                    return match entry.author {
                        Author::You => user_message(
                            &row_theme,
                            ChatMessage {
                                key,
                                author_name: m.display_name(),
                                timestamp: &ts,
                                body: entry.body.clone(),
                                grouped,
                                streaming: false,
                            },
                            host.user_avatar(),
                        ),
                        Author::FrontDesk => assistant_message(
                            &row_theme,
                            ChatMessage {
                                key,
                                author_name: room_name,
                                timestamp: &ts,
                                body: entry.body.clone(),
                                grouped,
                                streaming: false,
                            },
                            &icons::ROOM,
                        ),
                    };
                }
                if let Some(live) = m.selected_streaming() {
                    let grouped = matches!(
                        m.selected_thread(),
                        Some(Thread::Ready(msgs))
                            if msgs.last().is_some_and(|last| last.author == Author::FrontDesk)
                    );
                    return assistant_message(
                        &row_theme,
                        ChatMessage {
                            key: "msg-streaming".to_owned(),
                            author_name: room_name,
                            timestamp: "",
                            body: live.body.clone(),
                            grouped,
                            streaming: true,
                        },
                        &icons::ROOM,
                    );
                }
                let detail = match m.active_subagent_count() {
                    0 => "Thinking…".to_owned(),
                    1 => "Working with 1 helper…".to_owned(),
                    n => format!("Working with {n} helpers…"),
                };
                thinking_row(&row_theme, detail)
            },
        )
        .virtual_rows_version(version)
        .whole_rows();

    let mut scroller = col()
        .key("thread")
        .w_full()
        .min_w(0.0)
        .instant_changes()
        .scroll(ScrollSpec::stick_bottom())
        .scroll_anchor()
        .scroll_edge_fade(16.0)
        .child(list);
    if (working || streaming.is_some())
        && let Some(key) = last_user_key
    {
        scroller = scroller.stick_bottom_stop_at(key, 16.0);
    }

    scroll_area(t, "thread-area", "thread", scroller)
}

pub fn front_desk<H: Host>(t: &Theme, model: &Model, draft: &TextEdit, class: SizeClass) -> El {
    let Some(room) = model.selected_room() else {
        return empty_workspace::<H>(t, class);
    };
    let name = room.name.clone();
    let send = Action::Submit(Draft::Composer, Intent::Send);
    let input = bare_area::<H>(
        t,
        "composer",
        draft,
        "Message the Front Desk",
        Draft::Composer,
        Intent::Send,
    )
    .py(space::XS);
    let card = composer(
        t,
        row()
            .key("composer-card")
            .w_full()
            .min_w(0.0)
            .items_end()
            .gap(space::SM)
            .pl(space::LG)
            .pr(space::SM)
            .py(space::SM),
    )
    .child(input)
    .child(
        icon_button::<H>(t, "send", &icons::SEND, "Send", model.can_send(), send).ride_trailing(),
    );

    let mut pane = col()
        .key("front-desk")
        .w_full()
        .min_w(0.0)
        .h_full()
        .min_h(0.0);
    if let Some(bar) = chrome::<H>(t, name, class) {
        pane = pane.child(bar);
    }
    pane = pane.child(thread_area::<H>(t, model, class));
    pane.child(
        el().w_full()
            .min_w(0.0)
            .px(inset(class))
            .pb(space::LG)
            .child(card),
    )
    .grow(1.0)
    .shrink()
    .min_w(0.0)
    .h_full()
    .min_h(0.0)
}
