# Core lifecycle and backend

Core lifecycle and backend supervise a real `meow` proxy core binary in an isolated data directory: generating and validating YAML config (`meow -t`), spawning and health-checking over the Unix control socket, rebinding the mixed port, importing/rejecting/deleting URI profiles, streaming live traffic into the real Rune UI, and shutting down cleanly.

## Sub-features

- `core-config-lifecycle` validates generated config with `meow -t`, spawns real `meow`, passes Unix socket health check, and stops cleanly.
- `backend-live-commands` rebinds mixed port, imports a valid URI, rejects a broken URI, deletes a profile, and streams traffic.
- `backend-dual-memory` samples both client (`meow-desktop`) and supervised core (`meow`) macOS `phys_footprint` in `meow-platform`, resets core memory to `None` when core stops while keeping client memory live, and preserves `peak >= current`.
- `backend-clean-shutdown` shuts down the Tokio runtime and supervised core without panicking from non-Tokio threads.
- `full-stack-gui-live-core` runs the real `meow-desktop` binary headlessly with `--realtime`, `MEOW_LIVE_HEADLESS=1`, an isolated `MEOW_DATA_DIR`, and an ephemeral `MEOW_MIXED_PORT`, verifying `BackendEvent` reaches the Rune UI (`内核运行中` plus live `ov-mem-client` / `ov-mem-core` readings) and `meow.pid` / `controller.sock` are removed on exit.

## How to get to it (user POV)

- Launch Meow Desktop normally so the backend spawns and supervises `meow` automatically after the first frame paints (`on_ready`).
- Change the mixed port in Settings, import or delete a subscription/URI, or quit the app (`Cmd+Q`).

## Driving it with verify-meow

Preconditions:

- `verify-meow.sh doctor` reports `READY`.
- A real `meow` binary (`>= 0.30`) is discoverable by `CoreStore::resolve_binary()` (on `PATH` or installed in the managed directory).

- **Run isolated live-backend and lifecycle suite.** Run `.agents/skills/verify-meow-desktop/scripts/verify-meow.sh live-backend --run-id "$RUN_ID"`. Confirm exit code `0` and inspect `target/verify-proof/$RUN_ID/live-backend/transcript.log` for:
  - `lifecycle_tests::generated_config_validates_spawns_and_health_checks_real_meow ... ok`
  - `backend::tests::live_backend_rebinds_mixed_port_imports_uri_rejects_broken_and_deletes ... ok`
  - `backend::tests::live_backend_starts_real_meow_streams_traffic_handles_commands_and_quits_cleanly ... ok`
  - Absence of `skipping lifecycle test`.
- **Run full-stack GUI + live `meow` core E2E.** Run `.agents/skills/verify-meow-desktop/scripts/verify-meow.sh live-e2e --run-id "$RUN_ID"`. This automatically picks a free port, creates `/tmp/meow-verify-$RUN_ID/live-data`, launches `MEOW_LIVE_HEADLESS=1 MEOW_DATA_DIR=... MEOW_MIXED_PORT=... target/debug/meow-desktop --realtime`, waits for real `meow` core startup, taps `nav-Settings`, captures `target/verify-proof/$RUN_ID/live-e2e/live-settings.png` and `.tree.json`, asserts `"内核运行中"` is visible in the UI tree, and verifies `meow.pid` and `controller.sock` are cleanly removed on exit.
- **Verify live Overview dual-memory readings.** Pass a custom script `[{"t": 2.5, "type": "mark", "name": "end"}]` with `--label live-overview --at mark:end` to `live-e2e`, assert `ov-mem-cell`, `ov-mem-total`, `ov-mem-peak`, `ov-mem-client`, and `ov-mem-core` are present with live non-placeholder client + core values, and cross-check against macOS `footprint`/`top` when auditing accuracy.
- **Visual proof.** Inspect `target/verify-proof/$RUN_ID/live-e2e/live-settings.png` to confirm the live sidebar shows `内核运行中` and the Settings page shows the isolated config path.

## Gotchas

- `MEOW_LIVE_HEADLESS=1` is intentionally refused unless `MEOW_DATA_DIR` is explicitly set, so an agent can never accidentally drive the user's real profile in headless live mode.
- If `meow` is missing from the machine, `lifecycle_tests::generated_config_validates_spawns_and_health_checks_real_meow` prints `skipping lifecycle test: no meow binary installed` and exits `0`; always report skips honestly.
