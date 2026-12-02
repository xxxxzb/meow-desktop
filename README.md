<div align="center">

<img src="docs/screenshots/app-icon.png" width="96" height="96" alt="Meow Desktop Icon" />

# Meow Desktop

**纯 Rust 原生 GPU 渲染的 macOS 代理客户端，托管 [meow-rs](https://github.com/meow-rs/meow-rs) 代理内核。**

**简体中文** | [English](README_EN.md)

![macOS 13+](https://img.shields.io/badge/macOS-13.0%2B-0e0f12?style=flat-square&logo=apple&logoColor=e3bb7d)
![Rust 2024](https://img.shields.io/badge/Rust-Edition%202024-0e0f12?style=flat-square&logo=rust&logoColor=e3bb7d)
![UI Rune](https://img.shields.io/badge/UI-Rune%20(GPU)-0e0f12?style=flat-square&labelColor=0e0f12&color=94651f)
![License MIT](https://img.shields.io/badge/License-MIT-0e0f12?style=flat-square&color=94651f)

[界面预览](#界面预览) · [核心特性](#核心特性) · [下载与安装](#下载与安装) · [从源码构建](#从源码构建) · [架构设计](#架构设计) · [参与贡献](#参与贡献与安全)

<br />

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/overview-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="docs/screenshots/overview-light.png">
  <img alt="Meow Desktop 概览" src="docs/screenshots/overview-dark.png" width="100%" />
</picture>

</div>

---

## 界面预览

### 深浅双主题

遵循「精密仪器」视觉语言：深色采用石墨灰与香槟金，浅色采用暖纸白与深金强调色；全界面等宽数字排版，支持跟随系统外观自动切换。

<table>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/overview-dark.png" alt="概览 - 深色主题" />
      <br /><sub><b>深色主题 · 概览</b></sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/overview-light.png" alt="概览 - 浅色主题" />
      <br /><sub><b>浅色主题 · 概览</b></sub>
    </td>
  </tr>
</table>

### 原生 macOS 菜单栏弹出面板

集成原生 `NSStatusItem` 菜单栏图标与浮动 Popover，不打开主窗口即可查看实时网速与 40 秒速率曲线、一键切换系统代理 / TUN / 出站模式、快速切换延迟最低的常用节点并查看订阅用量。

<table>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/menubar-dark.png" alt="菜单栏面板 - 深色" width="320" />
      <br /><sub><b>菜单栏面板 · 深色</b></sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/menubar-light.png" alt="菜单栏面板 - 浅色" width="320" />
      <br /><sub><b>菜单栏面板 · 浅色</b></sub>
    </td>
  </tr>
</table>

### 功能页面

<table>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/proxies-dark.png" alt="代理节点与策略组" />
      <br /><sub><b>代理</b> · 策略组、地区筛选、延迟信号格、按延迟排序与测速</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/drawer-dark.png" alt="实时连接与详情抽屉" />
      <br /><sub><b>连接</b> · 实时连接表与侧滑详情抽屉（规则、链路、Fake-IP、进程路径）</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/rules-dark.png" alt="规则与规则集" />
      <br /><sub><b>规则</b> · 规则集更新、按策略筛选、命中统计、单条开关与排序</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/dns-dark.png" alt="DNS 诊断与记录" />
      <br /><sub><b>DNS</b> · 实时域名解析、Fake-IP 标记、缓存清空与解析记录表</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/logs-dark.png" alt="实时分级日志" />
      <br /><sub><b>日志</b> · 按级别筛选、关键词检索、暂停日志流与定位日志目录</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/settings-dark.png" alt="系统与内核设置" />
      <br /><sub><b>设置</b> · 外观主题、订阅管理、端口与局域网共享、DNS 及内核通道</sub>
    </td>
  </tr>
</table>

---

## 核心特性

- **纯 Rust 原生 GPU 渲染**：无 Electron / WebView 运行时开销，基于 [Rune UI](https://github.com/anomalyco/rune)（Metal / `wgpu`）直接绘制主窗口与菜单栏弹出面板；支持 `--background` 静默驻留菜单栏启动。
- **严谨的内核生命周期托管**：托管 [meow-rs](https://github.com/meow-rs/meow-rs)（`>= 0.30`）代理内核，通过 Unix Domain Socket（`controller.sock`）与 Bearer Secret 通信；启动前自动执行 `meow -v` / `meow -t` 校验，内置崩溃退避重启与升级失败自动回滚状态机（经穷举 BFS 状态机模型检验）。
- **本地离线订阅转换**：兼容 Clash / mihomo YAML 订阅与本地配置文件，同时内置纯离线节点链接转换器，支持 `ss://`、`trojan://`、`vless://`、`vmess://`、`hysteria2://`、`hy2://`、`anytls://` 明文及 Base64 订阅，节点凭据不经过任何第三方转换服务器。
- **清晰的安全边界**：
  - 敏感配置、订阅文件与控制密钥以 `0600` 权限原子写入；
  - 系统代理接管与退出清理按网络服务安全还原，不误伤外部已配置的代理；
  - TUN 模式由独立特权守护进程 `meow-helper` 通过版本化 IPC 托管，拒绝直接执行任意二进制路径，仅接受经 SHA-256 校验与 `-v`/`-t` 验证的官方发布归档，并限制局域网允许网段。
- **全工作区零 `unsafe`**：Workspace 级严格 lint（`unsafe_code = "forbid"`、`await_holding_lock = "deny"`、`dbg_macro = "deny"`）与编译期依赖 DAG 检查。

---

## 下载与安装

发布版本可从 [GitHub Releases](https://github.com/xxxxzb/meow-desktop/releases) 获取（已内置对应架构的 `meow` 内核二进制与 `SHA256SUMS.txt` 校验文件）：

- **Apple Silicon（M1/M2/M3/M4）**：下载 `Meow-<version>-macos-arm64.dmg`（或 `.zip`）
- **Intel Mac**：下载 `Meow-<version>-macos-x86_64.dmg`（或 `.zip`）

打开 `.dmg` 后将 **Meow.app** 拖入 `Applications` 即可使用。

> [!NOTE]
> 发布包目前使用 ad-hoc 签名（暂未接入 Apple Developer ID 公证），首次打开可能被 macOS Gatekeeper 拦截，可任选以下方式放行：
> 1. **系统设置（推荐）**：双击尝试打开后，前往 **系统设置 → 隐私与安全性**，滑到最下方「安全性」栏点击 **仍要打开**。
> 2. **终端命令**（若系统直接提示「已损坏，无法打开」且设置里未出现「仍要打开」）：
>    ```bash
>    xattr -dr com.apple.quarantine /Applications/Meow.app
>    ```

---

## 快捷键

| 快捷键 | 功能 |
| :--- | :--- |
| `⌘1` – `⌘6` | 依次切换至 概览 / 代理 / 连接 / 规则 / DNS / 日志 |
| `⌘,` / `⌘7` | 打开设置 |
| `⌘F` | 聚焦当前页面搜索框（代理 / 连接 / 规则 / DNS / 日志） |
| `⌘O` | 打开主窗口 / 回到概览 |
| `Esc` | 关闭连接详情抽屉 / 收起菜单栏面板 |
| `⌘Q` | 退出应用并安全清理内核进程与系统代理 |

---

## 从源码构建

### 前置条件

- **操作系统**：macOS 13.0+（Apple Silicon 或 Intel）
- **工具链**：Rust `stable`（仓库已包含 [rust-toolchain.toml](rust-toolchain.toml)，`rustup` 会自动配置）与 Xcode Command Line Tools
- **代理内核**：已安装 `meow`（`>= 0.30`，来自 [meow-rs](https://github.com/meow-rs/meow-rs)），位于 `PATH` 下或通过 `MEOW_CORE_BINARY` 指定

### 本地运行

```bash
git clone https://github.com/xxxxzb/meow-desktop.git
cd meow-desktop

# 推荐：开发隔离模式（独立单实例锁、开发端口与数据目录，不影响已安装的正式版）
MEOW_DESKTOP_DEV=1 MEOW_DATA_DIR=/tmp/meow-dev cargo run -p meow-desktop

# 纯界面演示模式（使用内置演示数据，不启动内核也不修改系统代理）
MEOW_DESKTOP_DEMO=1 cargo run -p meow-desktop

# 仅在菜单栏静默启动（不打开主窗口与 Dock 图标）
cargo run -p meow-desktop -- --background
```

### 打包 macOS `.app` / `.dmg` / `.zip`

仓库内置了一键打包脚本 [scripts/package-macos.sh](scripts/package-macos.sh)，会自动编译 `release` 二进制、渲染 `AppIcon.icns`、内置 `meow` 内核、执行 ad-hoc 签名与完整性校验：

```bash
# 构建 dist/Meow.app 并安装到 /Applications/Meow.app
./scripts/package-macos.sh

# 仅构建 dist/Meow.app，同时生成带 SHA-256 校验的 .dmg 与 .zip 发布包
./scripts/package-macos.sh --no-install --dmg --zip

# 指定内核二进制路径并在打包后直接启动
./scripts/package-macos.sh --core /path/to/meow --open

# 查看全部打包参数
./scripts/package-macos.sh --help
```

### 常用环境变量

| 环境变量 | 说明 |
| :--- | :--- |
| `MEOW_DESKTOP_DEV=1` | 启用开发隔离（独立单实例 ID `app.meow.desktop.dev`、独立数据目录 `Meow-Dev` 与开发端口） |
| `MEOW_DESKTOP_DEMO=1` | 加载内置演示数据运行界面，不启动真实 `meow` 内核 |
| `MEOW_CORE_BINARY=<path>` | 显式指定 `meow` 代理内核二进制路径 |
| `MEOW_DATA_DIR=<dir>` | 显式指定应用数据目录（存放 `config.yaml`、`controller.sock`、`meow.pid`、`settings.json` 与 `profiles/`） |
| `MEOW_MIXED_PORT=<port>` | 覆盖默认混合代理端口（HTTP / SOCKS5 共用，需 `>= 1024`） |

---

## 架构设计

整个仓库按职责拆分为 8 个独立的 Rust crate，并由 [architecture_dag.rs](crates/meow-desktop/tests/architecture_dag.rs) 在测试期强制守护依赖边界：

| Crate | 职责 | 边界约束 |
| :--- | :--- | :--- |
| [`meow-desktop`](crates/meow-desktop) | 桌面应用入口与 Tokio 后台 Actor，编排内核、平台能力与 UI 通道 | 不直接依赖 `rune` |
| [`meow-desktop-ui`](crates/meow-desktop-ui) | 全部 7 个页面、菜单栏 Popover、原生托盘与无头场景测试 | **唯一**允许依赖 `rune` 的 crate |
| [`meow-desktop-model`](crates/meow-desktop-model) | 纯领域类型、宽容 API 模型与内核监督状态机（`CoreMachine`） | 仅依赖 `serde`，零网络 / I/O / 异步 / UI 依赖 |
| [`meow-core-manager`](crates/meow-core-manager) | 内核版本管理、配置生成、离线 URI 转换、进程监管与升级下载 | 不依赖 UI |
| [`meow-core-client`](crates/meow-core-client) | mihomo 兼容 REST & WebSocket 客户端（Unix Socket / Loopback TCP） | 不依赖 UI |
| [`meow-platform`](crates/meow-platform) | macOS 系统代理安全接管、Keychain、开机自启、Finder 与出口 IP 查询 | 平台抽象层 |
| [`meow-helper`](crates/meow-helper) | TUN 模式特权守护进程，负责归档校验、配置白名单审查与内核启动 | 独立权限边界 |
| [`meow-helper-proto`](crates/meow-helper-proto) | 桌面端与 `meow-helper` 之间的版本化 IPC 协议 | 共享协议定义 |

更多界面规范与交互原型可参阅 [docs/meow-desktop-design.md](docs/meow-desktop-design.md)。

---

## 测试与验证

```bash
# 运行完整本地检查（fmt + check + clippy -D warnings + workspace 测试 + 7 页 960x640 布局检查 + 隔离真内核 live-e2e）
./scripts/ci.sh

# 仅运行核心托管状态机的穷举 BFS 形式化模型检验
cargo test -p meow-desktop-model --test formal_core_machine -- --nocapture

# 查看全部内置 Rune 无头预览场景并导出截图
cargo build -p meow-desktop
target/debug/meow-desktop --list-scenes
target/debug/meow-desktop --scene overview --size 1280x820 --chrome --snap /tmp/overview.png
```

---

## 参与贡献与安全

- 欢迎提交 Issue 与 Pull Request，贡献流程与验证要求请参阅 [CONTRIBUTING.md](CONTRIBUTING.md)。
- 安全边界说明与漏洞私密报告方式请参阅 [SECURITY.md](SECURITY.md)。

---

## 开源许可

本项目采用 **MIT License** 开源，详见 [LICENSE](LICENSE)。
