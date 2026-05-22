# 01 — Project scaffold

**Status:** pending

## Goals

- CREV builds as a Rust binary with core dependencies in place.
- Minimal module layout ready for TUI and glab integration in later tasks.
- `crev --version` prints the crate version.

## Requirements

- Add dependencies to [`Cargo.toml`](../Cargo.toml): `ratatui`, `crossterm`, `anyhow`, `serde`, `serde_json`.
- Split entry point: [`src/main.rs`](../src/main.rs) calls into [`src/app.rs`](../src/app.rs) (create this file).
- Parse `--version` / `-V` and print version from `CARGO_PKG_VERSION`, then exit 0.
- With no args, exit 0 after a placeholder run (e.g. print short usage or “not implemented yet”—no TUI yet).
- Project compiles with `cargo build` and tests pass with `cargo test`.

## Implementation

- `main.rs`: CLI arg handling only (`--version`, default path).
- `app.rs`: `pub fn run() -> anyhow::Result<()>` as the future app entry (stub for now).
- Keep diffs small; no TUI loop or glab calls in this task.

## Tests

- Integration test in `tests/cli.rs` (or inline in a module): run binary with `--version`, assert stdout contains the version string and exit code is 0.
- Unit test for a small pure helper if you extract version/usage formatting; optional if integration test covers behavior.

## Done criteria

- [ ] Requirements met
- [ ] Tests added and passing (`cargo test`)
- [ ] File renamed to `01-project-scaffold-done.md`
