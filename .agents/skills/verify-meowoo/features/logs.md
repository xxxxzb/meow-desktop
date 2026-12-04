# Logs

Logs let a user stream and inspect runtime core logs, filter by severity level (`全部`, `调试`, `信息`, `警告`, `错误`), search log lines, pause/resume streaming, and open the log directory in Finder.

## Sub-features

- `logs-level-filter` filters log rows using `lv-all`, `lv-dbg`, `lv-inf`, `lv-wrn`, and `lv-err` (sliding `logs:level-seg/seg-indicator`) and updates `log-count-summary` (`显示 N 条` when unfiltered vs `匹配 M / N 条` when filtered).
- `logs-nomatch-reset` distinguishes genuinely empty logs (`暂无日志输出`) from filtered no-match states (`logs-nomatch`: `log-empty-state` shows active filter summary + total count and `log-clear-filter` resets level and search filters).
- `logs-list-clip-fade` bounds the log stream inside `log-list-scroll` with `El::clip_fade` top/bottom soft edge masks and inner padding so top/bottom rows stay high-contrast at rest.
- `logs-search` narrows visible rows via `log-search` (or `Cmd+F`).
- `logs-pause` toggles log stream pause via `log-pause`.
- `logs-open-folder` triggers revealing the logs directory via `log-open-folder`.

## How to get to it (user POV)

- Click `日志` (`nav-Logs`) in the left sidebar or press `Cmd+7`.
- Click a severity pill (`全部`, `调试`, `信息`, `警告`, `错误`), press `Cmd+F` to focus `log-search`, or click `暂停` (`log-pause`).

## Driving it with verify-meowoo

Preconditions:

- `verify-meowoo.sh doctor` reports `READY`.
- Scratch directory `/tmp/meowoo-verify-$RUN_ID` exists.

- **Capture baseline Logs page.** Run `.agents/skills/verify-meowoo/scripts/verify-meowoo.sh drive --run-id "$RUN_ID" --feature logs --scene logs --label before-logs --chrome`. Assert `page-Logs`, `log-table-card`, `lv-all`, `lv-err`, `log-search`, `log-pause`, and `log-1` are present.
- **Filter to Error level and toggle pause.** Write `/tmp/meowoo-verify-$RUN_ID/logs-filter.json` containing `[{"t": 0.1, "type": "tap", "key": "lv-err"}, {"t": 0.25, "type": "tap", "key": "log-pause"}, {"t": 0.5, "type": "mark", "name": "end"}]` and run `.agents/skills/verify-meowoo/scripts/verify-meowoo.sh drive --run-id "$RUN_ID" --feature logs --scene logs --label after-err-pause --script "/tmp/meowoo-verify-$RUN_ID/logs-filter.json" --at mark:end`. Inspect `after-err-pause.tree.json` and `after-err-pause.png` to confirm non-error rows are filtered out and the pause button reflects paused state.
- **Reset filtered no-match state.** Run `.agents/skills/verify-meowoo/scripts/verify-meowoo.sh drive --run-id "$RUN_ID" --feature logs --scene logs-nomatch --label before-clear-filter --chrome`, assert `log-empty-state`, `log-clear-filter`, and `log-count-summary` are present and `log-1` is absent. Then write `/tmp/meowoo-verify-$RUN_ID/logs-clear.json` containing `[{"t": 0.1, "type": "tap", "key": "log-clear-filter"}, {"t": 0.65, "type": "mark", "name": "end"}]` and drive `logs-nomatch` to `after-clear-filter`; assert `log-1` is restored and `log-empty-state` / `log-clear-filter` are absent.
- **Verify light theme readability.** Run `.agents/skills/verify-meowoo/scripts/verify-meowoo.sh drive --run-id "$RUN_ID" --feature logs --scene logs-light --label logs-light --chrome` and inspect `logs-light.png` for badge contrast across severity levels.

## Gotchas

- `log-open-folder` dispatches a platform Finder action that is a no-op in headless `--scene` mode without a backend bridge.
- Log row keys are indexed (`log-1`..`log-10` in demo fixture); when asserting filtered counts, check that non-matching rows disappear rather than assuming fixed IDs remain.
