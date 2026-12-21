//! Use rich editing for simple documents and preserve complex Markdown as editable source.

use std::ops::Range;

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use rune::TextEdit;
use rune::edit::{Block, Mark, MarkRange};

pub(crate) const TODO: &str = "☐ ";
pub(crate) const DONE: &str = "☑ ";

struct Line {
    block: Block,
    text: String,
    marks: Vec<MarkRange>,
}

#[derive(Default)]
struct Reader {
    lines: Vec<Line>,
    current: Option<Line>,
    open: Vec<(Mark, usize)>,
    lists: Vec<bool>,
    quotes: usize,
    code: bool,
}

impl Reader {
    fn line(&mut self) -> &mut Line {
        let block = if self.code {
            Block::Code
        } else if self.quotes > 0 {
            Block::Quote
        } else {
            Block::Paragraph
        };
        self.current.get_or_insert_with(|| Line {
            block,
            text: String::new(),
            marks: Vec::new(),
        })
    }

    fn start(&mut self, block: Block) {
        self.flush();
        self.line().block = block;
    }

    fn flush(&mut self) {
        let Some(mut line) = self.current.take() else {
            return;
        };
        for (mark, start) in &mut self.open {
            if *start < line.text.len() {
                line.marks
                    .push(MarkRange::new(*start..line.text.len(), mark.clone()));
            }
            *start = 0;
        }
        self.lines.push(line);
    }

    fn open(&mut self, mark: Mark) {
        let at = self.line().text.len();
        self.open.push((mark, at));
    }

    fn close(&mut self) {
        if let Some((mark, start)) = self.open.pop() {
            let line = self.line();
            if start < line.text.len() {
                line.marks
                    .push(MarkRange::new(start..line.text.len(), mark));
            }
        }
    }

    fn event(&mut self, event: Event<'_>) {
        match event {
            Event::Start(tag) => self.tag(tag),
            Event::End(end) => self.end(end),
            Event::Text(text) if self.code => {
                for part in text.split_inclusive('\n') {
                    self.line().text.push_str(part.trim_end_matches('\n'));
                    if part.ends_with('\n') {
                        self.flush();
                    }
                }
            }
            Event::Text(text) | Event::Html(text) | Event::InlineHtml(text) => {
                self.line().text.push_str(text.trim_end_matches('\n'));
            }
            Event::Code(text) => {
                self.open(Mark::Code);
                self.line().text.push_str(&text);
                self.close();
            }
            Event::SoftBreak => self.line().text.push(' '),
            Event::HardBreak => {
                let block = self.line().block;
                self.start(block);
            }
            Event::Rule => {
                self.start(Block::Rule);
                self.flush();
            }
            Event::TaskListMarker(done) => {
                self.line().text.push_str(if done { DONE } else { TODO });
            }
            _ => {}
        }
    }

    fn tag(&mut self, tag: Tag<'_>) {
        match tag {
            Tag::Heading { level, .. } => self.start(Block::Heading(level as u8)),
            Tag::List(first) => {
                self.flush();
                self.lists.push(first.is_some());
            }
            Tag::Item => {
                let level = u8::try_from(self.lists.len().saturating_sub(1)).unwrap_or(0);
                self.start(if self.lists.last() == Some(&true) {
                    Block::Numbered(level)
                } else {
                    Block::Bullet(level)
                });
            }
            Tag::BlockQuote(_) => {
                self.flush();
                self.quotes += 1;
            }
            Tag::CodeBlock(_) => {
                self.flush();
                self.code = true;
            }
            Tag::TableHead | Tag::TableRow => self.start(Block::Paragraph),
            Tag::TableCell => {
                // A cell start with text already there is not the first cell.
                let line = self.line();
                if !line.text.is_empty() {
                    line.text.push('\t');
                }
            }
            Tag::Strong => self.open(Mark::Bold),
            Tag::Emphasis => self.open(Mark::Italic),
            Tag::Strikethrough => self.open(Mark::Strike),
            Tag::Link { dest_url, .. } | Tag::Image { dest_url, .. } => {
                self.open(Mark::Link(dest_url.into_string()));
            }
            _ => {}
        }
    }

