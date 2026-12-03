# Connections and drawer

Connections and drawer let a user inspect active proxy/direct connections, filter or search them, open the slide-over connection detail drawer by clicking a row, and dismiss it with `Escape`.

## Sub-features

- `conn-list-filters` filters active connections via `cx-all`, `cx-proxy`, `cx-direct` (sliding `connections:filter-seg/seg-indicator`), and `cx-search`, while showing the live active count (`cx-active-count`), filtered match count (`cx-filtered-count` when filtered with active connections), and table container (`conn-table-card` / `conn-table-header`).
- `conn-empty-and-nomatch-reset` distinguishes truly empty connections (`connections-empty`: `conn-empty-state` shows `暂无活跃连接` with `cx-clear-filter` absent) from filtered no-match states (`connections-nomatch` / `connections-nomatch-light`: `conn-empty-state` shows active filter summary + total count and `cx-clear-filter` resets both segment and search filters in one click).
- `conn-list-clip-fade` bounds the connection rows inside `conn-list-scroll` with `El::clip_fade` top/bottom soft edge masks (plus inner breathing padding so first/last rows remain crisp) and applies soft edge fading to the detail drawer scroll body.
- `conn-drawer-open` opens the detail drawer when clicking a connection row (such as `conn-c2`).
- `conn-drawer-escape` closes the open detail drawer when pressing `Escape`.
- `conn-card-clip` keeps `conn-table-header` and first/last hovered or selected rows clipped cleanly inside `conn-table-card`'s 1px rounded border and unclipped outer shadow in both dark (Mocha) and light (Latte) themes.

## How to get to it (user POV)

- Open the `连接` (`nav-Connections` or `Cmd+3`) page.
- Click a filter pill (`全部`, `经代理`, `直连`) or press `Cmd+F` to focus `cx-search`; when no active connections match, click `清除筛选` (`cx-clear-filter`) to reset filters and restore the list.
- Click any connection row (e.g. `conn-c2`) to open the right-hand inspector drawer; press `Escape` to dismiss it.

## Driving it with verify-meowoo

Preconditions:

- `verify-meowoo.sh doctor` reports `READY`.
- Scratch directory `/tmp/meowoo-verify-$RUN_ID` exists.

- **Capture baseline Connections list.** Run `.agents/skills/verify-meowoo/scripts/verify-meowoo.sh drive --run-id "$RUN_ID" --feature connections --scene connections --label before-list --chrome`. Assert `page-Connections`, `cx-active-count`, `cx-search`, `conn-table-card`, `conn-table-header`, and `conn-c2` are present.
- **Verify true empty vs filtered no-match and clear-filter recovery.**
  - Run `.agents/skills/verify-meowoo/scripts/verify-meowoo.sh drive --run-id "$RUN_ID" --feature connections --scene connections-empty --label conn-empty --chrome` and assert `conn-empty-state` and `cx-active-count` (`0`) are present while `cx-clear-filter` and `cx-filtered-count` are absent.
  - Run `.agents/skills/verify-meowoo/scripts/verify-meowoo.sh drive --run-id "$RUN_ID" --feature connections --scene connections-nomatch --label before-clear-filter --chrome` (plus `connections-nomatch-light` and `--size 960x640`). Assert `conn-empty-state`, `cx-clear-filter`, `cx-active-count`, and `cx-filtered-count` are present and `conn-c2` is absent; visually verify the no-match copy does not say `暂无活跃连接`.
  - Write `/tmp/meowoo-verify-$RUN_ID/clear-conn-filter.json` containing `[{"t": 0.1, "type": "tap", "key": "cx-clear-filter"}, {"t": 0.65, "type": "mark", "name": "end"}]` and run `.agents/skills/verify-meowoo/scripts/verify-meowoo.sh drive --run-id "$RUN_ID" --feature connections --scene connections-nomatch --label after-clear-filter --script "/tmp/meowoo-verify-$RUN_ID/clear-conn-filter.json" --at mark:end --chrome`. Assert `conn-c2` is restored and `conn-empty-state`, `cx-clear-filter`, and `cx-filtered-count` are absent.
- **Inspect table card corners across themes and sizes.** Capture both `connections` (Mocha) and `connections-light` (Latte) at `960x640` and `1280x820`, plus `--crop conn-table-card`, and visually verify all four rounded corners are continuous with intact 1px borders, unclipped outer drop shadow in Latte, and no sharp header/row corner bleed.
- **Open drawer by clicking a connection row.** Write `/tmp/meowoo-verify-$RUN_ID/open-drawer.json` containing `[{"t": 0.1, "type": "tap", "key": "conn-c2"}, {"t": 0.35, "type": "mark", "name": "end"}]` and run `.agents/skills/verify-meowoo/scripts/verify-meowoo.sh drive --run-id "$RUN_ID" --feature connections --scene connections --label after-open-drawer --script "/tmp/meowoo-verify-$RUN_ID/open-drawer.json" --at mark:end`. Inspect `after-open-drawer.png` to confirm the drawer overlays the list with `chatgpt.com` details.
- **Dismiss drawer with Escape.** Write `/tmp/meowoo-verify-$RUN_ID/close-drawer.json` containing `[{"t": 0.1, "type": "key", "name": "Escape"}, {"t": 0.35, "type": "mark", "name": "end"}]` and run `.agents/skills/verify-meowoo/scripts/verify-meowoo.sh drive --run-id "$RUN_ID" --feature connections --scene drawer --label after-escape --script "/tmp/meowoo-verify-$RUN_ID/close-drawer.json" --at mark:end`. Compare `after-escape.png` against `before-list.png` to confirm the drawer is dismissed.

## Gotchas

- Allow at least `0.25s` after clicking `conn-c2` or pressing `Escape` before `mark:end` so the drawer transition finishes cleanly before the screenshot; allow `0.5s` after clicking `cx-clear-filter` so the exiting empty-state fade settles completely.
- Compare both the `.tree.json` and `.png` — a drawer that renders behind content or clips off-screen is only caught visually.
