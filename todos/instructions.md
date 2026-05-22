# Todo tasks

Progressive task list for [CREV](../app_idea.md). Each task is one unit of work—aim for one commit or one MR per task.

## Naming

```
{NN}-{short-slug}-{status}.md
```

| Part | Example | Notes |
|------|---------|-------|
| Number | `01`, `02` | Zero-padded, execution order |
| Slug | `project-scaffold` | Kebab-case |
| Status | `pending`, `done` | Encoded in the filename |

**Finished tasks:** rename the file so the suffix is `-done` (e.g. `01-project-scaffold-done.md`). Do not duplicate files for the same number.

## Workflow

1. Open the lowest-numbered `-pending` task.
2. Implement only what that file specifies.
3. Add and run the tests listed under **Tests**.
4. Rename the file to `-done`.
5. Commit (one task ≈ one commit).

## New tasks

Use the next number. Start as `-pending`. Keep each task focused enough for a single commit.

## Task file template

```markdown
# {NN} — {Title}

**Status:** pending

## Goals
-

## Requirements
-

## Implementation
-

## Tests
-

## Done criteria
- [ ] Requirements met
- [ ] Tests added and passing (`cargo test`)
- [ ] File renamed to `{NN}-{slug}-done.md`
```

## Stack reference

Rust · Ratatui · crossterm · glab (subprocess + JSON)
