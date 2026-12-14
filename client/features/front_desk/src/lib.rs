#![forbid(unsafe_code)]

use client_core::{Author, Intent, Model, Thread};
use rune::{El, ScrollSpec, TextEdit, col, el, row};
use ui::{Draft, Host, body, button, caption, color, field, font, heading, space};

pub fn front_desk<H: Host>(model: &Model, composer: &TextEdit) -> El {
    let title = model
        .selected_room()
        .map_or_else(|| "Front Desk".to_owned(), |room| room.name.clone());

    let mut thread = col()
        .key("thread")
        .w_full()
        .gap(space::SM)
        .padding(space::LG);
    match model.selected_thread() {
        None | Some(Thread::Loading) => thread = thread.child(caption("Loading…")),
        Some(Thread::Ready(messages)) if messages.is_empty() => {
            thread = thread.child(caption("No messages yet"))
        }
        Some(Thread::Ready(messages)) => {
            for (index, message) in messages.iter().enumerate() {
                let (fill, tint) = match message.author {
                    Author::You => (color::accent_soft(), color::ink()),
                    Author::FrontDesk => (color::card(), color::ink()),
                };
                let bubble = el()
                    .key(format!("msg-{index}"))
                    .max_w(520.0)
                    .px(space::MD)
                    .py(space::SM)
                    .radius(space::RADIUS)
                    .fill(fill)
                    .border(1.0, color::line())
                    .child(body(message.body.clone(), tint));
                let line = match message.author {
                    Author::You => row().w_full().justify_end().child(bubble),
                    Author::FrontDesk => row().w_full().child(bubble),
                };
                thread = thread.child(line);
            }
        }
    }

    let ready = model.can_send();
    let input = field(composer, font::BODY, "Message the Front Desk")
        .key("composer")
        .grow(1.0)
        .on_edit(|host: &mut H| host.draft(Draft::Composer))
        .on_submit(|host: &mut H, _| host.submit(Draft::Composer, Intent::Send));
    let send = button("Send", ready)
        .key("send")
        .label("Send")
        .on_press(|host: &mut H| host.submit(Draft::Composer, Intent::Send));

    let mut pane = col()
        .key("front-desk")
        .grow(1.0)
        .h_full()
        .fill(color::canvas())
        .child(
            col()
                .w_full()
                .px(space::XL)
                .pt(space::LG)
                .pb(space::SM)
                .gap(2.0)
                .child(heading(title))
                .child(caption("Front Desk")),
        )
        .child(
            thread
                .scroll(ScrollSpec::stick_bottom())
                .grow(1.0)
                .shrink()
                .min_h(0.0),
        );
    if let Some(notice) = &model.notice {
        pane = pane.child(
            el().key("notice")
                .px(space::XL)
                .child(body(notice.clone(), color::alert())),
        );
    }
    pane.child(
        row()
            .w_full()
            .gap(space::SM)
            .px(space::XL)
            .py(space::LG)
            .child(input)
            .child(send),
    )
}
