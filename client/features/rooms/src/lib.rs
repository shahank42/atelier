#![forbid(unsafe_code)]

use client_core::{Intent, Model, RoomStatus};
use rune::{El, TextEdit, col, el, row, text};
use ui::{Draft, Host, caption, color, field, font, heading, pill, space};

pub fn rail<H: Host>(model: &Model, new_room: &TextEdit) -> El {
    let mut rooms = col().key("rooms").gap(2.0);
    for (index, room) in model.rooms.iter().enumerate() {
        let id = room.id.clone();
        let selected = model.selected.as_ref() == Some(&room.id);
        let mut item = row()
            .key(format!("room-{index}"))
            .h(36.0)
            .px(space::MD)
            .gap(space::SM)
            .center_y()
            .radius(space::RADIUS)
            .label(room.name.clone())
            .child(
                text(room.name.clone())
                    .font(font::BODY)
                    .color(color::ink())
                    .grow(1.0)
                    .truncate(),
            )
            .on_press(move |host: &mut H| {
                host.dispatch(Intent::SelectRoom(id.clone()));
            });
        if selected {
            item = item.fill(color::card()).border(1.0, color::line());
        }
        if room.status == RoomStatus::Working {
            item = item.child(pill("Working", color::accent()));
        }
        rooms = rooms.child(item);
    }

    let create = field(new_room, font::BODY, "New room")
        .key("new-room")
        .on_edit(|host: &mut H| host.draft(Draft::NewRoom))
        .on_submit(|host: &mut H, _| host.submit(Draft::NewRoom, Intent::CreateRoom));

    col()
        .key("rail")
        .w(232.0)
        .h_full()
        .padding(space::LG)
        .gap(space::LG)
        .fill(color::rail())
        .child(heading("Atelier"))
        .child(
            col()
                .key("needs-you")
                .gap(space::SM)
                .padding(space::MD)
                .radius(space::RADIUS)
                .fill(color::card())
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .center_y()
                        .child(text("Needs You").font(font::LABEL).color(color::ink()))
                        .child(pill("0", color::muted())),
                ),
        )
        .child(caption("Rooms"))
        .child(rooms.grow(1.0).shrink().min_h(0.0))
        .child(el().w_full().child(create.w_full()))
}
