#![forbid(unsafe_code)]

use std::cell::Cell;

use client_core::{
    Decision, DecisionAction, Detent, Intent, Model, RightPanelTab, Subagent, TaskGroup,
};
use rune::{El, GesturePhase, ScrollSpec, Tx, WheelEvent, col};
use ui::inbox::{InboxRow, empty_state, group_header, inbox_row, recessed_group};
use ui::rail::Signal;
use ui::{
    Action, ButtonKind, Host, SheetEdge, SheetSpec, Theme, button, icons, panel, panel_tabs,
    scroll_area, sheet, space, swipe_tabs,
};

const TABS: &[(RightPanelTab, &str, &rune::Icon)] = &[
    (RightPanelTab::Threads, "Agents", &icons::THREADS),
    (RightPanelTab::Widgets, "Widgets", &icons::WIDGETS),
];

pub fn right_panel<H: Host>(t: &Theme, model: &Model) -> El {
    panel(t, content::<H>(t, model, false))
        .w_full()
        .min_w(0.0)
        .min_h(0.0)
}

fn time_ago(now: i64, then: i64) -> String {
    let mins = (now - then).max(0) / 60_000;
    match mins {
        0 => "now".to_owned(),
        1..=59 => format!("{mins}m"),
        60..=1439 => format!("{}h", mins / 60),
        _ => format!("{}d", mins / 1440),
    }
}

