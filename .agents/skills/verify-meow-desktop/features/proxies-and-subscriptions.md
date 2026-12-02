# Proxies and subscriptions

Proxies and subscriptions guide a first-time user from an empty node list through subscription URL validation, clipboard paste, or local config file import, and let users search, filter by region, and clear no-match filters once populated.

## Sub-features

- `proxies-empty-validation` blocks empty or non-`http(s)://` URLs with inline error messages when clicking `pe-add-btn`.
- `proxies-empty-paste` pastes a subscription URL from clipboard via `pe-paste` and clears any prior validation error.
- `proxies-empty-file` opens a native file dialog via `pe-import-file` and dispatches local profile import.
- `proxies-nomatch-reset` clears active region and search filters via `px-clear-filter` to restore node cards.

## How to get to it (user POV)

- Open the `代理` (`nav-Proxies` or `Cmd+2`) page with no imported nodes to see the onboarding card (`px-empty`).
- Enter a URL in `pe-url-in`, click `pe-paste` (`从剪贴板粘贴`), click `pe-add-btn` (`添加订阅`), or click `pe-import-file` (`导入配置文件`).
- On a populated Proxies page, press `Cmd+F` or click `px-search` to filter nodes; when no nodes match, click `px-clear-filter`.

## Driving it with verify-meow

Preconditions:

- `verify-meow.sh doctor` reports `READY`.
- Scratch directory `/tmp/meow-verify-$RUN_ID` exists.

- **Capture empty-state baseline.** Run `.agents/skills/verify-meow-desktop/scripts/verify-meow.sh drive --run-id "$RUN_ID" --feature proxies --scene proxies-empty --label before-empty --chrome`. Assert `px-empty`, `pe-add-btn`, `pe-paste`, and `pe-import-file` are present and `px-search` is absent.
- **Trigger inline empty validation.** Write `/tmp/meow-verify-$RUN_ID/empty-submit.json` containing `[{"t": 0.1, "type": "tap", "key": "pe-add-btn"}, {"t": 0.3, "type": "mark", "name": "end"}]` and run `.agents/skills/verify-meow-desktop/scripts/verify-meow.sh drive --run-id "$RUN_ID" --feature proxies --scene proxies-empty --label after-empty-submit --script "/tmp/meow-verify-$RUN_ID/empty-submit.json" --at mark:end`. Confirm the inline error text `先粘贴一个订阅链接` appears in `after-empty-submit.tree.json` and `after-empty-submit.png`.
- **Reset no-match filter.** Write `/tmp/meow-verify-$RUN_ID/clear-filter.json` containing `[{"t": 0.1, "type": "tap", "key": "px-clear-filter"}, {"t": 0.3, "type": "mark", "name": "end"}]` and run `.agents/skills/verify-meow-desktop/scripts/verify-meow.sh drive --run-id "$RUN_ID" --feature proxies --scene proxies-nomatch --label after-clear-filter --script "/tmp/meow-verify-$RUN_ID/clear-filter.json" --at mark:end`. Assert `px-nodes-empty` is absent in `after-clear-filter.tree.json`.
- **Runtime end-to-end onboarding proof.** Run `.agents/skills/verify-meow-desktop/scripts/verify-meow.sh live-backend --run-id "$RUN_ID"` and verify `proxies_empty_state_validates_submits_pastes_and_imports_file` and `proxies_nomatch_state_clears_region_and_search_filters` pass in `transcript.log`.

## Gotchas

- In headless `--scene` mode, no live backend bridge is attached, so clicking `pe-add-btn` with a valid URL enters the UI busy state (`sub_importing = true`) without completing a real network fetch; use `live-backend` tests to verify the backend import completion path.
- `Cmd+F` on `proxies-empty` intentionally does nothing because `px-search` is hidden until leaf nodes exist.
