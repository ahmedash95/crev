use std::path::Path;
use std::sync::OnceLock;

use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use syntect::easy::HighlightLines;
use syntect::highlighting::{FontStyle, Style as SyntectStyle, Theme, ThemeSet};
use syntect::parsing::SyntaxSet;
use syntect::util::LinesWithEndings;
use syntect_tui::translate_font_style;

use crate::terminal_theme::TerminalColorScheme;

pub struct SyntaxText {
    lines: Vec<Line<'static>>,
    line_offset: usize,
}

static SYNTAX_SET: OnceLock<SyntaxSet> = OnceLock::new();
static DARK_THEME: OnceLock<Theme> = OnceLock::new();
static LIGHT_THEME: OnceLock<Theme> = OnceLock::new();

fn syntax_set() -> &'static SyntaxSet {
    SYNTAX_SET.get_or_init(SyntaxSet::load_defaults_newlines)
}

fn load_theme(name: &str) -> Theme {
    let mut theme_set = ThemeSet::load_defaults();
    theme_set
        .themes
        .remove(name)
        .unwrap_or_else(|| panic!("syntect default theme {name} should exist"))
}

fn syntax_theme(scheme: TerminalColorScheme) -> &'static Theme {
    match scheme {
        TerminalColorScheme::Dark => {
            DARK_THEME.get_or_init(|| load_theme(TerminalColorScheme::Dark.syntax_theme_name()))
        }
        TerminalColorScheme::Light => {
            LIGHT_THEME.get_or_init(|| load_theme(TerminalColorScheme::Light.syntax_theme_name()))
        }
    }
}

impl SyntaxText {
    pub fn highlight(
        content: &str,
        file_path: &Path,
        scheme: TerminalColorScheme,
    ) -> anyhow::Result<Self> {
        let plain_text = syntax_set().find_syntax_plain_text();
        let syntax = match syntax_set().find_syntax_for_file(file_path) {
            Ok(Some(syntax)) => syntax,
            _ => plain_text,
        };

        let preamble = highlight_preamble(file_path);
        let line_offset = preamble.map(|text| text.lines().count()).unwrap_or(0);
        let source = match preamble {
            Some(prefix) => format!("{prefix}\n{content}"),
            None => content.to_string(),
        };

        let mut highlighter = HighlightLines::new(syntax, syntax_theme(scheme));
        let mut lines = Vec::new();

        for line in LinesWithEndings::from(&source) {
            let highlighted = highlighter.highlight_line(line, syntax_set())?;
            let mut spans = Vec::new();
            for (style, text) in highlighted {
                // `LinesWithEndings` keeps `\n` on the last token; Ratatui omits `\n` graphemes when
                // measuring/rendering, so strip them here to match `Paragraph` width accounting.
                let text = text.trim_end_matches(['\r', '\n']);
                if text.is_empty() {
                    continue;
                }
                spans.push(Span::styled(
                    text.to_string(),
                    syntect_style_to_tui(&style, scheme),
                ));
            }
            if spans.is_empty() && !line.is_empty() {
                let line_text = line.trim_end_matches(['\r', '\n']);
                if !line_text.is_empty() {
                    spans.push(Span::styled(
                        line_text.to_string(),
                        Style::default().fg(scheme.default_text_color()),
                    ));
                }
            }
            lines.push(Line::from(spans));
        }

        Ok(Self { lines, line_offset })
    }

    pub fn line(&self, diff_line_index: usize) -> Option<&Line<'static>> {
        self.lines.get(diff_line_index + self.line_offset)
    }

    pub fn is_highlighted(&self, diff_line_index: usize) -> bool {
        self.line(diff_line_index)
            .is_some_and(|line| line.spans.len() > 1)
    }
}

/// Syntect needs language context that diff hunks often omit (e.g. PHP requires `<?php`).
fn highlight_preamble(file_path: &Path) -> Option<&'static str> {
    if is_php_path(file_path) {
        Some("<?php")
    } else {
        None
    }
}

fn is_php_path(file_path: &Path) -> bool {
    let path = file_path.to_string_lossy().to_ascii_lowercase();
    const PHP_SUFFIXES: [&str; 7] = [".php", ".phtml", ".php3", ".php4", ".php5", ".phps", ".ctp"];
    PHP_SUFFIXES.iter().any(|suffix| path.ends_with(suffix))
}

fn syntect_style_to_tui(style: &SyntectStyle, scheme: TerminalColorScheme) -> Style {
    let mut ratatui_style = Style::default().fg(syntax_foreground(style.foreground, scheme));

    if let Ok(modifiers) = translate_font_style(style.font_style) {
        ratatui_style = ratatui_style.add_modifier(modifiers);
    } else {
        if style.font_style.contains(FontStyle::BOLD) {
            ratatui_style = ratatui_style.add_modifier(Modifier::BOLD);
        }
        if style.font_style.contains(FontStyle::ITALIC) {
            ratatui_style = ratatui_style.add_modifier(Modifier::ITALIC);
        }
        if style.font_style.contains(FontStyle::UNDERLINE) {
            ratatui_style = ratatui_style.add_modifier(Modifier::UNDERLINED);
        }
    }

    ratatui_style
}

/// Foreground only — syntect theme backgrounds clash with the diff pane in Ratatui.
fn syntax_foreground(color: syntect::highlighting::Color, scheme: TerminalColorScheme) -> Color {
    if color.a == 0 {
        return scheme.default_text_color();
    }

    let indexed = rgb_to_xterm256(color.r, color.g, color.b);
    ensure_visible(indexed, scheme)
}

