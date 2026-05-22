# 02 — TUI bootstrap

**Status:** done

**Layout:** Option A — Sidebar + stack

## Goals

- Launch a keyboard-driven TUI when running `crev` with no args (replace the placeholder message).
- Lazygit-style feel: bordered panes, clear focus, status bar with shortcuts.
- Jump between panes with number keys (`1`, `2`, `3`) for fast navigation.
- Stub content only—no glab calls yet; real data comes in later tasks.

## Layout choice

Option A — Sidebar + stack: MR list on the left; detail and diff stacked on the right.

```
┌─ MRs [1] ──┐┌─ Detail [2] ─────────────────────┐
│ !123 auth  ││ Title · author · labels           │
│ !124 deps  ││ Description preview…              │
│            │├─ Diff [3] ────────────────────────┤
│            ││ + added line                      │
│            ││ - removed line                    │
└────────────┘└───────────────────────────────────┘
 1 MRs  2 Detail  3 Diff  j/k move  q quit
```

## Requirements

- [`src/app.rs`](../src/app.rs): wire `run()` to start the TUI (terminal init, event loop, restore on exit).
- Modules: `src/tui/mod.rs`, `src/tui/ui.rs`, `src/tui/state.rs`
- **Panes (stub data):** MR list (3 fake MRs), detail text, diff lines.
- **Focus:** `1` / `2` / `3` focus MRs / Detail / Diff panes.
- **Navigation:** `j` / `k` (and arrows) move within focused pane only.
- **Quit:** `q` or `Esc` exits cleanly.
- **Status bar:** bottom row with shortcuts.
- Non-TTY stdin: print message and exit 0 (keeps CI tests working).

## Tests

- Unit tests for focus, j/k, focus preservation, quit, bounds.
- CLI tests still pass.

## Done criteria

- [x] Requirements met
- [x] Tests added and passing (`cargo test`)
- [x] File renamed to `02-tui-bootstrap-done.md`
