#![forbid(unsafe_code)]

use client_core::Model;
use rune::{El, col, row};
use ui::{Host, Theme, Tone, glyph, icons, label, panel, panel_header, space};

pub fn right_panel<H: Host>(t: &Theme, _model: &Model) -> El {
    panel(
        t,
        col()
            .key("right-panel")
            .w_full()
            .h_full()
            .child(panel_header(
                t,
                row()
                    .padding(10.0)
                    .gap(space::SM)
                    .child(glyph(t, &icons::AGENT, 16.0, Tone::Muted))
                    .child(label(t, "Agents", Tone::Muted)),
            ))
            .child(col().w_full().padding(space::MD).child(label(
                t,
                "No agents running",
                Tone::Faint,
            ))),
    )
}
