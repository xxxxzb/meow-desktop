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
- **Open add-rule form.** Write `/tmp/meowoo-verify-$RUN_ID/rules-add.json` containing `[{"t": 0.1, "type": "tap", "key": "rule-add-open"}, {"t": 0.35, "type": "mark", "name": "end"}]` and run `.agents/skills/verify-meowoo/scripts/verify-meowoo.sh drive --run-id "$RUN_ID" --feature rules --scene rules --label after-add-open --script "/tmp/meowoo-verify-$RUN_ID/rules-add.json" --at mark:end`. Inspect `after-add-open.png` to verify the add-rule editor renders without clipping.
- **Responsive minimum size check.** Run `.agents/skills/verify-meowoo/scripts/verify-meowoo.sh chrome-audit --run-id "$RUN_ID" --feature rules --scene rules --size 960x640`.

## Gotchas

- At narrow widths (like `960x640`), the recent-hit column hides deliberately (`!narrow`); verify row switches (`rule-sw-*`) remain aligned and unclipped.
- Verify both `rules` (dark) and `rules-light` when touching row colors, chip contrast, or switch styling.
