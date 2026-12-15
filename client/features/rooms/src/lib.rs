#![forbid(unsafe_code)]

mod context;

use client_core::{Intent, Model, Room, RoomStatus};
use rune::{El, PointerPress, Tx, col, el, row};
use ui::icons;
use ui::{
    Action, ButtonKind, Host, Theme, Tone, app_menu, body, glyph, icon_button, icon_text_button,
    label, nav_row, section, space, title, working_dot,
};

/// A pin glyph for a pinned room and the working dot, after its name.
fn trailing(t: &Theme, room: &Room) -> Option<El> {
    let pin = room
        .pinned
        .then(|| glyph(t, &icons::PIN, 14.0, Tone::Muted));
    let working = (room.status == RoomStatus::Working).then(|| working_dot(t));
    (pin.is_some() || working.is_some()).then(|| {
        row()
            .gap(space::XS)
            .center_y()
            .children(pin)
            .children(working)
    })
}

pub fn rail<H: Host>(t: &Theme, model: &Model, layer: &mut Vec<El>) -> El {
    let mut rooms = col().key("rooms").gap(2.0);
    for (index, room) in model.ordered_rooms().into_iter().enumerate() {
        let selected = model.selected.as_ref() == Some(&room.id);
        let action = Action::Dispatch(Intent::SelectRoom(room.id.clone()));
        let id = room.id.clone();
        let room_row = nav_row::<H>(
            t,
            format!("room-{index}"),
            &room.name,
            selected,
            trailing(t, room),
            action,
        )
        .on_secondary_press(move |host: &mut H, press: PointerPress, _: &mut Tx| {
            host.dispatch(Intent::OpenRoomMenu(id.clone(), press.x, press.y));
        });
        rooms = rooms.child(
            context::room_menu::<H>(t, model, room, index, room_row.w_full(), layer).w_full(),
        );
    }
    context::delete_dialog::<H>(t, model, layer);

    let header = row()
        .key("rail-header")
        .w_full()
        .px(10.0)
        .pb(space::XS)
        .gap(space::SM)
        .center_y()
        .child(app_menu::<H>(
            t,
            model.menu.as_deref(),
            model.menu_section.as_deref(),
            layer,
        ))
        .child(title(t, "Atelier"))
        .child(el().grow(1.0))
        .child(icon_button::<H>(
            t,
            "rail-toggle",
            &icons::SIDEBAR,
            "Hide sidebar",
            true,
            Action::Dispatch(Intent::ToggleRail),
        ));
    let needs_you = row()
        .key("needs-you")
        .w_full()
        .h(32.0)
        .px(10.0)
        .gap(space::SM)
        .center_y()
        .child(glyph(t, &icons::INBOX, 16.0, Tone::Muted))
        .child(body(t, "Needs You", Tone::Strong))
        .child(el().grow(1.0))
        .child(label(t, "0", Tone::Faint));

    col()
        .key("rail")
        .w_full()
        .h_full()
        .px(10.0)
        .py(14.0)
        .gap(space::SM)
        .child(header)
        .child(needs_you)
        .child(row().px(10.0).pt(space::SM).child(section(t, "Rooms")))
        .child(rooms.grow(1.0).shrink().min_h(0.0))
        .child(
            icon_text_button::<H>(
                t,
                "new-room",
                &icons::PLUS,
                "New room",
                ButtonKind::Quiet,
                true,
                Action::Dispatch(Intent::OpenNewRoom),
            )
            .w_full(),
        )
}
