use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver};
use std::thread;

use crossterm::event::KeyCode;
use ratatui::text::{Line, Span};
use ratatui::widgets::ListState;

use crate::diff::{
    DiffFile, FileTreeEntry, ParsedDiff, build_file_tree, highlight_diff_file, parse_unified_diff,
    render_diff_file, selectable_file_indices,
};
use crate::glab::GlabClient;
use crate::mr::{MergeRequest, build_detail_content};
use crate::terminal_theme::TerminalColorScheme;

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
    pub diff_display_lines: Vec<Line<'static>>,
    pub diff_highlighting: bool,
    pub loading_tick: usize,
    pub color_scheme: TerminalColorScheme,
    highlight_rx: Option<Receiver<Vec<Line<'static>>>>,
    fetch_rx: Option<Receiver<(u64, Result<ParsedDiff, String>)>>,
    fetch_pending_iid: Option<u64>,
    fetch_count: usize,
    /// Set when the underlying content changes in a way that risks visual residue
    /// (MR switch, file switch). Consumed by the run loop to issue a real `terminal.clear()`
    /// before the next `terminal.draw`.
    pending_full_redraw: bool,
}

impl AppState {
    pub fn new(
        mrs: Vec<MergeRequest>,
        project_label: String,
        glab: GlabClient,
        color_scheme: TerminalColorScheme,
    ) -> Self {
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
            diff_display_lines: vec![Line::from("Open the Diff tab to load changes.")],
            diff_highlighting: false,
            loading_tick: 0,
            color_scheme,
            highlight_rx: None,
            fetch_rx: None,
            fetch_pending_iid: None,
            fetch_count: 0,
            pending_full_redraw: true,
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
            TerminalColorScheme::Dark,
        );

