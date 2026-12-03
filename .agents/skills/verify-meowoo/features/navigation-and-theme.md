# Navigation and theme

Navigation and theme let a user switch across all seven desktop pages (Overview, Proxies, Connections, Rules, DNS, Logs, Settings) from the sidebar or keyboard shortcuts, toggle between dark and light modes from the top toolbar (`tb-theme`), and switch orthogonally among four dual-mode color themes (`Catppuccin` default, `晨曦极光`, `晴空薄雾`, `拿铁柔彩`) from the lightweight topbar palette popover (`tb-theme-preset`) or Settings appearance cards.

## Sub-features

- `nav-sidebar` switches pages when clicking `nav-Overview`, `nav-Proxies`, `nav-Connections`, `nav-Rules`, `nav-Dns`, `nav-Logs`, and `nav-Settings`, sliding the `El::matched` active indicator bar (`nav-active-indicator`, scope `main:sidebar-indicator`) on a critically damped spring (`theme::motion::INDICATOR`) with smooth mid-flight retargeting and zero idle redraws at rest.
- `nav-shortcuts` switches pages via `Cmd+1` through `Cmd+7` (and `Cmd+,` for Settings).
- `toolbar-mode-and-switch-motion` glides the toolbar outbound mode segmented indicator (`main:mode-seg/seg-indicator` across `tb-rule` / `tb-global` / `tb-direct`) underneath segment labels via `equal_columns` + `grid_cell` + `theme::motion::CONTROL` and animates switch knobs (`tb-sysproxy` / `knob`) without overshoot or clipping overflow.
- `theme-toggle` toggles the active appearance mode between dark and light via toolbar button `tb-theme` while preserving the active color theme preset (all 8 palettes backed by WCAG 2.1 contrast regression tests in `crates/meowoo-ui/src/theme.rs`).
- `color-theme-popover` opens the lightweight topbar theme palette popover via `tb-theme-preset`, lists all four presets (`theme-preset-catppuccin`, `theme-preset-aurora-mist`, `theme-preset-cloud-iris`, `theme-preset-pastel-porcelain`) with multi-color preview dots, Chinese titles, and explicit checkmarks, dismisses on outside click (`theme-popover-scrim`) or `Escape`, persists via `UiCommand::SaveSettings`, and stays synced with Settings and the menubar flyout.
- `overview-dual-memory` displays combined memory total (`ov-mem-total`), combined peak (`ov-mem-peak`), and client (`ov-mem-client`) + core (`ov-mem-core`) breakdown inside the 292pt Overview stats column (`ov-mem-cell`) cleanly across `1280x820` and `960x640` in dark and light themes.
- `chrome-clearance` keeps sidebar, toolbar controls, and open popover scrims clear of macOS traffic lights (`--chrome`).

## How to get to it (user POV)

- Click any item in the left sidebar (`概览`, `代理`, `连接`, `规则`, `DNS`, `日志`, `设置`).
- Press `Cmd+1`..`Cmd+7`, `Cmd+,` (Settings), or `Cmd+O` (Overview).
- Click the palette button (`tb-theme-preset`) in the top toolbar to open the lightweight color-theme popover and pick `Catppuccin`, `晨曦极光`, `晴空薄雾`, or `拿铁柔彩` (click outside or press `Escape` to dismiss).
- Click the sun/moon button (`tb-theme`) in the top toolbar, or choose `跟随系统` / `深色` / `浅色` and color-theme preview cards on the Settings page.

## Driving it with verify-meowoo

Preconditions:

- `verify-meowoo.sh doctor` reports `READY`.
- Scratch directory `/tmp/meowoo-verify-$RUN_ID` exists.

- **Capture baseline Overview (dark & light, 1280x820 & 960x640) and dual-memory keys.** Run `.agents/skills/verify-meowoo/scripts/verify-meowoo.sh drive --run-id "$RUN_ID" --feature navigation --scene overview --label before-overview --chrome` (and repeat for `--scene overview-light`, plus `--size 960x640` and `--crop ov-mem-cell`). Verify Overview, theme buttons, and dual-memory keys are present: `.agents/skills/verify-meowoo/scripts/verify-meowoo.sh assert-key "target/verify-proof/$RUN_ID/navigation/before-overview.tree.json" --present page-Overview --present nav-Proxies --present tb-theme --present tb-theme-preset --present ov-mem-cell --present ov-mem-total --present ov-mem-peak --present ov-mem-client --present ov-mem-core`.
- **Drive the topbar theme palette popover (open, switch presets, dismiss via outside click & Escape).**
  - Write `/tmp/meowoo-verify-$RUN_ID/open-theme-popover.json` containing `[{"t": 0.1, "type": "tap", "key": "tb-theme-preset"}, {"t": 0.35, "type": "mark", "name": "end"}]` and run `.agents/skills/verify-meowoo/scripts/verify-meowoo.sh drive --run-id "$RUN_ID" --feature navigation --scene overview-light --label theme-popover-open --script "/tmp/meowoo-verify-$RUN_ID/open-theme-popover.json" --at mark:end --chrome`. Assert `theme-popover`, `theme-preset-catppuccin`, `theme-preset-aurora-mist`, `theme-preset-cloud-iris`, and `theme-preset-pastel-porcelain` are present with zero traffic-light overlaps.
  - Write `/tmp/meowoo-verify-$RUN_ID/pick-aurora-toggle-dark.json` containing `[{"t": 0.1, "type": "tap", "key": "tb-theme-preset"}, {"t": 0.25, "type": "tap", "key": "theme-preset-aurora-mist"}, {"t": 0.8, "type": "tap", "key": "tb-theme"}, {"t": 1.4, "type": "mark", "name": "end"}]` and drive from `--scene overview-light` to prove selecting `晨曦极光` closes the popover and toggling `tb-theme` switches orthogonally to `晨曦极光 · Dark`.
  - Capture all three multi-pastel themes in both dark and light modes (`overview-aurora`, `overview-aurora-light`, `overview-cloud-iris`, `overview-cloud-iris-light`, `overview-pastel-porcelain`, `overview-pastel-porcelain-light`) at `1280x820` and `960x640` with `--chrome` and visually inspect every PNG.
