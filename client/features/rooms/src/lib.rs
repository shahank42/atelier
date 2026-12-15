#![forbid(unsafe_code)]

use client_core::{Intent, Model, RoomStatus};
use rune::{El, col, row};
use ui::{
    Action, ButtonKind, Host, Theme, app_menu, button, count_row, nav_row, panel, section, space,
    title, working_dot,
};

pub fn rail<H: Host>(t: &Theme, model: &Model, layer: &mut Vec<El>) -> El {
    let mut rooms = col().key("rooms").gap(2.0);
    for (index, room) in model.rooms.iter().enumerate() {
        let selected = model.selected.as_ref() == Some(&room.id);
        let trailing = (room.status == RoomStatus::Working).then(|| working_dot(t));
        let action = Action::Dispatch(Intent::SelectRoom(room.id.clone()));
        rooms = rooms.child(nav_row::<H>(
            t,
            format!("room-{index}"),
            &room.name,
            selected,
            trailing,
            action,
        ));
    }

    panel(
        t,
        col()
            .key("rail")
            .w(212.0)
            .h_full()
            .px(10.0)
            .py(14.0)
            .gap(space::SM)
            .child(
                row()
                    .px(10.0)
                    .pb(space::XS)
                    .w_full()
                    .justify_between()
                    .center_y()
                    .child(title(t, "Atelier"))
                    .child(app_menu::<H>(
                        t,
                        model.menu.as_deref(),
                        model.menu_section.as_deref(),
                        layer,
                    )),
            )
            .child(count_row(t, "needs-you", "Needs You", 0))
            .child(row().px(10.0).pt(space::SM).child(section(t, "Rooms")))
            .child(rooms.grow(1.0).shrink().min_h(0.0))
            .child(
                button::<H>(
                    t,
                    "new-room",
                    "New room",
                    ButtonKind::Quiet,
                    true,
                    Action::Dispatch(Intent::OpenNewRoom),
                )
                .w_full(),
            ),
    )
}