    fn end(&mut self, end: TagEnd) {
        match end {
            TagEnd::Paragraph
            | TagEnd::Heading(_)
            | TagEnd::Item
            | TagEnd::TableHead
            | TagEnd::TableRow => self.flush(),
            TagEnd::List(_) => {
                self.flush();
                self.lists.pop();
            }
            TagEnd::BlockQuote(_) => {
                self.flush();
                self.quotes = self.quotes.saturating_sub(1);
            }
            TagEnd::CodeBlock => {
                self.flush();
                self.code = false;
            }
            TagEnd::Strong
            | TagEnd::Emphasis
            | TagEnd::Strikethrough
            | TagEnd::Link
            | TagEnd::Image => self.close(),
            _ => {}
        }
    }
}

/// Lines of one family sit together; anything else gets a blank line around it.
fn joined(a: Block, a_text: &str, b: Block, b_text: &str) -> bool {
    (a.is_list() && b.is_list())
        || (a == Block::Code && b == Block::Code)
        || (a == Block::Paragraph
            && b == Block::Paragraph
            && a_text.contains('\t')
            && b_text.contains('\t'))
}

/// Keep source intact when the rich field cannot represent the Markdown losslessly.
pub fn editor(markdown: &str) -> TextEdit {
    let advanced = Parser::new_ext(markdown, Options::all()).any(|event| {
        matches!(
            event,
            Event::Start(
                Tag::Table(_) | Tag::Image { .. } | Tag::CodeBlock(_) | Tag::FootnoteDefinition(_)
            ) | Event::Html(_)
                | Event::InlineMath(_)
                | Event::DisplayMath(_)
        )
    });
    if advanced {
        TextEdit::new(markdown)
    } else {
        document(markdown)
    }
}

/// The rich field for a document's Markdown.
pub fn document(markdown: &str) -> TextEdit {
    let mut reader = Reader::default();
    let options =
        Options::ENABLE_TABLES | Options::ENABLE_TASKLISTS | Options::ENABLE_STRIKETHROUGH;
    for event in Parser::new_ext(markdown, options) {
        reader.event(event);
    }
    reader.flush();

    let mut text = String::new();
    let mut blocks = Vec::new();
    let mut marks = Vec::new();
    let mut previous: Option<(Block, String)> = None;
    for line in reader.lines {
        if let Some((block, last)) = &previous {
            text.push('\n');
            if !joined(*block, last, line.block, &line.text) {
                blocks.push(Block::Paragraph);
                text.push('\n');
            }
        }
        let at = text.len();
        marks.extend(
            line.marks
                .iter()
                .map(|m| MarkRange::new(at + m.start..at + m.end, m.mark.clone())),
        );
        text.push_str(&line.text);
        blocks.push(line.block);
        previous = Some((line.block, line.text));
    }
    TextEdit::from_parts(text, marks, blocks)
}

fn escape(text: &str, out: &mut String) {
    for c in text.chars() {
        if matches!(c, '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '~' | '|') {
            out.push('\\');
        }
        out.push(c);
    }
}

/// Keeps typed text such as "# 1" or "2. " from turning into a block.
fn escape_start(line: &mut String) {
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    if line.starts_with(['#', '>', '-', '+', '=']) {
        line.insert(0, '\\');
    } else if digits > 0 && line[digits..].starts_with(['.', ')']) {
        line.insert(digits, '\\');
    }
}

fn rank(mark: &Mark) -> Option<u8> {
    match mark {
        Mark::Link(_) => Some(0),
        Mark::Bold => Some(1),
        Mark::Italic => Some(2),
        Mark::Strike => Some(3),
        Mark::Code => Some(4),
        _ => None,
    }
}

