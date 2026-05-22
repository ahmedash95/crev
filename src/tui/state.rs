use crossterm::event::KeyCode;

use crate::mr::{format_detail_lines, format_list_item, MergeRequest};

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
    pub project_label: String,
    pub mrs: Vec<MergeRequest>,
    pub mr_labels: Vec<String>,
    pub detail_lines: Vec<String>,
    pub diff_lines: Vec<String>,
}

impl AppState {
    pub fn new(mrs: Vec<MergeRequest>, project_label: String) -> Self {
        let mr_labels = mrs.iter().map(format_list_item).collect();

        let mut state = Self {
            focus: FocusedPane::Mrs,
            content_tab: ContentTab::Detail,
            mr_selected: 0,
            detail_scroll: 0,
            diff_scroll: 0,
            project_label,
            mrs,
            mr_labels,
            detail_lines: Vec::new(),
            diff_lines: vec![
                "Diff view coming in a later task.".into(),
                String::new(),
                "Select an MR and switch to [3] Diff.".into(),
            ],
        };

        state.sync_detail();
        state
    }

    #[cfg(test)]
    pub fn with_test_data() -> Self {
        let json = include_str!("../../tests/fixtures/mr_list.json");
        let mrs = crate::mr::parse_mr_list(json).unwrap();
        Self::new(mrs, "gitlab-org/cli".into())
    }

    pub fn sync_detail(&mut self) {
        self.detail_lines = self
            .mrs
            .get(self.mr_selected)
            .map(format_detail_lines)
            .unwrap_or_else(|| vec!["No merge request selected.".into()]);
        self.detail_scroll = 0;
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
                    self.sync_detail();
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
                    self.sync_detail();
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
        let mut state = AppState::with_test_data();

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
        let mut state = AppState::with_test_data();

        state.handle_key(KeyCode::Char('j'));
        assert_eq!(state.mr_selected, 1);
        assert_eq!(state.detail_scroll, 0);

        state.handle_key(KeyCode::Char('2'));
        state.handle_key(KeyCode::Char('j'));
        assert_eq!(state.mr_selected, 1);
        assert!(state.detail_scroll > 0);

        state.handle_key(KeyCode::Char('3'));
        state.handle_key(KeyCode::Char('j'));
        assert!(state.diff_scroll > 0);
    }

    #[test]
    fn mr_selection_updates_detail() {
        let mut state = AppState::with_test_data();
        let first_title = state.detail_lines.first().cloned().unwrap();

        state.handle_key(KeyCode::Char('j'));
        assert_ne!(state.detail_lines.first().cloned().unwrap(), first_title);
    }

    #[test]
    fn focus_switch_preserves_selection() {
        let mut state = AppState::with_test_data();

        state.handle_key(KeyCode::Char('j'));
        assert_eq!(state.mr_selected, 1);

        state.handle_key(KeyCode::Char('2'));
        state.handle_key(KeyCode::Char('j'));
        let detail_scroll = state.detail_scroll;
        state.handle_key(KeyCode::Char('1'));

        assert_eq!(state.mr_selected, 1);
        assert_eq!(state.detail_scroll, detail_scroll);
    }

    #[test]
    fn q_quits() {
        let mut state = AppState::with_test_data();
        assert_eq!(state.handle_key(KeyCode::Char('q')), AppAction::Quit);
    }
}