fn rgb_to_xterm256(r: u8, g: u8, b: u8) -> Color {
    if r == g && g == b {
        if r < 8 {
            return Color::Indexed(234);
        }
        if r > 248 {
            return Color::Indexed(255);
        }
        let index = 232 + (r.saturating_sub(8) / 10);
        return Color::Indexed(index);
    }

    let r = (u16::from(r) * 5 / 255) as u8;
    let g = (u16::from(g) * 5 / 255) as u8;
    let b = (u16::from(b) * 5 / 255) as u8;
    Color::Indexed(16 + 36 * r + 6 * g + b)
}

fn ensure_visible(color: Color, scheme: TerminalColorScheme) -> Color {
    let Color::Indexed(index) = color else {
        return color;
    };

    match scheme {
        TerminalColorScheme::Dark => match index {
            0..=15 | 232..=243 => Color::Indexed(index.saturating_add(60).min(255)),
            _ => Color::Indexed(index),
        },
        TerminalColorScheme::Light => match index {
            250..=255 | 231 => Color::Indexed(236),
            244..=249 => Color::Indexed(index.saturating_sub(45).max(236)),
            _ => Color::Indexed(index),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highlights_rust_source_lines() {
        let source = "use ratatui::Frame;\n\nfn main() {}";
        let syntax =
            SyntaxText::highlight(source, Path::new("src/main.rs"), TerminalColorScheme::Dark)
                .unwrap();
        let line = syntax.line(0).unwrap();
        assert!(line.spans.len() > 1);
        assert!(syntax.is_highlighted(0));
    }

    #[test]
    fn spans_omit_trailing_line_endings_from_syntect_tokens() {
        let syntax = SyntaxText::highlight(
            "fn x() {}\nlet y = 1;",
            Path::new("a.rs"),
            TerminalColorScheme::Dark,
        )
        .unwrap();
        for line in &syntax.lines {
            for span in &line.spans {
                assert!(
                    !span.content.ends_with('\n') && !span.content.ends_with('\r'),
                    "line-ending graphemes skew Paragraph width versus Span::width: {:?}",
                    span.content
                );
            }
        }
    }

    #[test]
    fn highlights_php_without_opening_tag_in_diff() {
        let source = "$name = 'world';\necho $name;";
        let syntax =
            SyntaxText::highlight(source, Path::new("src/User.php"), TerminalColorScheme::Dark)
                .unwrap();
        let line = syntax.line(0).unwrap();
        assert!(
            line.spans.len() > 1,
            "expected PHP tokens to be highlighted without <?php in diff"
        );
        assert!(syntax.is_highlighted(0));
    }

    #[test]
    fn php_preamble_is_not_mapped_to_diff_lines() {
        let source = "return $value;";
        let syntax =
            SyntaxText::highlight(source, Path::new("helpers.php"), TerminalColorScheme::Dark)
                .unwrap();
        let line = syntax.line(0).unwrap();
        let text: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
        assert!(text.contains("return"));
        assert!(!text.contains("<?php"));
    }

    #[test]
    fn uses_distinct_indexed_colors_for_rust_tokens() {
        let source = "let count = 42;\nconst NAME: &str = \"hi\";";
        let syntax =
            SyntaxText::highlight(source, Path::new("main.rs"), TerminalColorScheme::Dark).unwrap();
        let line = syntax.line(0).unwrap();
        let colors: Vec<Color> = line.spans.iter().filter_map(|span| span.style.fg).collect();
        assert!(colors.len() > 1);
        assert!(
            colors
                .iter()
                .any(|color| matches!(color, Color::Indexed(_)))
        );
        assert!(colors.windows(2).any(|pair| pair[0] != pair[1]));
    }

    #[test]
    fn invisible_black_maps_to_visible_gray_on_dark_background() {
        let style = SyntectStyle {
            foreground: syntect::highlighting::Color {
                r: 0,
                g: 0,
                b: 0,
                a: 255,
            },
            ..Default::default()
        };
        let fg = syntax_foreground(style.foreground, TerminalColorScheme::Dark);
        assert!(matches!(fg, Color::Indexed(idx) if idx >= 234));
    }

    #[test]
    fn invisible_white_maps_to_visible_gray_on_light_background() {
        let style = SyntectStyle {
            foreground: syntect::highlighting::Color {
                r: 255,
                g: 255,
                b: 255,
                a: 255,
            },
            ..Default::default()
        };
        let fg = syntax_foreground(style.foreground, TerminalColorScheme::Light);
        assert!(matches!(fg, Color::Indexed(idx) if idx <= 249));
    }

    #[test]
    fn light_and_dark_schemes_use_different_theme_tokens() {
        let source = "fn main() {}";
        let dark =
            SyntaxText::highlight(source, Path::new("main.rs"), TerminalColorScheme::Dark).unwrap();
        let light = SyntaxText::highlight(source, Path::new("main.rs"), TerminalColorScheme::Light)
            .unwrap();
        let dark_colors: Vec<Color> = dark
            .line(0)
            .unwrap()
            .spans
            .iter()
            .filter_map(|s| s.style.fg)
            .collect();
        let light_colors: Vec<Color> = light
            .line(0)
            .unwrap()
            .spans
            .iter()
            .filter_map(|s| s.style.fg)
            .collect();
        assert_ne!(dark_colors, light_colors);
    }
}
