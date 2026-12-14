#![forbid(unsafe_code)]

use client_core::{ConnectionState, Intent, Model, PanelTab, RoomStatus};
use rune::{El, col, el, row, text};
use ui::{Host, body, caption, color, font, pill, space};

fn tab<H: Host>(key: &str, label: &str, tab: PanelTab, active: PanelTab) -> El {
    let on = tab == active;
    el().key(key.to_owned())
        .px(space::MD)
        .py(6.0)
        .radius(space::RADIUS)
        .fill(if on { color::card() } else { color::rail() })
        .label(label.to_owned())
        .child(text(label.to_owned()).font(font::LABEL).color(if on {
            color::ink()
        } else {
            color::muted()
        }))
        .on_press(move |host: &mut H| {
            host.dispatch(Intent::ShowTab(tab));
        })
}

fn card(key: &str, title: &str) -> El {
    col()
        .key(key.to_owned())
        .w_full()
        .gap(space::SM)
        .padding(space::MD)
        .radius(space::RADIUS)
        .fill(color::card())
        .border(1.0, color::line())
        .child(caption(title.to_owned()))
}

fn status_tab(model: &Model) -> El {
    let room = match model.selected_room() {
        Some(room) => match room.status {
            RoomStatus::Ready => pill("Ready", color::calm()),
            RoomStatus::Working => pill("Working on it", color::accent()),
        },
        None => pill("No room selected", color::muted()),
    };
    let connection = match &model.connection {
        ConnectionState::Online => col().child(row().child(pill("Connected", color::calm()))),
        ConnectionState::Connecting { attempt } => col()
            .gap(space::XS)
            .child(row().child(pill("Connecting…", color::muted())))
            .child(caption(format!("Attempt {attempt}"))),
        ConnectionState::Offline { reason } => col()
            .gap(space::XS)
            .child(row().child(pill("Offline", color::alert())))
            .child(body(reason.clone(), color::muted())),
    };
    col()
        .w_full()
        .gap(space::MD)
        .child(card("room-status", "This room").child(row().child(room)))
        .child(card("connection", "Connection").child(connection.key("connection-state")))
}

pub fn right_panel<H: Host>(model: &Model) -> El {
    let content = match model.tab {
        PanelTab::Status => status_tab(model),
        PanelTab::SideThreads => {
            card("side-threads", "Side threads").child(caption("None running"))
        }
    };
    col()
        .key("right-panel")
        .w(272.0)
        .h_full()
        .padding(space::LG)
        .gap(space::LG)
        .fill(color::rail())
        .child(
            row()
                .gap(space::XS)
                .child(tab::<H>(
                    "tab-status",
                    "Status",
                    PanelTab::Status,
                    model.tab,
                ))
                .child(tab::<H>(
                    "tab-side-threads",
                    "Side threads",
                    PanelTab::SideThreads,
                    model.tab,
                )),
        )
        .child(content)
}
