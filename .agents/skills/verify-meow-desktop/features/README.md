# Meow Desktop verification map

This directory is the maintained source for verifying the user-facing behavior of Meow Desktop. Read this index before driving the app, then follow the matching feature file as the recipe.

## Baseline preconditions

- Build the binary once: `cargo build -p meow-desktop`.
- Pick a unique `RUN_ID` (for example `date +%Y%m%d-%H%M%S`) and put scratch input scripts in `/tmp/meow-verify-$RUN_ID`.
- Run `.agents/skills/verify-meow-desktop/scripts/verify-meow.sh doctor` and require `READY`.
- Headless Rune drives (`--scene` / `--script` / `--tree` / `--snap`) and `live-backend` tests are fully isolated and never touch the user's real system proxy or `AppDirs::default_platform()`.
- Never drive an already-running live desktop instance owned by the user.

## Driving conventions

- Start every UI recipe from its named scene unless its preconditions say otherwise.
- Target controls by stable Rune element `key` (such as `nav-Proxies`, `tb-theme`, `pe-add-btn`, `conn-c2`) or keyboard shortcut, never brittle pixel coordinates.
- Run headless UI drives through `.agents/skills/verify-meow-desktop/scripts/verify-meow.sh drive`.
- Run tree assertions through `.agents/skills/verify-meow-desktop/scripts/verify-meow.sh assert-key`.
- Run real-core backend verification through `.agents/skills/verify-meow-desktop/scripts/verify-meow.sh live-backend`.
- Clean up `/tmp/meow-verify-$RUN_ID` after each run; never remove proof artifacts under `target/verify-proof/$RUN_ID/`.

## Proof and skip reporting

- Capture before and after (or the user action and resulting state), not only the final screen.
- UI proof includes both the `.tree.json` accessibility snapshot and the `.png` screenshot (visually inspected).
- Backend proof includes the full command transcript (`transcript.log`) with exit code `0`.
- If `live-backend` reports a skipped test because no `meow` binary is installed, report the skip explicitly rather than claiming it passed.
- Record the feature ID and entry point used with every artifact.

## Feature entry contract

Each feature file starts with an H1 title and one paragraph describing the user-visible behavior. It then uses exactly four H2 sections in this order:

1. `Sub-features` lists short IDs with one line for each behavior.
2. `How to get to it (user POV)` lists every user entry point.
3. `Driving it with verify-meow` starts with `Preconditions:` and pairs each user action with an exact command and observable result.
4. `Gotchas` lists traps that can waste or invalidate a verification run.

## Features

- [Navigation and theme](./navigation-and-theme.md) covers sidebar clicks, keyboard shortcuts (`Cmd+1`..`Cmd+7`, `Cmd+,`), and dark/light theme toggling.
- [Proxies and subscriptions](./proxies-and-subscriptions.md) covers empty-state onboarding, inline URL validation, clipboard paste, local file import, and no-match filter reset.
- [Connections and drawer](./connections-and-drawer.md) covers connection filtering, opening the inspector drawer on a connection row, and dismissing it with `Escape`.
- [Core lifecycle and backend](./core-lifecycle-and-backend.md) covers real `meow` config validation, isolated core spawn, Unix socket health check, port rebinding, URI import/delete, and clean shutdown.
