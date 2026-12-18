#![forbid(unsafe_code)]

use std::cell::Cell;

use client_core::{Decision, DecisionAction, Intent, Model, RightPanelTab, SubagentStatus};
use rune::{El, GesturePhase, ScrollSpec, Tx, WheelEvent, col, row};
use ui::{
    Action, ButtonKind, Host, SheetEdge, SheetSpec, Theme, Tone, body, button, icons, panel,
    panel_tabs, scroll_area, sheet, space, swipe_tabs, task_row,
};

const TABS: &[(RightPanelTab, &str, &rune::Icon)] = &[
    (RightPanelTab::Threads, "Agents", &icons::THREADS),
    (RightPanelTab::Widgets, "Widgets", &icons::WIDGETS),
];

pub fn right_panel<H: Host>(t: &Theme, model: &Model) -> El {
    panel(t, content::<H>(t, model))
        .w_full()
        .min_w(0.0)
        .min_h(0.0)
}

fn threads_tab<H: Host>(t: &Theme, model: &Model) -> El {
    use SubagentStatus::*;
    let room_key = format!(
        "agents-list-{}",
        model.selected.as_ref().map_or("none", |r| r.as_str())
    );
    let mut rows = col()
        .key(room_key)
        .w_full()
        .min_w(0.0)
        .px(space::MD)
        .py(space::SM)
        .gap(space::SM)
        .instant_changes()
        .motion(rune::Spring::NONE);
    let tasks = model.selected_subagents();
    if tasks.is_empty() {
        return rows.child(body(t, "No agents running", Tone::Faint));
    }
    let [attention, working, completed, history] = model.task_groups();
    for (heading, entries) in [
        (Some("Needs attention"), attention),
        (Some("Working"), working),
        (Some("Completed"), completed),
        (None, history),
    ] {
        if entries.is_empty() {
            continue;
        }
        if let Some(title) = heading {
            rows = rows.child(
                row()
                    .w_full()
                    .center_y()
                    .pt(space::SM)
                    .pb(space::XS)
                    .px(space::XS)
                    .child(ui::label(t, title, Tone::Muted).grow(1.0))
                    .child(ui::label(t, entries.len().to_string(), Tone::Faint)),
            );
        } else {
            rows = rows.child(button::<H>(
                t,
                "history",
                &format!(
                    "{} · {}",
                    if model.history_open {
                        "Hide history"
                    } else {
                        "History"
                    },
                    entries.len()
                ),
                ButtonKind::Quiet,
                true,
                Action::Dispatch(Intent::ToggleHistory),
            ));
            if !model.history_open {
                continue;
            }
        }
        let entries_share_summary =
            entries.len() > 1 && entries.iter().all(|a| a.summary == entries[0].summary);
        for a in entries {
            let selected = model.task_selected(&a.id);
            let header = task_row::<H>(
                t,
                a,
                selected,
                ui::TaskPlace::Panel {
                    show_status: heading.is_none() || !matches!(a.status, Working | Done),
                },
            );
            let detailed = !a.summary.is_empty()
                && a.summary != a.status.label()
                && (selected
                    || a.status == Blocked
                    || (a.status.attention() && !entries_share_summary));
            let mut body_col = col()
                .w_full()
                .min_w(0.0)
                .px(space::MD)
                .pb(space::MD)
                .gap(space::SM);
            let mut has_body = false;
            if detailed {
                has_body = true;
                body_col = body_col.child(
                    body(
                        t,
                        &a.summary,
                        if a.needs_approval() {
                            Tone::Strong
                        } else {
                            Tone::Muted
                        },
                    )
                    .w_full(),
                );
            }
            if selected && matches!(a.status, Failed | Done | Cancelled) {
                has_body = true;
                let dismissed = model.dismissed(a);
                body_col = body_col.child(row().child(button::<H>(
                    t,
                    &format!("dismiss-{}", a.id.as_str()),
                    if dismissed { "Restore" } else { "Dismiss" },
                    ButtonKind::Quiet,
                    true,
                    Action::Dispatch(Intent::SetDismissed(a.id.clone(), !dismissed)),
                )));
            }
            if selected && let Some(revision) = a.revision {
                let actions: &[_] = match a.status {
                    NeedsInput if a.needs_approval() => {
                        &[DecisionAction::Confirm, DecisionAction::Decline]
                    }
                    Working | Pending | Blocked => &[DecisionAction::Cancel],
                    _ => &[],
                };
                if !actions.is_empty() {
                    has_body = true;
                    let mut controls = row().w_full().gap(space::SM);
                    for &action in actions {
                        controls = controls.child(button::<H>(
                            t,
                            &format!("{}-{}", action.label(), a.id.as_str()),
                            action.label(),
                            if matches!(action, DecisionAction::Confirm) {
                                ButtonKind::Primary
                            } else {
                                ButtonKind::Quiet
                            },
                            model.can_send(),
                            Action::Dispatch(Intent::Decide(Decision {
                                task_id: a.id.clone(),
                                revision,
                                action,
                            })),
                        ));
                    }
                    body_col = body_col.child(controls);
                }
            }
            rows = rows.child(ui::panel_task::<H>(
                t,
                a,
                header,
                has_body.then_some(body_col),
                selected,
            ));
        }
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
const UNSEEN: &[(RightPanelTab, &str, &rune::Icon)] = &[
    (RightPanelTab::Threads, "Agents •", &icons::THREADS),
    TABS[1],
];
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
            if model.right_panel_tab == RightPanelTab::Widgets && model.unseen() {
                UNSEEN
            } else {
                TABS
            },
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
            .child(threads_tab::<H>(t, model)),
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
