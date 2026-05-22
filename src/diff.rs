use std::collections::BTreeMap;
use std::path::Path;

use diffy::patch_set::{FileOperation, ParseOptions, PatchKind, PatchSet};
use diffy::{Hunk, Line as DiffyLine, Patch};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};

use crate::syntax_text::SyntaxText;
use crate::terminal_theme::TerminalColorScheme;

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

pub fn parse_unified_diff(raw: &str) -> anyhow::Result<ParsedDiff> {
    let mut files = Vec::new();
    let mut patches = PatchSet::parse(raw, ParseOptions::gitdiff());

    while let Some(result) = patches.next() {
        let file_patch = result.map_err(|error| anyhow::anyhow!("failed to parse diff: {error}"))?;
        let operation = file_patch.operation().strip_prefix(1);
        let (path, old_path) = paths_from_operation(&operation);

        match file_patch.patch() {
            PatchKind::Text(patch) => {
                files.push(patch_to_diff_file(path, old_path, patch));
            }
            PatchKind::Binary(_) => {
                files.push(binary_diff_file(path, old_path));
            }
        }
    }

    Ok(ParsedDiff { files })
}

fn paths_from_operation(operation: &FileOperation<'_, str>) -> (String, Option<String>) {
    match operation {
        FileOperation::Create(path) => (path.to_string(), None),
        FileOperation::Delete(path) => (path.to_string(), Some(path.to_string())),
        FileOperation::Modify { original, modified } => {
            (modified.to_string(), Some(original.to_string()))
        }
        FileOperation::Rename { from, to } => (to.to_string(), Some(from.to_string())),
        FileOperation::Copy { from, to } => (to.to_string(), Some(from.to_string())),
    }
}

fn patch_to_diff_file(path: String, old_path: Option<String>, patch: &Patch<'_, str>) -> DiffFile {
    let mut additions = 0;
    let mut deletions = 0;
    let mut hunks = Vec::new();

    for hunk in patch.hunks() {
        let mut lines = Vec::new();
        for line in hunk.lines() {
            let (kind, prefix) = match line {
                DiffyLine::Context(_) => (DiffLineKind::Context, ' '),
                DiffyLine::Delete(_) => {
                    deletions += 1;
                    (DiffLineKind::Deletion, '-')
                }
                DiffyLine::Insert(_) => {
                    additions += 1;
                    (DiffLineKind::Addition, '+')
                }
            };
            let text = line_text(line);
            let text = text.strip_suffix('\n').unwrap_or(text);
            lines.push(DiffLine {
                kind,
                content: format!("{prefix}{text}"),
            });
        }
        hunks.push(DiffHunk {
            header: format_hunk_header(hunk),
            lines,
        });
    }

    DiffFile {
        path,
        old_path,
        hunks,
        additions,
        deletions,
    }
}

fn binary_diff_file(path: String, old_path: Option<String>) -> DiffFile {
    DiffFile {
        path,
        old_path,
        hunks: vec![DiffHunk {
            header: String::new(),
            lines: vec![DiffLine {
                kind: DiffLineKind::Header,
                content: "Binary file (not shown)".into(),
            }],
        }],
        additions: 0,
        deletions: 0,
    }
}

fn format_hunk_header(hunk: &Hunk<'_, str>) -> String {
    let mut header = format!(
        "@@ -{} +{} @@",
        hunk.old_range(),
        hunk.new_range()
    );
    if let Some(context) = hunk.function_context() {
        header.push(' ');
        header.push_str(context);
    }
    header
}

fn line_text<'a>(line: &'a DiffyLine<'a, str>) -> &'a str {
    match line {
        DiffyLine::Context(text) | DiffyLine::Delete(text) | DiffyLine::Insert(text) => text,
    }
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

pub fn build_highlight_source(file: &DiffFile) -> String {
    let mut lines = Vec::new();
    for hunk in &file.hunks {
        for line in &hunk.lines {
            match line.kind {
                DiffLineKind::Context | DiffLineKind::Addition | DiffLineKind::Deletion => {
                    lines.push(line.content[1..].to_string());
                }
                _ => {}
            }
        }
    }
    lines.join("\n")
}

pub fn render_diff_file(
    file: &DiffFile,
    syntax: Option<&SyntaxText>,
    scheme: TerminalColorScheme,
) -> Vec<Line<'static>> {
    let mut lines = vec![Line::from(format!("── {} ──", file.path))];
    let mut highlight_idx = 0usize;

    for hunk in &file.hunks {
        if !hunk.header.is_empty() {
            lines.push(header_line(&hunk.header));
        }

        for line in &hunk.lines {
            match line.kind {
                DiffLineKind::Header => lines.push(header_line(&line.content)),
                DiffLineKind::Deletion => {
                    lines.push(highlighted_diff_line(
                        '-',
                        scheme.diff_deletion_prefix_fg(),
                        scheme.diff_deletion_bg(),
                        scheme.default_text_color(),
                        highlight_idx,
                        syntax,
                        &line.content[1..],
                    ));
                    highlight_idx += 1;
                }
                DiffLineKind::Addition => {
                    lines.push(highlighted_diff_line(
                        '+',
                        scheme.diff_addition_prefix_fg(),
                        scheme.diff_addition_bg(),
                        scheme.default_text_color(),
                        highlight_idx,
                        syntax,
                        &line.content[1..],
                    ));
                    highlight_idx += 1;
                }
                DiffLineKind::Context => {
                    lines.push(highlighted_diff_line(
                        ' ',
                        Color::DarkGray,
                        Color::Reset,
                        scheme.default_text_color(),
                        highlight_idx,
                        syntax,
                        &line.content[1..],
                    ));
                    highlight_idx += 1;
                }
            }
        }
    }

    lines
}

