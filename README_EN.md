<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/hero-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="docs/screenshots/hero-light.png">
  <img alt="Meowoo～ — Native macOS Proxy · Pure Rust" src="docs/screenshots/hero-light.png" width="760" />
</picture>

**A quiet, pure-Rust native macOS proxy companion that supervises the [meow-rs](https://github.com/meow-rs/meow-rs) core from your menu bar.**

[简体中文](README.md) | **English**

![macOS 13+ Apple Silicon](https://img.shields.io/badge/macOS-13.0%2B%20Apple%20Silicon-1e1e2e?style=flat-square&logo=apple&logoColor=cba6f7)
![Rust 2024](https://img.shields.io/badge/Rust-Edition%202024-1e1e2e?style=flat-square&logo=rust&logoColor=cba6f7)
![UI Rune](https://img.shields.io/badge/UI-Rune%20(GPU)-1e1e2e?style=flat-square&labelColor=1e1e2e&color=8839ef)
![Theme Catppuccin](https://img.shields.io/badge/Theme-Catppuccin%20Mauve-1e1e2e?style=flat-square&labelColor=1e1e2e&color=cba6f7)
![License MIT](https://img.shields.io/badge/License-MIT-1e1e2e?style=flat-square&color=8839ef)

[Screenshots](#screenshots) · [Why Meowoo](#why-meowoo) · [Measured memory](#measured-memory) · [Download and install](#download-and-install) · [Build from source](#build-from-source) · [Architecture](#architecture) · [Contributing](#contributing-and-security)

<br />

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/overview-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="docs/screenshots/overview-light.png">
  <img alt="Meowoo Overview" src="docs/screenshots/overview-dark.png" width="100%" />
</picture>

</div>

---

## Why the name "Meowoo"?

**Meowoo** comes from the [meow-rs](https://github.com/meow-rs/meow-rs) core underneath, with a gentle extra `"oo"` stretched onto the end—a soft, playful *"meowoo~"* instead of a utilitarian *"Meow Desktop."*

That's also how it's meant to feel on your Mac: like a quiet cat curled up in the menu bar, sipping almost no memory until you tap the cat-ear `M` icon to check traffic or switch nodes.

---

## Screenshots

### Catppuccin dark and light themes

Meowoo uses the official [Catppuccin](https://catppuccin.com) palette with **Mocha** in dark mode, **Latte** in light mode, and **Mauve** as the primary accent. The window follows your macOS appearance setting automatically, and automated WCAG 2.1 contrast tests verify readability across cards, sidebars, inputs, and buttons in both themes.

<table>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/overview-dark.png" alt="Overview - Catppuccin Mocha Dark" />
      <br /><sub><b>Catppuccin Mocha · Overview</b></sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/overview-light.png" alt="Overview - Catppuccin Latte Light" />
      <br /><sub><b>Catppuccin Latte · Overview</b></sub>
    </td>
  </tr>
</table>

### Native macOS menu bar popover

Meowoo stays tucked into your macOS menu bar as a native `NSStatusItem`. Click the cat-ear `M` icon to check live speed and a 40-second sparkline, toggle System Proxy or TUN, switch outbound mode, pick one of your fastest nodes, or check subscription usage without opening the main window.

<table>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/menubar-dark.png" alt="Menu Bar Popover - Mocha" width="320" />
      <br /><sub><b>Menu bar popover · Mocha</b></sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/menubar-light.png" alt="Menu Bar Popover - Latte" width="320" />
      <br /><sub><b>Menu bar popover · Latte</b></sub>
    </td>
  </tr>
</table>

### All views

<table>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/proxies-dark.png" alt="Proxies and Groups" />
      <br /><sub><b>Proxies</b> · Policy groups, region filters, latency bars, sorting, and delay tests</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/drawer-dark.png" alt="Connections and Inspector Drawer" />
      <br /><sub><b>Connections</b> · Live table and slide-out inspector (rule, chain, Fake-IP, process path)</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/rules-dark.png" alt="Rules and Rule Providers" />
      <br /><sub><b>Rules</b> · Rule-provider refresh cards, target chips, hit counts, per-rule toggle, and reorder</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/dns-dark.png" alt="DNS Lookup and Records" />
      <br /><sub><b>DNS</b> · Live lookup, Fake-IP badge, DNS and Fake-IP cache flush, and recent records</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/logs-dark.png" alt="Live Logs" />
      <br /><sub><b>Logs</b> · Severity filter pills, search, stream pause, and reveal log folder</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/settings-dark.png" alt="Settings" />
      <br /><sub><b>Settings</b> · Catppuccin appearance, subscriptions, mixed port, LAN sharing, DNS, and core updates</sub>
    </td>
  </tr>
</table>

---

## Why Meowoo

- **Pure-Rust GPU rendering with no Electron or WebView.** Both the main window and the menu bar popover render directly with [Rune UI](https://github.com/anomalyco/rune) over Metal (`wgpu`). Idle frames cost zero redraws, and `--background` lets Meowoo stay quietly in your menu bar without a Dock icon.
- **Calm, supervised `meow` core lifecycle.** Meowoo supervises [meow-rs](https://github.com/meow-rs/meow-rs) (`>= 0.30`) over a local Unix domain socket (`controller.sock`) authenticated with a `0600` Bearer secret. Before starting or upgrading, Meowoo checks the binary and generated config with `meow -v` and `meow -t`. Bounded crash backoff and upgrade rollback are backed by an exhaustive BFS formal state-machine test.
- **Offline subscription and URI parsing.** Meowoo loads Clash and mihomo YAML profiles as well as plaintext and Base64 share links (`ss://`, `trojan://`, `vless://`, `vmess://`, `hysteria2://`, `hy2://`, `anytls://`) locally on your Mac. Your node credentials never go to an external converter.
- **Clear security boundaries.**
  - Generated configs, profiles, and control secrets are atomically written with `0600` permissions, and subscription URLs live in the macOS Keychain under `app.meowoo`.
  - macOS system proxy takeover tracks Meowoo's own settings per network service, asks before replacing another active proxy or PAC configuration, and restores cleanly on exit.
  - TUN mode runs through the privileged `meowoo-helper` daemon over versioned IPC. The helper rejects raw binary paths, verifies SHA-256 and `-v` / `-t` on official release archives, and restricts `allow-lan` CIDRs to private ranges.
- **Zero `unsafe` code across the workspace.** Workspace lints enforce `unsafe_code = "forbid"`, `await_holding_lock = "deny"`, and `dbg_macro = "deny"`, paired with a crate dependency DAG test.

---

## Measured memory

Electron and WebView proxy clients often use 200 to 400 MB or more of RAM before traffic flows. Because both Meowoo and `meow` compile to native Rust binaries, the daily menu bar background pair uses about **42 MiB** of physical footprint, and keeping the full Retina GPU window open stays around **117 MiB** combined.

Measurements from 5 interleaved isolated cold launches per mode using the `0.2.0` release build (median and min to max range):

| Mode | Meowoo client `phys_footprint` | `meow` core `phys_footprint` | Combined `phys_footprint` | Combined `ps -o rss=` |
| :--- | :--- | :--- | :--- | :--- |
| **Menu bar background** (`--background`, no main window) | **35.6 MiB** (32.2 to 36.4 MiB) | **7.6 MiB** (6.9 to 8.2 MiB) | **42.4 MiB** (39.1 to 43.9 MiB) | **97.2 MiB** (93.7 to 98.7 MiB) |
| **Main window open** (`1280x820` Retina GPU window) | **109.3 MiB** (109.1 to 113.1 MiB) | **7.7 MiB** (7.4 to 7.9 MiB) | **117.0 MiB** (116.5 to 120.8 MiB) | **110.8 MiB** (110.2 to 114.9 MiB) |

Environment, commands, and breakdown:

- **Machine.** Apple M1 Pro (10-core CPU, 16 GB unified memory), macOS 15.6.1 (24G90).
- **Binaries.** `cargo build --release -p meowoo` (`0.2.0`) supervising `/opt/homebrew/bin/meow` (`Meow Meta 0.30.0`).
- **Reproducible commands** (each run uses a fresh short `MEOWOO_DATA_DIR` and an unused `MEOWOO_MIXED_PORT`):
  ```bash
  # 1. Menu bar background mode
  MEOWOO_DEV=1 MEOWOO_DATA_DIR=/tmp/mw-bg MEOWOO_MIXED_PORT=17901 \
    MEOWOO_CORE_BINARY=/opt/homebrew/bin/meow target/release/meowoo --background

  # 2. Foreground main window mode
  MEOWOO_DEV=1 MEOWOO_DATA_DIR=/tmp/mw-fg MEOWOO_MIXED_PORT=17902 \
    MEOWOO_CORE_BINARY=/opt/homebrew/bin/meow target/release/meowoo
  ```
- **Procedure.** Each run alternated background and foreground launches, waited for `controller.sock` to answer `GET /version` with HTTP `200 OK` (median ready time: `220.8 ms` background, `327.7 ms` foreground), waited 3 seconds in steady state, re-checked `GET /version`, and sampled both PIDs with macOS `proc_pid_rusage` (`RUsageInfoV4::ri_phys_footprint`, the same metric shown in Activity Monitor and on Meowoo's Overview page) and `ps -o rss=`. Every run stopped both processes and verified zero leftover processes or temp files.
- **Why the open window adds ~74.5 MiB.** A separate `vmmap -summary` profile shows that about **61 MiB** of the increase comes from GPU surfaces for the `2560x1640` Retina window (`IOSurface` grows from `5.0 MiB` to `53.0 MiB`, and `IOAccelerator (graphics)` grows from `6.3 MiB` to `18.9 MiB`), while Rust `MALLOC_*` heap grows by only `5.5 MiB`. In `--background` mode, `ps -o rss=` exceeds `phys_footprint` because macOS RSS counts shared read-only system frameworks (AppKit and Metal), whereas `phys_footprint` tracks private dirty pages and GPU surfaces.
- **Scope note.** These figures measure the idle default bootstrap profile. Large rule sets, heavy DNS caches, and high concurrency increase `meow` core memory during active browsing.

---

## Download and install

Prebuilt Apple Silicon macOS packages (with the `arm64` `meow` core binary bundled and `SHA256SUMS.txt`) are published on [GitHub Releases](https://github.com/xxxxzb/meowoo/releases):

- **Apple Silicon (M1 or later):** `Meowoo-<version>-macos-arm64.dmg` (or `.zip`)

Open the `.dmg` and drag **Meowoo.app** into `Applications`.

> [!NOTE]
> Release bundles are currently ad-hoc signed rather than notarized with an Apple Developer ID, so macOS Gatekeeper may block the first launch. You can allow Meowoo in either way:
> 1. **System Settings (recommended):** try opening **Meowoo.app** once, then open **System Settings -> Privacy & Security**, scroll to **Security**, and click **Open Anyway**.
> 2. **Terminal** (if macOS reports *"is damaged and can't be opened"* and **Open Anyway** does not appear):
>    ```bash
>    xattr -dr com.apple.quarantine /Applications/Meowoo.app
>    ```

---

## Keyboard shortcuts

| Shortcut | Action |
| :--- | :--- |
| `⌘1` – `⌘6` | Switch between Overview, Proxies, Connections, Rules, DNS, and Logs |
| `⌘,` or `⌘7` | Open Settings |
| `⌘F` | Focus the search bar on the current page |
| `⌘O` | Open the main window or jump to Overview |
| `Esc` | Dismiss the connection inspector drawer or menu bar popover |
| `⌘Q` | Quit cleanly and tear down the supervised core and system proxy |

---

## Build from source

### Prerequisites

- **OS:** macOS 13.0+ (Apple Silicon only)
- **Toolchain:** Rust `stable` (pinned via [rust-toolchain.toml](rust-toolchain.toml)) and Xcode Command Line Tools
- **Proxy core:** `meow` (`>= 0.30` from [meow-rs](https://github.com/meow-rs/meow-rs)) on `PATH` or pointed to by `MEOWOO_CORE_BINARY` (falls back to `MEOW_CORE_BINARY` if unset or empty)

### Run locally

```bash
git clone https://github.com/xxxxzb/meowoo.git
cd meowoo

# Recommended: isolated dev mode (separate single-instance lock, port, and data dir)
MEOWOO_DEV=1 MEOWOO_DATA_DIR=/tmp/meowoo-dev cargo run -p meowoo

# Demo UI mode (built-in fixture data, no core spawned, system proxy untouched)
MEOWOO_DEMO=1 cargo run -p meowoo

# Launch silently in the menu bar (no main window or Dock icon)
cargo run -p meowoo -- --background
```

### Package macOS `.app`, `.dmg`, and `.zip`

Run [scripts/package-macos.sh](scripts/package-macos.sh) to compile a release binary, render the Catppuccin Mauve `AppIcon.icns`, bundle `meow`, ad-hoc sign, and verify the bundle:

```bash
# Build dist/Meowoo.app and install to /Applications/Meowoo.app
./scripts/package-macos.sh

# Build dist/Meowoo.app plus .dmg, .zip, and .sha256 checksums without installing
./scripts/package-macos.sh --no-install --dmg --zip

# Bundle a specific meow binary and launch immediately
./scripts/package-macos.sh --core /path/to/meow --open
```

### Environment variables

| Variable | Description |
| :--- | :--- |
| `MEOWOO_DEV=1` | Isolated dev profile (`app.meowoo.dev`, `Meowoo-Dev` data dir, dev port) |
| `MEOWOO_DEMO=1` | Render built-in demo state without starting a live `meow` core |
| `MEOWOO_CORE_BINARY=<path>` | Explicit path to the `meow` core binary (falls back to `MEOW_CORE_BINARY` when unset or empty) |
| `MEOWOO_DATA_DIR=<dir>` | Override the application data directory (default `~/Library/Application Support/Meowoo`) |
| `MEOWOO_MIXED_PORT=<port>` | Override the HTTP and SOCKS5 mixed port (`>= 1024`) |
| `MEOWOO_NO_SYSPROXY=1` | Explicitly disable host macOS system proxy reads/writes by injecting a side-effect-free in-memory backend (useful with `MEOWOO_DEV=1` or custom `MEOWOO_DATA_DIR`; enabled automatically under `MEOWOO_LIVE_HEADLESS=1`) |
| `MEOWOO_CODESIGN_IDENTITY=<id>` | Signing identity for `scripts/package-macos.sh` (default `-`, ad-hoc) |

---

## Architecture

The workspace is split into 8 crates with dependency boundaries enforced by [architecture_dag.rs](crates/meowoo/tests/architecture_dag.rs):

| Crate | Responsibility | Boundary rule |
| :--- | :--- | :--- |
| [`meowoo`](crates/meowoo) | Binary entrypoint and Tokio backend actor coordinating core, platform, and UI | Must not depend on `rune` |
| [`meowoo-ui`](crates/meowoo-ui) | All 7 pages, Catppuccin theme, menu bar popover, native tray, and headless scene regression tests | **Only** crate allowed to depend on `rune` |
| [`meowoo-model`](crates/meowoo-model) | Pure domain types, lenient API schemas, and `CoreMachine` supervisor state machine | Depends only on `serde` (no I/O, async, or UI) |
| [`meowoo-core-manager`](crates/meowoo-core-manager) | Versioned core storage, config generation, offline URI conversion, process supervisor, and release client | UI-independent |
| [`meowoo-core-client`](crates/meowoo-core-client) | mihomo-compatible REST and WebSocket client over Unix socket or loopback TCP | UI-independent |
| [`meowoo-platform`](crates/meowoo-platform) | Safe macOS system proxy, Keychain, login item, physical memory sampling, Finder reveal, and exit IP lookup | Platform abstraction |
| [`meowoo-helper`](crates/meowoo-helper) | Privileged TUN daemon with archive SHA-256 checks and LAN CIDR allowlist | Isolated privilege boundary |
| [`meowoo-helper-proto`](crates/meowoo-helper-proto) | Versioned IPC protocol between `meowoo` and `meowoo-helper` | Shared protocol types |

See [docs/meowoo-design.md](docs/meowoo-design.md) for the UI design tokens and layout notes.

---

## Testing and verification

```bash
# Full local CI (fmt, check, clippy -D warnings, workspace tests, 7-page 960x640 chrome audit, live-e2e)
./scripts/ci.sh

# Exhaustive BFS formal model check of the core supervisor state machine
cargo test -p meowoo-model --test formal_core_machine -- --nocapture

# Inspect built-in Rune headless scenes and render an offscreen snapshot
cargo build -p meowoo
target/debug/meowoo --list-scenes
target/debug/meowoo --scene overview --size 1280x820 --chrome --snap /tmp/overview.png
```

---

## Contributing and security

- Contributions are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) for local setup, architecture constraints, and PR checklists.
- To report a security issue privately, follow [SECURITY.md](SECURITY.md).

---

## License

Licensed under the **MIT License**. See [LICENSE](LICENSE) for details.
