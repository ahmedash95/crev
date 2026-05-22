use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, List, ListItem, Paragraph},
};

use crate::diff::{DiffPane, build_tree_line, extend_lines_background, wrap_lines_to_width};
use crate::mr::build_list_line;

use super::state::{AppState, ContentTab, DiffLoadState, DiffSubFocus, FocusedPane};

pub fn draw(frame: &mut Frame, state: &mut AppState) {
    let area = frame.area();
    // Reset every cell to defaults so styled diff cells from prior frames cannot ghost into
    // neighbouring panes (MR list / Files tree).
    frame.render_widget(Clear, area);
    let [body, status] = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(5), Constraint::Length(1)])
        .areas(area);

    let [sidebar, content] = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(25), Constraint::Min(20)])
        .areas(body);

    // Content first, then the MR list on the left. Styled diff lines (wide chars / padding) can
    // occasionally touch buffer cells outside the diff pane; redrawing the sidebar last keeps the
    // MR list authoritative for its rectangle.
    render_content_pane(frame, content, state);
    render_mr_list(frame, sidebar, state);
    render_status_bar(frame, status, state);
}

fn pane_block<'a>(title: Line<'a>, focused: bool) -> Block<'a> {
    let border_style = if focused {
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(Color::DarkGray)
    };

    Block::default()
        .borders(Borders::ALL)
        .border_style(border_style)
        .title(title)
}

fn content_tab_title(state: &AppState) -> Line<'static> {
    let inactive = Style::default().fg(Color::DarkGray);
    let active = Style::default()
        .fg(Color::Cyan)
        .add_modifier(Modifier::BOLD);
    let divider = Style::default().fg(Color::DarkGray);

    let (detail_style, diff_style) = match state.content_tab {
        ContentTab::Detail => (active, inactive),
        ContentTab::Diff => (inactive, active),
    };

    Line::from(vec![
        Span::styled(" [2] Detail ", detail_style),
        Span::styled(" │ ", divider),
        Span::styled(" [3] Diff ", diff_style),
    ])
}

fn diff_subpane_title(label: &str, number: char, active: bool) -> Line<'static> {
    let style = if active {
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(Color::DarkGray)
    };

    Line::from(Span::styled(format!(" [{number}] {label} "), style))
}

fn render_mr_list(frame: &mut Frame, area: ratatui::layout::Rect, state: &mut AppState) {
    let focused = state.focus == FocusedPane::Mrs;
    let items: Vec<ListItem> = state
        .mrs
        .iter()
        .map(|mr| ListItem::new(build_list_line(mr)))
        .collect();

    let highlight_style = if focused {
        Style::default().add_modifier(Modifier::REVERSED | Modifier::BOLD)
    } else {
        Style::default().add_modifier(Modifier::DIM | Modifier::BOLD)
    };

    let list = List::new(items)
        .block(pane_block(Line::from(Span::raw(" [1] MRs ")), focused))
        .highlight_style(highlight_style)
        .highlight_symbol("▸ ");

    frame.render_stateful_widget(list, area, &mut state.mr_list_state);
}

fn render_content_pane(frame: &mut Frame, area: ratatui::layout::Rect, state: &mut AppState) {
    let focused = matches!(state.focus, FocusedPane::Detail | FocusedPane::Diff);

    let block = pane_block(content_tab_title(state), focused);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    match state.content_tab {
        ContentTab::Detail => render_detail_body(frame, inner, state),
        ContentTab::Diff => render_diff_body(frame, inner, state),
    }
}

fn render_detail_body(frame: &mut Frame, area: ratatui::layout::Rect, state: &AppState) {
    let paragraph =
        Paragraph::new(state.detail_content.clone()).scroll((state.detail_scroll as u16, 0));
    frame.render_widget(paragraph, area);
}

fn render_diff_body(frame: &mut Frame, area: ratatui::layout::Rect, state: &mut AppState) {
    let tree_focused =
        state.focus == FocusedPane::Diff && state.diff_subfocus == DiffSubFocus::FileTree;
    let hunks_focused =
        state.focus == FocusedPane::Diff && state.diff_subfocus == DiffSubFocus::Hunks;

    let [tree_area, hunk_area] = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(30), Constraint::Min(10)])
        .areas(area);

    let tree_items: Vec<ListItem> = state
        .file_tree
        .iter()
        .map(|entry| ListItem::new(build_tree_line(entry, state.color_scheme)))
        .collect();

    let tree = List::new(tree_items)
        .block(pane_block(
            diff_subpane_title("Files", '4', tree_focused),
            tree_focused,
        ))
        .highlight_style(state.color_scheme.list_selection_style(tree_focused))
        .highlight_symbol("▸ ");

    let mut diff_title = diff_subpane_title("Diff", '5', hunks_focused);
    if state.is_diff_loading() {
        diff_title = Line::from(vec![
            Span::styled(" [5] Diff ", {
                if hunks_focused {
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(Color::DarkGray)
                }
            }),
            Span::styled("(loading…)", Style::default().fg(Color::Cyan)),
        ]);
    }

    let hunk_lines = if matches!(state.diff_load_state, DiffLoadState::Loading) {
        state.loading_display_lines()
    } else {
        state.diff_display_lines().to_vec()
    };
    let hunk_block = pane_block(diff_title, hunks_focused);
    let hunk_inner = hunk_block.inner(hunk_area);
    let hunk_width = hunk_inner.width;
    let wrapped_lines = wrap_lines_to_width(hunk_lines, hunk_width);
    let display_lines = extend_lines_background(wrapped_lines, hunk_width);

    // Paint the block (border + title) first into a clean rect; DiffPane is bounds-checked to
    // hunk_inner so it can never touch the border cells. This keeps the right/top/bottom borders
    // intact regardless of the diff content's last-column rendering.
    frame.render_widget(hunk_block, hunk_area);
    frame.render_widget(DiffPane::new(display_lines, state.diff_scroll), hunk_inner);

    frame.render_stateful_widget(tree, tree_area, &mut state.file_tree_state);
}

fn render_status_bar(frame: &mut Frame, area: ratatui::layout::Rect, state: &AppState) {
    let focus_label = match state.focus {
        FocusedPane::Mrs => "[1] MRs",
        FocusedPane::Detail => "[2] Detail",
        FocusedPane::Diff => match state.diff_subfocus {
            DiffSubFocus::FileTree => "[4] Files",
            DiffSubFocus::Hunks => "[5] Diff",
        },
    };

    let diff_hint = if state.focus == FocusedPane::Diff {
        if state.is_diff_loading() {
            "  │  4 Files  5 Diff  │  Tab/h/l  │  loading"
        } else {
            "  │  4 Files  5 Diff  │  Tab/h/l"
        }
    } else {
        ""
    };

    let line = Line::from(vec![
        Span::raw("Project: "),
        Span::styled(
            &state.project_label,
            Style::default().add_modifier(Modifier::BOLD),
        ),
        Span::raw("  │  Focus: "),
        Span::styled(focus_label, Style::default().add_modifier(Modifier::BOLD)),
        Span::raw("  │  1 MRs  2 Detail  3 Diff"),
        Span::raw(diff_hint),
        Span::raw("  │  j/k move  │  q quit"),
    ]);

    frame.render_widget(Paragraph::new(line), area);
}
