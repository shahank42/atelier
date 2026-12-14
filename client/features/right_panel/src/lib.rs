#![forbid(unsafe_code)]

use client_core::{ConnectionState, Intent, Model, PanelTab, RoomStatus};
use rune::{El, col, row};
use ui::{
    Host, Status, Theme, Tone, body, card, label, panel, panel_header, segmented, space, status,
};

const TABS: &[(PanelTab, &str)] = &[
    (PanelTab::Status, "Status"),
    (PanelTab::SideThreads, "Side threads"),
];

fn status_tab(t: &Theme, model: &Model) -> El {
    let room = match model.selected_room().map(|room| room.status) {
        Some(RoomStatus::Ready) => status(t, Status::Ready),
        Some(RoomStatus::Working) => status(t, Status::Working),
        None => status(t, Status::Idle),
    };
    let connection = match &model.connection {
        ConnectionState::Online => col().child(status(t, Status::Connected)),
        ConnectionState::Connecting { attempt } => col()
            .gap(space::XS)
            .child(status(t, Status::Connecting))
            .child(label(t, format!("Attempt {attempt}"), Tone::Faint)),
        ConnectionState::Offline { reason } => col()
            .gap(space::XS)
            .child(status(t, Status::Offline))
            .child(body(t, reason.clone(), Tone::Muted)),
    };
    col()
        .w_full()
        .gap(space::SM)
        .child(card(t, "This room", room).key("room-status"))
        .child(card(t, "Connection", connection).key("connection"))
}

pub fn right_panel<H: Host>(t: &Theme, model: &Model) -> El {
    let content = match model.tab {
        PanelTab::Status => status_tab(t, model),
        PanelTab::SideThreads => {
            card(t, "Side threads", body(t, "None running", Tone::Muted)).key("side-threads")
        }
    };
    panel(
        t,
        col()
            .key("right-panel")
            .w(252.0)
            .h_full()
            .child(
                panel_header(t, row().padding(10.0)).child(segmented::<H, PanelTab>(
                    t,
                    "tabs",
                    TABS,
                    model.tab,
                    Intent::ShowTab,
                )),
            )
            .child(col().w_full().padding(space::MD).child(content)),
    )
}
