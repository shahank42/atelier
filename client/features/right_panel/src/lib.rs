#![forbid(unsafe_code)]

mod markdown;

use std::cell::Cell;

use client_core::{
    Artifact, Decision, DecisionAction, Detent, Intent, Model, RightPanelTab, Subagent, TaskGroup,
    Thread,
};
pub use markdown::{editor as document, markdown};
use rune::edit::{Block, Mark};
use rune::{El, GesturePhase, ScrollSpec, TextEdit, Tx, WheelEvent, col, el, row};
use ui::inbox::{InboxRow, empty_state, group_header, inbox_row, recessed_group};
use ui::rail::Signal;
use ui::{
    Action, ButtonKind, DialogSpec, Draft, Host, SheetEdge, SheetSpec, Theme, Tone, button, icons,
    panel, panel_tabs, scroll_area, sheet, space, swipe_tabs,
};

const TABS: &[(RightPanelTab, &str)] = &[
    (RightPanelTab::Artifacts, "Artifacts"),
    (RightPanelTab::Widgets, "Widgets"),
];

pub fn right_panel<H: Host>(t: &Theme, model: &Model, edit: &TextEdit, layer: &mut Vec<El>) -> El {
    panel(t, content::<H>(t, model, edit, false, layer))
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

/// The newest revision of every document in the selected room, newest first.
fn artifacts(model: &Model) -> Vec<(&Artifact, i64)> {
    let Some(Thread::Ready(messages)) = model.selected_thread() else {
        return Vec::new();
    };
    let mut found: Vec<(&Artifact, i64)> = Vec::new();
    for message in messages.iter().rev() {
        let Some(artifact) = &message.artifact else {
            continue;
        };
        match found.iter_mut().find(|(a, _)| a.id == artifact.id) {
            Some(kept) if kept.0.revision < artifact.revision => kept.0 = artifact,
            Some(_) => {}
            None => found.push((artifact, message.created_at)),
        }
    }
    found
}

/// The user's edit to `id` is on its way to the assistant.
fn updating(model: &Model, id: &str) -> bool {
    model.sending.values().any(|(room, s)| {
        model.selected.as_ref() == Some(room)
            && s.artifact_edit.as_ref().is_some_and(|e| e.id == id)
    })
}

fn artifact_list<H: Host>(t: &Theme, model: &Model) -> El {
    if model.loading() || matches!(model.selected_thread(), Some(Thread::Loading)) {
        return ui::chat::loading_list(t, "Loading documents").key("artifacts-loading");
    }
    let found = artifacts(model);
    if found.is_empty() {
        return empty_state(
            t,
            "artifacts-empty",
            "No artifacts yet",
            "Documents the assistant writes for you show up here.",
        );
    }
    let now = found.iter().map(|(_, at)| *at).max().unwrap_or_default();
    let rows = found.into_iter().map(|(a, at)| {
        let draft = model.artifact_draft.as_ref().filter(|d| d.id == a.id);
        let busy = updating(model, &a.id);
        let meta = if busy {
            "Updating…".to_owned()
        } else if draft.is_some() {
            "Edited".to_owned()
        } else {
            time_ago(now, at)
        };
        ui::inbox::document_row::<H>(
            t,
            format!("artifact-{}", a.id),
            &a.title,
            &meta,
            busy,
            draft.is_some() && !busy,
            Intent::OpenArtifact(a.id.clone()),
        )
    });
    let list = col()
        .key("artifacts-scroll")
        .w_full()
        .min_w(0.0)
        .px(space::SM)
        .py(space::XS)
        .gap(2.0)
        .scroll(ScrollSpec::default())
        .children(rows);
    scroll_area(t, "artifacts-area", "artifacts-scroll", list)
}

/// Hands the field's text back to the model as Markdown.
fn save<H: Host>(host: &mut H) {
    let body = markdown(host.draft(Draft::Artifact));
    host.dispatch(Intent::EditArtifact(body));
}

fn toggle_checklist(edit: &mut TextEdit) {
    let caret = edit.anchor.min(edit.focus);
    let start = edit.text[..caret].rfind('\n').map_or(0, |i| i + 1);
    let line = edit.text[start..].split('\n').next().unwrap_or_default();
    let boxed = [markdown::TODO, markdown::DONE]
        .into_iter()
        .find(|b| line.starts_with(b));
    match boxed {
        // Ticks the box, then clears it; the list button removes the item.
        Some(markdown::TODO) => swap_prefix(edit, start, markdown::TODO, markdown::DONE),
        Some(found) => swap_prefix(edit, start, found, ""),
        None => {
            if !matches!(current_block(edit), Block::Bullet(_)) {
                edit.set_block(Block::Bullet(0));
            }
            swap_prefix(edit, start, "", markdown::TODO);
        }
    }
}

fn swap_prefix(edit: &mut TextEdit, start: usize, old: &str, new: &str) {
    let caret = edit.anchor.min(edit.focus);
    edit.set_selection(start, start + old.len());
    edit.insert(new);
    let caret = (caret + new.len())
        .saturating_sub(old.len())
        .max(start + new.len());
    edit.set_selection(caret, caret);
}

fn current_block(edit: &TextEdit) -> Block {
    let line = edit.text[..edit.focus].matches('\n').count();
    edit.blocks().get(line).copied().unwrap_or_default()
}

fn tool<H: Host>(
    t: &Theme,
    name: &'static str,
    icon: &'static rune::Icon,
    active: bool,
    apply: fn(&mut TextEdit),
) -> El {
    // The action list has no formatting entry, so the button gets its own press handler.
    let button = ui::icon_button::<H>(
        t,
        name,
        icon,
        name,
        true,
        Action::Dispatch(Intent::CancelDiscard),
    )
    .on_press(move |host: &mut H| {
        apply(host.draft(Draft::Artifact));
        save(host);
    });
    let button = if t.touch() {
        button.size(36.0, 36.0)
    } else {
        button
    };
    ui::pressed_in(t, button, active)
}

const BLOCK_STYLES: [(&str, Block); 3] = [
    ("Text", Block::Paragraph),
    ("Title", Block::Heading(1)),
    ("Heading", Block::Heading(2)),
];

fn set_block_style<H: Host>(host: &mut H, block: Block) {
    host.draft(Draft::Artifact).set_block(block);
    save(host);
    host.dispatch(Intent::SetMenu(None));
}

fn toolbar<H: Host>(t: &Theme, model: &Model, edit: &TextEdit, layer: &mut Vec<El>) -> El {
    let current = current_block(edit);
    let style = match current {
        Block::Heading(1) => "Title",
        Block::Heading(_) => "Heading",
        _ => "Text",
    };
    let block = ui::dropdown::<H>(
        t,
        "block-style",
        style,
        model.menu.as_deref() == Some("block-style"),
        BLOCK_STYLES
            .iter()
            .map(|&(name, block)| {
                let pick: fn(&mut H) = match block {
                    Block::Heading(1) => |h| set_block_style(h, Block::Heading(1)),
                    Block::Heading(_) => |h| set_block_style(h, Block::Heading(2)),
                    _ => |h| set_block_style(h, Block::Paragraph),
                };
                (name, style == name, pick)
            })
            .collect(),
        layer,
    );
    let tools = row()
        .gap(2.0)
        .center_y()
        .child(block)
        .child(tool::<H>(
            t,
            "Bold",
            &icons::BOLD,
            edit.has_mark(&Mark::Bold) && !matches!(current, Block::Heading(_)),
            |e| {
                e.toggle_mark(Mark::Bold);
            },
        ))
        .child(tool::<H>(
            t,
            "Italic",
            &icons::ITALIC,
            edit.has_mark(&Mark::Italic),
            |e| {
                e.toggle_mark(Mark::Italic);
            },
        ))
        .child(tool::<H>(
            t,
            "Bulleted list",
            &icons::LIST,
            matches!(current, Block::Bullet(_)),
            |e| {
                e.toggle_block(Block::Bullet(0));
            },
        ))
        .child(tool::<H>(
            t,
            "Checklist",
            &icons::CHECKLIST,
            false,
            toggle_checklist,
        ))
        .child(tool::<H>(
            t,
            "Quote",
            &icons::QUOTE,
            current == Block::Quote,
            |e| {
                e.toggle_block(Block::Quote);
            },
        ));
    row()
        .key("artifact-toolbar")
        .px(if t.touch() {
            space::SM
        } else {
            space::XXL - 3.0
        })
        .pb(space::SM)
        .child(ui::toolbar_tray(t, tools))
}

fn doc_error<H: Host>(t: &Theme, id: &str) -> El {
    col()
        .key("artifact-error")
        .w_full()
        .min_w(0.0)
        .px(space::XXL)
        .py(48.0)
        .gap(space::SM)
        .items_center()
        .child(ui::glyph(t, &icons::FILE_X, 24.0, Tone::Muted))
        .child(ui::label(t, "Couldn't open this document", Tone::Strong))
        .child(ui::label(t, "Check your connection, then try again.", Tone::Faint).wrap())
        .child(button::<H>(
            t,
            "artifact-retry",
            "Try again",
            ButtonKind::Quiet,
            true,
            Action::Dispatch(Intent::OpenArtifact(id.to_owned())),
        ))
}

/// One document: the way back, the formatting bar and the formatted text.
fn doc_view<H: Host>(
    t: &Theme,
    model: &Model,
    edit: &TextEdit,
    id: &str,
    layer: &mut Vec<El>,
) -> El {
    let found = model.artifact(id).is_some();
    let busy = updating(model, id);
    let mut head = row()
        .key("artifact-head")
        .w_full()
        .min_w(0.0)
        .px(space::MD)
        .py(space::XS)
        .gap(space::SM)
        .center_y()
        .child(ui::back_button::<H>(
            t,
            "artifact-back",
            "Artifacts",
            Action::Dispatch(Intent::CloseArtifact),
        ));
    if busy {
        head = head
            .child(ui::rail::status_icon(t, Signal::Working, 11.0))
            .child(ui::label(t, "Updating…", Tone::Working));
    }
    if found && !busy {
        let body = markdown(edit);
        head = head.child(el().grow(1.0)).child(
            ui::icon_button::<H>(
                t,
                "artifact-copy",
                ui::copy_icon(model, "artifact-copy"),
                "Copy",
                true,
                Action::Dispatch(Intent::CancelDiscard),
            )
            .on_press(move |h: &mut H, tx: &mut Tx| h.copy(tx, "artifact-copy", body.clone())),
        );
    }
    let pane = col()
        .key(format!("artifact-doc-{id}"))
        .w_full()
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .child(head);
    if !found {
        return pane.child(
            if matches!(model.selected_thread(), Some(Thread::Loading)) {
                ui::chat::loading_rows(t).key("artifact-loading")
            } else {
                doc_error::<H>(t, id)
            },
        );
    }
    let mut bar = if edit.is_rich() {
        toolbar::<H>(t, model, edit, layer)
    } else {
        row().px(space::XL).pb(space::SM).child(button::<H>(
            t,
            "toggle-markdown",
            if model.edit_markdown {
                "Preview"
            } else {
                "Edit Markdown"
            },
            ButtonKind::Quiet,
            true,
            Action::Dispatch(Intent::ToggleMarkdown),
        ))
    };
    let content = if edit.is_rich() || model.edit_markdown {
        ui::document_editor::<H>(
            t,
            "artifact-editor",
            edit,
            Draft::Artifact,
            save::<H>,
            model.editor_highlight.clone(),
        )
    } else {
        ui::citations::selectable::<H>(
            ui::chat::reply_body(t, "artifact-preview".into(), edit.text.to_string(), false),
            id.to_owned(),
            true,
        )
    };
    let mut body = col()
        .key("artifact-scroll")
        .w_full()
        .min_w(0.0)
        .px(space::XXL)
        .py(space::MD)
        .scroll(ScrollSpec::default())
        .gap(space::MD)
        .children(model.artifact(id).map(|doc| ui::doc_title(t, &doc.title)))
        .child(content);
    if busy {
        bar = bar.layer_opacity(0.35).inert();
        body = body.inert();
    }
    pane.child(bar)
        .child(scroll_area(t, "artifact-area", "artifact-scroll", body))
}

/// The Artifacts tab: the list, or the open document.
fn artifacts_tab<H: Host>(t: &Theme, model: &Model, edit: &TextEdit, layer: &mut Vec<El>) -> El {
    match &model.open_artifact {
        Some(id) => doc_view::<H>(t, model, edit, id, layer),
        None => artifact_list::<H>(t, model),
    }
}

/// Right panel with Artifacts and Widgets tabs, switchable by clicking or by two-finger
/// horizontal touchpad swipe. The agents list has no tab and shows only when the model asks.
fn content<H: Host>(
    t: &Theme,
    model: &Model,
    edit: &TextEdit,
    folded: bool,
    layer: &mut Vec<El>,
) -> El {
    let tabs = col()
        .w_full()
        .min_w(0.0)
        .padding(space::MD)
        .child(panel_tabs::<H, RightPanelTab>(
            t,
            "right-panel-tabs",
            TABS,
            model.right_panel_tab,
            Intent::SetRightPanelTab,
        ));

    let first = if model.right_panel_tab == RightPanelTab::Threads {
        threads_tab::<H>(t, model, folded)
    } else {
        artifacts_tab::<H>(t, model, edit, layer)
    };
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
                        RightPanelTab::Artifacts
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
            first,
            widgets_scroller,
        ))
}

