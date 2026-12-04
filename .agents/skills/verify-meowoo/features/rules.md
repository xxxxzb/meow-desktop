# Rules

Rules let a user inspect routing rules and rule providers, filter rules by target group chip or keyword search, toggle individual rules on/off, reorder rule priority, and open the add-rule form.

## Sub-features

- `rules-filter-chip` filters the rule table by clicking target chips (`rule-chip-all`, `rule-chip-DIRECT`, `rule-chip-OpenAI`, `rule-chip-REJECT`, `rule-chip-节点选择`, etc.) and displays `rule-count-summary` / `rule-filtered-count` (`匹配 M / N`) while filtered.
- `rules-nomatch-reset` distinguishes genuinely empty rules (`暂无规则`) from filtered no-match states (`rules-nomatch`: `rule-empty-state` shows active filter summary + total count and `rule-clear-filter` clears policy chip and search).
- `rules-list-clip-fade` bounds the rule rows inside `rule-list-scroll` with `El::clip_fade` top/bottom soft edge masks and inner padding so rows glide cleanly under the table header without hard clipping.
- `rules-search` narrows displayed rules via `rule-search` (or `Cmd+F`).
- `rules-toggle-and-reorder` toggles rule enabled state (`rule-sw-0`, `rule-sw-1`, ...) and moves rule priority (`rule-up-0`, `rule-up-1`, ...).
- `rules-provider-refresh` refreshes all rule providers (`rp-refresh-all`) or an individual provider (`rp-ref-openai`, `rp-ref-streaming`, etc.).
- `rules-add-open` opens the new-rule creation form via `rule-add-open`.
- `rules-overlay-persistence` persists user rule additions, priority reorders, and disabled flags as a per-subscription structured overlay (`AppSettings::rule_overlays`) in `settings.json`, re-merging into `config.yaml` and replaying `PATCH /rules/disable` across `hot_apply_config` (`ReloadConfig` / settings changes), port rebind, TUN hot-reload, subscription switch/refresh, and full app restart without mutating original profile YAML.

## How to get to it (user POV)

- Click `规则` (`nav-Rules`) in the left sidebar or press `Cmd+4`.
- Click a target filter chip, press `Cmd+F` to focus `rule-search`, click `添加规则` (`rule-add-open`), or toggle a row's switch (`rule-sw-0`).

## Driving it with verify-meowoo

Preconditions:

- `verify-meowoo.sh doctor` reports `READY`.
- Scratch directory `/tmp/meowoo-verify-$RUN_ID` exists.

