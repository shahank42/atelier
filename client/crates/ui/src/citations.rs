use crate::{Host, Theme, Tone, font, glyph, hover, icons, space, styled};
use client_core::{Citation, Intent};
use rune::{El, TextEdit, Tx, row};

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

/// Lights up `quote` inside a message. A quote over several blocks matches line by line.
pub fn highlighted(t: &Theme, content: El, quote: &str) -> El {
    let color = t.p.accent.alpha(0.3);
    content.highlight_texts(|text| {
        quote
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .filter_map(|line| {
                let start = text.find(line)?;
                Some(rune::TextHighlight::new(start..start + line.len(), color))
            })
            .collect::<Vec<_>>()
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

/// A quote waiting to be sent, as one of the strips above the composer: only the note.
pub fn strip<H: Host>(t: &Theme, i: usize, c: &Citation) -> El {
    let visit = c.clone();
    let icon = if c.document {
        &icons::FILE
    } else {
        &icons::QUOTE
    };
    let target = row()
        .key(format!("citation-{i}"))
        .label(format!("Show original: {}", c.quote))
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .h_full()
        .center_y()
        .gap(space::SM)
        .radius(8.0)
        .hover(hover(t))
        .press(t.kit.c.pressed)
        .child(glyph(t, icon, 14.0, Tone::Muted))
        .child(
            styled(c.note.replace('\n', " "), font::SECTION, t.p.text)
                .truncate()
                .shrink()
                .min_w(0.0),
        )
        .on_press(move |h: &mut H, tx: &mut Tx| h.visit_citation(visit.clone(), tx));
    row()
        .w_full()
        .min_w(0.0)
        .h(30.0)
        .pl(space::MD)
        .pr(space::XS)
        .center_y()
        .gap(space::SM)
        .child(target)
        .child(crate::chat::close_button::<H>(
            t,
            &format!("remove-citation-{i}"),
            "Remove citation",
            Intent::RemoveCitation(i),
        ))
}
