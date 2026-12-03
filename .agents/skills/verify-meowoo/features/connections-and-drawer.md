# Connections and drawer

Connections and drawer let a user inspect active proxy/direct connections, filter or search them, open the slide-over connection detail drawer by clicking a row, and dismiss it with `Escape`.

## Sub-features

- `conn-list-filters` filters active connections via `cx-all`, `cx-proxy`, `cx-direct`, and `cx-search`.
- `conn-drawer-open` opens the detail drawer when clicking a connection row (such as `conn-c2`).
- `conn-drawer-escape` closes the open detail drawer when pressing `Escape`.

## How to get to it (user POV)

- Open the `连接` (`nav-Connections` or `Cmd+3`) page.
- Click a filter pill (`全部`, `经代理`, `直连`) or press `Cmd+F` to focus `cx-search`.
- Click any connection row (e.g. `conn-c2`) to open the right-hand inspector drawer; press `Escape` to dismiss it.

## Driving it with verify-meowoo

Preconditions:

- `verify-meowoo.sh doctor` reports `READY`.
- Scratch directory `/tmp/meowoo-verify-$RUN_ID` exists.

- **Capture baseline Connections list.** Run `.agents/skills/verify-meowoo/scripts/verify-meowoo.sh drive --run-id "$RUN_ID" --feature connections --scene connections --label before-list --chrome`. Assert `page-Connections`, `cx-search`, and `conn-c2` are present.
- **Open drawer by clicking a connection row.** Write `/tmp/meowoo-verify-$RUN_ID/open-drawer.json` containing `[{"t": 0.1, "type": "tap", "key": "conn-c2"}, {"t": 0.35, "type": "mark", "name": "end"}]` and run `.agents/skills/verify-meowoo/scripts/verify-meowoo.sh drive --run-id "$RUN_ID" --feature connections --scene connections --label after-open-drawer --script "/tmp/meowoo-verify-$RUN_ID/open-drawer.json" --at mark:end`. Inspect `after-open-drawer.png` to confirm the drawer overlays the list with `chatgpt.com` details.
- **Dismiss drawer with Escape.** Write `/tmp/meowoo-verify-$RUN_ID/close-drawer.json` containing `[{"t": 0.1, "type": "key", "name": "Escape"}, {"t": 0.35, "type": "mark", "name": "end"}]` and run `.agents/skills/verify-meowoo/scripts/verify-meowoo.sh drive --run-id "$RUN_ID" --feature connections --scene drawer --label after-escape --script "/tmp/meowoo-verify-$RUN_ID/close-drawer.json" --at mark:end`. Compare `after-escape.png` against `before-list.png` to confirm the drawer is dismissed.

## Gotchas

- Allow at least `0.25s` after clicking `conn-c2` or pressing `Escape` before `mark:end` so the drawer transition finishes cleanly before the screenshot.
- Compare both the `.tree.json` and `.png` — a drawer that renders behind content or clips off-screen is only caught visually.
