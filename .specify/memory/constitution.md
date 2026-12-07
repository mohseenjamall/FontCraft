# FontCraft Constitution

## Core Principles

### I. Never harm the person's fonts
Font files, archives and FontBase data MUST NOT be modified, moved or deleted. System fonts are
never touched. Windows settings removed on "turn off" are saved first and restored exactly.

### II. Do not reinvent the wheel
Use a platform feature or an existing, maintained library before writing our own. A new
dependency MUST be justified in the plan with its measured size cost.

### III. Fast and small, measured
Budgets: ready <= 2.2 s, working set <= 110 MB, release binary within the budget the owner set.
Every story ends with a measurement; exceeding a budget stops work until the owner approves.

### IV. Tests with the logic
New parsing, file, archive or state logic MUST ship with a test that fails without it.
`cargo test` passes with no warnings on every commit.

### V. Small focused modules
New features live in new files under `src/`; `app.rs` only gets the wiring.

## Constraints

Windows is the primary target. macOS and Linux MUST keep building and passing tests; a
Windows-only feature is hidden there, not broken.

## Workflow

One branch per version (`release/X.Y.Z`). No push, pull request or release without the owner's
explicit OK. A release follows the checklist: what's-new notes, site, README, winget manifest.

## Governance

Changes to this file need the owner's approval and a version bump.

**Version**: 1.0.0 | **Ratified**: 2026-12-07 | **Last Amended**: 2026-12-07
