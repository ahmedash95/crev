use std::collections::BTreeMap;
use std::sync::OnceLock;

use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use syntect::easy::HighlightLines;
use syntect::highlighting::{Theme, ThemeSet};
use syntect::parsing::SyntaxSet;
use syntect_tui::into_span;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiffLineKind {
    Addition,
    Deletion,
    Context,
    Header,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffLine {
    pub kind: DiffLineKind,
    pub content: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffHunk {
    pub header: String,
    pub lines: Vec<DiffLine>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffFile {
    pub path: String,
    pub old_path: Option<String>,
    pub hunks: Vec<DiffHunk>,
    pub additions: usize,
    pub deletions: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ParsedDiff {
    pub files: Vec<DiffFile>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileTreeEntry {
    pub label: String,
    pub depth: usize,
    pub file_index: Option<usize>,
    pub additions: usize,
    pub deletions: usize,
    pub is_dir: bool,
}

pub fn parse_unified_diff(raw: &str) -> ParsedDiff {
    let mut files = Vec::new();
    let mut current_file: Option<DiffFile> = None;
    let mut current_hunk: Option<DiffHunk> = None;

    for line in raw.lines() {
        if line.starts_with("diff --git ") {
            if let Some(mut file) = current_file.take() {
                if let Some(hunk) = current_hunk.take() {
                    file.hunks.push(hunk);
                }
                files.push(file);
            }
            current_file = Some(DiffFile {
                path: String::new(),
                old_path: None,
                hunks: Vec::new(),
                additions: 0,
                deletions: 0,
            });
            current_hunk = None;
            continue;
        }

        let Some(file) = &mut current_file else {
            continue;
        };

        if line.starts_with("--- ") {
            file.old_path = parse_diff_path(line.strip_prefix("--- ").unwrap_or(""));
            continue;
        }

        if line.starts_with("+++ ") {
            file.path = parse_diff_path(line.strip_prefix("+++ ").unwrap_or(""))
                .unwrap_or_default();
            continue;
        }

        if line.starts_with("@@") {
            if let Some(hunk) = current_hunk.take() {
                file.hunks.push(hunk);
            }
            current_hunk = Some(DiffHunk {
                header: line.to_string(),
                lines: Vec::new(),
            });
            continue;
        }

        let kind = if line.starts_with('+') && !line.starts_with("+++") {
            file.additions += 1;
            DiffLineKind::Addition
        } else if line.starts_with('-') && !line.starts_with("---") {
            file.deletions += 1;
            DiffLineKind::Deletion
        } else if line.starts_with(' ') {
            DiffLineKind::Context
        } else {
            DiffLineKind::Header
        };

        let diff_line = DiffLine {
            kind,
            content: line.to_string(),
        };

        if let Some(hunk) = &mut current_hunk {
            hunk.lines.push(diff_line);
        } else {
            file.hunks.push(DiffHunk {
                header: String::new(),
                lines: vec![diff_line],
            });
        }
    }

    if let Some(mut file) = current_file.take() {
        if let Some(hunk) = current_hunk.take() {
            file.hunks.push(hunk);
        }
        if !file.path.is_empty() || !file.hunks.is_empty() {
            files.push(file);
        }
    }

    ParsedDiff { files }
}

fn parse_diff_path(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed == "/dev/null" {
        return None;
    }

    let path = trimmed
        .strip_prefix("a/")
        .or_else(|| trimmed.strip_prefix("b/"))
        .unwrap_or(trimmed);

    Some(path.to_string())
}

pub fn build_file_tree(files: &[DiffFile]) -> Vec<FileTreeEntry> {
    let mut root: BTreeMap<String, TreeNode> = BTreeMap::new();

    for (index, file) in files.iter().enumerate() {
        insert_path(
            &mut root,
            &file.path,
            index,
            file.additions,
            file.deletions,
        );
    }

    let mut entries = Vec::new();
    flatten_tree(&root, 0, &mut entries);
    entries
}

#[derive(Default)]
struct TreeNode {
    children: BTreeMap<String, TreeNode>,
    file_index: Option<usize>,
    additions: usize,
    deletions: usize,
}

fn insert_path(
    root: &mut BTreeMap<String, TreeNode>,
    path: &str,
    file_index: usize,
    additions: usize,
    deletions: usize,
) {
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    if parts.is_empty() {
        return;
    }

    let mut current = root;
    for (index, part) in parts.iter().enumerate() {
        let is_file = index + 1 == parts.len();
        let node = current.entry(part.to_string()).or_default();
        if is_file {
            node.file_index = Some(file_index);
            node.additions = additions;
            node.deletions = deletions;
        }
        current = &mut node.children;
    }
}

fn flatten_tree(nodes: &BTreeMap<String, TreeNode>, depth: usize, out: &mut Vec<FileTreeEntry>) {
    for (name, node) in nodes {
        let is_dir = node.file_index.is_none();
        let label = if is_dir {
            format!("{name}/")
        } else {
            name.clone()
        };

        out.push(FileTreeEntry {
            label,
            depth,
            file_index: node.file_index,
            additions: node.additions,
            deletions: node.deletions,
            is_dir,
        });

        flatten_tree(&node.children, depth + 1, out);
    }
}

pub fn selectable_file_indices(tree: &[FileTreeEntry]) -> Vec<usize> {
    tree.iter()
        .filter_map(|entry| entry.file_index)
        .collect()
}

pub fn tree_row_for_file(tree: &[FileTreeEntry], file_index: usize) -> Option<usize> {
    tree.iter().position(|entry| entry.file_index == Some(file_index))
}

struct HighlighterState {
    syntax_set: SyntaxSet,
    theme: Theme,
}

static HIGHLIGHTER: OnceLock<HighlighterState> = OnceLock::new();

fn highlighter_state() -> &'static HighlighterState {
    HIGHLIGHTER.get_or_init(|| {
        let syntax_set = SyntaxSet::load_defaults_newlines();
        let theme_set = ThemeSet::load_defaults();
        let theme = theme_set.themes["base16-ocean.dark"].clone();
        HighlighterState { syntax_set, theme }
    })
}

pub fn render_file_lines(file: &DiffFile) -> Vec<Line<'static>> {
    let state = highlighter_state();
    let extension = file
        .path
        .rsplit('.')
        .next()
        .unwrap_or("");
    let syntax = state
        .syntax_set
        .find_syntax_by_extension(extension)
        .or_else(|| state.syntax_set.find_syntax_by_name("Plain Text"));

    let mut lines = Vec::new();

    for hunk in &file.hunks {
        if !hunk.header.is_empty() {
            lines.push(header_line(&hunk.header));
        }

        for diff_line in &hunk.lines {
            lines.push(render_diff_line(
                diff_line,
                syntax,
                &state.syntax_set,
                &state.theme,
            ));
        }
    }

    lines
}

fn header_line(text: &str) -> Line<'static> {
    Line::from(Span::styled(
        text.to_string(),
        Style::default().fg(Color::DarkGray),
    ))
}

fn render_diff_line(
    diff_line: &DiffLine,
    syntax: Option<&syntect::parsing::SyntaxReference>,
    syntax_set: &SyntaxSet,
    theme: &Theme,
) -> Line<'static> {
    match diff_line.kind {
        DiffLineKind::Header => header_line(&diff_line.content),
        DiffLineKind::Deletion => Line::from(Span::styled(
            diff_line.content.clone(),
            Style::default().fg(Color::Red),
        )),
        DiffLineKind::Addition => highlight_code_line(
            '+',
            &diff_line.content[1..],
            Color::Green,
            syntax,
            syntax_set,
            theme,
        ),
        DiffLineKind::Context => highlight_code_line(
            ' ',
            &diff_line.content[1..],
            Color::Gray,
            syntax,
            syntax_set,
            theme,
        ),
    }
}

fn highlight_code_line(
    prefix: char,
    code: &str,
    prefix_color: Color,
    syntax: Option<&syntect::parsing::SyntaxReference>,
    syntax_set: &SyntaxSet,
    theme: &Theme,
) -> Line<'static> {
    let mut spans = vec![Span::styled(
        prefix.to_string(),
        Style::default().fg(prefix_color),
    )];

    if let Some(syntax) = syntax {
        let mut highlighter = HighlightLines::new(syntax, theme);
        let highlighted = highlighter.highlight_line(code, syntax_set);
        if let Ok(segments) = highlighted {
            for segment in segments {
                if let Ok(span) = into_span(segment) {
                    spans.push(Span::styled(
                        span.content.into_owned(),
                        span.style,
                    ));
                }
            }
            return Line::from(spans);
        }
    }

    spans.push(Span::raw(code.to_string()));
    Line::from(spans)
}

