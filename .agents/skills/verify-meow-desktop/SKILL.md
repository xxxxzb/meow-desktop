---
name: verify-meow-desktop
description: "Drive and prove user-facing behavior of the Meow Desktop macOS Rune GUI app and its supervised meow proxy core using Rune's AI-first headless tooling (--scene, --script, --tree, --snap, --crop, --chrome, --trace motion-lint, --strip, --video, --first-pixels) plus isolated live-backend tests. Use whenever verifying UI changes, user flows, motion/layout quality, or backend/core lifecycle changes in meow-desktop."
---

# Verify Meow Desktop

`meow-desktop` is a native macOS GPU-rendered desktop app built with **Rune UI** (`crates/meow-desktop` + `crates/meow-desktop-ui`) supervising a local `meow` proxy core (`crates/meow-core-manager`, `crates/meow-core-client`, `crates/meow-helper`).

This skill leverages **Rune's built-in AI verification tooling** so agents can drive the real GPU-rendered UI headlessly, inspect structured accessibility trees, verify macOS chrome clearance, audit motion/idle-draw quality, crop specific components, and capture filmstrip or video proofs without touching the user's live desktop session.

Read [`features/README.md`](features/README.md) first, then follow the matching feature file for the behavior you are proving.

## Launch

Build the desktop binary once before driving:

```bash
cargo build -p meow-desktop
```

`meow-desktop` has three fully isolated verification surfaces (safe to run concurrently across worktrees and never touch your real OS system proxy or real app data):

1. **Headless Rune UI surface (primary AI-first UI harness)**: invoking `target/debug/meow-desktop` with Rune tooling flags (`--scene`, `--script`, `--tree`, `--snap`, `--crop`, `--chrome`, `--trace`, `--strip`, `--video`, `--first-pixels`) triggers `is_headless_invocation()`, bypasses the single-instance lock, renders GPU-complete frames offscreen in ~150 ms, and exits cleanly when finished.
2. **Full-stack headless GUI + live `meow` core (`live-e2e`)**: setting `MEOW_LIVE_HEADLESS=1` together with an explicit isolated `MEOW_DATA_DIR` and ephemeral `MEOW_MIXED_PORT` and running with Rune's `--realtime` executes `on_ready`, spawns a real `meow` core in the disposable directory, feeds live `BackendEvent`s into the real Rune UI (`内核运行中`), replays UI interactions, captures `.png` + `.tree.json`, and tears down `meow.pid` and `controller.sock` cleanly on exit. (`MEOW_LIVE_HEADLESS=1` is refused if `MEOW_DATA_DIR` is missing.)
3. **Isolated live-core backend tests (`live-backend`)**: `cargo test -p meow-desktop backend::tests::live_backend_` and `cargo test -p meow-core-manager --test lifecycle` create a disposable `tempfile::tempdir()` (`AppDirs::from_root`), validate generated YAML with real `meow -t`, spawn a real `meow` process on ephemeral loopback ports, exercise the Unix control socket, and shut down cleanly.

**Live interactive window tip**: `MEOW_DESKTOP_DEV=1 MEOW_DATA_DIR=/tmp/meow-dev-manual cargo run -p meow-desktop` isolates single-instance lock (`app.meow.desktop.dev`), default port (`Port::DEV_MIXED`), and data directory (`MEOW_DATA_DIR`) when manually inspecting native AppKit windowing.

## Doctor

Run the read-only doctor check before driving any feature:

```bash
.agents/skills/verify-meow-desktop/scripts/verify-meow.sh doctor
```

Doctor verifies:
- `target/debug/meow-desktop` exists and is executable
- `--list-scenes` succeeds and lists the required built-in scenes (`overview`, `proxies`, `proxies-empty`, `connections`, `drawer`, `settings`)
- `cargo`, `ffmpeg` (for `--video`), Rune's `motion-audit/analyze.py`, and `meow` core availability

## Drive

Use the executable helper `.agents/skills/verify-meow-desktop/scripts/verify-meow.sh`, which wraps Rune's AI-verification capabilities:

### 1. Key-based headless interaction & offscreen snapshot (`drive`)

Write a Rune input script JSON using stable element keys (`nav-Proxies`, `tb-theme`, `pe-add-btn`, `conn-c2`), keyboard shortcuts (`{"type": "key", "name": ",", "cmd": true}`), clipboard (`{"type": "paste", "text": "..."}`), file dialogs (`{"type": "file-dialog", "path": "..."}`), and marks (`{"type": "mark", "name": "end"}`) into `/tmp/meow-verify-<RUN_ID>/`, then drive:

```bash
.agents/skills/verify-meow-desktop/scripts/verify-meow.sh drive \
  --run-id <RUN_ID> \
  --feature <feature-id> \
  --scene <scene-name> \
  --script /tmp/meow-verify-<RUN_ID>/<script>.json \
  --at mark:end \
  --chrome --first-pixels
```

