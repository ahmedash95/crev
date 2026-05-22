use crossterm::event::KeyCode;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusedPane {
    Mrs,
    Detail,
    Diff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContentTab {
    Detail,
    Diff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppAction {
    Continue,
    Quit,
}

pub struct AppState {
    pub focus: FocusedPane,
    pub content_tab: ContentTab,
    pub mr_selected: usize,
    pub detail_scroll: usize,
    pub diff_scroll: usize,
    pub mrs: Vec<String>,
    pub detail_lines: Vec<String>,
    pub diff_lines: Vec<String>,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            focus: FocusedPane::Mrs,
            content_tab: ContentTab::Detail,
            mr_selected: 0,
            detail_scroll: 0,
            diff_scroll: 0,
            mrs: vec![
                "!123 Fix auth".into(),
                "!124 Update deps".into(),
                "!125 Refactor tui".into(),
            ],
            detail_lines: vec![
                "Fix auth".into(),
                "Author: alice".into(),
                "Labels: bug, security".into(),
                String::new(),
                "Validate tokens on every request and reject expired sessions."
                    .into(),
            ],
            diff_lines: vec![
                "@@ -1,3 +1,4 @@".into(),
                " fn main() {".into(),
                "+    auth::validate();".into(),
                "-    // todo".into(),
                " }".into(),
            ],
        }
    }

    pub fn handle_key(&mut self, key: KeyCode) -> AppAction {
        match key {
            KeyCode::Char('q') | KeyCode::Esc => return AppAction::Quit,
            KeyCode::Char('1') => self.focus = FocusedPane::Mrs,
            KeyCode::Char('2') => {
                self.focus = FocusedPane::Detail;
                self.content_tab = ContentTab::Detail;
            }
            KeyCode::Char('3') => {
                self.focus = FocusedPane::Diff;
                self.content_tab = ContentTab::Diff;
            }
            KeyCode::Char('j') | KeyCode::Down => self.move_down(),
            KeyCode::Char('k') | KeyCode::Up => self.move_up(),
            _ => {}
        }

        AppAction::Continue
    }

    fn move_down(&mut self) {
        match self.focus {
            FocusedPane::Mrs => {
                if self.mr_selected + 1 < self.mrs.len() {
                    self.mr_selected += 1;
                }
            }
            FocusedPane::Detail => {
                let max = self.detail_lines.len().saturating_sub(1);
                if self.detail_scroll < max {
                    self.detail_scroll += 1;
                }
            }
            FocusedPane::Diff => {
                let max = self.diff_lines.len().saturating_sub(1);
                if self.diff_scroll < max {
                    self.diff_scroll += 1;
                }
            }
        }
    }

    fn move_up(&mut self) {
        match self.focus {
            FocusedPane::Mrs => {
                if self.mr_selected > 0 {
                    self.mr_selected -= 1;
                }
            }
            FocusedPane::Detail => {
                if self.detail_scroll > 0 {
                    self.detail_scroll -= 1;
                }
            }
            FocusedPane::Diff => {
                if self.diff_scroll > 0 {
                    self.diff_scroll -= 1;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_keys_set_focus_and_tab() {
        let mut state = AppState::new();

        state.handle_key(KeyCode::Char('2'));
        assert_eq!(state.focus, FocusedPane::Detail);
        assert_eq!(state.content_tab, ContentTab::Detail);

        state.handle_key(KeyCode::Char('3'));
        assert_eq!(state.focus, FocusedPane::Diff);
        assert_eq!(state.content_tab, ContentTab::Diff);

        state.handle_key(KeyCode::Char('1'));
        assert_eq!(state.focus, FocusedPane::Mrs);
        assert_eq!(state.content_tab, ContentTab::Diff);
    }

    #[test]
    fn j_k_move_within_focused_pane_only() {
        let mut state = AppState::new();

        state.handle_key(KeyCode::Char('j'));
        assert_eq!(state.mr_selected, 1);
        assert_eq!(state.detail_scroll, 0);
        assert_eq!(state.diff_scroll, 0);

        state.handle_key(KeyCode::Char('2'));
        state.handle_key(KeyCode::Char('j'));
        assert_eq!(state.mr_selected, 1);
        assert_eq!(state.detail_scroll, 1);

        state.handle_key(KeyCode::Char('3'));
        state.handle_key(KeyCode::Char('j'));
        assert_eq!(state.detail_scroll, 1);
        assert_eq!(state.diff_scroll, 1);
    }

    #[test]
    fn focus_switch_preserves_selection() {
        let mut state = AppState::new();

        state.handle_key(KeyCode::Char('j'));
        state.handle_key(KeyCode::Char('j'));
        assert_eq!(state.mr_selected, 2);

        state.handle_key(KeyCode::Char('2'));
        state.handle_key(KeyCode::Char('j'));
        state.handle_key(KeyCode::Char('1'));

        assert_eq!(state.mr_selected, 2);
        assert_eq!(state.detail_scroll, 1);
    }

    #[test]
    fn q_quits() {
        let mut state = AppState::new();
        assert_eq!(state.handle_key(KeyCode::Char('q')), AppAction::Quit);
    }

    #[test]
    fn selection_clamped_at_bounds() {
        let mut state = AppState::new();
        state.mr_selected = state.mrs.len() - 1;

        state.handle_key(KeyCode::Char('j'));
        assert_eq!(state.mr_selected, state.mrs.len() - 1);

        state.focus = FocusedPane::Detail;
        state.detail_scroll = 0;
        state.handle_key(KeyCode::Char('k'));
        assert_eq!(state.detail_scroll, 0);
    }
}
