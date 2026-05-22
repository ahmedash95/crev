use std::collections::HashMap;

use crossterm::event::KeyCode;
use ratatui::text::Line;
use ratatui::widgets::ListState;

use crate::diff::{
    build_file_tree, parse_unified_diff, render_file_lines, selectable_file_indices,
    FileTreeEntry, ParsedDiff,
};
use crate::glab::GlabClient;
use crate::mr::{build_detail_content, MergeRequest};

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
pub enum DiffSubFocus {
    FileTree,
    Hunks,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiffLoadState {
    Idle,
    Loading,
    Loaded,
    Error(String),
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
    pub mr_list_state: ListState,
    pub detail_scroll: usize,
    pub diff_scroll: usize,
    pub diff_subfocus: DiffSubFocus,
    pub file_tree_state: ListState,
    pub project_label: String,
    pub mrs: Vec<MergeRequest>,
    pub detail_content: Vec<Line<'static>>,
    pub glab: GlabClient,
    pub diff_cache: HashMap<u64, ParsedDiff>,
    pub diff_load_state: DiffLoadState,
    pub diff_loaded_iid: Option<u64>,
    pub file_tree: Vec<FileTreeEntry>,
    pub file_selected: usize,
    fetch_count: usize,
}

impl AppState {
    pub fn new(mrs: Vec<MergeRequest>, project_label: String, glab: GlabClient) -> Self {
        let mut mr_list_state = ListState::default();
        mr_list_state.select(Some(0));

        let file_tree_state = ListState::default();

        let mut state = Self {
            focus: FocusedPane::Mrs,
            content_tab: ContentTab::Detail,
            mr_selected: 0,
            mr_list_state,
            detail_scroll: 0,
            diff_scroll: 0,
            diff_subfocus: DiffSubFocus::FileTree,
            file_tree_state,
            project_label,
            mrs,
            detail_content: Vec::new(),
            glab,
            diff_cache: HashMap::new(),
            diff_load_state: DiffLoadState::Idle,
            diff_loaded_iid: None,
            file_tree: Vec::new(),
            file_selected: 0,
            fetch_count: 0,
        };

        state.sync_detail();
        state
    }

    #[cfg(test)]
    pub fn with_test_data() -> Self {
        let json = include_str!("../../tests/fixtures/mr_list.json");
        let mrs = crate::mr::parse_mr_list(json).unwrap();
        let mut state = Self::new(
            mrs,
            "gitlab-org/cli".into(),
            GlabClient::new(crate::config::ProjectTarget::GitLabRepo(
                "gitlab-org/cli".into(),
            )),
        );

        let patch = include_str!("../../tests/fixtures/mr_diff.patch");
        let parsed = parse_unified_diff(patch);
        state.diff_cache.insert(3310, parsed);
        state
    }

    #[cfg(test)]
    pub fn load_fixture_diff(&mut self) {
        let iid = self.selected_mr().map(|mr| mr.iid);
        if let Some(iid) = iid {
            if !self.diff_cache.contains_key(&iid) {
                let patch = include_str!("../../tests/fixtures/mr_diff.patch");
                self.diff_cache
                    .insert(iid, parse_unified_diff(patch));
            }
            if let Some(parsed) = self.diff_cache.get(&iid).cloned() {
                self.apply_parsed_diff(iid, parsed);
            }
        }
    }

    pub fn selected_mr(&self) -> Option<&MergeRequest> {
        self.mrs.get(self.mr_selected)
    }

    pub fn selected_mr_iid(&self) -> Option<u64> {
        self.selected_mr().map(|mr| mr.iid)
    }

    pub fn sync_detail(&mut self) {
        self.detail_content = self
            .mrs
            .get(self.mr_selected)
            .map(build_detail_content)
            .unwrap_or_else(|| vec![Line::from("No merge request selected.")]);
        self.detail_scroll = 0;
        self.mr_list_state.select(Some(self.mr_selected));
        self.reset_diff_view();
    }

    fn reset_diff_view(&mut self) {
        self.file_selected = 0;
        self.diff_scroll = 0;
        self.file_tree.clear();
        self.file_tree_state.select(None);
        self.diff_loaded_iid = None;
        self.diff_load_state = DiffLoadState::Idle;
    }