fn delimiter(mark: &Mark, opening: bool, out: &mut String) {
    match mark {
        Mark::Bold => out.push_str("**"),
        Mark::Italic => out.push('*'),
        Mark::Strike => out.push_str("~~"),
        Mark::Code => out.push('`'),
        Mark::Link(_) if opening => out.push('['),
        Mark::Link(url) => {
            out.push_str("](");
            out.push_str(url);
            out.push(')');
        }
        _ => {}
    }
}

fn inline(text: &str, line: Range<usize>, marks: &[MarkRange]) -> String {
    // Markdown emphasis cannot begin or end on a space, so each mark shrinks to its words.
    let mut spans: Vec<(u8, Range<usize>, &Mark)> = marks
        .iter()
        .filter_map(|m| {
            let (start, end) = (m.start.max(line.start), m.end.min(line.end));
            let part = text.get(start..end)?;
            let start = start + part.len() - part.trim_start().len();
            let end = end - (part.len() - part.trim_end().len());
            (start < end).then_some((rank(&m.mark)?, start..end, &m.mark))
        })
        .collect();
    spans.sort_by_key(|(rank, range, _)| (*rank, range.start));
    let mut cuts = vec![line.start, line.end];
    cuts.extend(spans.iter().flat_map(|(_, r, _)| [r.start, r.end]));
    cuts.sort_unstable();
    cuts.dedup();

    let mut out = String::new();
    let mut open: Vec<&Mark> = Vec::new();
    for pair in cuts.windows(2) {
        let active: Vec<&Mark> = spans
            .iter()
            .filter(|(_, r, _)| r.start <= pair[0] && pair[1] <= r.end)
            .map(|(_, _, m)| *m)
            .collect();
        let keep = open.iter().zip(&active).take_while(|(a, b)| a == b).count();
        // Closing delimiters go before any space already written.
        let spaces = out.len() - out.trim_end().len();
        let tail = if open.len() > keep {
            out.split_off(out.len() - spaces)
        } else {
            String::new()
        };
        while open.len() > keep {
            if let Some(mark) = open.pop() {
                delimiter(mark, false, &mut out);
            }
        }
        out.push_str(&tail);
        let part = &text[pair[0]..pair[1]];
        let words = part.trim_start();
        out.push_str(&part[..part.len() - words.len()]);
        for mark in &active[keep..] {
            delimiter(mark, true, &mut out);
            open.push(mark);
        }
        if open.contains(&&Mark::Code) {
            out.push_str(words);
        } else {
            escape(words, &mut out);
        }
    }
    while let Some(mark) = open.pop() {
        delimiter(mark, false, &mut out);
    }
    out
}

