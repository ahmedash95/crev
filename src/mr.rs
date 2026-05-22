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
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct References {
    pub short: String,
}

pub fn parse_mr_list(json: &str) -> anyhow::Result<Vec<MergeRequest>> {
    let mrs: Vec<MergeRequest> = serde_json::from_str(json)?;
    Ok(mrs)
}

pub fn format_list_item(mr: &MergeRequest) -> String {
    let draft = if mr.draft { " [draft]" } else { "" };
    format!(
        "{} {}{} · @{}",
        mr.references.short, mr.title, draft, mr.author.username
    )
}

pub fn format_detail_lines(mr: &MergeRequest) -> Vec<String> {
    let mut lines = vec![
        mr.title.clone(),
        format!("Author: {} (@{})", mr.author.name, mr.author.username),
        format!(
            "Branch: {} → {}",
            mr.source_branch, mr.target_branch
        ),
        format!(
            "State: {}{}",
            mr.state,
            mr.detailed_merge_status
                .as_ref()
                .map(|status| format!(" · {status}"))
                .unwrap_or_default()
        ),
    ];

    if !mr.labels.is_empty() {
        lines.push(format!("Labels: {}", mr.labels.join(", ")));
    }

    lines.push(format!("URL: {}", mr.web_url));
    lines.push(String::new());

    if let Some(description) = &mr.description {
        lines.extend(description.lines().map(str::to_string));
    }

    lines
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
    fn format_list_item_includes_iid_and_author() {
        let json = fs::read_to_string("tests/fixtures/mr_list.json").unwrap();
        let mrs = parse_mr_list(&json).unwrap();
        let line = format_list_item(&mrs[0]);
        assert!(line.contains("!3310"));
        assert!(line.contains("@brendan777"));
    }

    #[test]
    fn format_detail_includes_metadata_and_description() {
        let json = fs::read_to_string("tests/fixtures/mr_list.json").unwrap();
        let mrs = parse_mr_list(&json).unwrap();
        let lines = format_detail_lines(&mrs[0]);
        assert!(lines.iter().any(|line| line.contains("Author:")));
        assert!(lines.iter().any(|line| line.contains("Branch:")));
        assert!(lines.iter().any(|line| line.contains("Description")));
    }
}
