# Meow Desktop — Agent & Auto-Merge Operating Rules

This repository is set up for poteto-style autonomous PR development and verified merging (`/poteto-mode`, `Shipping`, `Autopilot-full`). Every agent working in this repo must follow these structural gates.

## 1. Architecture & Code Gates

- `rune` is ONLY allowed in `crates/meow-desktop-ui` (enforced by `crates/meow-desktop/tests/architecture_dag.rs`).
- `meow-desktop-model` stays pure (no network, IO, async, or UI deps).
- Workspace lints in `Cargo.toml` are strict (`unsafe_code = "forbid"`, `await_holding_lock = "deny"`, `dbg_macro = "deny"`).
- Run `./scripts/ci.sh` before pushing any PR head (`cargo fmt --check`, `cargo check --workspace --all-targets`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`).
- GitHub Actions runs `.github/workflows/ci.yml` (`Local macOS CI`) automatically on the local Mac self-hosted runner (`0` GitHub Actions minutes).

## 2. Parallel Worktree Isolation (Required for Multi-PR / Autopilot)

- Never run two PR owners or concurrent agents inside the same checkout directory.
- Give each PR owner its own `git worktree` branched cleanly off `origin/main` (for example under `../meow-desktop-wt/<branch>`), and clean it up after merge (`git worktree remove`).
- Because `Cargo.toml` references `rune` at `../../grok-desktop-rune/rune/crates/rune`, place worktrees at the **same relative directory depth** as the main checkout (e.g. `/Users/ben/workspace/bot/proxy-core/meow-desktop-<slug>`) so `../../grok-desktop-rune` resolves identically without touching `Cargo.toml`.
- Share `CARGO_TARGET_DIR=/Users/ben/workspace/bot/proxy-core/meow-desktop/target` (or a dedicated worktree cache dir) when appropriate, or let each worktree keep its own target dir if running concurrent builds.

## 3. Mandatory Verification Skills

- **UI / user flows / visual layout / live core**: follow `.agents/skills/verify-meow-desktop/SKILL.md` and its full 9-feature map under `features/` (covering all 7 pages, menubar flyout, and live backend).
  - Drive the app with Rune's headless AI tooling (`--scene`, `--script`, `--tree`, `--snap`, `--crop`, `--chrome`, `--trace`, `--strip`, `--video`, `--first-pixels`) via `.agents/skills/verify-meow-desktop/scripts/verify-meow.sh`.
  - Visually inspect every generated `.png` / `.strip.png` artifact before reporting pass.
  - Run `live-e2e` (full-stack Rune GUI + real `meow` core in an isolated `MEOW_DATA_DIR`) and `live-backend` for any change touching `meow-desktop/src/main.rs`, `meow-desktop/src/backend.rs`, `meow-core-manager`, `meow-core-client`, or `meow-helper`.
  - Keep the skill and feature map in sync regularly with `/maintain-verification-skill`.
- **Core state machine (`crates/meow-desktop-model/src/core_machine.rs`)**: follow `.agents/skills/verify-formal-core-machine/SKILL.md` and run `cargo test -p meow-desktop-model --test formal_core_machine -- --nocapture`. Keep in sync with `/maintain-formal-verification-skill`.

## 4. PR Review & Auto-Merge Discipline

- **Green CI alone never authorizes a merge.** Every PR must pass:
  1. `Local macOS CI` (`gh pr checks` green on the exact head SHA).
  2. Skeptical diff audit (`/interrogate`) before marking merge-ready (especially important because this private repo has no GitHub PR review bot).
  3. Independent user-path verification by an **agent that did not write the code** using `verify-meow-desktop` (and `verify-formal-core-machine` when `core_machine.rs` changed), posting `PASS` or `PASS+NOTES`.
- Keep PRs small, independent off `main`, and squash-merged (`gh pr merge <pr> --squash`).
- Never push or report on a dirty working tree.
- When an agent repeats a mistake, encode the fix structurally (lint, test, architecture guard, or skill update) via `/correct` or `/reflect` instead of adding ad-hoc prompt reminders.
