use pulldown_cmark::{Event, Tag, TagEnd};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};

pub fn render(markdown: &str) -> Vec<Line<'static>> {
    let mut renderer = MarkdownRenderer::default();
    renderer.push(markdown);
    renderer.finish()
}

#[derive(Default)]
struct MarkdownRenderer {
    lines: Vec<Line<'static>>,
    current: Vec<Span<'static>>,
    styles: Vec<Style>,
    list_depth: usize,
    in_code_block: bool,
    code_block: String,
}

impl MarkdownRenderer {
    fn push(&mut self, markdown: &str) {
        for event in pulldown_cmark::Parser::new(markdown) {
            self.handle_event(event);
        }
    }

    fn finish(mut self) -> Vec<Line<'static>> {
        self.flush_line();
        self.lines
    }

    fn handle_event(&mut self, event: Event<'_>) {
        match event {
            Event::Start(tag) => self.start_tag(tag),
            Event::End(tag) => self.end_tag(tag),
            Event::Text(text) => self.text(text.to_string()),
            Event::Code(text) => self.push_span(text.to_string(), Self::code_style()),
            Event::SoftBreak => self.push_span(" ".into(), self.current_style()),
            Event::HardBreak => self.flush_line(),
            Event::Rule => {
                self.flush_line();
                self.lines.push(Line::from(Span::styled(
                    "─".repeat(32),
                    Style::default().fg(Color::DarkGray),
                )));
            }
            _ => {}
        }
    }

    fn start_tag(&mut self, tag: Tag<'_>) {
        match tag {
            Tag::Heading { level, .. } => {
                self.flush_line();
                self.styles.push(Self::heading_style(level as u8));
            }
            Tag::Paragraph => self.flush_line(),
            Tag::Strong => self.styles.push(
                self.current_style().add_modifier(Modifier::BOLD),
            ),
            Tag::Emphasis => self.styles.push(
                self.current_style().add_modifier(Modifier::ITALIC),
            ),
            Tag::Strikethrough => self.styles.push(
                self.current_style().add_modifier(Modifier::CROSSED_OUT),
            ),
            Tag::Link { .. } => {
                self.styles.push(
                    Style::default()
                        .fg(Color::Blue)
                        .add_modifier(Modifier::UNDERLINED),
                );
            }
            Tag::List(_) => {
                self.flush_line();
                self.list_depth = self.list_depth.saturating_add(1);
            }
            Tag::Item => {
                self.flush_line();
                let indent = "  ".repeat(self.list_depth.saturating_sub(1));
                self.push_span(
                    format!("{indent}• "),
                    Style::default().fg(Color::Yellow),
                );
            }
            Tag::CodeBlock(_) => {
                self.flush_line();
                self.in_code_block = true;
                self.code_block.clear();
            }
            Tag::BlockQuote(_) => {
                self.flush_line();
                self.styles.push(Style::default().fg(Color::Gray));
                self.push_span("▏ ".into(), self.current_style());
            }
            _ => {}
        }
    }

    fn end_tag(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Heading { .. } | TagEnd::Paragraph => self.flush_line(),
            TagEnd::Strong | TagEnd::Emphasis | TagEnd::Strikethrough | TagEnd::Link => {
                self.styles.pop();
            }
            TagEnd::List(_) => {
                self.list_depth = self.list_depth.saturating_sub(1);
                self.flush_line();
            }
            TagEnd::Item => self.flush_line(),
            TagEnd::CodeBlock => {
                if self.code_block.is_empty() {
                    self.lines.push(Line::from(""));
                } else {
                    for line in self.code_block.lines() {
                        self.lines.push(Line::from(Span::styled(
                            format!("  {line}"),
                            Self::code_style(),
                        )));
                    }
                }
                self.in_code_block = false;
                self.code_block.clear();
            }
            TagEnd::BlockQuote(_) => {
                self.styles.pop();
                self.flush_line();
            }
            _ => {}
        }
    }

    fn text(&mut self, text: String) {
        if self.in_code_block {
            self.code_block.push_str(&text);
            return;
        }

        self.push_span(text, self.current_style());
    }

    fn push_span(&mut self, text: String, style: Style) {
        if text.is_empty() {
            return;
        }

        self.current.push(Span::styled(text, style));
    }

    fn flush_line(&mut self) {
        if self.current.is_empty() {
            if self.lines.last().is_some_and(|line| !line.spans.is_empty()) {
                self.lines.push(Line::from(""));
            }
            return;
        }

        self.lines.push(Line::from(std::mem::take(&mut self.current)));
    }

    fn current_style(&self) -> Style {
        self.styles.last().copied().unwrap_or_default()
    }

    fn heading_style(level: u8) -> Style {
        let color = match level {
            1 => Color::Cyan,
            2 => Color::Yellow,
            _ => Color::Green,
        };

        Style::default()
            .fg(color)
            .add_modifier(Modifier::BOLD)
    }

    fn code_style() -> Style {
        Style::default().fg(Color::Magenta)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_heading_and_list() {
        let lines = render("## Description\n\n- first\n- second");
        let text: String = lines
            .iter()
            .flat_map(|line| line.spans.iter().map(|span| span.content.as_ref()))
            .collect::<Vec<_>>()
            .join("\n");

        assert!(text.contains("Description"));
        assert!(text.contains("first"));
        assert!(text.contains("second"));
    }

    #[test]
    fn renders_inline_code() {
        let lines = render("Use `cargo test` here.");
        let text: String = lines
            .iter()
            .flat_map(|line| line.spans.iter().map(|span| span.content.as_ref()))
            .collect::<Vec<_>>()
            .join("");

        assert!(text.contains("cargo test"));
    }
}
