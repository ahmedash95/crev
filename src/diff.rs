use std::collections::BTreeMap;
use std::path::Path;

use diffy::patch_set::{FileOperation, ParseOptions, PatchKind, PatchSet};
use diffy::{Hunk, Line as DiffyLine, Patch};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Widget;
use unicode_width::UnicodeWidthStr;

const DISPLAY_TAB_STOP: usize = 4;

/// Expand `\t` to spaces so terminal tab stops cannot paint columns outside our buffer cells.
fn expand_tabs(text: &str, start_col: usize, tab_stop: usize) -> String {
    if !text.contains('\t') {
        return text.to_string();
    }

    let mut out = String::with_capacity(text.len());
    let mut col = start_col;
    for ch in text.chars() {
        if ch == '\t' {
            let rem = col % tab_stop;
            let advance = if rem == 0 { tab_stop } else { tab_stop - rem };
            out.extend(std::iter::repeat_n(' ', advance));
            col += advance;
        } else {
            out.push(ch);
            col += unicode_width::UnicodeWidthChar::width(ch).unwrap_or(0);
        }
    }
    out
}

fn leading_whitespace_run(text: &str) -> &str {
    let mut end = 0;
    for (idx, ch) in text.char_indices() {
        if ch == ' ' {
            end = idx + ch.len_utf8();
        } else {
            break;
        }
    }
    &text[..end]
}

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
        let file_patch =
            result.map_err(|error| anyhow::anyhow!("failed to parse diff: {error}"))?;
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
            let text = expand_tabs(text, 0, DISPLAY_TAB_STOP);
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
    let mut header = format!("@@ -{} +{} @@", hunk.old_range(), hunk.new_range());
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
        insert_path(&mut root, &file.path, index, file.additions, file.deletions);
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
    tree.iter().filter_map(|entry| entry.file_index).collect()
}