pub fn extend_line_background(line: Line<'static>, width: u16) -> Line<'static> {
    if width == 0 {
        return line;
    }

    let bg = line.spans.iter().find_map(|span| span.style.bg);
    let Some(bg) = bg else {
        return line;
    };

    let used = line.width();
    let pad = (width as usize).saturating_sub(used);
    if pad == 0 {
        return line;
    }

    let mut spans = line.spans;
    spans.push(Span::styled(
        " ".repeat(pad),
        Style::default().bg(bg),
    ));
    Line::from(spans)
}

fn header_line(text: &str) -> Line<'static> {
    Line::from(Span::styled(
        text.to_string(),
        Style::default().fg(Color::DarkGray),
    ))
}

fn highlighted_diff_line(
    prefix: char,
    prefix_fg: Color,
    bg: Color,
    fallback_fg: Color,
    highlight_idx: usize,
    syntax: Option<&SyntaxText>,
    fallback: &str,
) -> Line<'static> {
    let line_bg = if bg == Color::Reset { None } else { Some(bg) };
    let prefix_style = match line_bg {
        Some(bg) => Style::default().fg(prefix_fg).bg(bg),
        None => Style::default().fg(prefix_fg),
    };
    let mut spans = vec![Span::styled(prefix.to_string(), prefix_style)];

    if let Some(highlighted) = syntax.and_then(|text| text.line(highlight_idx)) {
        if highlighted.spans.len() > 1
            || syntax.is_some_and(|text| text.is_highlighted(highlight_idx))
        {
            spans.extend(spans_with_background(&highlighted.spans, line_bg));
            return Line::from(spans);
        }
        if !highlighted.spans.is_empty() {
            spans.extend(spans_with_background(&highlighted.spans, line_bg));
            return Line::from(spans);
        }
    }

    let fallback_style = match line_bg {
        Some(bg) => Style::default().fg(fallback_fg).bg(bg),
        None => Style::default().fg(fallback_fg),
    };
    spans.push(Span::styled(fallback.to_string(), fallback_style));
    Line::from(spans)
}

fn spans_with_background(spans: &[Span<'static>], bg: Option<Color>) -> Vec<Span<'static>> {
    spans
        .iter()
        .map(|span| {
            let style = match bg {
                Some(bg) => span.style.bg(bg),
                None => span.style,
            };
            Span::styled(span.content.to_string(), style)
        })
        .collect()
}

pub fn highlight_diff_file(
    file: &DiffFile,
    scheme: TerminalColorScheme,
) -> anyhow::Result<SyntaxText> {
    let source = build_highlight_source(file);
    if source.is_empty() {
        anyhow::bail!("no highlightable lines");
    }
    SyntaxText::highlight(&source, Path::new(&file.path), scheme)
}

pub fn build_tree_line(entry: &FileTreeEntry, scheme: TerminalColorScheme) -> Line<'static> {
    let indent = "  ".repeat(entry.depth);
    let mut spans = vec![Span::raw(indent)];

    let name_style = if entry.is_dir {
        Style::default().fg(Color::Yellow)
    } else {
        Style::default()
    };

    spans.push(Span::styled(entry.label.clone(), name_style));

    if !entry.is_dir {
        spans.push(Span::raw(" "));
        spans.push(Span::styled(
            format!("+{}", entry.additions),
            Style::default()
                .fg(scheme.file_tree_addition_fg())
                .add_modifier(Modifier::DIM),
        ));
        spans.push(Span::raw(" "));
        spans.push(Span::styled(
            format!("-{}", entry.deletions),
            Style::default()
                .fg(scheme.file_tree_deletion_fg())
                .add_modifier(Modifier::DIM),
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
        parse_unified_diff(&raw).unwrap()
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
        let syntax = highlight_diff_file(&diff.files[0], TerminalColorScheme::Dark).unwrap();
        assert!(syntax.is_highlighted(0));
        let lines = render_diff_file(&diff.files[0], Some(&syntax), TerminalColorScheme::Dark);
        let highlighted = lines
            .iter()
            .find(|line| {
                line.spans.first().is_some_and(|span| span.content.starts_with('+'))
                    && line.spans.len() > 2
                    && line
                        .spans
                        .iter()
                        .any(|span| span.content.contains("Style"))
            })
            .expect("expected a highlighted addition line");

        assert!(highlighted.spans.len() > 2);
        assert!(
            highlighted
                .spans
                .iter()
                .all(|span| span.style.bg == Some(TerminalColorScheme::Dark.diff_addition_bg())),
            "addition lines should carry a green background"
        );
    }

    #[test]
    fn deletion_lines_use_red_background() {
        let diff = fixture_diff();
        let lines = render_diff_file(&diff.files[0], None, TerminalColorScheme::Dark);
        let deletion = lines
            .iter()
            .find(|line| line.spans.first().is_some_and(|span| span.content.starts_with('-')))
            .expect("expected a deletion line");

        assert!(
            deletion
                .spans
                .iter()
                .all(|span| span.style.bg == Some(TerminalColorScheme::Dark.diff_deletion_bg())),
            "deletion lines should carry a red background"
        );
    }

    #[test]
    fn extend_line_background_pads_to_width() {
        let line = Line::from(Span::styled(
            "+added",
            Style::default()
                .fg(Color::Green)
                .bg(TerminalColorScheme::Dark.diff_addition_bg()),
        ));
        let extended = extend_line_background(line, 20);
        assert!(extended.width() >= 20);
        assert!(
            extended
                .spans
                .last()
                .is_some_and(|span| span.style.bg == Some(TerminalColorScheme::Dark.diff_addition_bg()))
        );
    }
}
