# CREV (Code Review)

A terminal UI for reviewing GitLab merge requests without leaving the shell. CREV wraps [glab](https://gitlab.com/gitlab-org/cli) so you can browse, filter, and act on MRs from one place.

## Why

Reviewing MRs often means switching between the browser, terminal, and CI logs. CREV keeps the workflow in the terminal: list MRs, read diffs, check pipeline status, and skim comments in a single session.

## Core features

- **MR list** — show open merge requests for a project or group, with filters (author, label, draft, etc.)
- **MR detail** — title, description, approvals, and metadata at a glance
- **Diff view** — scroll through file changes without opening the web UI
- **Pipelines** — see job status and failures for the MR’s latest pipeline
- **Comments** — read (and eventually reply to) discussion threads on the diff

## Out of scope (for now)

- Full GitLab administration
- Replacing glab for non-review tasks (issues, releases, etc.)
- A GUI or web frontend

## Stack

- **Rust** — CLI binary
- **TUI** — keyboard-driven interface
- **glab** — GitLab API and auth (reuse existing login and config)