/// The right panel as a sheet, for windows without room for it beside the room: a right-side
/// sheet in a medium window, a bottom sheet on a phone. Callers show it only when the window is not
/// expanded; the desktop layout puts `right_panel` in a column instead.
pub fn right_panel_sheet<H: Host>(
    t: &Theme,
    model: &Model,
    edit: &TextEdit,
    overlay: Vec<El>,
    layer: &mut Vec<El>,
) {
    let edge = if t.touch() {
        SheetEdge::Bottom
    } else {
        SheetEdge::Right
    };
    // Phones pull the drawer to two heights: a list or document height, then nearly the screen.
    let full = model.detent == Detent::Full;
    let open = model.open_artifact.is_some();
    let spec = SheetSpec {
        key: "agents-sheet",
        title: if t.touch() && !open { "Artifacts" } else { "" },
        description: "",
        open: model.agents_open,
        close: Intent::ToggleAgents,
        edge,
        height: (t.touch() && !full).then_some(if open { 680.0 } else { 520.0 }),
        expanded: t.touch() && full,
        grab: t.touch().then_some(Intent::SetDetent(if full {
            Detent::Half
        } else {
            Detent::Full
        })),
    };
    let mut menus = Vec::new();
    let body = if t.touch() {
        artifacts_tab::<H>(t, model, edit, &mut menus)
    } else {
        content::<H>(t, model, edit, false, &mut menus)
    };
    let body = col()
        .key("sheet-content")
        .w_full()
        .h_full()
        .min_h(0.0)
        .child(body)
        .children(overlay);
    sheet::<H>(t, spec, body, layer);
    layer.append(&mut menus);
}