    pub fn ensure_diff_loaded(&mut self) {
        let Some(iid) = self.selected_mr_iid() else {
            return;
        };

        if self.diff_loaded_iid == Some(iid) {
            return;
        }

        if let Some(parsed) = self.diff_cache.get(&iid).cloned() {
            self.apply_parsed_diff(iid, parsed);
            return;
        }

        self.diff_load_state = DiffLoadState::Loading;
        self.fetch_count += 1;
        match self.glab.fetch_mr_diff(iid) {
            Ok(raw) => {
                let parsed = parse_unified_diff(&raw);
                self.diff_cache.insert(iid, parsed.clone());
                self.apply_parsed_diff(iid, parsed);
            }
            Err(error) => {
                self.diff_load_state = DiffLoadState::Error(error.to_string());
                self.diff_loaded_iid = None;
                self.file_tree.clear();
            }
        }
    }

    fn apply_parsed_diff(&mut self, iid: u64, parsed: ParsedDiff) {
        self.file_tree = build_file_tree(&parsed.files);
        self.file_selected = selectable_file_indices(&self.file_tree)
            .first()
            .copied()
            .unwrap_or(0);
        self.sync_file_tree_selection();
        self.diff_scroll = 0;
        self.diff_loaded_iid = Some(iid);
        self.diff_load_state = if parsed.files.is_empty() {
            DiffLoadState::Error("No changes in this merge request.".into())
        } else {
            DiffLoadState::Loaded
        };
    }

    fn sync_file_tree_selection(&mut self) {
        if self.file_tree.is_empty() {
            self.file_tree_state.select(None);
            return;
        }

        let row = crate::diff::tree_row_for_file(&self.file_tree, self.file_selected)
            .unwrap_or(0);
        self.file_tree_state.select(Some(row));
    }

    pub fn current_diff(&self) -> Option<&ParsedDiff> {
        let iid = self.diff_loaded_iid?;
        self.diff_cache.get(&iid)
    }

    pub fn diff_rendered_lines(&self) -> Vec<Line<'static>> {
        match &self.diff_load_state {
            DiffLoadState::Idle => vec![Line::from("Open the Diff tab to load changes.")],
            DiffLoadState::Loading => vec![Line::from("Loading diff...")],
            DiffLoadState::Error(message) => vec![Line::from(message.clone())],
            DiffLoadState::Loaded => {
                let Some(diff) = self.current_diff() else {
                    return vec![Line::from("No diff loaded.")];
                };
                let Some(file) = diff.files.get(self.file_selected) else {
                    return vec![Line::from("Select a file to view its diff.")];
                };

                let mut lines = vec![Line::from(format!("── {} ──", file.path))];
                lines.extend(render_file_lines(file));
                lines
            }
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
                self.ensure_diff_loaded();
            }
            KeyCode::Tab => {
                if self.focus == FocusedPane::Diff {
                    self.toggle_diff_subfocus();
                }
            }
            KeyCode::Char('h') | KeyCode::Left => {
                if self.focus == FocusedPane::Diff {
                    self.diff_subfocus = DiffSubFocus::FileTree;
                }
            }
            KeyCode::Char('l') | KeyCode::Right => {
                if self.focus == FocusedPane::Diff {
                    self.diff_subfocus = DiffSubFocus::Hunks;
                }
            }
            KeyCode::Char('j') | KeyCode::Down => self.move_down(),
            KeyCode::Char('k') | KeyCode::Up => self.move_up(),
            _ => {}
        }

