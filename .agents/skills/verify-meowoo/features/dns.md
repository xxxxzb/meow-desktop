# DNS

DNS lets a user inspect DNS resolver configuration and Fake-IP/cache status, run ad-hoc DNS queries, flush DNS or Fake-IP caches, and search recent DNS records, adapting gracefully when core capabilities vary (`dns` vs `dns-caps`).

## Sub-features

- `dns-query` enters a domain in `dns-query-input` and triggers lookup via `dns-query-btn` (`解析`).
- `dns-flush` triggers cache clears via `dns-flush-cache` (`清空 DNS 缓存`) and `dns-flush-fakeip` (`清空 Fake-IP`).
- `dns-search` filters DNS records via `dns-search` (or `Cmd+F`).
- `dns-capabilities-mode` renders capability-gated states accurately between `dns` and `dns-caps`.

## How to get to it (user POV)

- Click `DNS` (`nav-Dns`) in the left sidebar or press `Cmd+5`.
- Type a hostname into `dns-query-input` and click `解析` (`dns-query-btn`), or click either cache-flush button.

## Driving it with verify-meowoo

Preconditions:

- `verify-meowoo.sh doctor` reports `READY`.
- Scratch directory `/tmp/meowoo-verify-$RUN_ID` exists.

- **Capture baseline DNS page (dark & caps variant).** Run `.agents/skills/verify-meowoo/scripts/verify-meowoo.sh drive --run-id "$RUN_ID" --feature dns --scene dns --label before-dns --chrome` and `.agents/skills/verify-meowoo/scripts/verify-meowoo.sh drive --run-id "$RUN_ID" --feature dns --scene dns-caps --label dns-caps --chrome`. Assert `page-Dns`, `dns-table-card`, `dns-table-header`, `dns-query-input`, `dns-query-btn`, `dns-flush-cache`, `dns-flush-fakeip`, and `dns-search` are present in `before-dns.tree.json`.
- **Inspect DNS table card corners across themes.** Capture `dns` and `dns-light` with `--crop dns-table-card` to confirm `dns-table-header` and the bottom row stay clipped inside the 1px rounded card frame.
- **Drive query input and submit.** Write `/tmp/meowoo-verify-$RUN_ID/dns-query.json` containing `[{"t": 0.1, "type": "tap", "key": "dns-query-input"}, {"t": 0.2, "type": "type", "text": "example.com"}, {"t": 0.35, "type": "tap", "key": "dns-query-btn"}, {"t": 0.6, "type": "mark", "name": "end"}]` and run `.agents/skills/verify-meowoo/scripts/verify-meowoo.sh drive --run-id "$RUN_ID" --feature dns --scene dns --label after-query --script "/tmp/meowoo-verify-$RUN_ID/dns-query.json" --at mark:end`. Inspect `after-query.png` and `after-query.tree.json` to confirm the typed domain and query feedback state render cleanly.
- **Verify light-mode `dns-query-input` caret & `Cmd+A` selection (`--crop dns-query-input`).** Write `/tmp/meowoo-verify-$RUN_ID/dns-light-caret.json` tapping `dns-query-input`, replacing text via `Cmd+A` + `{"type": "paste", "text": "chatgpt.com"}` (`mark:focused`), then pressing `Cmd+A` (`mark:selected`), and drive `--scene dns-light` with `--crop dns-query-input` at both marks; inspect both PNGs to confirm the themed caret and selection highlight are clearly visible on white `field_bg`.
- **Visual comparison across modes.** Inspect `before-dns.png` and `dns-caps.png` (and `dns-light` when changing palette) to confirm capability banners/controls match the core capability flags.

## Gotchas

- In pure `--scene` headless mode, no live `meow` core answers the DNS query; use `verify-meowoo.sh live-e2e` when verifying live DNS lookup responses from the backend.
- Always test both `dns` and `dns-caps` when editing capability-gated UI in `pages/dns.rs`.