- **Capture baseline Rules page.** Run `.agents/skills/verify-meowoo/scripts/verify-meowoo.sh drive --run-id "$RUN_ID" --feature rules --scene rules --label before-rules --chrome`. Assert `page-Rules`, `rule-table-card`, `rule-table-header`, `rule-chip-all`, `rule-add-open`, and `rule-0` are present.
- **Inspect table card corners across themes.** Capture `rules` and `rules-light` with `--crop rule-table-card` to verify rounded corners, 1px border continuity, and unclipped Latte outer shadow around `rule-table-header` and the final row.
- **Filter by target chip.** Write `/tmp/meowoo-verify-$RUN_ID/rules-filter.json` containing `[{"t": 0.1, "type": "tap", "key": "rule-chip-OpenAI"}, {"t": 0.35, "type": "mark", "name": "end"}]` and run `.agents/skills/verify-meowoo/scripts/verify-meowoo.sh drive --run-id "$RUN_ID" --feature rules --scene rules --label after-chip-openai --script "/tmp/meowoo-verify-$RUN_ID/rules-filter.json" --at mark:end`. Inspect `after-chip-openai.tree.json` and `after-chip-openai.png` to confirm only OpenAI-targeted rules remain visible.
- **Reset filtered no-match state.** Run `.agents/skills/verify-meowoo/scripts/verify-meowoo.sh drive --run-id "$RUN_ID" --feature rules --scene rules-nomatch --label before-clear-filter --chrome`, assert `rule-empty-state`, `rule-clear-filter`, and `rule-filtered-count` are present and `rule-0` is absent. Then write `/tmp/meowoo-verify-$RUN_ID/rules-clear.json` containing `[{"t": 0.1, "type": "tap", "key": "rule-clear-filter"}, {"t": 0.65, "type": "mark", "name": "end"}]` and drive `rules-nomatch` to `after-clear-filter`; assert `rule-0` is restored and `rule-empty-state` / `rule-clear-filter` / `rule-filtered-count` are absent.
- **Open add-rule form.** Write `/tmp/meowoo-verify-$RUN_ID/rules-add.json` containing `[{"t": 0.1, "type": "tap", "key": "rule-add-open"}, {"t": 0.35, "type": "mark", "name": "end"}]` and run `.agents/skills/verify-meowoo/scripts/verify-meowoo.sh drive --run-id "$RUN_ID" --feature rules --scene rules --label after-add-open --script "/tmp/meowoo-verify-$RUN_ID/rules-add.json" --at mark:end`. Inspect `after-add-open.png` to verify the add-rule editor renders without clipping. In `--scene rules-light`, tap `rule-search` (or tap `rule-add-open` -> `add-rule-input`), paste sample text (`{"type": "paste", "text": "..."}`), and capture `--crop` at focused and `Cmd+A` selected marks to confirm the themed accent caret and translucent selection highlight stay clearly visible on white `field_bg`.
- **Two-round live restart & reload persistence (`rule-restart`).** Using the same `--run-id "$RUN_ID"` (so both rounds share `/tmp/meowoo-verify-$RUN_ID/live-data`):
  1. Round 1: write `/tmp/meowoo-verify-$RUN_ID/round1-rules.json` tapping `nav-Rules`, `rule-add-open`, `add-rule-input`, pasting `"DOMAIN-SUFFIX,persist-e2e.test,DIRECT"`, tapping `add-rule-submit`, `rule-up-1`, `rule-sw-0`, `nav-Settings`, scrolling down to reveal `set-reload-cfg` (e.g. two `{"type": "wheel", "x": 700, "y": 420, "dy": -600}` steps in the default `1280x820` viewport), tapping `set-reload-cfg`, and returning to `nav-Rules` before `mark:end`. Run `.agents/skills/verify-meowoo/scripts/verify-meowoo.sh live-e2e --run-id "$RUN_ID" --script "/tmp/meowoo-verify-$RUN_ID/round1-rules.json" --at mark:end --label round1-rules` while querying `GET /rules` over `/tmp/meowoo-verify-$RUN_ID/live-data/controller.sock`.
  2. Round 2 (restart): write `/tmp/meowoo-verify-$RUN_ID/round2-rules.json` tapping `nav-Rules` then `mark:end`, and run `.agents/skills/verify-meowoo/scripts/verify-meowoo.sh live-e2e --run-id "$RUN_ID" --script "/tmp/meowoo-verify-$RUN_ID/round2-rules.json" --at mark:end --label round2-rules` while querying `GET /rules`.
  3. Confirm Round 1 and Round 2 `/rules` JSON match identically (`[0: DomainSuffix persist-e2e.test DIRECT disabled=true, 1: Match 节点选择 disabled=false]`), and visually inspect `round1-rules.png` and `round2-rules.png` to confirm row `001` stays pinned at top and shows `已停用` with switch OFF.
- **Responsive minimum size check.** Run `.agents/skills/verify-meowoo/scripts/verify-meowoo.sh chrome-audit --run-id "$RUN_ID" --feature rules --scene rules --size 960x640`.

## Gotchas

- At narrow widths (like `960x640`), the recent-hit column hides deliberately (`!narrow`); verify row switches (`rule-sw-*`) remain aligned and unclipped.
- Verify both `rules` (dark) and `rules-light` when touching row colors, chip contrast, or switch styling.
