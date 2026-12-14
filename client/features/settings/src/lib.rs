#![forbid(unsafe_code)]

use client_core::{Appearance, Intent, Model};
use rune::{El, col, row};
use ui::{DialogSpec, Host, Theme, Tone, body, dialog, label, segmented, space};

const APPEARANCE: &[(Appearance, &str)] = &[
    (Appearance::Light, "Light"),
    (Appearance::Dark, "Dark"),
    (Appearance::System, "System"),
];

pub fn mount<H: Host>(t: &Theme, model: &Model, layer: &mut Vec<El>) {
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
    let spec = DialogSpec {
        key: "settings",
        title: "Settings",
        description: "Ctrl+, opens this anywhere",
        open: model.settings_open,
        close: Intent::CloseSettings,
    };
    dialog::<H>(t, spec, appearance, layer);
}