Extra Rune-native flags supported by `drive`:
- `--crop <KEY>`: crop the PNG directly to one element key (e.g. `--crop px-empty`) for focused visual inspection
- `--size <WxH>`: test responsive layout at minimum window size (`--size 960x640`) or default (`1280x820`)
- `--theme dark|light`: override system appearance
- `--strip x,y,w,h [--frames 36 --every 6]`: tile an interaction or animation into a single filmstrip PNG so an AI reviewer can inspect the whole motion in one image
- `--video`: stream frames into `ffmpeg` with `--keys` (on-screen keycaps) and `--pointer` (click ripples) to produce `<label>.mp4`
- `--trace`: emit Rune motion-lint JSONL (`<label>.trace.jsonl`)

### 2. Accessibility tree assertion (`assert-key`)

Assert element presence/absence from `--tree` JSON:

```bash
.agents/skills/verify-meow-desktop/scripts/verify-meow.sh assert-key \
  target/verify-proof/<RUN_ID>/<feature-id>/<label>.tree.json \
  --present page-Proxies \
  --absent page-Overview
```

### 3. macOS traffic-light & first-pixel audit (`chrome-audit`)

Verify zero overlap with macOS window traffic lights at default or minimum window size (`960x640`) and record `--first-pixels` timing:

```bash
.agents/skills/verify-meow-desktop/scripts/verify-meow.sh chrome-audit \
  --run-id <RUN_ID> \
  --feature layout \
  --scene overview \
  --size 960x640
```

### 4. Motion-lint & idle zero-redraw audit (`motion-audit`)

Capture `--trace` JSONL over an interaction script and run Rune's `motion-audit/analyze.py` (when available) to catch jank, unexpected retargets, or idle redraws (`at-rest frames 0`):

```bash
.agents/skills/verify-meow-desktop/scripts/verify-meow.sh motion-audit \
  --run-id <RUN_ID> \
  --feature connections \
  --scene connections \
  --script /tmp/meow-verify-<RUN_ID>/open-drawer.json
```

### 5. Full-stack GUI + live `meow` core E2E (`live-e2e`)

Run the real desktop binary with Rune `--realtime`, an isolated `MEOW_DATA_DIR`, and an ephemeral `MEOW_MIXED_PORT` to prove `UI <-> backend.rs <-> real meow core` end to end:

```bash
.agents/skills/verify-meow-desktop/scripts/verify-meow.sh live-e2e --run-id <RUN_ID>
```

You can also pass a custom `--script FILE.json`, `--at mark:end`, and `--label <name>`. `live-e2e` automatically verifies `内核运行中` appears in the rendered accessibility tree and that `meow.pid` and `controller.sock` are cleanly removed on exit.

### 6. Live-core & UI runtime integration checks (`live-backend`)

Run isolated real-`meow` backend tests and headless Rune `Runtime` interaction tests:

```bash
.agents/skills/verify-meow-desktop/scripts/verify-meow.sh live-backend --run-id <RUN_ID>
```

## Evidence

Proof artifacts are stored under `target/verify-proof/<RUN_ID>/` (ignored by git via `/target/`):

- `<feature-id>/<label>.tree.json` — Rune accessibility tree (`key`, `role`, `name`, `actions`, `bounds`)
- `<feature-id>/<label>.png` — GPU-complete offscreen PNG (or `--crop KEY` component crop); **always visually inspect via `read_file`**
- `<feature-id>/<label>.strip.png` / `<label>.mp4` — filmstrip or annotated video proof for transitions/animations
- `<feature-id>/<label>.trace.jsonl` / `<label>.motion.log` — Rune motion-lint trace and analyzer findings
- `<feature-id>/<label>.log` — Rune frame timings (`gpu init`, `first frame`, `at-rest frames`), `--first-pixels`, and `--chrome` overlap checks
- `live-backend/transcript.log` — full `cargo test` stdout/stderr and exit code for real `meow` core lifecycle & backend tests

Proof standards:
- Exercise the real user path (key-based tap, keyboard shortcut, real `meow` core) rather than internal state setters.
- Capture **before and after** (or a `--strip` filmstrip) for state transitions, not only the final screen.
- Visually inspect every `.png` / `.strip.png` artifact before reporting pass.
- Report any skipped live test explicitly (never claim a skipped test as verified).

## Cleanup

Clean only the scratch input directory for your `RUN_ID`; never kill processes by name and never delete proof artifacts:

```bash
.agents/skills/verify-meow-desktop/scripts/verify-meow.sh cleanup --run-id <RUN_ID>
```

Confirm after cleanup that `target/verify-proof/<RUN_ID>/` still contains every proof artifact.

## Helpers

- [`.agents/skills/verify-meow-desktop/scripts/verify-meow.sh`](scripts/verify-meow.sh) — executable helper implementing `doctor`, `drive`, `assert-key`, `chrome-audit`, `motion-audit`, `live-e2e`, `live-backend`, and `cleanup`.
