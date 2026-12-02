# Settings

Settings let a user configure appearance (`跟随系统` / `深色` / `浅色`), manage subscriptions (add, switch active, refresh, delete), toggle system proxy/TUN/LAN/login-item, edit mixed port, choose DNS mode (`Fake-IP` / `Redir-Host`), pick core update channel (`稳定版` / `Alpha`), check core updates, and set log verbosity.

## Sub-features

- `settings-theme` switches theme preference via `theme-跟随系统`, `theme-深色`, and `theme-浅色`.
- `settings-subscriptions` manages subscription rows (`sub-add-btn`, `sub-row-*`, `sub-use-*`, `sub-ref-*`, `sub-del-*`).
- `settings-network` toggles `set-sysproxy`, `set-tun`, `set-lan`, edits `set-port-in`, and toggles DNS mode (`dns-mode-fakeip`, `dns-mode-redir`).
- `settings-core-and-logs` switches update channel (`ch-stable`, `ch-alpha`), checks updates (`core-check-update`), reveals/reloads config (`set-reveal-cfg`, `set-reload-cfg`), and sets log level (`set-lv-dbg`..`set-lv-err`).

## How to get to it (user POV)

- Click `设置` (`nav-Settings`) in the left sidebar, press `Cmd+,`, or press `Cmd+7`.
- Scroll the settings pane to reach Network, DNS, Core Update, and Logging sections.

## Driving it with verify-meow

Preconditions:

- `verify-meow.sh doctor` reports `READY`.
- Scratch directory `/tmp/meow-verify-$RUN_ID` exists.

- **Capture baseline Settings page.** Run `.agents/skills/verify-meow-desktop/scripts/verify-meow.sh drive --run-id "$RUN_ID" --feature settings --scene settings --label before-settings --chrome`. Assert `page-Settings`, `theme-深色`, `theme-浅色`, `sub-add-btn`, `set-port-in`, and `ch-stable` are present.
- **Switch to Light theme and Alpha channel.** Write `/tmp/meow-verify-$RUN_ID/settings-toggle.json` containing `[{"t": 0.1, "type": "tap", "key": "theme-浅色"}, {"t": 0.3, "type": "tap", "key": "ch-alpha"}, {"t": 0.9, "type": "mark", "name": "end"}]` and run `.agents/skills/verify-meow-desktop/scripts/verify-meow.sh drive --run-id "$RUN_ID" --feature settings --scene settings --label after-light-alpha --script "/tmp/meow-verify-$RUN_ID/settings-toggle.json" --at mark:end`. Inspect `after-light-alpha.png` to confirm the light palette settled completely and `Alpha` is selected.
- **Verify real isolated settings path & live port.** Run `.agents/skills/verify-meow-desktop/scripts/verify-meow.sh live-e2e --run-id "$RUN_ID"` and inspect `target/verify-proof/$RUN_ID/live-e2e/live-settings.png` and `live-settings.tree.json` to confirm the isolated `MEOW_DATA_DIR` config path and real running core status (`内核运行中`) appear in Settings.

## Gotchas

- Theme transitions crossfade smoothly over ~0.4s; leave at least `0.6s` between clicking `theme-浅色` / `theme-深色` and `mark:end` so screenshots capture the settled palette instead of mid-fade gray.
- Never toggle `set-sysproxy` or `set-tun` against a live non-isolated user session; keep live system-proxy tests inside unit tests or disposable environments.
