#![forbid(unsafe_code)]

use client_core::{Appearance, Intent, Model, ZOOM_LEVELS};
use rune::{El, col, row};
use ui::{
    Action, ButtonKind, Host, Theme, Tone, button, group, icon_button, icons, label, panel,
    panel_header, segmented, setting_row, space, title,
};

const APPEARANCE: &[(Appearance, &str)] = &[
    (Appearance::Light, "Light"),
    (Appearance::Dark, "Dark"),
    (Appearance::System, "System"),
];

/// The settings page fills the space right of the rail; it opens and closes without motion.
pub fn page<H: Host>(t: &Theme, model: &Model) -> El {
    let appearance = setting_row(
        t,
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
    let zoom = row()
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
        ));
    let size = setting_row(
        t,
        "Text and interface size",
        "Ctrl and + or − change it, Ctrl 0 resets",
        zoom,
    );
    let header = panel_header(
        t,
        row()
            .pl(space::SM)
            .pr(space::XL)
            .gap(space::SM)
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
    panel(
        t,
        col().h_full().grow(1.0).child(header).child(
            row().w_full().justify_center().child(
                col()
                    .w_full()
                    .max_w(640.0)
                    .px(space::XL)
                    .py(space::XXL)
                    .child(group(t, vec![appearance, size])),
            ),
        ),
    )
}
