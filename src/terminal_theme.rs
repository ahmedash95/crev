use std::env;

use ratatui::style::{Color, Modifier, Style};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TerminalColorScheme {
    #[default]
    Dark,
    Light,
}

impl TerminalColorScheme {
    /// Detect terminal background before entering raw mode (OSC query + COLORFGBG).
    pub fn detect() -> Self {
        Self::from_env().unwrap_or_else(|| match terminal_light::luma() {
            Ok(luma) if luma > 0.6 => Self::Light,
            Ok(_) => Self::Dark,
            Err(_) => Self::Dark,
        })
    }

    fn from_env() -> Option<Self> {
        let value = env::var("CREV_COLOR_SCHEME").ok()?;
        match value.to_ascii_lowercase().as_str() {
            "light" => Some(Self::Light),
            "dark" => Some(Self::Dark),
            _ => None,
        }
    }

    pub fn syntax_theme_name(self) -> &'static str {
        match self {
            Self::Dark => "base16-eighties.dark",
            Self::Light => "InspiredGitHub",
        }
    }

    pub fn default_text_color(self) -> Color {
        match self {
            Self::Dark => Color::Gray,
            Self::Light => Color::DarkGray,
        }
    }

    pub fn diff_addition_bg(self) -> Color {
        match self {
            // Soft green wash — vivid indexed greens (e.g. 22) read too heavy on dark terminals.
            Self::Dark => Color::Rgb(24, 42, 29),
            Self::Light => Color::Indexed(194),
        }
    }

    pub fn diff_deletion_bg(self) -> Color {
        match self {
            Self::Dark => Color::Rgb(42, 24, 24),
            Self::Light => Color::Indexed(224),
        }
    }

    pub fn diff_addition_prefix_fg(self) -> Color {
        match self {
            Self::Dark => Color::LightGreen,
            Self::Light => Color::Green,
        }
    }

    pub fn diff_deletion_prefix_fg(self) -> Color {
        match self {
            Self::Dark => Color::LightRed,
            Self::Light => Color::Red,
        }
    }

    pub fn list_selection_style(self, active: bool) -> Style {
        if active {
            match self {
                Self::Dark => Style::default()
                    .bg(Color::Indexed(238))
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
                Self::Light => Style::default()
                    .bg(Color::Indexed(252))
                    .fg(Color::Blue)
                    .add_modifier(Modifier::BOLD),
            }
        } else {
            Style::default().add_modifier(Modifier::DIM)
        }
    }

    pub fn file_tree_addition_fg(self) -> Color {
        match self {
            Self::Dark => Color::Indexed(108),
            Self::Light => Color::Indexed(28),
        }
    }

    pub fn file_tree_deletion_fg(self) -> Color {
        match self {
            Self::Dark => Color::Indexed(167),
            Self::Light => Color::Indexed(124),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_env_override_values() {
        assert_eq!(
            TerminalColorScheme::from_env(),
            env::var("CREV_COLOR_SCHEME").ok().and_then(|value| {
                match value.to_ascii_lowercase().as_str() {
                    "light" => Some(TerminalColorScheme::Light),
                    "dark" => Some(TerminalColorScheme::Dark),
                    _ => None,
                }
            })
        );
    }
}
