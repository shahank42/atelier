#![forbid(unsafe_code)]

use client_core::Model;
use rune::{El, col, row};
use ui::{Host, Theme, Tone, body, glyph, icons, panel, panel_header, space};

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
                    .px(space::LG)
                    .gap(space::SM)
                    .child(glyph(t, &icons::AGENT, 16.0, Tone::Muted))
                    .child(body(t, "Agents", Tone::Strong)),
            ))
            .child(col().w_full().px(space::LG).py(space::LG).child(body(
                t,
                "No agents running",
                Tone::Faint,
            ))),
    )
}
