# Meow Desktop — Agent & Auto-Merge Operating Rules

This repository is set up for poteto-style autonomous PR development and verified merging (`/poteto-mode`, `Shipping`, `Autopilot-full`). Every agent working in this repo must follow these structural gates.

## 1. Architecture & Code Gates

- `rune` is ONLY allowed in `crates/meow-desktop-ui` (enforced by `crates/meow-desktop/tests/architecture_dag.rs`).
- `meow-desktop-model` stays pure (no network, IO, async, or UI deps).
- Workspace lints in `Cargo.toml` are strict (`unsafe_code = "forbid"`, `await_holding_lock = "deny"`, `dbg_macro = "deny"`).
- Run `./scripts/ci.sh` before pushing any PR head (`cargo fmt --check`, `cargo check --workspace --all-targets`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`).
- GitHub Actions runs `.github/workflows/ci.yml` (`Local macOS CI`) automatically on the local Mac self-hosted runner (`0` GitHub Actions minutes).

## 2. Mandatory Verification Skills

- **UI / user flows / visual layout / live core**: follow `.agents/skills/verify-meow-desktop/SKILL.md` and its `features/` map.
  - Drive the app with Rune's headless AI tooling (`--scene`, `--script`, `--tree`, `--snap`, `--crop`, `--chrome`, `--trace`, `--strip`, `--video`, `--first-pixels`) via `.agents/skills/verify-meow-desktop/scripts/verify-meow.sh`.
  - Visually inspect every generated `.png` / `.strip.png` artifact before reporting pass.
  - Run `live-backend` for any change touching `meow-desktop/src/backend.rs`, `meow-core-manager`, `meow-core-client`, or `meow-helper`.
  - Keep the skill in sync with `/maintain-verification-skill`.
- **Core state machine (`crates/meow-desktop-model/src/core_machine.rs`)**: follow `.agents/skills/verify-formal-core-machine/SKILL.md` and run `cargo test -p meow-desktop-model --test formal_core_machine -- --nocapture`. Keep in sync with `/maintain-formal-verification-skill`.

## 3. PR & Auto-Merge Discipline

- **Green CI alone never authorizes a merge.** Every PR must be proven by an **independent verifier agent that did not write the code** using `verify-meow-desktop` (and `verify-formal-core-machine` when `core_machine.rs` changed) and receive `PASS` or `PASS+NOTES`.
- Keep PRs small, independent off `main`, and squash-merged (`gh pr merge <pr> --squash`).
- Never push or report on a dirty working tree.
- When an agent repeats a mistake, encode the fix structurally (lint, test, architecture guard, or skill update) via `/correct` or `/reflect` instead of adding ad-hoc prompt reminders.