        let patch = include_str!("../../tests/fixtures/mr_diff.patch");
        let parsed = parse_unified_diff(patch).unwrap();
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
                    .insert(iid, parse_unified_diff(patch).unwrap());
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
        self.pending_full_redraw = true;
    }

    pub fn take_pending_full_redraw(&mut self) -> bool {
        std::mem::replace(&mut self.pending_full_redraw, false)
    }

    fn reset_diff_view(&mut self) {
        self.file_selected = 0;
        self.diff_scroll = 0;
        self.file_tree.clear();
        self.file_tree_state.select(None);
        self.diff_loaded_iid = None;
        self.diff_load_state = DiffLoadState::Idle;
        self.highlight_rx = None;
        self.fetch_rx = None;
        self.fetch_pending_iid = None;
        self.diff_highlighting = false;
        self.loading_tick = 0;
        self.diff_display_lines = vec![Line::from("Open the Diff tab to load changes.")];
    }

    pub fn is_diff_loading(&self) -> bool {
        matches!(self.diff_load_state, DiffLoadState::Loading) || self.diff_highlighting
    }

    pub fn loading_display_lines(&self) -> Vec<Line<'static>> {
        const FRAMES: [&str; 4] = ["⠋", "⠙", "⠹", "⠸"];
        let frame = FRAMES[self.loading_tick % FRAMES.len()];
        let message = match &self.diff_load_state {
            DiffLoadState::Loading => format!("{frame} Fetching diff from GitLab..."),
            _ if self.diff_highlighting => format!("{frame} Applying syntax highlighting..."),
            _ => format!("{frame} Loading..."),
        };
        vec![
            Line::from(Span::styled(
                message,
                ratatui::style::Style::default().fg(ratatui::style::Color::Cyan),
            )),
            Line::from(""),
            Line::from("Diff lines appear first; colors refine shortly after."),
        ]
    }

    pub fn ensure_diff_loaded(&mut self) {
        let Some(iid) = self.selected_mr_iid() else {
            return;
        };

        if self.diff_loaded_iid == Some(iid) {
            return;
        }

        if self.fetch_pending_iid == Some(iid) {
            return;
        }

        if let Some(parsed) = self.diff_cache.get(&iid).cloned() {
            self.apply_parsed_diff(iid, parsed);
            return;
        }

        self.start_diff_fetch(iid);
    }

    fn start_diff_fetch(&mut self, iid: u64) {
        self.fetch_count += 1;
        self.fetch_pending_iid = Some(iid);
        self.diff_load_state = DiffLoadState::Loading;
        self.diff_loaded_iid = None;
        self.file_tree.clear();
        self.file_tree_state.select(None);
        self.highlight_rx = None;
        self.diff_highlighting = false;
        self.loading_tick = 0;
        self.diff_display_lines = self.loading_display_lines();

        let glab = self.glab.clone();
        let (tx, rx) = mpsc::channel();
        self.fetch_rx = Some(rx);

        thread::spawn(move || {
            let result = glab
                .fetch_mr_diff(iid)
                .map_err(|error| error.to_string())
                .and_then(|raw| parse_unified_diff(&raw).map_err(|error| error.to_string()));
            let _ = tx.send((iid, result));
        });
    }

    pub fn poll_diff_fetch(&mut self) {
        if matches!(self.diff_load_state, DiffLoadState::Loading) {
            self.loading_tick = self.loading_tick.wrapping_add(1);
            self.diff_display_lines = self.loading_display_lines();
        }

        let Some(rx) = self.fetch_rx.as_ref() else {
            return;
        };

        match rx.try_recv() {
            Ok((iid, result)) => {
                self.fetch_rx = None;
                self.fetch_pending_iid = None;

                if self.selected_mr_iid() != Some(iid) {
                    return;
                }

                match result {
                    Ok(parsed) => {
                        self.diff_cache.insert(iid, parsed.clone());
                        self.apply_parsed_diff(iid, parsed);
                    }
                    Err(error) => {
                        self.diff_load_state = DiffLoadState::Error(error.clone());
                        self.diff_loaded_iid = None;
                        self.file_tree.clear();
                        self.diff_display_lines = vec![Line::from(error)];
                    }
                }
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                self.fetch_rx = None;
                self.fetch_pending_iid = None;
                if matches!(self.diff_load_state, DiffLoadState::Loading) {
                    self.diff_load_state = DiffLoadState::Error("Diff fetch failed.".into());
                    self.diff_display_lines = vec![Line::from("Diff fetch failed.")];
                }
            }
            Err(mpsc::TryRecvError::Empty) => {}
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
            self.diff_display_lines = vec![Line::from("No changes in this merge request.")];
            DiffLoadState::Error("No changes in this merge request.".into())
        } else {
            DiffLoadState::Loaded
        };
        if !parsed.files.is_empty() {
            self.refresh_diff_display();
        }
    }

    fn refresh_diff_display(&mut self) {
        // Switching the displayed file (or freshly loading one) replaces every line in the diff
        // pane; flush the terminal once to guarantee no stale glyphs survive in cells the new
        // content happens not to repaint.
        self.pending_full_redraw = true;
        let Some(diff) = self.current_diff().cloned() else {
            self.diff_display_lines = vec![Line::from("No diff loaded.")];
            return;
        };

        let Some(file) = diff.files.get(self.file_selected).cloned() else {
            self.diff_display_lines = vec![Line::from("Select a file to view its diff.")];
            return;
        };

        self.diff_display_lines = render_diff_file(&file, None, self.color_scheme);
        self.diff_scroll = self
            .diff_scroll
            .min(self.diff_display_lines.len().saturating_sub(1));
        self.loading_tick = 0;
        self.spawn_diff_highlight(file);
    }

    fn spawn_diff_highlight(&mut self, file: DiffFile) {
        if crate::diff::build_highlight_source(&file).is_empty() {
            self.diff_highlighting = false;
            self.highlight_rx = None;
            return;
        }

        self.diff_highlighting = true;
        self.loading_tick = 0;
        let (tx, rx) = mpsc::channel();
        self.highlight_rx = Some(rx);
        let scheme = self.color_scheme;

        thread::spawn(move || {
            let lines = match highlight_diff_file(&file, scheme) {
                Ok(syntax) => render_diff_file(&file, Some(&syntax), scheme),
                Err(_) => render_diff_file(&file, None, scheme),
            };
            let _ = tx.send(lines);
        });
    }

    pub fn poll_diff_highlight(&mut self) {
        if self.diff_highlighting {
            self.loading_tick = self.loading_tick.wrapping_add(1);
        }

        let Some(rx) = self.highlight_rx.as_ref() else {
            return;
        };

        match rx.try_recv() {
            Ok(lines) => {
                self.diff_display_lines = lines;
                self.diff_scroll = self
                    .diff_scroll
                    .min(self.diff_display_lines.len().saturating_sub(1));
                self.diff_highlighting = false;
                self.highlight_rx = None;
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                self.diff_highlighting = false;
                self.highlight_rx = None;
            }
            Err(mpsc::TryRecvError::Empty) => {}
        }
    }

    fn sync_file_tree_selection(&mut self) {
        if self.file_tree.is_empty() {
            self.file_tree_state.select(None);
            return;
        }

        let row = crate::diff::tree_row_for_file(&self.file_tree, self.file_selected).unwrap_or(0);
        self.file_tree_state.select(Some(row));
    }

    pub fn current_diff(&self) -> Option<&ParsedDiff> {
        let iid = self.diff_loaded_iid?;
        self.diff_cache.get(&iid)
    }

    pub fn diff_line_count(&self) -> usize {
        self.diff_display_lines.len()
    }

    pub fn diff_display_lines(&self) -> &[Line<'static>] {
        &self.diff_display_lines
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
            KeyCode::Char('4') => {
                self.focus = FocusedPane::Diff;
                self.content_tab = ContentTab::Diff;
                self.diff_subfocus = DiffSubFocus::FileTree;
                self.ensure_diff_loaded();
            }
            KeyCode::Char('5') => {
                self.focus = FocusedPane::Diff;
                self.content_tab = ContentTab::Diff;
                self.diff_subfocus = DiffSubFocus::Hunks;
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
                    let max = self.diff_line_count().saturating_sub(1);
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
        self.refresh_diff_display();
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

        state.handle_key(KeyCode::Char('4'));
        assert_eq!(state.focus, FocusedPane::Diff);
        assert_eq!(state.diff_subfocus, DiffSubFocus::FileTree);

        state.handle_key(KeyCode::Char('5'));
        assert_eq!(state.focus, FocusedPane::Diff);
        assert_eq!(state.diff_subfocus, DiffSubFocus::Hunks);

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
