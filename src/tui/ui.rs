use ratatui::{
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, Paragraph},
    Frame,
};

use crate::mr::build_list_line;

use super::state::{AppState, ContentTab, FocusedPane};

pub fn draw(frame: &mut Frame, state: &mut AppState) {
    let area = frame.area();
    let [body, status] = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(5), Constraint::Length(1)])
        .areas(area);

    let [sidebar, content] = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(25), Constraint::Min(20)])
        .areas(body);

    render_mr_list(frame, sidebar, state);
    render_content_pane(frame, content, state);
    render_status_bar(frame, status, state);
}

fn pane_block<'a>(title: Line<'a>, focused: bool) -> Block<'a> {
    let border_style = if focused {
        Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)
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
    let active = Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD);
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
        .block(pane_block(
            Line::from(Span::raw(" [1] MRs ")),
            focused,
        ))
        .highlight_style(highlight_style)
        .highlight_symbol("▸ ");

    frame.render_stateful_widget(list, area, &mut state.mr_list_state);
}

fn render_content_pane(frame: &mut Frame, area: ratatui::layout::Rect, state: &AppState) {
    let focused = matches!(
        state.focus,
        FocusedPane::Detail | FocusedPane::Diff
    );

    let block = pane_block(content_tab_title(state), focused);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    match state.content_tab {
        ContentTab::Detail => render_detail_body(frame, inner, state),
        ContentTab::Diff => render_diff_body(frame, inner, state),
    }
}

fn render_detail_body(frame: &mut Frame, area: ratatui::layout::Rect, state: &AppState) {
    let paragraph = Paragraph::new(state.detail_content.clone())
        .scroll((state.detail_scroll as u16, 0));
    frame.render_widget(paragraph, area);
}

fn render_diff_body(frame: &mut Frame, area: ratatui::layout::Rect, state: &AppState) {
    let lines: Vec<Line> = state
        .diff_lines
        .iter()
        .map(|line| {
            if line.starts_with('+') {
                Line::from(Span::styled(line.as_str(), Style::default().fg(Color::Green)))
            } else if line.starts_with('-') {
                Line::from(Span::styled(line.as_str(), Style::default().fg(Color::Red)))
            } else {
                Line::from(line.as_str())
            }
        })
        .collect();

    let paragraph = Paragraph::new(lines).scroll((state.diff_scroll as u16, 0));
    frame.render_widget(paragraph, area);
}

fn render_status_bar(frame: &mut Frame, area: ratatui::layout::Rect, state: &AppState) {
    let focus_label = match state.focus {
        FocusedPane::Mrs => "[1] MRs",
        FocusedPane::Detail => "[2] Detail",
        FocusedPane::Diff => "[3] Diff",
    };

    let line = Line::from(vec![
        Span::raw("Project: "),
        Span::styled(&state.project_label, Style::default().add_modifier(Modifier::BOLD)),
        Span::raw("  │  Focus: "),
        Span::styled(focus_label, Style::default().add_modifier(Modifier::BOLD)),
        Span::raw("  │  1 MRs  2 Detail  3 Diff  │  j/k move  │  q quit"),
    ]);

    frame.render_widget(Paragraph::new(line), area);
}
