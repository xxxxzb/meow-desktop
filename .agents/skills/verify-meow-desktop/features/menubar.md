# Menubar flyout

The menubar flyout gives quick access to system proxy and TUN toggles, outbound mode (`规则` / `全局` / `直连`), quick node selection, subscription usage summary, opening the main window (`Cmd+O`), and quitting (`Cmd+Q`).

## Sub-features

- `menubar-toggles` shows and toggles `mb-sysproxy` (`mb-sysproxy-sw`) and `mb-tun` (`mb-tun-sw`), reflecting both enabled (`menubar`) and disabled (`menubar-off`) states.
- `menubar-modes` switches outbound routing mode via `mb-mode-rule`, `mb-mode-global`, and `mb-mode-direct`.
- `menubar-nodes` selects quick nodes (`mb-node-自动选择`, `mb-node-东京 03`, etc.) or jumps to all nodes (`mb-all-nodes`).
- `menubar-window-actions` opens the main window (`mb-open-main` / `mb-open-win`), opens Settings (`mb-open-settings`), or quits (`mb-quit`).

## How to get to it (user POV)

- Click the Meow status bar icon in the macOS menu bar, or click `tb-menubar-toggle` in the desktop toolbar to preview the flyout.
- Press `Escape` or `Cmd+O` to dismiss the flyout preview and return to Overview.

## Driving it with verify-meow

Preconditions:

- `verify-meow.sh doctor` reports `READY`.
- Scratch directory `/tmp/meow-verify-$RUN_ID` exists.

- **Capture active, light, and off states.** Run:
  - `.agents/skills/verify-meow-desktop/scripts/verify-meow.sh drive --run-id "$RUN_ID" --feature menubar --scene menubar --label menubar-dark --crop menubar-flyout`
  - `.agents/skills/verify-meow-desktop/scripts/verify-meow.sh drive --run-id "$RUN_ID" --feature menubar --scene menubar-light --label menubar-light --crop menubar-flyout`
  - `.agents/skills/verify-meow-desktop/scripts/verify-meow.sh drive --run-id "$RUN_ID" --feature menubar --scene menubar-off --label menubar-off --crop menubar-flyout`
- **Assert flyout keys.** Run `.agents/skills/verify-meow-desktop/scripts/verify-meow.sh assert-key "target/verify-proof/$RUN_ID/menubar/menubar-dark.tree.json" --present menubar-flyout --present mb-sysproxy-sw --present mb-mode-rule --present mb-open-main --present mb-quit`.
- **Switch outbound mode inside flyout.** Write `/tmp/meow-verify-$RUN_ID/mb-global.json` containing `[{"t": 0.1, "type": "tap", "key": "mb-mode-global"}, {"t": 0.35, "type": "mark", "name": "end"}]` and run `.agents/skills/verify-meow-desktop/scripts/verify-meow.sh drive --run-id "$RUN_ID" --feature menubar --scene menubar --label after-mode-global --crop menubar-flyout --script "/tmp/meow-verify-$RUN_ID/mb-global.json" --at mark:end`. Visually inspect `after-mode-global.png` vs `menubar-dark.png` to confirm `全局` becomes active.

## Gotchas

- Use `--crop menubar-flyout` so screenshots focus cleanly on the popover card instead of empty canvas around it.
- Because `menubar` scenes do not render the desktop window sidebar/chrome, do not run `chrome-audit` on `menubar*` scenes.
