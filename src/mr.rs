use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct MergeRequest {
    pub iid: u64,
    pub title: String,
    pub state: String,
    pub draft: bool,
    pub description: Option<String>,
    pub author: User,
    pub labels: Vec<String>,
    pub source_branch: String,
    pub target_branch: String,
    pub web_url: String,
    pub detailed_merge_status: Option<String>,
    pub references: References,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct User {
    pub username: String,
    pub name: String,
    #[serde(default)]
    pub public_email: Option<String>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct References {
    pub short: String,
}

pub fn parse_mr_list(json: &str) -> anyhow::Result<Vec<MergeRequest>> {
    let mrs: Vec<MergeRequest> = serde_json::from_str(json)?;
    Ok(mrs)
}

pub fn build_list_line(mr: &MergeRequest) -> Line<'static> {
    Line::from(vec![
        Span::styled(
            format!("{} ", mr.references.short),
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            mr.title.clone(),
            Style::default().add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!(" · @{}", mr.author.username),
            Style::default().fg(Color::DarkGray),
        ),
    ])
}

pub fn build_detail_content(mr: &MergeRequest) -> Vec<Line<'static>> {
    let mut lines = vec![
        title_line(mr),
        author_line(&mr.author),
        branch_line(&mr.source_branch, &mr.target_branch),
        merge_status_line(mr),
    ];

    if !mr.labels.is_empty() {
        lines.push(Line::from(vec![
            Span::styled("Labels: ", Style::default().fg(Color::DarkGray)),
            Span::styled(
                mr.labels.join(", "),
                Style::default().fg(Color::Magenta),
            ),
        ]));
    }

    lines.push(Line::from(Span::styled(
        "─".repeat(40),
        Style::default().fg(Color::DarkGray),
    )));

    if let Some(description) = &mr.description {
        if !description.trim().is_empty() {
            lines.extend(crate::markdown::render(description));
        }
    } else {
        lines.push(Line::from(Span::styled(
            "No description provided.",
            Style::default().fg(Color::DarkGray),
        )));
    }

    lines
}

fn author_line(author: &User) -> Line<'static> {
    let contact = author_contact(author);
    Line::from(vec![
        Span::styled("Author: ", Style::default().fg(Color::DarkGray)),
        Span::styled(author.name.clone(), Style::default().fg(Color::Green)),
        Span::styled("<", Style::default().fg(Color::DarkGray)),
        Span::styled(contact, Style::default().fg(Color::Cyan)),
        Span::styled(">", Style::default().fg(Color::DarkGray)),
    ])
}

fn author_contact(author: &User) -> String {
    author
        .public_email
        .as_ref()
        .filter(|email| !email.is_empty())
        .cloned()
        .unwrap_or_else(|| format!("@{}", author.username))
}

fn branch_line(source: &str, target: &str) -> Line<'static> {
    Line::from(vec![
        Span::styled("Branch: ", Style::default().fg(Color::DarkGray)),
        Span::styled(source.to_string(), Style::default().fg(Color::Green)),
        Span::styled(" → ", Style::default().fg(Color::DarkGray)),
        Span::styled(target.to_string(), Style::default().fg(Color::Yellow)),
    ])
}

fn title_line(mr: &MergeRequest) -> Line<'static> {
    let mut spans = vec![
        Span::styled(
            mr.references.short.clone(),
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" - ", Style::default().fg(Color::DarkGray)),
        Span::styled(
            mr.title.clone(),
            Style::default().add_modifier(Modifier::BOLD),
        ),
        Span::raw(" "),
    ];
    spans.extend(status_tags(mr));
    Line::from(spans)
}

fn status_tags(mr: &MergeRequest) -> Vec<Span<'static>> {
    let mut tags = vec![status_tag(&mr.state)];
    if mr.draft {
        tags.push(Span::raw(" "));
        tags.push(draft_tag());
    }
    tags
}

