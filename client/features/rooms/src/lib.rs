#![forbid(unsafe_code)]

mod context;

use client_core::{Intent, Model, Room, RoomStatus};
use rune::{El, PointerEvent, PointerPress, Tx, col, el, row};
use ui::icons;
use ui::{
    Action, Host, Theme, Tone, action_row, app_menu, body, glyph, icon_button, label, nav_row,
    rail_header, section, size, space, title, working_dot,
};

/// Row height on a phone: a 44 pt touch target.
const TOUCH_ROW: f32 = 44.0;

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

/// The room list. `touch` makes each row 44 pt tall for a phone.
fn room_rows<H: Host>(t: &Theme, model: &Model, layer: &mut Vec<El>, touch: bool) -> El {
    let mut rooms = col().key("rooms").gap(2.0);
    for (index, room) in model.ordered_rooms().into_iter().enumerate() {
        let selected = model.selected.as_ref() == Some(&room.id);
        let action = Action::Dispatch(Intent::SelectRoom(room.id.clone()));
        let secondary_id = room.id.clone();
        let hold_id = room.id.clone();
        let mut room_row = nav_row::<H>(
            t,
            format!("room-{index}"),
            &room.name,
            selected,
            trailing(t, room),
            action,
        )
        .on_secondary_press(move |host: &mut H, press: PointerPress, _: &mut Tx| {
            host.dispatch(Intent::OpenRoomMenu(secondary_id.clone(), press.x, press.y));
        })
        .on_long_press(move |host: &mut H, press: PointerEvent, _: &mut Tx| {
            host.dispatch(Intent::OpenRoomMenu(
                hold_id.clone(),
                press.window_x,
                press.window_y,
            ));
        });
        if touch {
            room_row = room_row.h(TOUCH_ROW);
        }
        rooms = rooms.child(
            context::room_menu::<H>(t, model, room, index, room_row.w_full(), layer).w_full(),
        );
    }
    context::delete_dialog::<H>(t, model, layer);
    rooms
}

fn needs_you(t: &Theme, touch: bool) -> El {
    row()
        .key("needs-you")
        .w_full()
        .h(if touch { TOUCH_ROW } else { size::ROW })
        .px(space::SM)
        .gap(space::SM)
        .center_y()
        .child(glyph(t, &icons::INBOX, 16.0, Tone::Muted))
        .child(body(t, "Needs You", Tone::Strong))
        .child(el().grow(1.0))
        .child(label(t, "0", Tone::Faint))
}

fn new_room<H: Host>(t: &Theme, touch: bool) -> El {
    let row = action_row::<H>(
        t,
        "new-room",
        &icons::PLUS,
        "New room",
        Action::Dispatch(Intent::OpenNewRoom),
    );
    if touch { row.h(TOUCH_ROW) } else { row }
}

pub fn rail<H: Host>(t: &Theme, model: &Model, layer: &mut Vec<El>) -> El {
    let rooms = room_rows::<H>(t, model, layer, false);

    // The menu and toggle buttons are 28 wide around a 16 icon: a 2 inset puts both icons on the
    // same edges as the row icons and counts below.
    let header = rail_header(row().key("rail-header").px(2.0).gap(space::XS))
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

    col()
        .key("rail")
        .w_full()
        .h_full()
        .px(space::SM)
        .pb(space::SM)
        .child(header)
        .child(needs_you(t, false).mt(space::XS))
        .child(
            row()
                .h(size::ROW)
                .px(space::SM)
                .mt(space::LG)
                .center_y()
                .child(section(t, "Rooms")),
        )
        .child(rooms.grow(1.0).shrink().min_h(0.0))
        .child(new_room::<H>(t, false))
}

/// The phone's Rooms screen: the rail's content at full width, with 44 pt rows and "New room" as
/// a full-width row at the foot.
pub fn rooms_screen<H: Host>(t: &Theme, model: &Model, layer: &mut Vec<El>) -> El {
    let rooms = room_rows::<H>(t, model, layer, true);

    let header = rail_header(
        row()
            .key("rooms-header")
            .px(size::TOUCH_HEADER_INSET)
            .gap(space::XS),
    )
    .child(app_menu::<H>(
        t,
        model.menu.as_deref(),
        model.menu_section.as_deref(),
        layer,
    ))
    .child(title(t, "Atelier"))
    .child(el().grow(1.0));

    let list = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .px(space::SM)
        .pb(space::SM)
        .child(needs_you(t, true).mt(space::XS))
        .child(
            row()
                .h(TOUCH_ROW)
                .px(space::SM)
                .mt(space::LG)
                .center_y()
                .child(section(t, "Rooms")),
        )
        .child(rooms.grow(1.0).shrink().min_h(0.0))
        .child(new_room::<H>(t, true));
    col()
        .key("rooms-screen")
        .w_full()
        .h_full()
        .child(header)
        .child(list)
}
