//! The agents panel: rows for what needs the user, the recessed Working / Settled groups, and
//! the empty state.

use client_core::Intent;
use rune::{Anim, Color, El, col, row};

use crate::rail::{Signal, placeholder_tile, status_tile};
use crate::{Action, Host, ROW_RADIUS, Theme, Tone, font, glyph, hover, icons, space, styled};

pub struct InboxRow<'a> {
    pub key: String,
    pub title: &'a str,
    /// The question, the failure, or the live status line.
    pub detail: &'a str,
    /// Short time, shown on rows that need the user.
    pub time: &'a str,
    pub signal: Signal,
    pub selected: bool,
    pub action: Action,
    /// The room message that reported this agent's work, to scroll into view.
    pub report: Option<String>,
    /// Confirm / Decline for a question, under the detail.
    pub actions: Vec<El>,
    /// A trailing control (Cancel) shown on hover, or while selected on touch.
    pub trailing: Option<El>,
}

/// One agent. Rows that need the user sit on the accent tint and spell out the question.
pub fn inbox_row<H: Host>(t: &Theme, spec: InboxRow<'_>) -> El {
    let needs = spec.signal == Signal::NeedsYou;
    let failed = spec.signal == Signal::Failed;
    let (fill, hover_fill) = if needs {
        (t.p.accent_tint, t.p.accent_tint)
    } else if spec.selected {
        (t.p.selected, t.p.selected)
    } else {
        (Color::TRANSPARENT, hover(t))
    };
    let detail_ink = if needs {
        t.p.accent_strong
    } else if failed {
        t.p.failed
    } else {
        t.p.faint
    };
    let mut head = row().w_full().min_w(0.0).gap(space::SM).center_y().child(
        styled(spec.title, font::ROW, t.p.text)
            .truncate()
            .grow(1.0)
            .shrink()
            .min_w(0.0),
    );
    if !spec.time.is_empty() && (needs || failed) {
        head = head.child(
            styled(spec.time, font::LABEL, t.p.fainter)
                .shrink_by(0.0)
                .min_w(28.0),
        );
    }
    let mut text = col().grow(1.0).shrink().min_w(0.0).gap(2.0).child(head);
    if !spec.detail.is_empty() {
        let detail = styled(spec.detail, font::BODY, detail_ink);
        text = text.child(if needs {
            detail.wrap().max_lines(3)
        } else {
            detail.truncate()
        });
    }
    if !spec.actions.is_empty() {
        text = text.child(row().gap(space::SM).pt(space::SM).children(spec.actions));
    }
    let action = spec.action;
    let report = spec.report;
    row()
        .key(spec.key)
        .w_full()
        .min_w(0.0)
        .min_h(if t.touch() { 52.0 } else { 48.0 })
        .px(space::SM)
        .py(space::SM)
        .gap(space::MD)
        .items_start()
        .radius(ROW_RADIUS)
        .fill(fill)
        .hover(hover_fill)
        .press(t.p.selected_strong)
        .press_motion(Anim::INSTANT, Anim::INSTANT)
        .label(format!("Talk to {}", spec.title))
        .focus_ring(2.0, 1.0, t.p.accent)
        .hover_group()
        .child(status_tile(t, spec.signal, 32.0))
        .child(text)
        .children(spec.trailing.and_then(|el| {
            if !t.touch() {
                Some(el.group_opacity(0.0, 1.0))
            } else {
                spec.selected.then_some(el)
            }
        }))
        .on_press(move |h: &mut H, tx: &mut rune::Tx| {
            h.perform(&action);
            if let Some(key) = &report {
                tx.scroll_center_in("thread", key.clone());
            }
            tx.focus("composer", false);
        })
}

/// The inset group at the foot of the panel (Working, Settled).
pub fn recessed_group(t: &Theme, children: Vec<El>) -> El {
    col()
        .key("agents-groups")
        .w_full()
        .min_w(0.0)
        .padding(space::XS)
        .gap(2.0)
        .radius(14.0)
        .fill(t.p.recessed)
        .children(children)
}

/// A foldable group heading: "Working (2)" with a chevron.
pub fn group_header<H: Host>(
    t: &Theme,
    key: &str,
    name: &str,
    count: usize,
    open: bool,
    intent: Intent,
) -> El {
    row()
        .key(key.to_owned())
        .w_full()
        .min_w(0.0)
        .h(if t.touch() { 44.0 } else { 32.0 })
        .px(space::SM)
        .gap(6.0)
        .center_y()
        .radius(10.0)
        .hover(hover(t))
        .focus_ring(2.0, 1.0, t.p.accent)
        .label(format!("{} {name}", if open { "Hide" } else { "Show" }))
        .child(
            glyph(t, &icons::CHEVRON_RIGHT, 14.0, Tone::Faint)
                .rotate(if open {
                    std::f32::consts::FRAC_PI_2
                } else {
                    0.0
                })
                .rotate_motion(crate::ease_out()),
        )
        .child(styled(name, font::SECTION, t.p.secondary).grow(1.0))
        .child(styled(count.to_string(), font::LABEL, t.p.fainter))
        .on_press(move |h: &mut H| {
            h.dispatch(intent.clone());
        })
}

/// An empty panel: a dashed tile, a title and one line under it.
pub fn empty_state(t: &Theme, key: &str, title: &str, line: &str) -> El {
    col()
        .key(key.to_owned())
        .w_full()
        .min_w(0.0)
        .px(space::XXL)
        .py(48.0)
        .gap(space::SM)
        .center_y()
        .child(placeholder_tile(t, 40.0).mb(space::XS))
        .child(styled(title, font::ROW, t.p.secondary))
        .child(styled(line, font::BODY, t.p.faint).wrap())
}

/// One document in the list: its tile, title and a line about its state.
pub fn document_row<H: Host>(
    t: &Theme,
    key: String,
    title: &str,
    meta: &str,
    busy: bool,
    edited: bool,
    open: Intent,
) -> El {
    let icon = if busy {
        crate::rail::status_icon(t, Signal::Working, 14.0)
    } else {
        rune::icon(&crate::icons::FILE, 16.0).color(t.p.accent)
    };
    let mut line = row()
        .key(key)
        .w_full()
        .min_w(0.0)
        .px(10.0)
        .py(10.0)
        .gap(12.0)
        .center_y()
        .radius(10.0)
        .hover(crate::hover(t))
        .press(t.kit.c.pressed)
        .focus_ring(2.0, 1.0, t.p.accent)
        .label(format!("Open {title}"))
        .child(
            row()
                .size(34.0, 34.0)
                .shrink_by(0.0)
                .center()
                .radius(8.0)
                .fill(t.p.accent_tint)
                .child(icon),
        )
        .child(
            col()
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .gap(2.0)
                .child(styled(title.to_owned(), font::AUTHOR, t.p.text).truncate())
                .child(styled(
                    meta.to_owned(),
                    font::LABEL,
                    if busy || edited {
                        t.p.working
                    } else {
                        t.p.faint
                    },
                )),
        )
        .on_press(move |host: &mut H| {
            host.dispatch(open.clone());
        });
    if edited {
        line = line.child(
            rune::el()
                .size(7.0, 7.0)
                .shrink_by(0.0)
                .radius(3.5)
                .fill(t.p.working),
        );
    }
    line
}
