#![forbid(unsafe_code)]

use client_core::{Appearance, CloudState, Intent, Model, SizeClass, ZOOM_LEVELS};
use rune::{El, col, row};
use ui::{
    Action, ButtonKind, Host, Theme, Tone, body, button, group, icon_button, icons, label, panel,
    panel_header, segmented, setting_row, space, title,
};

const APPEARANCE: &[(Appearance, &str)] = &[
    (Appearance::Light, "Light"),
    (Appearance::Dark, "Dark"),
    (Appearance::System, "System"),
];

/// One setting. Wide: name on the left, control on the right. Compact: name above, control below.
fn setting(t: &Theme, size: SizeClass, name: &str, detail: &str, control: El) -> El {
    if size != SizeClass::Compact {
        return setting_row(t, name, detail, control);
    }
    col()
        .w_full()
        .gap(space::SM)
        .child(
            col()
                .gap(2.0)
                .child(body(t, name, Tone::Strong))
                .child(body(t, detail, Tone::Faint)),
        )
        .child(control)
}

/// The settings page fills the space right of the rail on wide screens, and the whole screen on phones.
pub fn page<H: Host>(t: &Theme, model: &Model, size: SizeClass) -> El {
    let appearance = setting(
        t,
        size,
        "Appearance",
        "Light, dark, or follow this computer",
        segmented::<H, Appearance>(
            t,
            "appearance",
            APPEARANCE,
            model.appearance,
            Intent::SetAppearance,
        ),
    );
    let minus = icon_button::<H>(
        t,
        "zoom-out",
        &icons::MINUS,
        "Smaller",
        model.zoom > ZOOM_LEVELS[0],
        Action::Dispatch(Intent::Zoom(-1)),
    );
    let level = row().key("zoom-level").w(48.0).center().child(label(
        t,
        format!("{:.0}%", model.zoom * 100.0),
        Tone::Strong,
    ));
    let plus = icon_button::<H>(
        t,
        "zoom-in",
        &icons::PLUS,
        "Larger",
        model.zoom < ZOOM_LEVELS[ZOOM_LEVELS.len() - 1],
        Action::Dispatch(Intent::Zoom(1)),
    );
    let reset = button::<H>(
        t,
        "zoom-reset",
        "Reset",
        ButtonKind::Quiet,
        (model.zoom - 1.0).abs() > f32::EPSILON,
        Action::Dispatch(Intent::Zoom(0)),
    );
    let zoom = if size == SizeClass::Compact {
        // four equal touch cells across the card
        row().w_full().center_y().children(
            [minus, level, plus, reset].map(|cell| row().grow(1.0).justify_center().child(cell)),
        )
    } else {
        row()
            .gap(space::XS)
            .center_y()
            .child(minus)
            .child(level)
            .child(plus)
            .child(reset)
    };
    let zoom_row = setting(
        t,
        size,
        "Text and interface size",
        if size == SizeClass::Compact {
            "Make text and buttons bigger or smaller"
        } else {
            "Ctrl and + or − change it, Ctrl 0 resets"
        },
        zoom,
    );
    let compact = size == SizeClass::Compact;
    let mut rows = vec![appearance, zoom_row];
    // Without a cloud address there is no account to open.
    if model.cloud != CloudState::Unavailable {
        rows.push(setting(
            t,
            size,
            "Atelier Cloud",
            "Your other computers, from this one",
            button::<H>(
                t,
                "cloud-open",
                "Open",
                ButtonKind::Quiet,
                true,
                Action::Dispatch(Intent::OpenAccount),
            ),
        ));
    }
    let header = panel_header(
        t,
        row()
            .pl(if compact {
                ui::size::TOUCH_HEADER_INSET
            } else {
                space::SM
            })
            .pr(space::XL)
            .gap(if compact { space::XS } else { space::SM })
            .child(icon_button::<H>(
                t,
                "settings-back",
                &icons::BACK,
                "Back",
                true,
                Action::Dispatch(Intent::CloseSettings),
            ))
            .child(title(t, "Settings")),
    );
    let (inset, top) = if compact {
        (space::LG, space::LG)
    } else {
        (space::XL, space::XXL)
    };
    panel(
        t,
        col().h_full().grow(1.0).child(header).child(
            row().w_full().justify_center().child(
                col()
                    .w_full()
                    .max_w(640.0)
                    .px(inset)
                    .py(top)
                    .child(group(t, rows)),
            ),
        ),
    )
}
