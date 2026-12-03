# Navigation and theme

Navigation and theme let a user switch across all seven desktop pages (Overview, Proxies, Connections, Rules, DNS, Logs, Settings) from the sidebar or keyboard shortcuts, and toggle between dark and light themes from the top toolbar.

## Sub-features

- `nav-sidebar` switches pages when clicking `nav-Overview`, `nav-Proxies`, `nav-Connections`, `nav-Rules`, `nav-Dns`, `nav-Logs`, and `nav-Settings`, sliding the `El::matched` active indicator bar (`nav-active-indicator`, scope `main:sidebar-indicator`) on a critically damped spring (`theme::motion::INDICATOR`) with smooth mid-flight retargeting and zero idle redraws at rest.
- `nav-shortcuts` switches pages via `Cmd+1` through `Cmd+7` (and `Cmd+,` for Settings).
- `toolbar-mode-and-switch-motion` glides the toolbar outbound mode segmented indicator (`main:mode-seg/seg-indicator` across `tb-rule` / `tb-global` / `tb-direct`) underneath segment labels via `equal_columns` + `grid_cell` + `theme::motion::CONTROL` and animates switch knobs (`tb-sysproxy` / `knob`) without overshoot or clipping overflow.
- `theme-toggle` toggles the active theme between Catppuccin Mocha (dark) and Catppuccin Latte (light) with Mauve primary accent via toolbar button `tb-theme` and re-renders the active page in the new palette (backed by WCAG 2.1 contrast regression tests in `crates/meowoo-ui/src/theme.rs`).
- `overview-dual-memory` displays combined memory total (`ov-mem-total`), combined peak (`ov-mem-peak`), and client (`ov-mem-client`) + core (`ov-mem-core`) breakdown inside the 292pt Overview stats column (`ov-mem-cell`) cleanly across `1280x820` and `960x640` in dark and light themes.
- `chrome-clearance` keeps sidebar and toolbar controls clear of macOS traffic lights (`--chrome`).

## How to get to it (user POV)

- Click any item in the left sidebar (`概览`, `代理`, `连接`, `规则`, `DNS`, `日志`, `设置`).
- Press `Cmd+1`..`Cmd+7`, `Cmd+,` (Settings), or `Cmd+O` (Overview).
- Click the theme button (`tb-theme`) in the top toolbar, or choose `深色` / `浅色` / `跟随系统` on the Settings page.

## Driving it with verify-meowoo

Preconditions:

- `verify-meowoo.sh doctor` reports `READY`.
- Scratch directory `/tmp/meowoo-verify-$RUN_ID` exists.

- **Capture baseline Overview (dark & light, 1280x820 & 960x640) and dual-memory keys.** Run `.agents/skills/verify-meowoo/scripts/verify-meowoo.sh drive --run-id "$RUN_ID" --feature navigation --scene overview --label before-overview --chrome` (and repeat for `--scene overview-light`, plus `--size 960x640` and `--crop ov-mem-cell`). Verify Overview and dual-memory keys are present: `.agents/skills/verify-meowoo/scripts/verify-meowoo.sh assert-key "target/verify-proof/$RUN_ID/navigation/before-overview.tree.json" --present page-Overview --present nav-Proxies --present tb-theme --present ov-mem-cell --present ov-mem-total --present ov-mem-peak --present ov-mem-client --present ov-mem-core`.
- **Click sidebar to Proxies and toggle theme.** Write `/tmp/meowoo-verify-$RUN_ID/nav-and-theme.json` containing `[{"t": 0.1, "type": "tap", "key": "nav-Proxies"}, {"t": 0.3, "type": "tap", "key": "tb-theme"}, {"t": 0.5, "type": "mark", "name": "end"}]` and run `.agents/skills/verify-meowoo/scripts/verify-meowoo.sh drive --run-id "$RUN_ID" --feature navigation --scene overview --label after-proxies-light --script "/tmp/meowoo-verify-$RUN_ID/nav-and-theme.json" --at mark:end --chrome`.
- **Verify state transition.** Run `.agents/skills/verify-meowoo/scripts/verify-meowoo.sh assert-key "target/verify-proof/$RUN_ID/navigation/after-proxies-light.tree.json" --present page-Proxies --present px-test --absent page-Overview`.
- **Verify keyboard shortcut to Settings.** Write `/tmp/meowoo-verify-$RUN_ID/cmd-settings.json` containing `[{"t": 0.1, "type": "key", "name": ",", "cmd": true}, {"t": 0.3, "type": "mark", "name": "end"}]` and run `.agents/skills/verify-meowoo/scripts/verify-meowoo.sh drive --run-id "$RUN_ID" --feature navigation --scene overview --label after-cmd-settings --script "/tmp/meowoo-verify-$RUN_ID/cmd-settings.json" --at mark:end`. Assert `page-Settings` and `theme-深色` are present.
- **Verify rapid-click motion audit & filmstrip.** Write `/tmp/meowoo-verify-$RUN_ID/rapid-motion.json` with rapid sidebar taps (`nav-Proxies`, `nav-Connections`, `nav-Settings`, `nav-Overview`) and rapid mode segmented taps (`tb-global`, `tb-direct`, `tb-rule`) followed by quiet settle time, then run `.agents/skills/verify-meowoo/scripts/verify-meowoo.sh motion-audit --run-id "$RUN_ID" --feature navigation --scene overview --script "/tmp/meowoo-verify-$RUN_ID/rapid-motion.json" --frames 150`. Confirm zero unexpected retarget/jank findings and `at-rest frames 0`. Capture `--strip` filmstrips over the sidebar (`0,96,224,360`) and toolbar segmented control (`760,0,260,52`) via `verify-meowoo.sh drive ... --strip ...` and visually inspect every tile for continuous trajectories and zero clipping/overflow.
- **Visual proof.** Inspect `before-overview.png`, `after-proxies-light.png`, and the `--strip` filmstrips to confirm dark-to-light transition, clean typography, continuous critically damped motion, and zero traffic-light overlap warnings in the `.log` file.

## Gotchas

- Always pass `--at mark:end` (or a timestamp after the last event) when using `--script`; omitting it may capture before animations settle.
- Check the `.log` file whenever `--chrome` is enabled — Rune logs any element bounds that collide with macOS traffic lights there.
