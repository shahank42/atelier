use super::*;
use client_core::Citation;

#[derive(Default)]
pub(super) struct Citing {
    pub source: Option<Citation>,
    pub note: TextEdit,
    anchor: Cell<Option<[f32; 4]>>,
    flash: Option<(Citation, f64)>,
    visible: bool,
}

impl State {
    pub(super) fn dismiss_citation(&mut self) {
        self.citing = Citing::default();
        self.model.editor_highlight = None;
        self.model.message_highlight = None;
    }

    pub(super) fn visit(&mut self, mut c: Citation, tx: &mut Tx) {
        self.dismiss_citation();
        tx.clear_text_selection();
        tx.blur();
        if c.document {
            self.dispatch(Intent::OpenArtifact(c.source.clone()));
            if self.model.confirm_discard {
                return;
            }
            // A sent citation has no range: find the passage again.
            let range = c.range.clone().or_else(|| {
                let start = self.document.text.find(&c.quote)?;
                Some(start..start + c.quote.len())
            });
            match range.filter(|r| self.document.text.get(r.clone()) == Some(c.quote.as_str())) {
                Some(range) => {
                    self.model.edit_markdown = !self.document.is_rich();
                    self.model.editor_highlight = Some(range.clone());
                    c.range = Some(range);
                    tx.scroll_center_highlight_unless_visible_in(
                        "artifact-scroll",
                        "artifact-editor",
                        "citation-highlight",
                    );
                }
                None if c.marks.is_empty() => {
                    self.model.notice = Some("The cited text has changed.".into());
                    return;
                }
                None => {
                    tx.scroll_center_unless_visible_in("artifact-scroll", c.marks[0].0.clone());
                }
            }
        } else {
            tx.release_stick_bottom("thread");
            tx.scroll_center_unless_visible_in("thread", format!("msg-{}", c.source));
            if c.marks.is_empty() {
                self.model.message_highlight = Some((c.source.clone(), c.quote.clone()));
            }
        }
        self.citing.visible = true;
        self.citing.flash = Some((c, tx.clock()));
        tx.wake_at(tx.clock() + 0.4);
    }

    pub(super) fn poll_citation(&mut self, now: f64, tx: &mut Tx) -> bool {
        if let Some((c, start)) = &self.citing.flash {
            let elapsed = now - *start;
            let shown = elapsed < 1.1 && (!ui::motion_on() || !(0.4..0.6).contains(&elapsed));
            let changed = shown != self.citing.visible;
            self.citing.visible = shown;
            if changed {
                self.model.editor_highlight = c.range.clone().filter(|_| shown);
                self.model.message_highlight = (shown && !c.document && c.marks.is_empty())
                    .then(|| (c.source.clone(), c.quote.clone()));
            }
            if elapsed >= 1.1 {
                self.citing.flash = None;
            } else {
                tx.wake_at(
                    *start
                        + if elapsed < 0.4 {
                            0.4
                        } else if elapsed < 0.6 {
                            0.6
                        } else {
                            1.1
                        },
                );
            }
            return changed;
        }
        if self.document.focused
            && let Some(id) = &self.model.open_artifact
        {
            let (a, b) = self.document.range();
            if a < b && !self.document.selected().trim().is_empty() {
                if self
                    .citing
                    .source
                    .as_ref()
                    .is_none_or(|c| c.range != Some(a..b))
                {
                    self.cite(Citation {
                        source: id.clone(),
                        document: true,
                        quote: self.document.selected().into(),
                        range: Some(a..b),
                        ..Default::default()
                    });
                    return true;
                }
            } else if self
                .citing
                .source
                .as_ref()
                .is_some_and(|c| c.range.is_some())
            {
                self.dismiss_citation();
                return true;
            }
        }
        false
    }

    pub(super) fn citation_layer(&self, t: &Theme, cx: &mut Cx<State>, layer: &mut Vec<El>) {
        let marks = |c: &Citation| {
            c.marks
                .iter()
                .map(|(path, range, text)| {
                    rune::TextMark::new(path.clone(), range.clone(), text.clone())
                })
                .collect::<Vec<_>>()
        };
        if let Some((c, _)) = &self.citing.flash
            && self.citing.visible
        {
            cx.mark_texts(marks(c));
        }
        let Some(c) = &self.citing.source else { return };
        let rects = if c.range.is_some() {
            cx.field_selection_rects("artifact-editor")
        } else {
            cx.selection_rects()
        };
        if let Some(rect) = rects.first() {
            self.citing.anchor.set(Some(*rect));
        }
        let Some([x, y, _, h]) = self.citing.anchor.get() else {
            return;
        };
        cx.mark_texts(marks(c));
        let (w, height) = cx.window_size();
        let [ox, oy, w, h_view] = cx.layout("sheet-content").unwrap_or([0.0, 0.0, w, height]);
        let x = x - ox;
        let y = y - oy;
        let bottom = h_view.min(height - cx.keyboard_inset() - oy) - 12.0;
        let width = (w - 24.0).min(if t.touch() { 358.0 } else { 340.0 });
        let left = (x - 12.0).clamp(12.0, (w - width - 12.0).max(12.0));
        let top = if y > 74.0 && c.document || y + h + 64.0 > bottom {
            y - 64.0
        } else {
            y + h + 9.0
        };
        let top = top.clamp(12.0, (bottom - 54.0).max(12.0));
        let valid = !self.citing.note.text.trim().is_empty();
        layer.push(rune::el().absolute(0.0, 0.0).w(w).h(height).on_press(
            |s: &mut State, tx: &mut Tx| {
                s.dismiss_citation();
                tx.clear_text_selection();
                tx.blur();
            },
        ));
        layer.push(
            ui::citations::bubble::<State>(t, &self.citing.note, width, valid)
                .absolute(left, top)
                .on_escape(|s: &mut State, tx| {
                    s.dismiss_citation();
                    tx.clear_text_selection();
                    tx.blur();
                }),
        );
    }
}