pub fn build_tree_line(entry: &FileTreeEntry, selected: bool) -> Line<'static> {
    let indent = "  ".repeat(entry.depth);
    let mut spans = vec![Span::raw(indent)];

    let name_style = if selected {
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD | Modifier::REVERSED)
    } else if entry.is_dir {
        Style::default().fg(Color::Yellow)
    } else {
        Style::default()
    };

    spans.push(Span::styled(entry.label.clone(), name_style));

    if !entry.is_dir {
        spans.push(Span::raw(" "));
        spans.push(Span::styled(
            format!("+{}", entry.additions),
            Style::default().fg(Color::Green),
        ));
        spans.push(Span::raw(" "));
        spans.push(Span::styled(
            format!("-{}", entry.deletions),
            Style::default().fg(Color::Red),
        ));
    }

    Line::from(spans)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn fixture_diff() -> ParsedDiff {
        let raw = fs::read_to_string("tests/fixtures/mr_diff.patch").unwrap();
        parse_unified_diff(&raw)
    }

    #[test]
    fn parses_fixture_file_count_and_paths() {
        let diff = fixture_diff();
        assert_eq!(diff.files.len(), 2);
        assert_eq!(diff.files[0].path, "src/tui/ui.rs");
        assert_eq!(diff.files[1].path, "README.md");
    }

    #[test]
    fn parses_fixture_line_counts() {
        let diff = fixture_diff();
        let ui = &diff.files[0];
        assert!(ui.additions > 0);
        assert!(ui.deletions > 0);
        assert!(!ui.hunks.is_empty());

        let readme = &diff.files[1];
        assert_eq!(readme.additions, 2);
        assert_eq!(readme.deletions, 0);
    }

    #[test]
    fn file_tree_orders_nested_paths() {
        let diff = fixture_diff();
        let tree = build_file_tree(&diff.files);

        assert!(tree.iter().any(|entry| entry.is_dir && entry.label == "src/"));
        assert!(tree.iter().any(|entry| entry.is_dir && entry.label == "tui/"));
        assert!(tree.iter().any(|entry| entry.file_index == Some(0)));
        assert!(tree.iter().any(|entry| entry.file_index == Some(1)));

        let readme_pos = tree
            .iter()
            .position(|entry| entry.file_index == Some(1))
            .unwrap();
        let src_pos = tree
            .iter()
            .position(|entry| entry.label == "src/")
            .unwrap();
        assert!(readme_pos < src_pos);
    }

    #[test]
    fn tree_row_lookup_by_file_index() {
        let diff = fixture_diff();
        let tree = build_file_tree(&diff.files);
        let row = tree_row_for_file(&tree, 0).unwrap();
        assert_eq!(tree[row].label, "ui.rs");
    }

    #[test]
    fn rust_highlighting_produces_multiple_spans() {
        let diff = fixture_diff();
        let lines = render_file_lines(&diff.files[0]);
        let highlighted = lines
            .iter()
            .find(|line| {
                line.spans.len() > 1
                    && line
                        .spans
                        .iter()
                        .any(|span| span.content.contains("ratatui"))
            })
            .expect("expected a highlighted line");

        assert!(highlighted.spans.len() > 2);
    }
}