fn status_tag(state: &str) -> Span<'static> {
    let (label, bg) = match state {
        "opened" => (" OPEN ", Color::Green),
        "closed" => (" CLOSED ", Color::Red),
        "merged" => (" MERGED ", Color::Blue),
        "locked" => (" LOCKED ", Color::DarkGray),
        other => {
            return Span::styled(
                format!(" {} ", other.to_uppercase()),
                tag_style(Color::DarkGray),
            );
        }
    };

    Span::styled(label, tag_style(bg))
}

fn draft_tag() -> Span<'static> {
    Span::styled(" DRAFT ", tag_style(Color::Yellow))
}

fn tag_style(bg: Color) -> Style {
    Style::default().fg(Color::Black).bg(bg).add_modifier(Modifier::BOLD)
}

fn merge_status_line(mr: &MergeRequest) -> Line<'static> {
    let Some(status) = &mr.detailed_merge_status else {
        return Line::from("");
    };

    Line::from(vec![
        Span::styled("Merge status: ", Style::default().fg(Color::DarkGray)),
        Span::styled(status.clone(), Style::default().fg(Color::Gray)),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn parses_fixture_mr_list() {
        let json = fs::read_to_string("tests/fixtures/mr_list.json").unwrap();
        let mrs = parse_mr_list(&json).unwrap();
        assert_eq!(mrs.len(), 2);
        assert_eq!(mrs[0].iid, 3310);
        assert_eq!(mrs[0].author.username, "brendan777");
    }

    #[test]
    fn list_line_shows_id_title_and_author() {
        let json = fs::read_to_string("tests/fixtures/mr_list.json").unwrap();
        let mrs = parse_mr_list(&json).unwrap();

        let line: String = build_list_line(&mrs[0])
            .spans
            .iter()
            .map(|span| span.content.as_ref())
            .collect();

        assert!(line.contains("!3310"));
        assert!(line.contains(&mrs[0].title));
        assert!(line.contains("@brendan777"));
        assert!(!line.contains("OPEN"));
        assert!(!line.contains("DRAFT"));
    }

    #[test]
    fn detail_title_includes_status_tags() {
        let json = fs::read_to_string("tests/fixtures/mr_list.json").unwrap();
        let mrs = parse_mr_list(&json).unwrap();
        let header: String = build_detail_content(&mrs[0])[0]
            .spans
            .iter()
            .map(|span| span.content.as_ref())
            .collect();

        assert!(header.contains("OPEN"));
        assert!(!header.contains("DRAFT"));

        let draft_header: String = build_detail_content(&mrs[1])[0]
            .spans
            .iter()
            .map(|span| span.content.as_ref())
            .collect();
        assert!(draft_header.contains("DRAFT"));
    }

    #[test]
    fn detail_header_uses_styled_metadata() {
        let json = fs::read_to_string("tests/fixtures/mr_list.json").unwrap();
        let mrs = parse_mr_list(&json).unwrap();
        let lines = build_detail_content(&mrs[0]);
        let header: String = lines[0]
            .spans
            .iter()
            .map(|span| span.content.as_ref())
            .collect();

        assert!(header.contains("!3310"));
        assert!(header.contains(" - "));
        assert!(header.contains(&mrs[0].title));

        let author: String = lines[1]
            .spans
            .iter()
            .map(|span| span.content.as_ref())
            .collect();
        assert!(author.contains("Author:"));
        assert!(author.contains("<@brendan777>"));

        let branch: String = lines[2]
            .spans
            .iter()
            .map(|span| span.content.as_ref())
            .collect();
        assert!(branch.contains("Branch:"));
        assert!(branch.contains("→"));
    }

    #[test]
    fn detail_renders_markdown_description() {
        let json = fs::read_to_string("tests/fixtures/mr_list.json").unwrap();
        let mrs = parse_mr_list(&json).unwrap();
        let lines = build_detail_content(&mrs[0]);
        let body: String = lines
            .iter()
            .flat_map(|line| line.spans.iter().map(|span| span.content.as_ref()))
            .collect::<Vec<_>>()
            .join("\n");

        assert!(body.contains("Description"));
        assert!(body.contains("help text"));
    }
}