pub fn tree_row_for_file(tree: &[FileTreeEntry], file_index: usize) -> Option<usize> {
    tree.iter()
        .position(|entry| entry.file_index == Some(file_index))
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

/// Display width of a line as [`Paragraph`] lays it out: per-grapheme widths with embedded `\n`
/// omitted (see `ratatui::text::Span::styled_graphemes`).
fn paragraph_line_display_width(line: &Line<'_>) -> usize {
    line.styled_graphemes(Style::default())
        .map(|g| g.symbol.width())
        .sum()
}

pub fn extend_line_background(line: Line<'static>, width: u16) -> Line<'static> {
    if width == 0 {
        return line;
    }

    let bg = line.spans.iter().find_map(|span| span.style.bg);
    let Some(bg) = bg else {
        return line;
    };

    let used = paragraph_line_display_width(&line);
    let pad = (width as usize).saturating_sub(used);
    if pad == 0 {
        return line;
    }

    let mut spans = line.spans;
    spans.push(Span::styled(" ".repeat(pad), Style::default().bg(bg)));
    Line::from(spans)
}

/// Pad each wrapped row so addition/deletion backgrounds extend to `width` columns.
pub fn extend_lines_background(lines: Vec<Line<'static>>, width: u16) -> Vec<Line<'static>> {
    lines
        .into_iter()
        .map(|line| extend_line_background(line, width))
        .collect()
}

/// Custom widget that paints already-wrapped diff lines directly into a `Buffer`. We bypass
/// `Paragraph` here because:
///   * we need to apply the addition/deletion background color to the whole row via
///     `buf.set_style` (so it leaves no trailing space spans that ratatui's diffing can leak), and
///   * we need a hard, per-cell bounds check so that no grapheme is ever written outside the
///     target rect, even when the terminal disagrees with `unicode-width`.
pub struct DiffPane {
    lines: Vec<Line<'static>>,
    scroll: usize,
}

impl DiffPane {
    pub fn new(lines: Vec<Line<'static>>, scroll: usize) -> Self {
        Self { lines, scroll }
    }
}

impl Widget for DiffPane {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.width == 0 || area.height == 0 {
            return;
        }
        let max_x = area.left().saturating_add(area.width);
        let max_y = area.top().saturating_add(area.height);

        for (row_idx, line) in self.lines.iter().skip(self.scroll).enumerate() {
            let Some(y) = u16::try_from(row_idx)
                .ok()
                .and_then(|offset| area.top().checked_add(offset))
            else {
                break;
            };
            if y >= max_y {
                break;
            }

            let line_bg = line
                .spans
                .iter()
                .find_map(|span| span.style.bg)
                .filter(|bg| *bg != Color::Reset);

            // Paint every cell in the row explicitly. `buf.set_style` alone is not enough for
            // leading whitespace (and tab-expanded indent): some terminals only apply background
            // when a glyph is written, so indent columns can look uncolored otherwise.
            if let Some(bg) = line_bg {
                let row_bg = Style::default().bg(bg);
                for x in area.left()..max_x {
                    if let Some(cell) = buf.cell_mut((x, y)) {
                        cell.set_symbol(" ").set_style(row_bg);
                    }
                }
            }

            let mut x = area.left();
            for grapheme in line.styled_graphemes(Style::default()) {
                let w = grapheme.symbol.width() as u16;
                if w == 0 {
                    continue;
                }
                if x.checked_add(w).is_none_or(|next| next > max_x) {
                    break;
                }
                if let Some(cell) = buf.cell_mut((x, y)) {
                    cell.set_symbol(grapheme.symbol).set_style(grapheme.style);
                }
                x += w;
            }
        }
    }
}

/// Hard-wrap each [`Line`] into a sequence of sub-lines that are guaranteed to be at most `width`
/// display columns wide. Ratatui's built-in [`Wrap`] is word-based and can leave very long code
/// tokens (URLs, JSON blobs, minified output) wider than the rect, which then bleeds past the diff
/// pane and into other parts of the TUI. Wrapping ourselves keeps every produced row strictly
/// within the diff pane.
///
/// `\n` and zero-width graphemes are dropped to match [`Paragraph`] rendering semantics.
pub fn wrap_lines_to_width(lines: Vec<Line<'static>>, width: u16) -> Vec<Line<'static>> {
    if width == 0 {
        return lines;
    }
    lines
        .into_iter()
        .flat_map(|line| wrap_line_to_width(line, width))
        .collect()
}

fn wrap_line_to_width(line: Line<'static>, width: u16) -> Vec<Line<'static>> {
    let max = width as usize;
    let mut result: Vec<Line<'static>> = Vec::new();
    let mut current_spans: Vec<Span<'static>> = Vec::new();
    let mut current_width: usize = 0;
    let mut buf = String::new();
    let mut buf_width: usize = 0;
    let mut buf_style: Style = Style::default();
    let mut buf_active = false;

    for grapheme in line.styled_graphemes(Style::default()) {
        let gw = grapheme.symbol.width();
        if gw == 0 {
            // Match Paragraph's rendering, which never emits zero-width graphemes.
            continue;
        }

        if buf_active && grapheme.style != buf_style {
            current_spans.push(Span::styled(std::mem::take(&mut buf), buf_style));
            current_width += buf_width;
            buf_width = 0;
            buf_active = false;
        }

        if current_width + buf_width + gw > max {
            if !buf.is_empty() {
                current_spans.push(Span::styled(std::mem::take(&mut buf), buf_style));
                buf_width = 0;
                buf_active = false;
            }
            result.push(Line::from(std::mem::take(&mut current_spans)));
            current_width = 0;
        }

        if !buf_active {
            buf_style = grapheme.style;
            buf_active = true;
        }
        buf.push_str(grapheme.symbol);
        buf_width += gw;
    }

    if buf_active && !buf.is_empty() {
        current_spans.push(Span::styled(buf, buf_style));
    }
    if !current_spans.is_empty() || result.is_empty() {
        result.push(Line::from(current_spans));
    }
    result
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
        let content_spans = if highlighted.spans.len() > 1
            || syntax.is_some_and(|text| text.is_highlighted(highlight_idx))
        {
            spans_with_background(&highlighted.spans, line_bg)
        } else if !highlighted.spans.is_empty() {
            spans_with_background(&highlighted.spans, line_bg)
        } else {
            Vec::new()
        };

        if !content_spans.is_empty() {
            spans.extend(restore_leading_whitespace(fallback, content_spans, line_bg));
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

/// Syntect occasionally omits leading indentation from highlighted tokens; put it back so the
/// diff background covers the full indent run.
fn restore_leading_whitespace(
    fallback: &str,
    spans: Vec<Span<'static>>,
    line_bg: Option<Color>,
) -> Vec<Span<'static>> {
    let leading = leading_whitespace_run(fallback);
    if leading.is_empty() {
        return spans;
    }

    let rendered: String = spans
        .iter()
        .map(|span| span.content.as_ref())
        .collect();
    if rendered.starts_with(leading) {
        return spans;
    }

    let mut style = Style::default();
    if let Some(bg) = line_bg {
        style = style.bg(bg);
    }
    let mut out = vec![Span::styled(leading.to_string(), style)];
    out.extend(spans);
    out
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
    fn addition_indent_spans_carry_background() {
        let raw = "diff --git a/t.rs b/t.rs\n--- a/t.rs\n+++ b/t.rs\n@@ -1 +1,2 @@\n fn main() {\n+        let x = 1;\n }\n";
        let diff = parse_unified_diff(raw).unwrap();
        let file = &diff.files[0];
        let syntax = highlight_diff_file(file, TerminalColorScheme::Dark).unwrap();
        let lines = render_diff_file(file, Some(&syntax), TerminalColorScheme::Dark);
        let addition = lines
            .iter()
            .find(|line| {
                line.spans
                    .first()
                    .is_some_and(|span| span.content.starts_with('+'))
            })
            .expect("addition line");

        let bg = TerminalColorScheme::Dark.diff_addition_bg();
        assert!(
            addition.spans.iter().all(|span| span.style.bg == Some(bg)),
            "all spans including indent whitespace should have addition background"
        );

        let wrapped = wrap_lines_to_width(vec![addition.clone()], 80);
        let display = extend_lines_background(wrapped, 80);
        let mut buf = Buffer::empty(Rect::new(0, 0, 80, 1));
        DiffPane::new(display, 0).render(Rect::new(0, 0, 80, 1), &mut buf);

        for x in 0..80 {
            assert_eq!(
                buf[(x, 0)].bg,
                bg,
                "column {x} should have addition background (symbol={:?})",
                buf[(x, 0)].symbol()
            );
        }
    }

    #[test]
    fn addition_tab_indent_spans_carry_background() {
        let raw = "diff --git a/t.rs b/t.rs\n--- a/t.rs\n+++ b/t.rs\n@@ -1 +1,2 @@\n fn main() {\n+\tlet x = 1;\n }\n";
        let diff = parse_unified_diff(raw).unwrap();
        let file = &diff.files[0];
        let syntax = highlight_diff_file(file, TerminalColorScheme::Dark).unwrap();
        let lines = render_diff_file(file, Some(&syntax), TerminalColorScheme::Dark);
        let addition = lines
            .iter()
            .find(|line| line.spans.first().is_some_and(|s| s.content.starts_with('+')))
            .expect("addition line");

        let bg = TerminalColorScheme::Dark.diff_addition_bg();
        for (i, span) in addition.spans.iter().enumerate() {
            assert_eq!(
                span.style.bg,
                Some(bg),
                "span {i} {:?} missing bg",
                span.content.replace('\t', "\\t")
            );
        }

        let display = extend_lines_background(wrap_lines_to_width(vec![addition.clone()], 80), 80);
        let mut buf = Buffer::empty(Rect::new(0, 0, 80, 1));
        DiffPane::new(display, 0).render(Rect::new(0, 0, 80, 1), &mut buf);

        for x in 0..80 {
            assert_eq!(buf[(x, 0)].bg, bg, "column {x}");
        }
    }

    #[test]
    fn addition_without_syntax_carries_background_on_indent() {
        let raw = "diff --git a/t.rs b/t.rs\n--- a/t.rs\n+++ b/t.rs\n@@ -0,0 +1 @@\n+        let x = 1;\n";
        let diff = parse_unified_diff(raw).unwrap();
        let file = &diff.files[0];
        let lines = render_diff_file(file, None, TerminalColorScheme::Dark);
        let addition = lines
            .iter()
            .find(|line| line.spans.first().is_some_and(|s| s.content.starts_with('+')))
            .expect("addition line");

        let bg = TerminalColorScheme::Dark.diff_addition_bg();
        assert!(addition.spans.iter().all(|span| span.style.bg == Some(bg)));

        let display = extend_lines_background(wrap_lines_to_width(vec![addition.clone()], 80), 80);
        let mut buf = Buffer::empty(Rect::new(0, 0, 80, 1));
        DiffPane::new(display, 0).render(Rect::new(0, 0, 80, 1), &mut buf);
        for x in 0..80 {
            assert_eq!(buf[(x, 0)].bg, bg, "column {x}");
        }
    }

    #[test]
    fn expand_tabs_replaces_tabs_with_spaces() {
        assert_eq!(expand_tabs("\tlet", 0, 4), "    let");
        assert_eq!(expand_tabs("\tlet", 0, 8), "        let");
        assert_eq!(expand_tabs(" \tx", 0, 4), "    x");
    }

    #[test]
    fn parse_expands_tabs_in_diff_lines() {
        let raw = "diff --git a/t.rs b/t.rs\n--- a/t.rs\n+++ b/t.rs\n@@ -0,0 +1 @@\n+\tlet x = 1;\n";
        let diff = parse_unified_diff(raw).unwrap();
        let line = &diff.files[0].hunks[0].lines[0];
        assert_eq!(line.content, "+    let x = 1;");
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

        assert!(
            tree.iter()
                .any(|entry| entry.is_dir && entry.label == "src/")
        );
        assert!(
            tree.iter()
                .any(|entry| entry.is_dir && entry.label == "tui/")
        );
        assert!(tree.iter().any(|entry| entry.file_index == Some(0)));
        assert!(tree.iter().any(|entry| entry.file_index == Some(1)));

        let readme_pos = tree
            .iter()
            .position(|entry| entry.file_index == Some(1))
            .unwrap();
        let src_pos = tree.iter().position(|entry| entry.label == "src/").unwrap();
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
                line.spans
                    .first()
                    .is_some_and(|span| span.content.starts_with('+'))
                    && line.spans.len() > 2
                    && line.spans.iter().any(|span| span.content.contains("Style"))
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
            .find(|line| {
                line.spans
                    .first()
                    .is_some_and(|span| span.content.starts_with('-'))
            })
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
        assert!(extended.spans.last().is_some_and(
            |span| span.style.bg == Some(TerminalColorScheme::Dark.diff_addition_bg())
        ));
        assert_eq!(
            super::paragraph_line_display_width(&extended),
            20,
            "padding must match Paragraph's grapheme width accounting"
        );
    }

    #[test]
    fn highlighted_diff_lines_match_span_and_grapheme_width() {
        let diff = fixture_diff();
        let file = &diff.files[0];
        let syntax = highlight_diff_file(file, TerminalColorScheme::Dark).unwrap();
        let lines = render_diff_file(file, Some(&syntax), TerminalColorScheme::Dark);

        for line in lines {
            if !line
                .spans
                .first()
                .is_some_and(|s| matches!(s.content.chars().next(), Some('-' | '+')))
            {
                continue;
            }

            let span_sum: usize = line.spans.iter().map(|span| span.width()).sum();
            let paragraph_width = super::paragraph_line_display_width(&line);

            assert_eq!(
                span_sum, paragraph_width,
                "syntax spans should not include width that Paragraph ignores (e.g. trailing \\n)"
            );
        }
    }

    #[test]
    fn wrap_lines_to_width_never_exceeds_target() {
        let long = "x".repeat(250);
        let lines = vec![
            Line::from(Span::styled(
                long,
                Style::default().bg(TerminalColorScheme::Dark.diff_addition_bg()),
            )),
            Line::from("short"),
        ];

        let wrapped = wrap_lines_to_width(lines, 40);

        for line in &wrapped {
            assert!(
                super::paragraph_line_display_width(line) <= 40,
                "wrapped row must fit within target width"
            );
        }
    }

    #[test]
    fn wrap_lines_preserves_styles_across_breaks() {
        let style_a = Style::default().fg(Color::Green);
        let style_b = Style::default().fg(Color::Red);
        let line = Line::from(vec![
            Span::styled("a".repeat(30), style_a),
            Span::styled("b".repeat(30), style_b),
        ]);

        let wrapped = wrap_lines_to_width(vec![line], 25);

        assert!(wrapped.len() >= 3, "long line should produce multiple rows");
        for row in &wrapped {
            assert!(super::paragraph_line_display_width(row) <= 25);
        }
        // Every wrapped row should only contain spans whose style is one of the two originals.
        for row in &wrapped {
            for span in &row.spans {
                assert!(
                    span.style == style_a || span.style == style_b,
                    "span styles must survive wrapping"
                );
            }
        }
    }

    #[test]
    fn wrap_then_pad_keeps_background_full_width() {
        let bg = TerminalColorScheme::Dark.diff_addition_bg();
        let line = Line::from(vec![
            Span::styled("+", Style::default().fg(Color::Green).bg(bg)),
            Span::styled("x".repeat(120), Style::default().bg(bg)),
        ]);

        let wrapped = wrap_lines_to_width(vec![line], 40);
        for row in wrapped {
            let padded = extend_line_background(row, 40);
            assert_eq!(super::paragraph_line_display_width(&padded), 40);
        }
    }
}
