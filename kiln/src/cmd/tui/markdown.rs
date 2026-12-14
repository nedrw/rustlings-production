//! Markdown → ratatui lines for the step body.
//!
//! The bodies are CommonMark plus GFM tables (the same subset `kiln site` renders, `site/render.rs`),
//! so the pull parser is the dependency kiln already has — no second markdown renderer. Only the
//! handful of things a step body uses get a terminal style: headings, emphasis, inline code, code
//! blocks, lists, quotes, rules, tables and links.

use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};

/// Render one step body (front matter already stripped) as lines a `Paragraph` can show.
#[must_use]
pub(super) fn lines(markdown: &str) -> Vec<Line<'static>> {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    let mut renderer = Renderer::default();
    for event in Parser::new_ext(markdown, options) {
        renderer.event(event);
    }
    renderer.finish()
}

#[derive(Default)]
struct Renderer {
    out: Vec<Line<'static>>,
    current: Vec<Span<'static>>,
    style: Style,
    styles: Vec<Style>,
    code_block: bool,
    quote_depth: usize,
    lists: Vec<Option<u64>>,
    item_prefix: Option<String>,
    item_depth: usize,
    cell_index: usize,
}

impl Renderer {
    fn event(&mut self, event: Event<'_>) {
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag),
            Event::Text(text) => self.text(&text),
            Event::Code(code) => {
                self.ensure_prefix();
                let style = Self::inline_code();
                self.current.push(Span::styled(code.into_string(), style));
            }
            Event::SoftBreak => {
                if !self.current.is_empty() {
                    self.current.push(Span::raw(" "));
                }
            }
            Event::HardBreak => self.flush_line(),
            Event::Rule => {
                self.flush_line();
                self.push_blank();
                self.out.push(Line::from(Span::styled(
                    "────────────────",
                    Style::default().fg(Color::DarkGray),
                )));
                self.push_blank();
            }
            // HTML, math, footnotes and task-list markers are not used by step bodies; keeping the
            // text of them would be noise, so they are left out rather than guessed at.
            _ => {}
        }
    }

    fn start(&mut self, tag: Tag<'_>) {
        match tag {
            Tag::Paragraph => {}
            Tag::Heading { level, .. } => {
                self.push_blank();
                let colour = match level {
                    HeadingLevel::H1 => Color::Cyan,
                    HeadingLevel::H2 => Color::Yellow,
                    _ => Color::Blue,
                };
                self.enter(|style| style.fg(colour).add_modifier(Modifier::BOLD));
            }
            Tag::BlockQuote(_) => self.quote_depth += 1,
            Tag::CodeBlock(_) => {
                self.flush_line();
                self.code_block = true;
            }
            Tag::List(start) => self.lists.push(start),
            Tag::Item => {
                self.item_depth += 1;
                let indent = "  ".repeat(self.lists.len().saturating_sub(1));
                let bullet = match self.lists.last_mut() {
                    Some(Some(number)) => {
                        let shown = *number;
                        *number = number.saturating_add(1);
                        format!("{shown}. ")
                    }
                    _ => "• ".to_owned(),
                };
                self.item_prefix = Some(format!("{indent}{bullet}"));
            }
            Tag::Emphasis => self.enter(|style| style.add_modifier(Modifier::ITALIC)),
            Tag::Strong => self.enter(|style| style.add_modifier(Modifier::BOLD)),
            Tag::Strikethrough => self.enter(|style| style.add_modifier(Modifier::CROSSED_OUT)),
            Tag::Link { .. } => {
                self.enter(|style| style.fg(Color::Blue).add_modifier(Modifier::UNDERLINED));
            }
            Tag::TableCell => {
                if self.cell_index > 0 {
                    self.current
                        .push(Span::styled(" │ ", Style::default().fg(Color::DarkGray)));
                }
            }
            Tag::Table(_) => {
                self.push_blank();
            }
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Paragraph => {
                self.flush_line();
                if self.item_depth == 0 && self.quote_depth == 0 {
                    self.push_blank();
                }
            }
            TagEnd::Heading(_) => {
                self.flush_line();
                self.leave();
                self.push_blank();
            }
            TagEnd::BlockQuote(_) => {
                self.flush_line();
                self.quote_depth = self.quote_depth.saturating_sub(1);
                self.push_blank();
            }
            TagEnd::CodeBlock => {
                self.code_block = false;
                self.push_blank();
            }
            TagEnd::List(_) => {
                self.lists.pop();
                if self.item_depth == 0 {
                    self.push_blank();
                }
            }
            TagEnd::Item => {
                self.flush_line();
                self.item_depth = self.item_depth.saturating_sub(1);
                if self.item_depth == 0 {
                    self.item_prefix = None;
                }
            }
            TagEnd::Emphasis | TagEnd::Strong | TagEnd::Strikethrough => self.leave(),
            TagEnd::Link => self.leave(),
            TagEnd::TableCell => self.cell_index += 1,
            TagEnd::TableRow => {
                self.flush_line();
                self.cell_index = 0;
            }
            TagEnd::TableHead => {
                self.flush_line();
                self.cell_index = 0;
            }
            TagEnd::Table => {
                self.flush_line();
                self.push_blank();
            }
            _ => {}
        }
    }

    fn text(&mut self, text: &str) {
        if self.code_block {
            for line in text.split('\n') {
                if line.is_empty() && text.ends_with('\n') && line.is_empty() {
                    continue;
                }
                self.out.push(Line::from(Span::styled(
                    format!("  {line}"),
                    Style::default().fg(Color::LightCyan),
                )));
            }
            return;
        }
        let style = self.style;
        for (index, part) in text.split('\n').enumerate() {
            if index > 0 {
                self.flush_line();
            }
            if part.is_empty() {
                continue;
            }
            self.ensure_prefix();
            self.current.push(Span::styled(part.to_owned(), style));
        }
    }

    /// The prefix of the current line: a list bullet once, the quote bar on every line.
    fn ensure_prefix(&mut self) {
        if self.current.is_empty() && self.quote_depth > 0 {
            let bar = "│ ".repeat(self.quote_depth);
            self.current
                .push(Span::styled(bar, Style::default().fg(Color::DarkGray)));
        }
        if let Some(prefix) = self.item_prefix.take() {
            self.current.push(Span::raw(prefix));
        }
    }

    fn enter(&mut self, style: impl FnOnce(Style) -> Style) {
        self.styles.push(self.style);
        self.style = style(self.style);
    }

    fn leave(&mut self) {
        if let Some(previous) = self.styles.pop() {
            self.style = previous;
        }
    }

    fn flush_line(&mut self) {
        if self.current.is_empty() {
            return;
        }
        self.out.push(Line::from(std::mem::take(&mut self.current)));
    }

    fn push_blank(&mut self) {
        let last_is_blank = self
            .out
            .last()
            .is_some_and(|line| line.spans.iter().all(|span| span.content.is_empty()));
        if !self.out.is_empty() && !last_is_blank {
            self.out.push(Line::default());
        }
    }

    fn finish(mut self) -> Vec<Line<'static>> {
        self.flush_line();
        while self
            .out
            .last()
            .is_some_and(|line| line.spans.iter().all(|span| span.content.is_empty()))
        {
            self.out.pop();
        }
        self.out
    }

    fn inline_code() -> Style {
        Style::default().fg(Color::Yellow)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(lines: &[Line<'_>]) -> Vec<String> {
        lines
            .iter()
            .map(|line| {
                line.spans
                    .iter()
                    .map(|span| span.content.as_ref())
                    .collect::<String>()
            })
            .collect()
    }

    #[test]
    fn headings_and_paragraphs_become_lines_with_blank_separation() {
        let lines = lines("# Title\n\nA paragraph with `code` in it.\n\nSecond one.");
        assert_eq!(
            text(&lines),
            [
                "Title",
                "",
                "A paragraph with code in it.",
                "",
                "Second one."
            ]
        );
        assert!(
            lines[0].spans[0]
                .style
                .add_modifier
                .contains(Modifier::BOLD)
        );
    }

    #[test]
    fn code_blocks_keep_their_lines_indented() {
        let lines = lines("Before.\n\n```rust\nfn main() {}\nlet x = 1;\n```\n\nAfter.");
        let rendered = text(&lines);
        assert!(
            rendered.iter().any(|line| line == "  fn main() {}"),
            "{rendered:?}"
        );
        assert!(
            rendered.iter().any(|line| line == "  let x = 1;"),
            "{rendered:?}"
        );
    }

    #[test]
    fn lists_get_bullets_and_ordered_numbers() {
        let bullets = lines("- one\n- two");
        assert_eq!(text(&bullets), ["• one", "• two"]);
        let ordered = lines("1. first\n2. second");
        assert_eq!(text(&ordered), ["1. first", "2. second"]);
    }

    #[test]
    fn tables_keep_their_cells_on_one_line_each() {
        let lines = lines("| a | b |\n|---|---|\n| 1 | 2 |");
        let rendered = text(&lines);
        assert!(
            rendered
                .iter()
                .any(|line| line.contains("a") && line.contains('│') && line.contains("b")),
            "{rendered:?}"
        );
    }
}
