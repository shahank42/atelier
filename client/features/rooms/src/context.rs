//! A room's right-click menu (Pin or Unpin, Delete) and the confirm dialog that guards Delete.

use client_core::{Intent, Model};
use rune::{El, col, el, row};
use ui::context::{Choice, context_menu};
use ui::{Action, ButtonKind, DialogSpec, Host, Theme, button, dialog, icons, space};

/// Mounts the open room context menu (if any) once into the overlay layer, compatible with a
/// virtualized room list.
pub fn active_room_menu<H: Host>(t: &Theme, model: &Model, layer: &mut Vec<El>) {
    let Some(menu) = &model.room_menu else {
        return;
    };
    let ordered = model.ordered_rooms();
    let Some((index, room)) = ordered
        .iter()
        .enumerate()
        .find(|(_, candidate)| candidate.id == menu.room)
    else {
        return;
    };
    let (pin_name, pin) = if room.pinned {
        ("Unpin", false)
    } else {
        ("Pin", true)
    };
    let choices = vec![
        Choice {
            key: format!("room-{index}-pin"),
            name: pin_name.to_owned(),
            icon: &icons::PIN,
            danger: false,
            intent: Intent::PinRoom(room.id.clone(), pin),
        },
        Choice {
            key: format!("room-{index}-delete"),
            name: "Delete".to_owned(),
            icon: &icons::TRASH,
            danger: true,
            intent: Intent::AskDeleteRoom(room.id.clone()),
        },
    ];
    let _ = context_menu::<H>(
        t,
        &format!("room-menu-{index}"),
        el(),
        Some((menu.x, menu.y)),
        choices,
        Intent::CloseRoomMenu,
        layer,
    );
}

/// The Delete confirmation. It names the room it will delete and is open while `confirm_delete` is set.
pub fn delete_dialog<H: Host>(t: &Theme, model: &Model, layer: &mut Vec<El>) {
    let target = model.confirm_delete.as_ref();
    let name = target
        .and_then(|id| model.rooms.iter().find(|room| &room.id == id))
        .map_or_else(|| "this room".to_owned(), |room| room.name.clone());
    let title = format!("Delete {name}?");
    let buttons = row()
        .w_full()
        .gap(space::SM)
        .justify_end()
        .child(button::<H>(
            t,
            "cancel-delete",
            "Cancel",
            ButtonKind::Quiet,
            true,
            Action::Dispatch(Intent::CancelDeleteRoom),
        ))
        .child(button::<H>(
            t,
            "confirm-delete",
            "Delete",
            ButtonKind::Danger,
            true,
            Action::Dispatch(Intent::ConfirmDeleteRoom),
        ));
    let spec = DialogSpec {
        key: "delete-room-dialog",
        title: &title,
        description: "Its messages are deleted too.",
        open: target.is_some(),
        close: Intent::CancelDeleteRoom,
    };
    dialog::<H>(t, spec, col().child(buttons), layer);
}
