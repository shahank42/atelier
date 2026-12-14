#![forbid(unsafe_code)]

use client_core::{Author, Intent, Model, Thread};
use rune::{El, ScrollSpec, TextEdit, col, el, row};
use ui::{
    Action, ButtonKind, Draft, Host, Theme, Tone, bare_field, body, bubble, button, composer,
    label, message, panel, panel_header, space, title,
};

fn thread(t: &Theme, model: &Model) -> El {
    let mut thread = col()
        .key("thread")
        .w_full()
        .gap(10.0)
        .px(space::XL)
        .py(18.0);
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

pub fn front_desk<H: Host>(t: &Theme, model: &Model, draft: &TextEdit) -> El {
    let name = model
        .selected_room()
        .map_or_else(|| "Front Desk".to_owned(), |room| room.name.clone());
    let send = Action::Submit(Draft::Composer, Intent::Send);
    let input = bare_field::<H>(
        t,
        "composer",
        draft,
        "Message the Front Desk",
        Draft::Composer,
        Intent::Send,
    )
    .w_full();
    let card = composer(
        t,
        col()
            .key("composer-card")
            .w_full()
            .gap(space::MD)
            .pl(space::LG)
            .pr(10.0)
            .pt(14.0)
            .pb(10.0),
    )
    .child(input)
    .child(row().w_full().justify_end().child(button::<H>(
        t,
        "send",
        "Send",
        ButtonKind::Primary,
        model.can_send(),
        send,
    )));

    let mut pane = col()
        .key("front-desk")
        .w_full()
        .h_full()
        .child(
            panel_header(
                t,
                row()
                    .px(space::XL)
                    .pt(14.0)
                    .pb(space::MD)
                    .gap(10.0)
                    .center_y(),
            )
            .child(title(t, name))
            .child(label(t, "Front Desk", Tone::Faint)),
        )
        .child(
            thread(t, model)
                .scroll(ScrollSpec::stick_bottom())
                .grow(1.0)
                .shrink()
                .min_h(0.0),
        );
    if let Some(notice) = &model.notice {
        pane = pane.child(el().key("notice").px(space::XL).pb(space::SM).child(body(
            t,
            notice.clone(),
            Tone::Danger,
        )));
    }
    panel(t, pane.child(el().w_full().px(14.0).pb(14.0).child(card)))
        .grow(1.0)
        .h_full()
}
