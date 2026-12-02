# Core lifecycle and backend

Core lifecycle and backend supervise a real `meow` proxy core binary in an isolated data directory: generating and validating YAML config (`meow -t`), spawning and health-checking over the Unix control socket, rebinding the mixed port, importing/rejecting/deleting URI profiles, streaming live traffic, and shutting down cleanly.

## Sub-features

- `core-config-lifecycle` validates generated config with `meow -t`, spawns real `meow`, passes Unix socket health check, and stops cleanly.
- `backend-live-commands` rebinds mixed port, imports a valid URI, rejects a broken URI, deletes a profile, and streams traffic.
- `backend-clean-shutdown` shuts down the Tokio runtime and supervised core without panicking from non-Tokio threads.

## How to get to it (user POV)

- Launch Meow Desktop normally so the backend spawns and supervises `meow` automatically.
- Change the mixed port in Settings, import or delete a subscription/URI, or quit the app (`Cmd+Q`).

## Driving it with verify-meow

Preconditions:

- `verify-meow.sh doctor` reports `READY`.
- A real `meow` binary (`>= 0.30`) is discoverable by `CoreStore::resolve_binary()` (on `PATH` or installed in the managed directory).

- **Run isolated live-backend and lifecycle suite.** Run `.agents/skills/verify-meow-desktop/scripts/verify-meow.sh live-backend --run-id "$RUN_ID"`.
- **Inspect proof transcript.** Confirm exit code `0` and check `target/verify-proof/$RUN_ID/live-backend/transcript.log` for:
  - `lifecycle_tests::generated_config_validates_spawns_and_health_checks_real_meow ... ok`
  - `backend::tests::live_backend_rebinds_mixed_port_imports_uri_rejects_broken_and_deletes ... ok`
  - `backend::tests::live_backend_starts_real_meow_streams_traffic_handles_commands_and_quits_cleanly ... ok`
- **Verify no silent skip.** Confirm `transcript.log` does **not** contain `skipping lifecycle test`.

## Gotchas

- If `meow` is missing from the machine, `lifecycle_tests::generated_config_validates_spawns_and_health_checks_real_meow` prints `skipping lifecycle test: no meow binary installed` and still exits `0`. Always check the warning from `verify-meow.sh live-backend` and never report a skipped test as verified.
- Never point live backend verification at `AppDirs::default_platform()`; the test harness always isolates state inside `tempfile::tempdir()`.
