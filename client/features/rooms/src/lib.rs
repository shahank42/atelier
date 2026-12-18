#![forbid(unsafe_code)]

mod context;

use std::borrow::Cow;
use std::rc::Rc;

use client_core::{Intent, Model, Room, RoomStatus};
use rune::{El, GrowthSpec, PointerEvent, PointerPress, ScrollSpec, Spring, Tx, col, el, row};
use ui::icons;
use ui::{
    Action, Host, NavRow, Theme, Tone, action_row, glyph, icon_button, nav_row, rail_divider,
    rail_header, scroll_area, section, size, space, title, working_dot,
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

/// Virtualized room list with overlay scroll bar.
fn room_rows<H: Host>(
    t: &Theme,
    model: &Model,
    layer: &mut Vec<El>,
    touch: bool,
    compact: bool,
) -> El {
    context::active_room_menu::<H>(t, model, layer);
    context::delete_dialog::<H>(t, model, layer);

    let ordered = model.ordered_rooms();
    let count = ordered.len();
    let row_h = if touch { TOUCH_ROW } else { size::ROW };
    let dark = t.dark();
    let size_class = t.size();

    let version: Vec<(String, String, bool, bool)> = ordered
        .iter()
        .map(|room| {
            (
                room.id.as_str().to_owned(),
                room.name.clone(),
                room.pinned,
                room.status == RoomStatus::Working,
            )
        })
        .collect();
    let cache_key = (
        dark,
        size_class as u8,
        compact,
        model.selected.clone(),
        version,
    );

    let row_theme = Rc::new(Theme::new(dark, size_class));
    let list = col()
        .key(if ordered.first().is_some_and(|r| r.pinned) {
            "rooms-pinned"
        } else {
            "rooms"
        })
        .w_full()
        .min_w(0.0)
        .gap(2.0)
        .instant_changes()
        .instant_entrances()
        .growth(GrowthSpec {
            spring: Spring::NONE,
            ..GrowthSpec::default()
        })
        .virtual_rows::<H>(
            count,
            row_h + 2.0,
            move |_host: &H, index: usize| -> Cow<'_, str> { Cow::Owned(format!("room-{index}")) },
            move |host: &H, index: usize| {
                let m = host.model();
                let ordered = m.ordered_rooms();
                let Some(room) = ordered.get(index) else {
                    return el().h(row_h);
                };
                let selected = m.selected.as_ref() == Some(&room.id);
                let action = Action::Dispatch(Intent::SelectRoom(room.id.clone()));
                let secondary_id = room.id.clone();
                let hold_id = room.id.clone();
                let mut room_row = nav_row::<H>(
                    &row_theme,
                    NavRow {
                        key: format!("room-{index}"),
                        icon: Some(&icons::ROOM),
                        name: &room.name,
                        selected,
                        compact,
                        trailing: trailing(&row_theme, room),
                        action,
                    },
                )
                .on_secondary_press(move |host: &mut H, press: PointerPress, _: &mut Tx| {
                    host.dispatch(Intent::OpenRoomMenu(secondary_id.clone(), press.x, press.y));
                })
                .on_long_press(
                    move |host: &mut H, press: PointerEvent, _: &mut Tx| {
                        host.dispatch(Intent::OpenRoomMenu(
                            hold_id.clone(),
                            press.window_x,
                            press.window_y,
                        ));
                    },
                );
                if touch {
                    room_row = room_row.h(TOUCH_ROW);
                }
                room_row
            },
        )
        .virtual_rows_version(cache_key)
        .whole_rows();

    let scroller = col()
        .key("rooms-scroll")
        .w_full()
        .min_w(0.0)
        .scroll(ScrollSpec::default())
        .child(list);

    scroll_area(t, "rooms-area", "rooms-scroll", scroller)
}

fn new_room<H: Host>(t: &Theme, touch: bool, compact: bool) -> El {
    let row = action_row::<H>(
        t,
        "new-room",
        &icons::PLUS,
        "New room",
        compact,
        Action::Dispatch(Intent::OpenNewRoom),
    );
    if touch { row.h(TOUCH_ROW) } else { row }
}

fn settings_button<H: Host>(t: &Theme, touch: bool, compact: bool) -> El {
    let row = action_row::<H>(
        t,
        "open-settings",
        &icons::SETTINGS,
        "Settings",
        compact,
        Action::Dispatch(Intent::OpenSettings),
    );
    if touch { row.h(TOUCH_ROW) } else { row }
}

pub fn rail<H: Host>(t: &Theme, model: &Model, layer: &mut Vec<El>) -> El {
    let compact = !model.rail_open;
    let rooms = room_rows::<H>(t, model, layer, false, compact);

    let logo_toggle = icon_button::<H>(
        t,
        "rail-toggle",
        &icons::LOGO,
        if compact {
            "Expand sidebar"
        } else {
            "Collapse sidebar"
        },
        true,
        Action::Dispatch(Intent::ToggleRail),
    );
    let mut header = rail_header(
        row()
            .key("rail-header")
            .min_w(0.0)
            .pl(space::XS)
            .pr(if compact { space::XS } else { space::SM }),
    )
    .child(logo_toggle);
    if !compact {
        header = header
            .gap(2.0)
            .child(title(t, "Atelier").pt(1.0).grow(1.0).shrink().min_w(0.0));
    }

    let rooms_heading = if compact {
        row()
            .w_full()
            .min_w(0.0)
            .h(size::ROW)
            .mt(space::MD)
            .center()
            .child(rail_divider(t))
    } else {
        row()
            .w_full()
            .min_w(0.0)
            .h(size::ROW)
            .pl(10.0)
            .pr(space::SM)
            .mt(space::MD)
            .center_y()
            .child(section(t, "Rooms"))
    };

    col()
        .key("rail")
        .w_full()
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .px(space::SM)
        .pb(space::SM)
        .child(header)
        .child(new_room::<H>(t, false, compact).mt(space::XS))
        .child(rooms_heading)
        .child(rooms)
        .child(
            col()
                .w_full()
                .min_w(0.0)
                .pt(space::XS)
                .child(settings_button::<H>(t, false, compact)),
        )
}

/// The phone's Rooms screen: the rail's content at full width, with 44 pt rows, New room at the
/// top and Settings at the foot.
pub fn rooms_screen<H: Host>(t: &Theme, model: &Model, layer: &mut Vec<El>) -> El {
    let rooms = room_rows::<H>(t, model, layer, true, false);

    let header = rail_header(row().key("rooms-header").px(space::LG).gap(space::XS))
        .child(title(t, "Atelier"))
        .child(el().grow(1.0));

    let list = col()
        .w_full()
        .min_w(0.0)
        .grow(1.0)
        .min_h(0.0)
        .px(space::SM)
        .pb(space::SM)
        .child(new_room::<H>(t, true, false).mt(space::XS))
        .child(
            row()
                .h(TOUCH_ROW)
                .pl(10.0)
                .pr(space::SM)
                .mt(space::MD)
                .center_y()
                .child(section(t, "Rooms")),
        )
        .child(rooms)
        .child(
            col()
                .w_full()
                .min_w(0.0)
                .pt(space::XS)
                .child(settings_button::<H>(t, true, false)),
        );
    col()
        .key("rooms-screen")
        .w_full()
        .h_full()
        .min_h(0.0)
        .child(header)
        .child(list)
}
