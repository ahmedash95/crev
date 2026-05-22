mod state;
mod ui;

use std::io::{self, stdout};
use std::time::Duration;

use crossterm::ExecutableCommand;
use crossterm::event::{self, Event, KeyEventKind};
use crossterm::terminal::{
    DisableLineWrap, EnableLineWrap, EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode,
    enable_raw_mode,
};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;

use crate::mr::MergeRequest;

use state::{AppAction, AppState};

use crate::terminal_theme::TerminalColorScheme;

pub fn run(
    mrs: Vec<MergeRequest>,
    project_label: String,
    glab: crate::glab::GlabClient,
) -> anyhow::Result<()> {
    let color_scheme = TerminalColorScheme::detect();

    enable_raw_mode()?;
    stdout().execute(EnterAlternateScreen)?;
    // Disable terminal-level auto-wrap (DECAWM). ratatui already lays out every cell at an
    // explicit (x, y); allowing the terminal to auto-wrap at the screen edge caused content from
    // the right-hand diff pane to spill onto column 0 of the next row (i.e. on top of the MR
    // list). With wrap off, any character past the screen edge is simply dropped, which is fine
    // because our diff pane wraps content internally via `wrap_lines_to_width`.
    stdout().execute(DisableLineWrap)?;

    let backend = CrosstermBackend::new(stdout());
    let mut terminal = Terminal::new(backend)?;
    let mut state = AppState::new(mrs, project_label, glab, color_scheme);
    let result = run_loop(&mut terminal, &mut state);

    let _ = stdout().execute(EnableLineWrap);
    disable_raw_mode()?;
    stdout().execute(LeaveAlternateScreen)?;

    result
}

fn run_loop(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    state: &mut AppState,
) -> anyhow::Result<()> {
    loop {
        if state.take_pending_full_redraw() {
            // Force a real terminal-level clear (escape sequence) so stale glyphs from the
            // previous diff content cannot survive a partial-buffer diff.
            terminal.clear()?;
        }
        terminal.draw(|frame| ui::draw(frame, state))?;

        if event::poll(Duration::from_millis(100))? {
            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press {
                    if state.handle_key(key.code) == AppAction::Quit {
                        break;
                    }
                }
            }
        }

        state.poll_diff_fetch();
        state.poll_diff_highlight();
    }

    Ok(())
}
