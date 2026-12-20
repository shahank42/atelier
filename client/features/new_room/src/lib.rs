#![forbid(unsafe_code)]

use client_core::{Intent, Model, NewRoom};
use rune::{El, TextEdit, col, row};
use ui::{
    Action, ButtonKind, DialogSpec, Draft, Host, Theme, button, dialog, error_line, space,
    text_area,
};

pub fn mount<H: Host>(t: &Theme, model: &Model, idea: &TextEdit, layer: &mut Vec<El>) {
    let (open, body) = match &model.new_room {
        NewRoom::Closed => (false, describe::<H>(t, idea, false, None)),
        NewRoom::Describing { error } => (true, describe::<H>(t, idea, false, error.as_deref())),
        NewRoom::Drafting | NewRoom::Saving => (true, describe::<H>(t, idea, true, None)),
    };
    let spec = DialogSpec {
        key: "new-room-dialog",
        title: "New room",
        description: "",
        open,
        close: Intent::CloseNewRoom,
    };
    dialog::<H>(t, spec, body, layer);
}

fn describe<H: Host>(t: &Theme, idea: &TextEdit, busy: bool, error: Option<&str>) -> El {
    let primary = button::<H>(
        t,
        "room-continue",
        if busy { "Thinking…" } else { "Continue" },
        ButtonKind::Primary,
        !busy && !idea.text.trim().is_empty(),
        Action::Dispatch(Intent::DescribeRoom(idea.text.clone())),
    )
    // Wide enough for "Thinking…" so the label swap keeps the button's size.
    .min_w(112.0);
    col()
        .key("new-room-describe")
        .w_full()
        .gap(space::LG)
        .child(
            text_area::<H>(
                t,
                "room-idea",
                idea,
                "What's this room for?",
                Draft::RoomIdea,
                Intent::DescribeRoom,
            )
            .w_full(),
        )
        .children(error.map(|text| error_line(t, text)))
        .child(row().w_full().justify_end().child(primary))
}
