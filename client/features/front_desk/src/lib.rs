#![forbid(unsafe_code)]

use client_core::{Author, Intent, Model, SizeClass, Thread};
use rune::{El, ScrollSpec, TextEdit, col, el, row};
use ui::{
    Action, Draft, Host, Theme, Tone, bare_area, body, bubble, composer, icon_button, icons, label,
    message, panel, panel_header, size, space, title,
};

/// Side inset of the thread and composer: the desktop inset, or a narrow margin on phones.
fn inset(class: SizeClass) -> f32 {
    if matches!(class, SizeClass::Compact) {
        space::LG
    } else {
        space::XL
    }
}

fn thread(t: &Theme, model: &Model, class: SizeClass) -> El {
    let mut thread = col()
        .key("thread-column")
        .w_full()
        .max_w(size::READABLE)
        .gap(space::MD)
        .px(inset(class))
        .py(space::XL);
    match model.selected_thread() {
        None | Some(Thread::Loading) => thread.child(body(t, "Loading…", Tone::Faint)),
        Some(Thread::Ready(messages)) if messages.is_empty() => {
            thread.child(body(t, "No messages yet", Tone::Faint))
        }
        Some(Thread::Ready(messages)) => {
            for (index, entry) in messages.iter().enumerate() {
                let key = format!("msg-{index}");
                let line = match entry.author {
                    Author::You => row().w_full().justify_end().child(bubble(
                        t,
                        el().key(key)
                            .max_w(460.0)
                            .child(message(t, entry.body.clone())),
                    )),
                    Author::FrontDesk => row().w_full().child(
                        el().key(key)
                            .max_w(520.0)
                            .child(message(t, entry.body.clone())),
                    ),
                };
                thread = thread.child(line);
            }
            thread
        }
    }
}

/// The room header. Phones get a back button and the Agents button; medium windows add the Agents button.
fn header<H: Host>(t: &Theme, model: &Model, name: String, class: SizeClass) -> El {
    let agents = icon_button::<H>(
        t,
        "agents-toggle",
        &icons::AGENT,
        "Agents",
        true,
        Action::Dispatch(Intent::ToggleAgents),
    );
    if matches!(class, SizeClass::Compact) {
        return row()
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
            .child(agents);
    }
    let mut head = row()
        .w_full()
        .max_w(size::READABLE)
        .center_y()
        .px(space::XL)
        .gap(space::SM);
    if !model.rail_open {
        head = head.child(icon_button::<H>(
            t,
            "rail-toggle",
            &icons::SIDEBAR,
            "Show sidebar",
            true,
            Action::Dispatch(Intent::ToggleRail),
        ));
    }
    head = head
        .child(title(t, name))
        .child(label(t, "Front Desk", Tone::Faint).ml(space::XS));
    if matches!(class, SizeClass::Medium) {
        head = head.child(el().grow(1.0)).child(agents);
    }
    // the same column as the thread, so the title lines up with the messages
    row().w_full().justify_center().center_y().child(head)
}

pub fn front_desk<H: Host>(t: &Theme, model: &Model, draft: &TextEdit, class: SizeClass) -> El {
    let name = model
        .selected_room()
        .map_or_else(|| "Front Desk".to_owned(), |room| room.name.clone());
    let send = Action::Submit(Draft::Composer, Intent::Send);
    let input = bare_area::<H>(
        t,
        "composer",
        draft,
        "Message the Front Desk",
        Draft::Composer,
        Intent::Send,
    )
    .grow(1.0);
    let card = composer(
        t,
        row()
            .key("composer-card")
            .w_full()
            .center_y()
            .gap(space::SM)
            .pl(space::LG)
            .pr(space::SM)
            .py(space::SM),
    )
    .child(input)
    .child(icon_button::<H>(
        t,
        "send",
        &icons::SEND,
        "Send",
        model.can_send(),
        send,
    ));

    let mut pane = col()
        .key("front-desk")
        .w_full()
        .h_full()
        .child(panel_header(t, header::<H>(t, model, name, class)))
        .child(
            row()
                .key("thread")
                .w_full()
                .justify_center()
                .scroll(ScrollSpec::stick_bottom())
                .grow(1.0)
                .shrink()
                .min_h(0.0)
                .child(thread(t, model, class)),
        );
    if let Some(notice) = &model.notice {
        pane = pane.child(
            el().key("notice")
                .px(inset(class))
                .pb(space::SM)
                .child(body(t, notice.clone(), Tone::Danger)),
        );
    }
    panel(
        t,
        pane.child(
            row()
                .w_full()
                .justify_center()
                .pb(space::LG)
                // the same width and inset as the thread, so the card lines up with the messages
                .child(
                    el().w_full()
                        .max_w(size::READABLE)
                        .px(inset(class))
                        .child(card),
                ),
        ),
    )
    .grow(1.0)
    .h_full()
}
