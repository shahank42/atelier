#![forbid(unsafe_code)]

use std::cell::Cell;

use client_core::{Intent, Model, RightPanelTab, Subagent, SubagentStatus};
use rune::{El, GesturePhase, ScrollSpec, Tx, WheelEvent, col};
use ui::{
    Host, SheetEdge, SheetSpec, Status, Theme, Tone, body, icons, panel, panel_tabs, scroll_area,
    sheet, space, subagent_row, swipe_tabs,
};

const TABS: &[(RightPanelTab, &str, &rune::Icon)] = &[
    (RightPanelTab::Threads, "Threads", &icons::THREADS),
    (RightPanelTab::Widgets, "Widgets", &icons::WIDGETS),
];

pub fn right_panel<H: Host>(t: &Theme, model: &Model) -> El {
    panel(t, content::<H>(t, model))
        .w_full()
        .min_w(0.0)
        .min_h(0.0)
}

fn subagent_status(status: SubagentStatus) -> Status {
    match status {
        SubagentStatus::Working => Status::Working,
        SubagentStatus::Done => Status::Done,
        SubagentStatus::Failed => Status::Failed,
    }
}

/// Active subagents first, then completed/failed, newest first within each group.
fn ordered_subagents(subagents: &[Subagent]) -> Vec<&Subagent> {
    let mut items: Vec<&Subagent> = subagents.iter().collect();
    items.sort_by_key(|subagent| {
        (
            subagent.status != SubagentStatus::Working,
            std::cmp::Reverse(subagent.updated_at),
        )
    });
    items
}

fn threads_tab(t: &Theme, model: &Model) -> El {
    let subagents = ordered_subagents(model.selected_subagents());
    if subagents.is_empty() {
        return col()
            .w_full()
            .min_w(0.0)
            .px(space::MD)
            .py(space::MD)
            .child(body(t, "No agents running", Tone::Faint));
    }
    let mut rows = col()
        .w_full()
        .min_w(0.0)
        .px(space::SM)
        .py(space::SM)
        .gap(2.0);
    for (index, subagent) in subagents.into_iter().enumerate() {
        rows = rows.child(subagent_row(
            t,
            format!("subagent-{index}"),
            &subagent.name,
            subagent_status(subagent.status),
        ));
    }
    rows
}

fn widgets_tab(t: &Theme) -> El {
    col()
        .w_full()
        .min_w(0.0)
        .px(space::MD)
        .py(space::MD)
        .child(body(t, "No widgets yet", Tone::Faint))
}

/// Right panel with Threads (subagents) and Widgets tabs, switchable by clicking or by two-finger
/// horizontal touchpad swipe.
fn content<H: Host>(t: &Theme, model: &Model) -> El {
    let tabs = col()
        .w_full()
        .min_w(0.0)
        .px(space::SM)
        .pt(space::SM)
        .pb(space::XS)
        .child(panel_tabs::<H, RightPanelTab>(
            t,
            "right-panel-tabs",
            TABS,
            model.right_panel_tab,
            Intent::SetRightPanelTab,
        ));

    let threads_scroller = scroll_area(
        t,
        "right-panel-threads-area",
        "right-panel-threads-scroll",
        col()
            .key("right-panel-threads-scroll")
            .w_full()
            .min_w(0.0)
            .scroll(ScrollSpec::default())
            .child(threads_tab(t, model)),
    );
    let widgets_scroller = scroll_area(
        t,
        "right-panel-widgets-area",
        "right-panel-widgets-scroll",
        col()
            .key("right-panel-widgets-scroll")
            .w_full()
            .min_w(0.0)
            .scroll(ScrollSpec::default())
            .child(widgets_tab(t)),
    );
    let active_index = usize::from(model.right_panel_tab == RightPanelTab::Widgets);

    let accum_dx = Cell::new(0.0_f32);
    let triggered = Cell::new(false);

    col()
        .key("right-panel")
        .w_full()
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .on_wheel::<H>(move |host: &mut H, ev: WheelEvent, _tx: &mut Tx| {
            if matches!(ev.phase, GesturePhase::Began) {
                accum_dx.set(0.0);
                triggered.set(false);
            }
            if ev.dx.abs() > ev.dy.abs() * 1.25 {
                let next = accum_dx.get() + ev.dx;
                accum_dx.set(next);
                if !triggered.get() && next.abs() >= 28.0 {
                    triggered.set(true);
                    let target = if next < 0.0 {
                        RightPanelTab::Widgets
                    } else {
                        RightPanelTab::Threads
                    };
                    host.dispatch(Intent::SetRightPanelTab(target));
                }
                if matches!(ev.phase, GesturePhase::Ended) {
                    accum_dx.set(0.0);
                    triggered.set(false);
                }
                return true;
            }
            if matches!(ev.phase, GesturePhase::Ended) {
                accum_dx.set(0.0);
                triggered.set(false);
            }
            false
        })
        .child(tabs)
        .child(swipe_tabs(
            "right-panel-swipe",
            active_index,
            threads_scroller,
            widgets_scroller,
        ))
}

/// The right panel as a sheet, for windows without room for it beside the room: a right-side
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
        height: t.touch().then_some(420.0),
    };
    sheet::<H>(t, spec, content::<H>(t, model), layer);
}
