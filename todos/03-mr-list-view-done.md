# 03 — MR list and view

**Status:** done

## Goals

- Fetch open MRs from GitLab via glab and show them in the TUI.
- Show MR detail (metadata + description) when selecting an MR.
- Default to the current git directory; support `--path` for explicit project testing.

## Requirements

- `--path OWNER/REPO` maps to `glab mr list -R`.
- Without `--path`, glab uses the current repository.
- MR list pane shows real MRs; detail tab updates on selection.
- Diff tab remains a placeholder for a later task.
- Tests use JSON fixtures (no network required in CI).

## Implementation

- [`src/config.rs`](../src/config.rs) — CLI config
- [`src/glab.rs`](../src/glab.rs) — glab subprocess wrapper
- [`src/mr.rs`](../src/mr.rs) — types, parse, format helpers
- [`tests/fixtures/mr_list.json`](../tests/fixtures/mr_list.json) — fixture data

## Tests

- Config parsing for `--path`
- MR JSON parse + format helpers
- TUI state updates detail on MR selection
- CLI accepts `--path` on non-TTY runs

## Done criteria

- [x] Requirements met
- [x] Tests added and passing (`cargo test`)
- [x] File renamed to `03-mr-list-view-done.md`
