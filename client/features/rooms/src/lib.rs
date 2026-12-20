#![forbid(unsafe_code)]

mod context;

use std::borrow::Cow;
use std::rc::Rc;

use client_core::{Intent, Model, RoomStatus};
use rune::{El, GrowthSpec, Pixels, PointerEvent, PointerPress, ScrollSpec, Spring, Tx, col, el};
use ui::rail::{RoomRow, rail_brand, rail_footer, room_row};
use ui::{Action, Host, Theme, scroll_area, size, space};

fn preview(message: &client_core::Message) -> &str {
    message
        .room_proposal()
        .map_or(&message.body, |draft| &draft.name)
}

/// Virtualized room list with overlay scroll bar.
fn room_rows<H: Host>(t: &Theme, model: &Model, layer: &mut Vec<El>, compact: bool) -> El {
    context::active_room_menu::<H>(t, model, layer);
    context::delete_dialog::<H>(t, model, layer);

    let ordered = model.ordered_rooms();
    let count = ordered.len();
    let row_h = size::ROOM_ROW;
    let dark = t.dark();
    let size_class = t.size();

    let version: Vec<(String, String, bool, bool, bool, String)> = ordered
        .iter()
        .map(|room| {
            (
                room.id.as_str().to_owned(),
                room.name.clone(),
                room.pinned,
                room.status == RoomStatus::Working,
                model.unread.contains(&room.id),
                model
                    .last_message(&room.id)
                    .map_or_else(|| room.purpose.clone(), |m| preview(m).to_owned()),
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
                let preview = m
                    .last_message(&room.id)
                    .map_or(room.purpose.as_str(), preview);
                let secondary_id = room.id.clone();
                let hold_id = room.id.clone();
                room_row::<H>(
                    &row_theme,
                    RoomRow {
                        key: format!("room-{index}"),
                        name: &room.name,
                        seed: room.id.as_str(),
                        preview,
                        selected: m.selected.as_ref() == Some(&room.id),
                        unread: m.unread.contains(&room.id),
                        working: room.status == RoomStatus::Working,
                        unnamed: room.unnamed(),
                        compact,
                        action: Action::Dispatch(Intent::SelectRoom(room.id.clone())),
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
                )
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

/// The sidebar, flat on the window: wordmark and New room, the rooms, the user and Settings.
pub fn rail<H: Host>(t: &Theme, model: &Model, avatar: Option<&Pixels>, layer: &mut Vec<El>) -> El {
    let compact = !model.rail_open;
    col()
        .key("rail")
        .w_full()
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .px(space::XS)
        .child(rail_brand::<H>(t, compact))
        .child(room_rows::<H>(t, model, layer, compact))
        .child(rail_footer::<H>(t, model.display_name(), avatar, compact))
}

/// The phone's sidebar: the same rail at full width, revealed beside the pushed chat.
pub fn rooms_screen<H: Host>(
    t: &Theme,
    model: &Model,
    avatar: Option<&Pixels>,
    layer: &mut Vec<El>,
) -> El {
    col()
        .key("rooms-screen")
        .w_full()
        .h_full()
        .min_h(0.0)
        .px(space::SM)
        .child(rail_brand::<H>(t, false))
        .child(room_rows::<H>(t, model, layer, false))
        .child(rail_footer::<H>(t, model.display_name(), avatar, false))
}
