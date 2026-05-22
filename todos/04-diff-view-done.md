# 04 — Diff view (file tree + syntax highlighting)

**Status:** done

## Goals

- Fetch the selected MR's unified diff from GitLab via glab.
- Replace the Diff tab placeholder with a file tree + scrollable hunk viewer.
- Syntax-highlight code lines based on file extension (Rust, JSON, Markdown, etc.).
- Keep CI tests offline using a patch fixture.

## Requirements

- Extend [`src/glab.rs`](../src/glab.rs) with `fetch_mr_diff(iid)` using `glab mr diff <iid> --color=never --raw`.
- New [`src/diff.rs`](../src/diff.rs): parse unified diff, build flat indented file tree, per-file `+/-` stats.
- Lazy-load diff on Diff tab open or MR change while Diff focused; cache by MR `iid`.
- Diff tab layout: ~30% file tree + ~70% highlighted hunk viewer.
- Sub-focus navigation: `Tab` or `h`/`l` toggles file tree vs hunk pane; `j`/`k` moves within focused sub-pane.
- Syntax highlighting via `syntect` + `syntect-tui`; highlight additions and context lines; deletions stay red.
- Pass `GlabClient` into TUI from [`src/app.rs`](../src/app.rs).

## Implementation

- [`src/diff.rs`](../src/diff.rs) — parse, file tree, highlight helpers
- [`src/glab.rs`](../src/glab.rs) — `fetch_mr_diff`
- [`src/tui/state.rs`](../src/tui/state.rs) — diff state, loading, navigation
- [`src/tui/ui.rs`](../src/tui/ui.rs) — split Diff layout + rendering
- [`src/tui/mod.rs`](../src/tui/mod.rs) — accept glab client
- [`src/app.rs`](../src/app.rs) — pass client into TUI
- [`tests/fixtures/mr_diff.patch`](../tests/fixtures/mr_diff.patch) — sample unified diff

## Tests

- Parser: fixture patch → file count, paths, hunk line counts, `+/-` stats
- File tree: nested paths produce correct indent order and file index lookup
- Highlighting: Rust snippet produces multiple styled spans
- TUI state: MR switch resets selection; file select resets scroll; sub-focus j/k isolation
- Glab: optional live test behind `CREV_RUN_GLAB_TESTS`
- All existing tests remain green (`cargo test`)

## Done criteria

- [x] Requirements met
- [x] Tests added and passing (`cargo test`)
- [x] File renamed to `04-diff-view-done.md`
