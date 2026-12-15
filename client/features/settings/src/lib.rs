#![forbid(unsafe_code)]

use client_core::{Appearance, Intent, Model, ZOOM_LEVELS};
use rune::{El, col, row};
use ui::{
    Action, ButtonKind, Host, Theme, Tone, body, button, icon_button, icon_text_button, icons,
    label, panel, segmented, space, title,
};

const APPEARANCE: &[(Appearance, &str)] = &[
    (Appearance::Light, "Light"),
    (Appearance::Dark, "Dark"),
    (Appearance::System, "System"),
];

/// The settings page fills the space right of the rail; it opens and closes without motion.
pub fn page<H: Host>(t: &Theme, model: &Model) -> El {
    let appearance = row()
        .w_full()
        .gap(space::LG)
        .justify_between()
        .center_y()
        .child(
            col()
                .gap(2.0)
                .child(body(t, "Appearance", Tone::Strong))
                .child(label(
                    t,
                    "Light, dark, or follow this computer",
                    Tone::Faint,
                )),
        )
        .child(segmented::<H, Appearance>(
            t,
            "appearance",
            APPEARANCE,
            model.appearance,
            Intent::SetAppearance,
        ));
    let size = row()
        .w_full()
        .gap(space::LG)
        .justify_between()
        .center_y()
        .child(
            col()
                .gap(2.0)
                .child(body(t, "Text and interface size", Tone::Strong))
                .child(label(
                    t,
                    "Ctrl and + or − change it, Ctrl 0 resets",
                    Tone::Faint,
                )),
        )
        .child(
            row()
                .gap(space::XS)
                .center_y()
                .child(icon_button::<H>(
                    t,
                    "zoom-out",
                    &icons::MINUS,
                    "Smaller",
                    model.zoom > ZOOM_LEVELS[0],
                    Action::Dispatch(Intent::Zoom(-1)),
                ))
                .child(row().key("zoom-level").w(48.0).center().child(label(
                    t,
                    format!("{:.0}%", model.zoom * 100.0),
                    Tone::Strong,
                )))
                .child(icon_button::<H>(
                    t,
                    "zoom-in",
                    &icons::PLUS,
                    "Larger",
                    model.zoom < ZOOM_LEVELS[ZOOM_LEVELS.len() - 1],
                    Action::Dispatch(Intent::Zoom(1)),
                ))
                .child(button::<H>(
                    t,
                    "zoom-reset",
                    "Reset",
                    ButtonKind::Quiet,
                    (model.zoom - 1.0).abs() > f32::EPSILON,
                    Action::Dispatch(Intent::Zoom(0)),
                )),
        );
    let content = col().w_full().gap(space::LG).child(appearance).child(size);
    let header = row()
        .w_full()
        .gap(space::MD)
        .center_y()
        .child(icon_text_button::<H>(
            t,
            "settings-back",
            &icons::BACK,
            "Back",
            ButtonKind::Quiet,
            true,
            Action::Dispatch(Intent::CloseSettings),
        ))
        .child(title(t, "Settings"));
    panel(
        t,
        col()
            .h_full()
            .grow(1.0)
            .padding(space::LG)
            .gap(space::XL)
            .child(header)
            .child(content),
    )
}
