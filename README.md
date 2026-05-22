# CREV

**CREV** (Code Review) is a terminal UI for reviewing GitLab merge requests without leaving the shell. It wraps [glab](https://gitlab.com/gitlab-org/cli) so you can browse MRs, read metadata, and scroll through diffs in one keyboard-driven session.

[![asciicast](https://asciinema.org/a/j9BAm88Q3dAX9ugy.svg)](https://asciinema.org/a/j9BAm88Q3dAX9ugy)

## Why CREV

Reviewing merge requests often means jumping between the browser, terminal, and CI logs. CREV keeps the review loop in the terminal: list open MRs, inspect details, and walk file changes without opening the GitLab web UI.

## Features

### Implemented

- **MR list** — fetch open merge requests from GitLab via `glab mr list`
- **MR detail** — title, author, branches, merge status, labels, and Markdown-rendered description
- **Diff view** — unified diff with an indented file tree, per-file `+/-` stats, and syntax highlighting (Rust, JSON, Markdown, and more via [syntect](https://github.com/trishume/syntect))
- **Project targeting** — use the current git repository, a local checkout, or an explicit `OWNER/REPO` path
- **Lazygit-style TUI** — bordered panes, clear focus indicators, and a status bar with shortcuts

### Planned

From the [product roadmap](app_idea.md):

- MR filters (author, label, draft, etc.)
- Pipeline status and failed job details
- Discussion threads on the diff (read, then reply)
- Approvals surfaced in the detail view

### Out of scope

- Full GitLab administration
- Replacing glab for non-review workflows (issues, releases, etc.)
- A GUI or web frontend

## Prerequisites

- [Rust](https://www.rust-lang.org/tools/install) (2024 edition)
- [glab](https://gitlab.com/gitlab-org/cli) installed and authenticated (`glab auth login`)
- An interactive terminal (CREV does not run in piped or non-TTY environments)

## Install

```bash
cargo install --path .
```

Or run from a clone:

```bash
cargo build --release
./target/release/crev
```

## Usage

```bash
# Review MRs for the current git repository
crev

# Target a specific GitLab project
crev --path gitlab-org/cli

# Target a local checkout (glab runs with that directory as cwd)
crev --path ~/code/my-project

# Print version
crev --version
```

If no open merge requests are found for the selected project, CREV exits with an error.

## Interface

CREV uses a sidebar + content layout: the MR list on the left, detail and diff stacked on the right.

```
┌─ MRs [1] ──┐┌─ Detail [2] │ Diff [3] ──────────────────────┐
│ !123 auth  ││ Title · author · labels                      │
│ !124 deps  ││ Description preview…                         │
│            │├─ Files [4] ─────┬─ Diff [5] ────────────────┤
│            ││ src/main.rs     │ + added line               │
│            ││ src/lib.rs      │ - removed line               │
└────────────┘└─────────────────┴────────────────────────────┘
 Project: current repo  │  Focus: [1] MRs  │  1 MRs  2 Detail  3 Diff  │  j/k move  │  q quit
```

### Keyboard shortcuts

| Key | Action |
|-----|--------|
| `1` | Focus MR list |
| `2` | Focus Detail tab |
| `3` | Focus Diff tab |
| `4` | Focus file tree (inside Diff) |
| `5` | Focus hunk viewer (inside Diff) |
| `j` / `k` or `↑` / `↓` | Move within the focused pane |
| `Tab`, `h`, `l`, or `←` / `→` | Toggle file tree vs hunk pane (when Diff is focused) |
| `q` or `Esc` | Quit |

Diffs are fetched lazily when you open the Diff tab or switch MRs while Diff is focused, then cached per MR.

## How it works

CREV is a Rust binary that shells out to glab for GitLab API access and auth. Your existing glab login and config are reused—no separate credentials.

| Layer | Role |
|-------|------|
| **glab** | `mr list`, `mr diff`, authentication |
| **Ratatui + crossterm** | Terminal rendering and input |
| **syntect + syntect-tui** | Syntax highlighting in the diff viewer |
| **pulldown-cmark** | Markdown rendering for MR descriptions |

## Development

The project is built incrementally; see [`todos/`](todos/) for the task list and [`todos/instructions.md`](todos/instructions.md) for workflow conventions.

```bash
# Run tests (offline fixtures; no network required)
cargo test

# Optional live glab integration tests
CREV_RUN_GLAB_TESTS=1 cargo test
```

### Project layout

```
src/
  app.rs           # Entry: TTY check, glab fetch, launch TUI
  config.rs        # CLI flags and project targeting
  glab.rs          # glab subprocess wrapper
  mr.rs            # MR types and list/detail formatting
  diff.rs          # Unified diff parsing, file tree, highlighting
  tui/             # Ratatui event loop, state, and rendering
tests/
  fixtures/        # Sample MR list JSON and diff patch for CI
todos/             # Incremental build tasks
```