/// Confirm / Decline for a question the agent is waiting on; Cancel for work in progress.
fn decisions<H: Host>(t: &Theme, model: &Model, a: &Subagent) -> Vec<El> {
    use client_core::SubagentStatus::*;
    let Some(revision) = a.revision else {
        return Vec::new();
    };
    let actions: &[DecisionAction] = match a.status {
        NeedsInput if a.needs_approval() => &[DecisionAction::Confirm, DecisionAction::Decline],
        _ => &[],
    };
    actions
        .iter()
        .map(|&action| {
            button::<H>(
                t,
                &format!("{}-{}", action.label(), a.id.as_str()),
                action.label(),
                if action == DecisionAction::Confirm {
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
            )
        })
        .collect()
}

/// Stops running work, through the same decision the old thread screen's Cancel sent.
fn cancel<H: Host>(t: &Theme, model: &Model, a: &Subagent) -> Option<El> {
    use client_core::SubagentStatus::*;
    let revision = a.revision?;
    if !matches!(a.status, Working | Pending | Blocked) {
        return None;
    }
    Some(ui::icon_button::<H>(
        t,
        &format!("Cancel-{}", a.id.as_str()),
        &icons::CLOSE,
        "Cancel",
        model.can_send(),
        Action::Dispatch(Intent::Decide(Decision {
            task_id: a.id.clone(),
            revision,
            action: DecisionAction::Cancel,
        })),
    ))
}

fn agent_row<H: Host>(t: &Theme, model: &Model, a: &Subagent, now: i64) -> El {
    let signal = Signal::of(a.status);
    let detail = match signal {
        Signal::Failed => "Couldn't finish",
        // The Working group and the spinner already say it.
        Signal::Working => "",
        // Anything the user needs to read comes from the room, not here.
        _ => a.status.label(),
    };
    inbox_row::<H>(
        t,
        InboxRow {
            key: format!("subagent-{}", a.id.as_str()),
            title: &a.name,
            detail,
            time: &time_ago(now, a.updated_at),
            signal,
            selected: model.target().is_some_and(|x| x.id == a.id),
            action: Action::Dispatch(Intent::TargetTask(a.id.clone())),
            report: model
                .report(&a.id)
                .map(|m| format!("msg-{}", m.id.as_str())),
            actions: decisions::<H>(t, model, a),
            trailing: cancel::<H>(t, model, a),
        },
    )
}

/// The inbox: what needs the user on top, the Working and Settled groups recessed at the foot.
/// `folded` draws both groups closed (the phone drawer's first detent).
fn threads_tab<H: Host>(t: &Theme, model: &Model, folded: bool) -> El {
    let room_key = format!(
        "agents-list-{}",
        model.selected.as_ref().map_or("none", |r| r.as_str())
    );
    let pane = col()
        .key(room_key)
        .w_full()
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .instant_changes()
        .motion(rune::Spring::NONE);
    if model.selected_subagents().is_empty() {
        return pane.child(empty_state(
            t,
            "agents-empty",
            "Nothing yet",
            "Ask this room for something and its agents show up here.",
        ));
    }
    let [needs, working, settled] = model.inbox();
    let now = model
        .selected_subagents()
        .iter()
        .map(|a| a.updated_at)
        .max()
        .unwrap_or_default();
    let top = col()
        .key("agents-needs-you")
        .w_full()
        .min_w(0.0)
        .px(space::SM)
        .gap(2.0)
        .scroll(ScrollSpec::default())
        .children(needs.iter().map(|a| agent_row::<H>(t, model, a, now)));
    let mut groups = Vec::new();
    for (group, name, entries, open) in [
        (TaskGroup::Working, "Working", working, model.groups_open[0]),
        (TaskGroup::Settled, "Settled", settled, model.groups_open[1]),
    ] {
        if entries.is_empty() {
            continue;
        }
        let open = open && !folded;
        groups.push(group_header::<H>(
            t,
            &format!("group-{}", name.to_lowercase()),
            name,
            entries.len(),
            open,
            Intent::ToggleGroup(group),
        ));
        // Rows stay mounted when closed: the wrapper's height springs to 0 under a clip, rows
        // stay anchored at the top, and the header below rides the same spring.
        let mut rows = col()
            .key(format!("group-rows-{}", name.to_lowercase()))
            .w_full()
            .min_w(0.0)
            .clip_rounded(0.0)
            .animated_changes()
            .frame_motion(ui::ease())
            .child(
                col()
                    .w_full()
                    .min_w(0.0)
                    .shrink_by(0.0)
                    .gap(2.0)
                    .children(entries.iter().map(|a| agent_row::<H>(t, model, a, now))),
            );
        if !open {
            rows = rows.h(0.0).min_h(0.0).inert();
        }
        groups.push(rows);
    }
    let pane = pane.child(scroll_area(t, "agents-needs-area", "agents-needs-you", top));
    if groups.is_empty() {
        return pane;
    }
    pane.child(
        col()
            .w_full()
            .min_w(0.0)
            .px(space::SM)
            .pb(space::SM)
            .pt(space::SM)
            // The section is pinned to the bottom, so its top edge rides the fold's spring too.
            .key("agents-groups-area")
            .animated_changes()
            .frame_motion(ui::ease())
            .child(
                col()
                    .key("agents-groups-scroll")
                    .w_full()
                    .min_w(0.0)
                    .max_h(460.0)
                    .animated_changes()
                    .frame_motion(ui::ease())
                    .scroll(ScrollSpec::default())
                    .child(ui::disclosure(t, recessed_group(t, groups))),
            ),
    )
}

fn widgets_tab(t: &Theme) -> El {
    empty_state(
        t,
        "widgets-empty",
        "No widgets yet",
        "Things this room keeps for you, like lists and plans, will show up here.",
    )
}

/// Right panel with Threads (subagents) and Widgets tabs, switchable by clicking or by two-finger
/// horizontal touchpad swipe.
const UNSEEN: &[(RightPanelTab, &str, &rune::Icon)] = &[
    (RightPanelTab::Threads, "Agents •", &icons::THREADS),
    TABS[1],
];
fn content<H: Host>(t: &Theme, model: &Model, folded: bool) -> El {
    let tabs = col()
        .w_full()
        .min_w(0.0)
        .px(space::SM)
        .pt(space::SM)
        .pb(space::SM)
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

    let threads_scroller = threads_tab::<H>(t, model, folded);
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
    // Phones pull the drawer to two heights: about half, then nearly the whole screen.
    let full = model.detent == Detent::Full;
    let spec = SheetSpec {
        key: "agents-sheet",
        title: "",
        description: "",
        open: model.agents_open,
        close: Intent::ToggleAgents,
        edge,
        height: (t.touch() && !full).then_some(440.0),
        expanded: t.touch() && full,
        grab: t.touch().then_some(Intent::SetDetent(if full {
            Detent::Half
        } else {
            Detent::Full
        })),
    };
    sheet::<H>(t, spec, content::<H>(t, model, t.touch() && !full), layer);
}