/// The Markdown a rich field stands for.
pub fn markdown(edit: &TextEdit) -> String {
    if !edit.is_rich() {
        return edit.text.to_string();
    }
    let text: &str = &edit.text;
    let blocks = edit.blocks();
    let mut lines = Vec::new();
    let mut at = 0;
    for (index, line) in text.split('\n').enumerate() {
        let block = blocks.get(index).copied().unwrap_or_default();
        lines.push((block, at..at + line.len()));
        at += line.len() + 1;
    }

    let mut out = String::new();
    let mut previous: Option<(Block, &str)> = None;
    let mut numbers = [0u32; 8];
    let mut in_code = false;
    for (block, range) in lines {
        let raw = &text[range.clone()];
        if raw.is_empty() && !matches!(block, Block::Code | Block::Rule) {
            continue;
        }
        let together = previous.is_some_and(|(b, t)| joined(b, t, block, raw));
        if in_code && block != Block::Code {
            out.push_str("\n```");
            in_code = false;
        }
        if previous.is_some() {
            out.push_str(match (together, previous) {
                (true, _) => "\n",
                (false, Some((Block::Quote, _))) if block == Block::Quote => "\n>\n",
                _ => "\n\n",
            });
        }
        if !block.is_list() {
            numbers = [0; 8];
        }
        let level = usize::from(block.list_level().unwrap_or(0)).min(numbers.len() - 1);
        match block {
            Block::Heading(n) => {
                out.push_str(&"#".repeat(usize::from(n)));
                out.push(' ');
                // Headings draw bold already, so a bold mark on one is not the user's.
                let marks: Vec<_> = edit
                    .marks()
                    .iter()
                    .filter(|m| m.mark != Mark::Bold)
                    .cloned()
                    .collect();
                out.push_str(&inline(text, range, &marks));
            }
            Block::Bullet(_) | Block::Numbered(_) => {
                out.push_str(&"    ".repeat(level));
                numbers[level + 1..].fill(0);
                if matches!(block, Block::Numbered(_)) {
                    numbers[level] += 1;
                    out.push_str(&format!("{}. ", numbers[level]));
                } else {
                    out.push_str("- ");
                }
                let mut start = range.start;
                for (boxed, source) in [(TODO, "[ ] "), (DONE, "[x] ")] {
                    if raw.starts_with(boxed) {
                        out.push_str(source);
                        start += boxed.len();
                    }
                }
                out.push_str(&inline(text, start..range.end, edit.marks()));
            }
            Block::Quote => {
                out.push_str("> ");
                out.push_str(&inline(text, range, edit.marks()));
            }
            Block::Code => {
                if !in_code {
                    out.push_str("```\n");
                    in_code = true;
                }
                out.push_str(raw);
            }
            Block::Rule => out.push_str("---"),
            _ if raw.contains('\t') => {
                let mut start = range.start;
                out.push('|');
                for cell in raw.split('\t') {
                    out.push(' ');
                    out.push_str(&inline(text, start..start + cell.len(), edit.marks()));
                    out.push_str(" |");
                    start += cell.len() + 1;
                }
                if !together {
                    out.push_str("\n|");
                    out.push_str(&" --- |".repeat(raw.split('\t').count()));
                }
            }
            _ => {
                let mut line = inline(text, range, edit.marks());
                escape_start(&mut line);
                out.push_str(&line);
            }
        }
        previous = Some((block, raw));
    }
    if in_code {
        out.push_str("\n```");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOC: &str = "# Vegetarian dinners\n\nThree dinners, **₹1,320** in *total*, see [the plan](https://example.com).\n\n## This week\n\n| Day | Dish | Cost |\n| --- | --- | --- |\n| Mon | Chana masala | ₹420 |\n| Wed | Paneer wraps | ₹510 |\n\n- [ ] Chickpeas, 500 g\n- [x] Paneer, 400 g\n    1. nested\n\n> Soak overnight.\n>\n> Then boil.\n\n---\n\n```\nlet a = *b;\n\nc\n```\n\n~~old~~ and `a_b`";

    #[test]
    fn preserve_table_source_including_alignment_and_empty_cells() {
        let source = "| Name | Value |\n| :--- | ---: |\n| | **5** |";
        let edit = editor(source);
        assert!(!edit.is_rich());
        assert_eq!(markdown(&edit), source);
        assert!(editor("## Title\n\nText").is_rich());
    }

    #[test]
    fn a_document_survives_the_editor() {
        assert_eq!(markdown(&document(DOC)), DOC);
    }

    #[test]
    fn source_marks_are_hidden_from_the_user() {
        let shown = document(DOC).text.to_string();
        for source in ["#", "**", "|", "[ ]", "```", "]("] {
            assert!(!shown.contains(source), "{source} in {shown}");
        }
    }

    #[test]
    fn typed_punctuation_stays_text() {
        for typed in ["# not a heading", "1. not a list", "2 * 3 * 4", "a [b] <c>"] {
            let written = markdown(&TextEdit::new(typed).rich());
            assert_eq!(&*document(&written).text, typed, "{written}");
        }
    }
}
