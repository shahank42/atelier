//! One agent's thread, opened from a handoff link or the agents panel, in place of the room.

use client_core::{
    Author, Decision, DecisionAction, Intent, Model, Subagent, SubagentStatus, Thread,
};
use rune::{El, ScrollSpec, col, row};
use ui::chat::{ChatMessage, Speaker, message_block, started_from, thread_header, working_line};
use ui::rail::Signal;
use ui::{Action, ButtonKind, Host, Theme, button, scroll_area, space};

use crate::{excerpt, format_time, room_speaker};

pub(crate) fn header<H: Host>(t: &Theme, model: &Model, agent: &Subagent) -> El {
    let (room, _) = room_speaker(model);
    thread_header::<H>(
        t,
        &agent.name,
        &format!("{room} · {}", agent.status.label()),
        Signal::of(agent.status),
    )
}

/// The user's message that started this agent: the message that handed it off, and the one it
/// answered.
fn source<'a>(model: &'a Model, agent: &Subagent) -> Option<&'a client_core::Message> {
    let Some(Thread::Ready(messages)) = model.selected_thread() else {
        return None;
    };
    let handoff = messages.iter().find(|m| m.task_ids.contains(&agent.id))?;
    match &handoff.reply_to {
        Some(id) => messages
            .iter()
            .find(|m| &m.id == id && m.author == Author::You),
        None => None,
    }
}

pub(crate) fn body<H: Host>(t: &Theme, model: &Model, agent: &Subagent) -> El {
    let mut column = col()
        .key(format!("agent-thread-{}", agent.id.as_str()))
        .w_full()
        .min_w(0.0)
        .gap(space::SM)
        .pt(space::SM)
        .pb(space::XL);
    let quoted = source(model, agent).map_or_else(|| agent.task.clone(), |m| excerpt(model, m));
    if !quoted.is_empty() {
        column = column.child(row().w_full().px(ui::chat::inset(t)).child(started_from(
            t,
            "your message",
            &quoted,
        )));
    }
    let said = if agent.output.is_empty() {
        &agent.summary
    } else {
        &agent.output
    };
    if !said.is_empty() {
        let ts = format_time(agent.updated_at);
        column = column.child(row().w_full().px(ui::chat::inset(t)).child(message_block(
            t,
            ChatMessage {
                key: format!("agent-msg-{}", agent.id.as_str()),
                author_name: &agent.name,
                timestamp: &ts,
                body: said.clone(),
                grouped: false,
                streaming: false,
                unsent: false,
                speaker: Speaker::Agent(Signal::of(agent.status)),
            },
        )));
    }
    use SubagentStatus::*;
    if matches!(agent.status, Working | Pending | Blocked) {
        column = column.child(working_line(
            t,
            if agent.summary.is_empty() || said == &agent.summary {
                agent.status.label()
            } else {
                &agent.summary
            },
        ));
    }
    if let Some(revision) = agent.revision {
        let actions: &[DecisionAction] = match agent.status {
            NeedsInput if agent.needs_approval() => {
                &[DecisionAction::Confirm, DecisionAction::Decline]
            }
            Working | Pending | Blocked => &[DecisionAction::Cancel],
            _ => &[],
        };
        let mut controls = row().gap(space::SM).pl(ui::chat::text_indent(t));
        for &action in actions {
            controls = controls.child(button::<H>(
                t,
                &format!("{}-{}", action.label(), agent.id.as_str()),
                action.label(),
                if action == DecisionAction::Confirm {
                    ButtonKind::Primary
                } else {
                    ButtonKind::Quiet
                },
                model.can_send(),
                Action::Dispatch(Intent::Decide(Decision {
                    task_id: agent.id.clone(),
                    revision,
                    action,
                })),
            ));
        }
        if !actions.is_empty() {
            column = column.child(controls);
        }
    }
    let scroller = col()
        .key("thread")
        .w_full()
        .min_w(0.0)
        .scroll(ScrollSpec::stick_bottom())
        .child(crate::readable(column));
    scroll_area(t, "thread-area", "thread", scroller)
}
