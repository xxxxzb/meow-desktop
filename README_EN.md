<div align="center">

<img src="docs/screenshots/app-icon.png" width="96" height="96" alt="Meow Desktop Icon" />

# Meow Desktop

**A pure-Rust, GPU-rendered native macOS proxy client supervising the [meow-rs](https://github.com/meow-rs/meow-rs) core.**

[简体中文](README.md) | **English**

![macOS 13+](https://img.shields.io/badge/macOS-13.0%2B-0e0f12?style=flat-square&logo=apple&logoColor=e3bb7d)
![Rust 2024](https://img.shields.io/badge/Rust-Edition%202024-0e0f12?style=flat-square&logo=rust&logoColor=e3bb7d)
![UI Rune](https://img.shields.io/badge/UI-Rune%20(GPU)-0e0f12?style=flat-square&labelColor=0e0f12&color=94651f)
![License MIT](https://img.shields.io/badge/License-MIT-0e0f12?style=flat-square&color=94651f)

[Screenshots](#screenshots) · [Features](#features) · [Download](#download--install) · [Build from Source](#build-from-source) · [Architecture](#architecture) · [Contributing](#contributing--security)

<br />

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/overview-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="docs/screenshots/overview-light.png">
  <img alt="Meow Desktop Overview" src="docs/screenshots/overview-dark.png" width="100%" />
</picture>

</div>

---

## Screenshots

### Dark & Light Themes

Designed with a "precision instrument" visual language — graphite & champagne gold in dark mode, warm paper & deep gold in light mode, monospaced tabular numerals throughout, and automatic system appearance tracking.

<table>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/overview-dark.png" alt="Overview - Dark Theme" />
      <br /><sub><b>Dark Theme · Overview</b></sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/overview-light.png" alt="Overview - Light Theme" />
      <br /><sub><b>Light Theme · Overview</b></sub>
    </td>
  </tr>
</table>

### Native macOS Menu Bar Popover

Native `NSStatusItem` menu bar icon and floating popover — check live throughput with a 40-second sparkline, toggle System Proxy / TUN / outbound mode, switch among your fastest nodes, and track subscription usage without opening the main window.

<table>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/menubar-dark.png" alt="Menu Bar Popover - Dark" width="320" />
      <br /><sub><b>Menu Bar Popover · Dark</b></sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/menubar-light.png" alt="Menu Bar Popover - Light" width="320" />
      <br /><sub><b>Menu Bar Popover · Light</b></sub>
    </td>
  </tr>
</table>

### All Views

<table>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/proxies-dark.png" alt="Proxies and Groups" />
      <br /><sub><b>Proxies</b> · Policy groups, region filters, latency bars, sorting & delay tests</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/drawer-dark.png" alt="Connections and Inspector Drawer" />
      <br /><sub><b>Connections</b> · Live table & slide-out inspector (rule, chain, Fake-IP, process path)</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/rules-dark.png" alt="Rules and Rule Providers" />
      <br /><sub><b>Rules</b> · Rule-provider refresh cards, target chips, hit counts, per-rule toggle & reorder</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/dns-dark.png" alt="DNS Lookup and Records" />
      <br /><sub><b>DNS</b> · Live lookup, Fake-IP badge, DNS/Fake-IP cache flush & recent records</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/logs-dark.png" alt="Live Logs" />
      <br /><sub><b>Logs</b> · Severity filter pills, search, stream pause & reveal log folder</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/settings-dark.png" alt="Settings" />
      <br /><sub><b>Settings</b> · Appearance, subscriptions, mixed port, LAN sharing, DNS & core channel</sub>
    </td>
  </tr>
</table>

---

## Features

- **Native GPU-Rendered Rust UI**: Zero Electron or WebView overhead. Powered by [Rune UI](https://github.com/anomalyco/rune) (Metal / `wgpu`) for both the main desktop window and the native macOS menu bar popover, with `--background` support for silent menu-bar-only launch.
- **Supervised Core Lifecycle**: Supervises [meow-rs](https://github.com/meow-rs/meow-rs) (`>= 0.30`) over a local Unix domain socket (`controller.sock`) authenticated with a `0600` Bearer secret. Validates binaries and configs via `meow -v` / `meow -t` before applying, with bounded crash-backoff recovery and atomic upgrade/rollback backed by an exhaustive BFS formal state-machine checker.
- **Offline Subscription & URI Converter**: Supports Clash / mihomo YAML subscriptions and local files, plus a built-in offline parser for plaintext and Base64 share links (`ss://`, `trojan://`, `vless://`, `vmess://`, `hysteria2://`, `hy2://`, `anytls://`) — credentials never leave your machine.
- **Explicit Security Boundaries**:
  - Sensitive configs, profiles, and control secrets are atomically written with `0600` permissions.
  - macOS system proxy enable/restore tracks only Meow's own configuration per network service without clobbering external proxies.
  - TUN mode is isolated behind the privileged `meow-helper` daemon over versioned IPC: it never executes arbitrary caller paths, only accepts SHA-256 verified release archives validated with `-v` / `-t`, and restricts `allow-lan` CIDRs to a strict allowlist.
- **Zero `unsafe` Across the Workspace**: Enforced via `unsafe_code = "forbid"`, `await_holding_lock = "deny"`, `dbg_macro = "deny"`, and a static crate dependency DAG test.

---

## Download & Install

Prebuilt macOS releases (with the matching `meow` core binary bundled and `SHA256SUMS.txt`) are published on [GitHub Releases](https://github.com/xxxxzb/meow-desktop/releases):

- **Apple Silicon (M1/M2/M3/M4)**: `Meow-<version>-macos-arm64.dmg` (or `.zip`)
- **Intel Mac**: `Meow-<version>-macos-x86_64.dmg` (or `.zip`)

Open the `.dmg` and drag **Meow.app** into `Applications`.

> [!NOTE]
> Release bundles are currently ad-hoc signed (not yet notarized with an Apple Developer ID), so macOS Gatekeeper may block the first launch. You can allow it in either way:
> 1. **System Settings (recommended)**: try opening the app once, then open **System Settings → Privacy & Security**, scroll to **Security**, and click **Open Anyway**.
> 2. **Terminal** (if macOS reports *"is damaged and can't be opened"* and **Open Anyway** does not appear):
>    ```bash
>    xattr -dr com.apple.quarantine /Applications/Meow.app
>    ```

---

## Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `⌘1` – `⌘6` | Switch between Overview / Proxies / Connections / Rules / DNS / Logs |
| `⌘,` / `⌘7` | Open Settings |
| `⌘F` | Focus the search bar on the current page |
| `⌘O` | Open main window / jump to Overview |
| `Esc` | Dismiss the connection inspector drawer or menu bar popover |
| `⌘Q` | Quit cleanly and tear down the supervised core and system proxy |

---

## Build from Source

### Prerequisites

- **OS**: macOS 13.0+ (Apple Silicon or Intel)
- **Toolchain**: Rust `stable` (pinned via [rust-toolchain.toml](rust-toolchain.toml)) and Xcode Command Line Tools
- **Proxy core**: `meow` (`>= 0.30` from [meow-rs](https://github.com/meow-rs/meow-rs)) on `PATH` or pointed to by `MEOW_CORE_BINARY`

### Run Locally

```bash
git clone https://github.com/xxxxzb/meow-desktop.git
cd meow-desktop

# Recommended: isolated dev mode (separate single-instance lock, port & data dir)
MEOW_DESKTOP_DEV=1 MEOW_DATA_DIR=/tmp/meow-dev cargo run -p meow-desktop

# Demo UI mode (built-in fixture data, no core spawned, system proxy untouched)
MEOW_DESKTOP_DEMO=1 cargo run -p meow-desktop

# Launch silently in the menu bar (no main window or Dock icon)
cargo run -p meow-desktop -- --background
```

### Package macOS `.app` / `.dmg` / `.zip`

Use [scripts/package-macos.sh](scripts/package-macos.sh) to compile a release build, render `AppIcon.icns`, bundle `meow`, ad-hoc sign, and verify the bundle:

```bash
# Build dist/Meow.app and install to /Applications/Meow.app
./scripts/package-macos.sh

# Build dist/Meow.app plus .dmg, .zip, and .sha256 checksums without installing
./scripts/package-macos.sh --no-install --dmg --zip

# Bundle a specific meow binary and launch immediately
./scripts/package-macos.sh --core /path/to/meow --open
```

### Environment Variables

| Variable | Description |
| :--- | :--- |
| `MEOW_DESKTOP_DEV=1` | Isolated dev profile (`app.meow.desktop.dev`, `Meow-Dev` data dir, dev port) |
| `MEOW_DESKTOP_DEMO=1` | Render built-in demo state without starting a live `meow` core |
| `MEOW_CORE_BINARY=<path>` | Explicit path to the `meow` core binary |
| `MEOW_DATA_DIR=<dir>` | Override the application data directory (`config.yaml`, `controller.sock`, `meow.pid`, `settings.json`, `profiles/`) |
| `MEOW_MIXED_PORT=<port>` | Override the HTTP/SOCKS5 mixed port (`>= 1024`) |

---

## Architecture

The workspace is split into 8 crates with dependency boundaries enforced by [architecture_dag.rs](crates/meow-desktop/tests/architecture_dag.rs):

| Crate | Responsibility | Boundary Rule |
| :--- | :--- | :--- |
| [`meow-desktop`](crates/meow-desktop) | Binary entrypoint and Tokio backend actor coordinating core, platform, and UI | Must not depend on `rune` |
| [`meow-desktop-ui`](crates/meow-desktop-ui) | All 7 pages, menu bar popover, native tray, and headless scene regression tests | **Only** crate allowed to depend on `rune` |
| [`meow-desktop-model`](crates/meow-desktop-model) | Pure domain types, lenient API schemas, and `CoreMachine` supervisor state machine | Depends only on `serde` (no I/O, async, or UI) |
| [`meow-core-manager`](crates/meow-core-manager) | Versioned core storage, config generation, offline URI conversion, process supervisor, and release client | UI-independent |
| [`meow-core-client`](crates/meow-core-client) | mihomo-compatible REST & WebSocket client over Unix socket / loopback TCP | UI-independent |
| [`meow-platform`](crates/meow-platform) | Safe macOS system proxy, Keychain, login item, Finder reveal, and exit IP lookup | Platform abstraction |
| [`meow-helper`](crates/meow-helper) | Privileged TUN daemon with archive SHA-256 checks and LAN CIDR allowlist | Isolated privilege boundary |
| [`meow-helper-proto`](crates/meow-helper-proto) | Versioned IPC protocol between `meow-desktop` and `meow-helper` | Shared protocol types |

---

## Testing & Verification

```bash
# Full local CI (fmt, check, clippy -D warnings, workspace tests, 7-page 960x640 chrome audit, live-e2e)
./scripts/ci.sh

# Exhaustive BFS formal model check of the core supervisor state machine
cargo test -p meow-desktop-model --test formal_core_machine -- --nocapture

# Inspect built-in Rune headless scenes and render an offscreen snapshot
cargo build -p meow-desktop
target/debug/meow-desktop --list-scenes
target/debug/meow-desktop --scene overview --size 1280x820 --chrome --snap /tmp/overview.png
```

---

## Contributing & Security

- Contributions are welcome! See [CONTRIBUTING.md](CONTRIBUTING.md) for local setup, architecture constraints, and PR checklists.
- To report a security issue privately, see [SECURITY.md](SECURITY.md).

---

## License

Licensed under the **MIT License**. See [LICENSE](LICENSE) for details.