- **Click sidebar to Proxies and toggle theme.** Write `/tmp/meowoo-verify-$RUN_ID/nav-and-theme.json` containing `[{"t": 0.1, "type": "tap", "key": "nav-Proxies"}, {"t": 0.3, "type": "tap", "key": "tb-theme"}, {"t": 0.5, "type": "mark", "name": "end"}]` and run `.agents/skills/verify-meowoo/scripts/verify-meowoo.sh drive --run-id "$RUN_ID" --feature navigation --scene overview --label after-proxies-light --script "/tmp/meowoo-verify-$RUN_ID/nav-and-theme.json" --at mark:end --chrome`.
- **Verify state transition.** Run `.agents/skills/verify-meowoo/scripts/verify-meowoo.sh assert-key "target/verify-proof/$RUN_ID/navigation/after-proxies-light.tree.json" --present page-Proxies --present px-test --absent page-Overview`.
<<<<<<< HEAD
- **Verify keyboard shortcut to Settings.** Write `/tmp/meowoo-verify-$RUN_ID/cmd-settings.json` containing `[{"t": 0.1, "type": "key", "name": ",", "cmd": true}, {"t": 0.3, "type": "mark", "name": "end"}]` and run `.agents/skills/verify-meowoo/scripts/verify-meowoo.sh drive --run-id "$RUN_ID" --feature navigation --scene overview --label after-cmd-settings --script "/tmp/meowoo-verify-$RUN_ID/cmd-settings.json" --at mark:end`. Assert `page-Settings` and `theme-深色` are present.
- **Verify rapid-click motion audit & filmstrip.** Write `/tmp/meowoo-verify-$RUN_ID/rapid-motion.json` with rapid sidebar taps (`nav-Proxies`, `nav-Connections`, `nav-Settings`, `nav-Overview`) and rapid mode segmented taps (`tb-global`, `tb-direct`, `tb-rule`) followed by quiet settle time, then run `.agents/skills/verify-meowoo/scripts/verify-meowoo.sh motion-audit --run-id "$RUN_ID" --feature navigation --scene overview --script "/tmp/meowoo-verify-$RUN_ID/rapid-motion.json" --frames 150`. Confirm zero unexpected retarget/jank findings and `at-rest frames 0`. Capture `--strip` filmstrips over the sidebar (`0,96,224,360`) and toolbar segmented control (`760,0,260,52`) via `verify-meowoo.sh drive ... --strip ...` and visually inspect every tile for continuous trajectories and zero clipping/overflow.
- **Visual proof.** Inspect `before-overview.png`, `after-proxies-light.png`, and the `--strip` filmstrips to confirm dark-to-light transition, clean typography, continuous critically damped motion, and zero traffic-light overlap warnings in the `.log` file.
=======
- **Verify keyboard shortcut to Settings.** Write `/tmp/meowoo-verify-$RUN_ID/cmd-settings.json` containing `[{"t": 0.1, "type": "key", "name": ",", "cmd": true}, {"t": 0.3, "type": "mark", "name": "end"}]` and run `.agents/skills/verify-meowoo/scripts/verify-meowoo.sh drive --run-id "$RUN_ID" --feature navigation --scene overview --label after-cmd-settings --script "/tmp/meowoo-verify-$RUN_ID/cmd-settings.json" --at mark:end`. Assert `page-Settings`, `theme-深色`, and `set-color-theme-aurora-mist` are present.
- **Visual proof.** Inspect `before-overview.png`, `theme-popover-open.png`, all multi-pastel theme PNGs, and `after-proxies-light.png` to confirm dark-to-light transitions, smooth 3-stop traffic chart gradients, restrained ambient glows, clean typography, and zero traffic-light overlap warnings in the `.log` files.
>>>>>>> 329c1a6 (feat(ui,theme): 新增晨曦极光、晴空薄雾与拿铁柔彩双模多浅色主题及顶栏色盘切换)

## Gotchas

- Always pass `--at mark:end` (or a timestamp after the last event) when using `--script`; omitting it may capture before animations settle.
- Check the `.log` file whenever `--chrome` is enabled — Rune logs any element bounds that collide with macOS traffic lights there.
