#![forbid(unsafe_code)]

use client_core::{Intent, Model, NewRoom};
use rune::{El, TextEdit, col, row};
use ui::{
    Action, ButtonKind, DialogSpec, Draft, Host, Theme, button, card, chip, dialog, error_line,
    field, labelled_field, space,
};

const STARTERS: [&str; 4] = [
    "Plan a trip",
    "Keep track of the garden",
    "Sort out my finances",
    "Plan a birthday party",
];

pub fn mount<H: Host>(
    t: &Theme,
    model: &Model,
    idea: &TextEdit,
    name: &TextEdit,
    purpose: &TextEdit,
    layer: &mut Vec<El>,
) {
    let (open, body) = match &model.new_room {
        NewRoom::Closed => (false, describe::<H>(t, idea, false, None)),
        NewRoom::Describing { error } => (true, describe::<H>(t, idea, false, error.as_deref())),
        NewRoom::Drafting => (true, describe::<H>(t, idea, true, None)),
        NewRoom::Reviewing { error, .. } => {
            (true, review::<H>(t, name, purpose, false, error.as_deref()))
        }
        NewRoom::Saving { .. } => (true, review::<H>(t, name, purpose, true, None)),
    };
    let spec = DialogSpec {
        key: "new-room-dialog",
        title: "New room",
        description: "Nothing is saved until you press Keep",
        open,
        close: Intent::CloseNewRoom,
    };
    dialog::<H>(t, spec, body, layer);
}

fn describe<H: Host>(t: &Theme, idea: &TextEdit, drafting: bool, error: Option<&str>) -> El {
    let starters =
        row()
            .w_full()
            .gap(space::SM)
            .flex_wrap()
            .children(STARTERS.iter().enumerate().map(|(index, text)| {
                let text = *text;
                chip::<H>(
                    t,
                    &format!("starter-{index}"),
                    text,
                    Action::Fill(Draft::RoomIdea, text),
                )
            }));
    let primary = button::<H>(
        t,
        "room-continue",
        if drafting { "Thinking…" } else { "Continue" },
        ButtonKind::Primary,
        !drafting && !idea.text.trim().is_empty(),
        Action::Dispatch(Intent::DescribeRoom(idea.text.clone())),
    );
    col()
        .key("new-room-describe")
        .w_full()
        .gap(space::LG)
        .child(
            field::<H>(
                t,
                "room-idea",
                idea,
                "What's this room for?",
                Draft::RoomIdea,
                Intent::DescribeRoom,
            )
            .w_full(),
        )
        .child(starters)
        .children(error.map(|text| error_line(t, text)))
        .child(row().w_full().justify_end().child(primary))
}

fn review<H: Host>(
    t: &Theme,
    name: &TextEdit,
    purpose: &TextEdit,
    saving: bool,
    error: Option<&str>,
) -> El {
    let fields = col()
        .w_full()
        .gap(space::MD)
        .child(labelled_field::<H>(t, "room-name", "Name", name, "", Draft::RoomName).w_full())
        .child(
            labelled_field::<H>(
                t,
                "room-purpose",
                "What it's for",
                purpose,
                "",
                Draft::RoomPurpose,
            )
            .w_full(),
        );
    let back = button::<H>(
        t,
        "room-back",
        "Back",
        ButtonKind::Quiet,
        !saving,
        Action::Dispatch(Intent::BackToDescribe),
    );
    let keep = button::<H>(
        t,
        "room-keep",
        if saving {
            "Saving…"
        } else {
            "Keep this room"
        },
        ButtonKind::Primary,
        !saving && !name.text.trim().is_empty(),
        Action::KeepRoom,
    );
    col()
        .key("new-room-review")
        .w_full()
        .gap(space::LG)
        .child(card(t, "Draft", fields))
        .children(error.map(|text| error_line(t, text)))
        .child(
            row()
                .w_full()
                .gap(space::SM)
                .justify_end()
                .child(back)
                .child(keep),
        )
}