        AppAction::Continue
    }

    fn toggle_diff_subfocus(&mut self) {
        self.diff_subfocus = match self.diff_subfocus {
            DiffSubFocus::FileTree => DiffSubFocus::Hunks,
            DiffSubFocus::Hunks => DiffSubFocus::FileTree,
        };
    }

    fn move_down(&mut self) {
        match self.focus {
            FocusedPane::Mrs => {
                if self.mr_selected + 1 < self.mrs.len() {
                    self.mr_selected += 1;
                    self.sync_detail();
                    if self.content_tab == ContentTab::Diff {
                        self.ensure_diff_loaded();
                    }
                }
            }
            FocusedPane::Detail => {
                let max = self.detail_content.len().saturating_sub(1);
                if self.detail_scroll < max {
                    self.detail_scroll += 1;
                }
            }
            FocusedPane::Diff => match self.diff_subfocus {
                DiffSubFocus::FileTree => self.select_next_file(),
                DiffSubFocus::Hunks => {
                    let max = self.diff_rendered_lines().len().saturating_sub(1);
                    if self.diff_scroll < max {
                        self.diff_scroll += 1;
                    }
                }
            },
        }
    }

    fn move_up(&mut self) {
        match self.focus {
            FocusedPane::Mrs => {
                if self.mr_selected > 0 {
                    self.mr_selected -= 1;
                    self.sync_detail();
                    if self.content_tab == ContentTab::Diff {
                        self.ensure_diff_loaded();
                    }
                }
            }
            FocusedPane::Detail => {
                if self.detail_scroll > 0 {
                    self.detail_scroll -= 1;
                }
            }
            FocusedPane::Diff => match self.diff_subfocus {
                DiffSubFocus::FileTree => self.select_previous_file(),
                DiffSubFocus::Hunks => {
                    if self.diff_scroll > 0 {
                        self.diff_scroll -= 1;
                    }
                }
            },
        }
    }

    fn selectable_files(&self) -> Vec<usize> {
        selectable_file_indices(&self.file_tree)
    }

    fn select_next_file(&mut self) {
        let files = self.selectable_files();
        if files.is_empty() {
            return;
        }

        let current_pos = files
            .iter()
            .position(|index| *index == self.file_selected)
            .unwrap_or(0);
        let next = files.get(current_pos + 1).copied().unwrap_or(files[0]);
        self.select_file(next);
    }

    fn select_previous_file(&mut self) {
        let files = self.selectable_files();
        if files.is_empty() {
            return;
        }

        let current_pos = files
            .iter()
            .position(|index| *index == self.file_selected)
            .unwrap_or(0);
        let previous = if current_pos == 0 {
            *files.last().unwrap()
        } else {
            files[current_pos - 1]
        };
        self.select_file(previous);
    }

    fn select_file(&mut self, file_index: usize) {
        self.file_selected = file_index;
        self.diff_scroll = 0;
        self.sync_file_tree_selection();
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
        state.load_fixture_diff();

        state.handle_key(KeyCode::Char('j'));
        assert_eq!(state.mr_selected, 1);
        assert_eq!(state.detail_scroll, 0);

        state.handle_key(KeyCode::Char('2'));
        state.handle_key(KeyCode::Char('j'));
        assert_eq!(state.mr_selected, 1);
        assert!(state.detail_scroll > 0);

        state.handle_key(KeyCode::Char('3'));
        state.load_fixture_diff();
        state.diff_subfocus = DiffSubFocus::Hunks;
        state.handle_key(KeyCode::Char('j'));
        assert!(state.diff_scroll > 0);
    }

    #[test]
    fn mr_selection_updates_detail() {
        let mut state = AppState::with_test_data();
        let first_header: String = state.detail_content[0]
            .spans
            .iter()
            .map(|span| span.content.as_ref())
            .collect();

        state.handle_key(KeyCode::Char('j'));
        let second_header: String = state.detail_content[0]
            .spans
            .iter()
            .map(|span| span.content.as_ref())
            .collect();

        assert_ne!(first_header, second_header);
        assert!(second_header.contains("!3307"));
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

    #[test]
    fn mr_switch_resets_diff_selection() {
        let mut state = AppState::with_test_data();
        state.load_fixture_diff();
        state.file_selected = 1;
        state.diff_scroll = 5;

        state.handle_key(KeyCode::Char('j'));
        assert_eq!(state.file_selected, 0);
        assert_eq!(state.diff_scroll, 0);
    }

    #[test]
    fn file_select_resets_diff_scroll() {
        let mut state = AppState::with_test_data();
        state.handle_key(KeyCode::Char('3'));
        state.load_fixture_diff();
        state.diff_subfocus = DiffSubFocus::Hunks;
        state.diff_scroll = 4;
        let before = state.file_selected;

        state.diff_subfocus = DiffSubFocus::FileTree;
        state.handle_key(KeyCode::Char('j'));
        assert_eq!(state.diff_scroll, 0);
        assert_ne!(state.file_selected, before);
    }

    #[test]
    fn diff_subfocus_isolated() {
        let mut state = AppState::with_test_data();
        state.handle_key(KeyCode::Char('3'));
        state.load_fixture_diff();
        let initial_file = state.file_selected;

        state.diff_subfocus = DiffSubFocus::Hunks;
        state.handle_key(KeyCode::Char('j'));
        assert_eq!(state.file_selected, initial_file);
        assert!(state.diff_scroll > 0);
    }

    #[test]
    fn cached_diff_not_refetched() {
        let mut state = AppState::with_test_data();
        state.load_fixture_diff();
        let first_count = state.fetch_count;

        state.ensure_diff_loaded();
        assert_eq!(state.fetch_count, first_count);
    }

    #[test]
    fn tab_toggles_diff_subfocus() {
        let mut state = AppState::with_test_data();
        state.handle_key(KeyCode::Char('3'));
        assert_eq!(state.diff_subfocus, DiffSubFocus::FileTree);

        state.handle_key(KeyCode::Tab);
        assert_eq!(state.diff_subfocus, DiffSubFocus::Hunks);

        state.handle_key(KeyCode::Tab);
        assert_eq!(state.diff_subfocus, DiffSubFocus::FileTree);
    }
}