/// The phone's Widgets page. The shell draws it in place of the drawer and handles the swipe.
pub fn phone_widgets<H: Host>(t: &Theme) -> El {
    col()
        .key("phone-widgets")
        .w_full()
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .child(
            row()
                .w_full()
                .h(52.0)
                .px(space::MD)
                .gap(space::SM)
                .center_y()
                .child(ui::icon_button::<H>(
                    t,
                    "widgets-back",
                    &icons::BACK,
                    "Back",
                    true,
                    Action::Dispatch(Intent::ToggleAgents),
                ))
                .child(ui::title(t, "Widgets")),
        )
        .child(widgets_tab(t))
}

/// Asks before unsent edits are thrown away. Call every frame.
pub fn discard_dialog<H: Host>(t: &Theme, model: &Model, layer: &mut Vec<El>) {
    let title = model
        .artifact_draft
        .as_ref()
        .map_or("this document", |d| d.title.as_str());
    let description =
        format!("Your edits to {title} will be undone, and the document goes back to how it was.");
    let spec = DialogSpec {
        key: "discard-artifact",
        title: "Discard your changes?",
        description: &description,
        open: model.confirm_discard,
        close: Intent::CancelDiscard,
    };
    let actions = row()
        .w_full()
        .gap(space::SM)
        .justify_end()
        .child(button::<H>(
            t,
            "discard-keep",
            "Keep editing",
            ButtonKind::Quiet,
            true,
            Action::Dispatch(Intent::CancelDiscard),
        ))
        .child(button::<H>(
            t,
            "discard-confirm",
            "Discard",
            ButtonKind::Danger,
            true,
            Action::Dispatch(Intent::DiscardArtifact),
        ));
    ui::dialog_sized::<H>(t, spec, 400.0, None, actions, layer);
}
