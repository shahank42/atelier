use crate::{Host, Theme, Tone, font, glyph, hover, icons, styled};
use client_core::{Citation, Intent};
use rune::{El, TextEdit, Tx, col, row};

pub fn selectable<H: Host>(element: El, source: String, document: bool) -> El {
    element.on_selection_change(move |host: &mut H, change, _| {
        if change.dragging() {
            return;
        }
        if let Some(selection) = change.selection().filter(|s| !s.text().trim().is_empty()) {
            let marks = selection
                .texts()
                .iter()
                .filter(|s| s.is_selected())
                .map(|s| {
                    let m = s.mark();
                    (m.path().to_owned(), m.range(), m.text().to_owned())
                })
                .collect();
            host.cite(Citation {
                source: source.clone(),
                document,
                quote: selection.text().to_owned(),
                marks,
                ..Default::default()
            });
        }
    })
}

pub fn bubble<H: Host>(t: &Theme, edit: &TextEdit, width: f32, valid: bool) -> El {
    let input = rune::text_input(edit, font::ROW)
        .key("citation-note")
        .label("Citation note")
        .placeholder("Add a note…", t.p.faint)
        .color(t.p.text)
        .grow(1.0)
        .min_w(0.0)
        .shrink()
        .on_edit(|h: &mut H| h.citation_note())
        .on_submit(|h: &mut H, tx| h.add_citation(tx));
    let add = row()
        .key("citation-add")
        .label("Add citation")
        .h(34.0)
        .px(12.0)
        .center()
        .radius(11.0)
        .fill(if valid { t.p.accent } else { t.p.selected })
        .child(styled(
            "Add",
            font::ROW,
            if valid { t.p.on_accent } else { t.p.faint },
        ));
    let add = if valid {
        add.hover(rune::Color::BLACK.alpha(0.1))
            .press(rune::Color::BLACK.alpha(0.2))
            .on_press(|h: &mut H, tx: &mut Tx| h.add_citation(tx))
    } else {
        add
    };
    let card = row()
        .key("citation-bubble")
        .w(width)
        .h(54.0)
        .pl(15.0)
        .pr(9.0)
        .gap(9.0)
        .center_y()
        .fill(t.p.card)
        .radius(16.0)
        .box_shadow(crate::hairline(t.p.field_edge))
        .child(glyph(t, &icons::QUOTE, 15.0, Tone::Accent))
        .child(input)
        .child(add);
    t.kit
        .elevation
        .raised
        .iter()
        .copied()
        .fold(card, El::box_shadow)
}

pub fn chips<H: Host>(t: &Theme, items: &[Citation]) -> El {
    let rows = items.iter().enumerate().map(|(i, c)| {
        let icon = if c.document {
            &icons::FILE
        } else {
            &icons::QUOTE
        };
        let target = col()
            .key(format!("citation-{i}"))
            .label(format!("Show original: {}", c.quote))
            .grow(1.0)
            .shrink()
            .min_w(0.0)
            .gap(1.0)
            .radius(8.0)
            .px(6.0)
            .hover(hover(t))
            .press(t.kit.c.pressed)
            .child(
                row()
                    .center_y()
                    .gap(6.0)
                    .child(glyph(t, icon, 12.0, Tone::Accent))
                    .child(
                        styled(c.quote.replace('\n', " "), font::LABEL, t.p.accent)
                            .truncate()
                            .shrink()
                            .min_w(0.0),
                    ),
            )
            .child(
                styled(c.note.clone(), font::BODY, t.p.text)
                    .truncate()
                    .min_w(0.0),
            )
            .on_press(move |h: &mut H, tx: &mut Tx| h.visit_citation(i, tx));
        row()
            .w_full()
            .min_w(0.0)
            .center_y()
            .child(target)
            .child(crate::icon_button::<H>(
                t,
                &format!("remove-citation-{i}"),
                &icons::CLOSE,
                "Remove citation",
                true,
                crate::Action::Dispatch(Intent::RemoveCitation(i)),
            ))
    });
    col()
        .key("citations")
        .w_full()
        .min_w(0.0)
        .max_h(148.0)
        .scroll(rune::ScrollSpec::default())
        .padding(8.0)
        .gap(6.0)
        .children(rows)
}
