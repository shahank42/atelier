#![forbid(unsafe_code)]

use client_core::{Intent, Model};
use rune::{El, col, row};
use ui::{
    Host, SheetEdge, SheetSpec, Theme, Tone, body, glyph, icons, panel, panel_header, sheet, space,
};

pub fn right_panel<H: Host>(t: &Theme, model: &Model) -> El {
    panel(t, agents(t, model))
}

/// The Agents content: its header and list, without the panel around it.
fn agents(t: &Theme, _model: &Model) -> El {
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
        )))
}

/// The Agents panel as a sheet, for windows without room for it beside the room: a right-side
/// sheet in a medium window, a bottom sheet on a phone. Callers show it only when the window is not
/// expanded; the desktop layout puts `right_panel` in a column instead.
pub fn right_panel_sheet<H: Host>(t: &Theme, model: &Model, layer: &mut Vec<El>) {
    let edge = if t.touch() {
        SheetEdge::Bottom
    } else {
        SheetEdge::Right
    };
    let spec = SheetSpec {
        key: "agents-sheet",
        title: "",
        description: "",
        open: model.agents_open,
        close: Intent::ToggleAgents,
        edge,
        height: None,
    };
    sheet::<H>(t, spec, agents(t, model), layer);
}
