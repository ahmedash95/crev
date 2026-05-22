mod state;
mod ui;

use std::io::{self, stdout};
use std::time::Duration;

use crossterm::event::{self, Event, KeyEventKind};
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use crossterm::ExecutableCommand;
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;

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

    let backend = CrosstermBackend::new(stdout());
    let mut terminal = Terminal::new(backend)?;
    let mut state = AppState::new(mrs, project_label, glab, color_scheme);
    let result = run_loop(&mut terminal, &mut state);

    disable_raw_mode()?;
    stdout().execute(LeaveAlternateScreen)?;

    result
}

fn run_loop(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    state: &mut AppState,
) -> anyhow::Result<()> {
    loop {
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
