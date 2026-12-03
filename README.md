<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/hero-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="docs/screenshots/hero-light.png">
  <img alt="Meowoo～ — Native macOS Proxy · Pure Rust" src="docs/screenshots/hero-light.png" width="760" />
</picture>

**一只安静待在 macOS 菜单栏里的纯 Rust 原生代理小猫，轻巧托管 [meow-rs](https://github.com/meow-rs/meow-rs) 内核。**

**简体中文** | [English](README_EN.md)

![macOS 13+ Apple Silicon](https://img.shields.io/badge/macOS-13.0%2B%20Apple%20Silicon-1e1e2e?style=flat-square&logo=apple&logoColor=cba6f7)
![Rust 2024](https://img.shields.io/badge/Rust-Edition%202024-1e1e2e?style=flat-square&logo=rust&logoColor=cba6f7)
![UI Rune](https://img.shields.io/badge/UI-Rune%20(GPU)-1e1e2e?style=flat-square&labelColor=1e1e2e&color=8839ef)
![Theme Catppuccin](https://img.shields.io/badge/Theme-Catppuccin%20Mauve-1e1e2e?style=flat-square&labelColor=1e1e2e&color=cba6f7)
![License MIT](https://img.shields.io/badge/License-MIT-1e1e2e?style=flat-square&color=8839ef)

[界面预览](#界面预览) · [为什么选 Meowoo](#为什么选-meowoo) · [实测内存占用](#实测内存占用) · [下载与安装](#下载与安装) · [从源码构建](#从源码构建) · [架构设计](#架构设计) · [参与贡献](#参与贡献与安全)

<br />

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/overview-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="docs/screenshots/overview-light.png">
  <img alt="Meowoo 概览" src="docs/screenshots/overview-dark.png" width="100%" />
</picture>

</div>

---

## 为什么叫 Meowoo

**Meowoo** 源于底层托管的 [meow-rs](https://github.com/meow-rs/meow-rs) 内核，在 `Meow` 后面多拖了一点尾音，念起来就像猫咪轻声应和的一句「喵呜～」。

我们不想把它叫成冷冰冰的 `Meow Desktop`——希望它更像一只安静窝在菜单栏角落的小猫：平时几乎不占内存、不打扰你；点一下猫耳 `M` 图标，切节点、看流量又随时在线。

---

## 界面预览

### Catppuccin 深浅双主题

Meowoo 采用官方 [Catppuccin](https://catppuccin.com) 配色体系。深色模式使用 **Mocha**，浅色模式使用 **Latte**，主色均为柔和的 **Mauve** 淡紫。界面跟随 macOS 系统外观自动切换，所有关键文本与按钮对比度都经过 WCAG 2.1 自动化回归测试把关。

<table>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/overview-dark.png" alt="概览 - Catppuccin Mocha 深色" />
      <br /><sub><b>Catppuccin Mocha · 概览</b></sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/overview-light.png" alt="概览 - Catppuccin Latte 浅色" />
      <br /><sub><b>Catppuccin Latte · 概览</b></sub>
    </td>
  </tr>
</table>

### 原生 macOS 菜单栏小窗

平时不用打开主窗口，点一下菜单栏里的猫耳 `M` 图标就能看实时网速与 40 秒小曲线，一键开关系统代理或 TUN，切换出站模式，顺手挑一个延迟最低的节点，或者看一眼当前订阅的剩余流量。

<table>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/menubar-dark.png" alt="菜单栏小窗 - Mocha 深色" width="320" />
      <br /><sub><b>菜单栏小窗 · Mocha</b></sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/menubar-light.png" alt="菜单栏小窗 - Latte 浅色" width="320" />
      <br /><sub><b>菜单栏小窗 · Latte</b></sub>
    </td>
  </tr>
</table>

### 全部功能页面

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
      <br /><sub><b>日志</b> · 按级别筛选、关键词检索、暂停日志流与打开日志目录</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/settings-dark.png" alt="系统与内核设置" />
      <br /><sub><b>设置</b> · Catppuccin 外观切换、订阅管理、端口、局域网共享、DNS 与内核更新</sub>
    </td>
  </tr>
</table>

---

## 为什么选 Meowoo

- **纯 Rust 原生 GPU 绘制，没有 Electron 和 WebView**：主窗口与菜单栏小窗都由 [Rune UI](https://github.com/anomalyco/rune)（Metal / `wgpu`）直接绘制，静止时零重绘。支持 `--background` 静默常驻菜单栏；关闭主窗口或收起菜单栏小窗时会释放 GPU 交换链与 Metal 上下文，双窗隐藏时自动休眠后台 WebSocket 遥测流与界面定时轮询。
- **稳稳看护你的 `meow` 内核**：托管 [meow-rs](https://github.com/meow-rs/meow-rs)（`>= 0.30`）代理内核，通过本地 Unix Domain Socket（`controller.sock`）和 `0600` 权限 Bearer Secret 通信。每次启动与升级前都会用 `meow -v` 和 `meow -t` 做校验，崩溃退避重试与升级失败回滚由经过穷举 BFS 检验的状态机驱动。
- **订阅与分享链接全部本地离线解析**：兼容 Clash / mihomo YAML 订阅和本地文件，也内置了离线链接转换器，支持 `ss://`、`trojan://`、`vless://`、`vmess://`、`hysteria2://`、`hy2://`、`anytls://` 明文和 Base64 订阅，节点凭据只在你自己的 Mac 上解析，不经过第三方转换服务。
- **克制、清晰的权限与安全边界**：
  - 配置、订阅文件和控制密钥采用 `0600` 权限原子写入，订阅链接存放在 macOS 钥匙串（`app.meowoo`）。
  - 系统代理按网络服务接管和还原；遇到其他代理应用占用或 PAC 时会先向你确认，退出时只清理自己写入的配置。
  - TUN 模式交给独立特权守护进程 `meowoo-helper`，通过版本化 IPC 通信，只接受通过 SHA-256 校验与 `-v`/`-t` 验证的官方发布归档，并限制局域网允许网段。
- **全工作区零 `unsafe`**：Workspace 强制启用 `unsafe_code = "forbid"`、`await_holding_lock = "deny"` 和 `dbg_macro = "deny"`，并由依赖 DAG 测试守住模块边界。

---

## 实测内存占用

相比动辄占用 200 MB 到 400 MB 以上的 Electron / WebView 客户端，纯 Rust 原生绘制的 Meowoo 与 `meow` 内核在 `--background` 菜单栏常驻模式下合计约 **25.6 MiB** 物理内存；打开完整的 `1280×820` Retina GPU 主窗口时双进程合计约 **109.8 MiB**；关闭主窗口只留菜单栏后，客户端立即释放 GPU 交换链与渲染上下文并休眠遥测流，客户端物理内存回落 **69.6%**（双进程合计约 **38.8 MiB**）。

以下为本仓库 `0.4.0` Release 构建在真机隔离环境下的实测数据（交替冷启动并执行主窗口关闭、菜单栏小窗展开/收起与 5 轮连续开关窗口，共测 5 轮，取中位数与最小到最大区间）：

| 使用形态 | Meowoo 客户端 `phys_footprint` | `meow` 内核 `phys_footprint` | 双进程合计 `phys_footprint` | 双进程合计 `ps -o rss=` |
| :--- | :--- | :--- | :--- | :--- |
| **常驻菜单栏后台**（`--background`，无主窗口） | **19.4 MiB**（18.9 至 23.2 MiB） | **6.0 MiB**（5.3 至 6.3 MiB） | **25.6 MiB**（24.3 至 29.1 MiB） | **84.5 MiB**（82.4 至 88.0 MiB） |
| **关闭主窗口仅留菜单栏**（释放 GPU 后） | **31.3 MiB**（27.8 至 31.4 MiB） | **7.9 MiB**（7.4 至 8.2 MiB） | **38.8 MiB**（35.4 至 39.7 MiB） | **110.2 MiB**（106.7 至 111.1 MiB） |
| **打开主窗口**（前台 `1280×820` Retina GPU 窗口） | **102.6 MiB**（99.1 至 103.5 MiB） | **7.6 MiB**（7.1 至 7.8 MiB） | **109.8 MiB**（106.4 至 111.2 MiB） | **110.7 MiB**（107.6 至 112.3 MiB） |

测量环境、复现命令与剖面拆解：

- **测试设备**：Apple M1 Pro（10 核，16 GB 统一内存），macOS 15.6.1（24G90）。
- **测试版本**：`cargo build --release -p meowoo`（`0.4.0`）搭配 `/opt/homebrew/bin/meow`（`Meow Meta 0.30.0`）。
- **复现命令**（每次在独立短路径 `MEOWOO_DATA_DIR` 与空闲本地端口 `MEOWOO_MIXED_PORT` 下冷启动，`MEOWOO_NO_SYSPROXY=1` 避免改动宿主机系统代理）：
  ```bash
  # 1. 常驻菜单栏后台模式
  MEOWOO_DEV=1 MEOWOO_NO_SYSPROXY=1 MEOWOO_DATA_DIR=/tmp/mw-bg MEOWOO_MIXED_PORT=17901 \
    MEOWOO_CORE_BINARY=/opt/homebrew/bin/meow target/release/meowoo --background

  # 2. 前台主窗口模式（测量打开态后按 Cmd+W 关闭主窗口并静置 3 秒测关闭态）
  MEOWOO_DEV=1 MEOWOO_NO_SYSPROXY=1 MEOWOO_DATA_DIR=/tmp/mw-fg MEOWOO_MIXED_PORT=17902 \
    MEOWOO_CORE_BINARY=/opt/homebrew/bin/meow target/release/meowoo
  ```
- **采样方法**：每轮交替冷启动后台与前台进程，等待 `controller.sock` 通过 Bearer 密钥响应 `GET /version` 返回 `200 OK`（就绪中位数：后台 `217.9 ms`，前台 `275.6 ms`），稳定静置 3 秒后复验接口并同时采集 macOS `proc_pid_rusage`（`RUsageInfoV4::ri_phys_footprint`，与「活动监视器」内存列及概览页显示同源）、`ps -o rss=` 与 `vmmap -summary` / `footprint -p`。关闭主窗口及展开/收起菜单栏小窗后同样静置 3 秒采样，结束后退出进程并确认零残留。
- **GPU 释放与内存拆解**：
  - 打开主窗口时，客户端新增内存几乎全部来自 `2560×1640` Retina 渲染缓冲与 Metal 图形资源（`IOSurface` 脏页中位数 `48.0 MiB`、`IOAccelerator` 脏页中位数 `14.0 MiB`、`owned unmapped memory` 约 `10.2 MiB`）。
  - 关闭主窗口后，`IOSurface` 回落至 `0 B`（5/5 轮一致），`IOAccelerator` 降至 `0.44 至 0.69 MiB`（客户端 `phys_footprint` 下降 `69.6%`）；相比冷启动 `--background`（`IOSurface 0 B`，`IOAccelerator <= 0.34 MiB`，`MALLOC_* 12.1 MiB`）多出的约 `12 MiB` 来自保留的界面 `Runtime`（字体与排版状态、页面选择和输入草稿，`MALLOC_*` 约 `22.0 MiB`），因此重开主窗口能无损恢复状态。
  - 展开菜单栏小窗并按 `Esc` 收起后，客户端回落至中位数 `32.3 MiB`（双进程合计 `41.3 MiB`），`IOSurface` 同样归零（`0 B`），`IOAccelerator <= 0.44 MiB`。连续 5 次打开与关闭主窗口，关闭态稳定在 `31.9` 至 `35.3 MiB`，每次 `IOSurface` 均归零，无持续增长。
- **后台静默 CPU 与唤醒**：主窗口关闭且菜单栏小窗隐藏后，后台断开全部 4 条 WebSocket 流并停掉 UI 250ms 周期定时器（仅保留外部系统代理冲突检测），8 秒静默采样测得客户端 CPU 仅 `12.4 ms`（`0.16%`），`pkg_idle_wkups` 为 `0.12 次/秒`（`--background` 8 秒静默为 `0.49%` CPU、`0.00 次/秒` `pkg_idle_wkups`）。
- **使用说明**：以上为空置默认配置下的基线占用；加载大型规则集、高频 DNS 缓存或大量并发连接时，`meow` 内核内存会随之正常增长。关闭主窗口或后台模式下 `ps -o rss=` 高于 `phys_footprint` 是因为 macOS `rss` 会计入共享只读系统框架（AppKit / Metal）。

---

## 下载与安装

前往 [GitHub Releases](https://github.com/xxxxzb/meowoo/releases) 下载安装包（仅支持 Apple Silicon，已内置 `arm64` 架构的 `meow` 内核与 `SHA256SUMS.txt` 校验文件）：

- **Apple Silicon（M1 及更新机型）**：`Meowoo-<version>-macos-arm64.dmg`（或 `.zip`）

打开 `.dmg`，把 **Meowoo.app** 拖进 `Applications` 即可开始使用。

> [!NOTE]
> 目前发布包采用 ad-hoc 签名（暂未接入 Apple Developer ID 公证），首次打开可能被 macOS Gatekeeper 拦截，可任选以下方式放行：
> 1. **系统设置（推荐）**：双击尝试打开后，前往 **系统设置 → 隐私与安全性**，滑到底部「安全性」栏点击 **仍要打开**。
> 2. **终端命令**（如果系统直接提示「已损坏，无法打开」且设置里没有出现「仍要打开」）：
>    ```bash
>    xattr -dr com.apple.quarantine /Applications/Meowoo.app
>    ```

---

## 快捷键

| 快捷键 | 功能 |
| :--- | :--- |
| `⌘1` – `⌘6` | 切换至 概览 / 代理 / 连接 / 规则 / DNS / 日志 |
| `⌘,` / `⌘7` | 打开设置 |
| `⌘F` | 聚焦当前页面搜索框（代理 / 连接 / 规则 / DNS / 日志） |
| `⌘O` | 打开主窗口 / 回到概览 |
| `Esc` | 关闭连接详情抽屉 / 收起菜单栏小窗 |
| `⌘Q` | 退出 Meowoo 并清理内核进程与系统代理 |

---

## 从源码构建

### 前置条件

- **操作系统**：macOS 13.0+（仅支持 Apple Silicon / M 系列芯片）
- **工具链**：Rust `stable`（仓库已配置 [rust-toolchain.toml](rust-toolchain.toml)，`rustup` 会自动匹配）与 Xcode Command Line Tools
- **代理内核**：已安装 `meow`（`>= 0.30`，来自 [meow-rs](https://github.com/meow-rs/meow-rs)），位于 `PATH` 下，或通过 `MEOWOO_CORE_BINARY`（兼容 `MEOW_CORE_BINARY`）指定路径

### 本地运行

```bash
git clone https://github.com/xxxxzb/meowoo.git
cd meowoo

# 推荐：开发隔离模式（独立单实例锁、开发端口与数据目录，不影响已安装的正式版）
MEOWOO_DEV=1 MEOWOO_DATA_DIR=/tmp/meowoo-dev cargo run -p meowoo

# 纯界面演示模式（加载内置演示数据，不启动内核也不修改系统代理）
MEOWOO_DEMO=1 cargo run -p meowoo

# 仅在菜单栏静默启动（不打开主窗口与 Dock 图标）
cargo run -p meowoo -- --background
```

### 打包 macOS `.app` / `.dmg` / `.zip`

使用 [scripts/package-macos.sh](scripts/package-macos.sh) 可以一键编译 Release 版本、渲染 Catppuccin Mauve `AppIcon.icns`、内置 `meow` 内核并完成签名与校验：

```bash
# 构建 dist/Meowoo.app 并安装到 /Applications/Meowoo.app
./scripts/package-macos.sh

# 仅构建 dist/Meowoo.app，并生成带 SHA-256 校验的 .dmg 与 .zip
./scripts/package-macos.sh --no-install --dmg --zip

# 指定内核二进制路径并在打包后直接启动
./scripts/package-macos.sh --core /path/to/meow --open

# 查看全部参数
./scripts/package-macos.sh --help
```

### 常用环境变量

| 环境变量 | 说明 |
| :--- | :--- |
| `MEOWOO_DEV=1` | 启用开发隔离（单实例 ID `app.meowoo.dev`、数据目录 `Meowoo-Dev` 与开发端口） |
| `MEOWOO_DEMO=1` | 使用内置演示数据运行界面，不启动真实 `meow` 内核 |
| `MEOWOO_CORE_BINARY=<path>` | 显式指定 `meow` 内核二进制路径（未设置或为空时自动回退读取 `MEOW_CORE_BINARY`） |
| `MEOWOO_DATA_DIR=<dir>` | 覆盖应用数据目录（默认 `~/Library/Application Support/Meowoo`，存放 `config.yaml`、`controller.sock`、`meow.pid`、`settings.json` 与 `profiles/`） |
| `MEOWOO_MIXED_PORT=<port>` | 覆盖默认混合代理端口（HTTP 与 SOCKS5 共用，需 `>= 1024`） |
| `MEOWOO_NO_SYSPROXY=1` | 显式禁用宿主机 macOS 系统代理读写（改用无副作用的内存实现，适用于 `MEOWOO_DEV=1` 或自定义 `MEOWOO_DATA_DIR` 隔离运行；`MEOWOO_LIVE_HEADLESS=1` 默认自动启用） |
| `MEOWOO_CODESIGN_IDENTITY=<id>` | 打包脚本使用的 macOS `codesign` 证书标识（默认 `-`，ad-hoc 签名） |

---

## 架构设计

仓库按职责拆分为 8 个独立 Rust crate，由 [architecture_dag.rs](crates/meowoo/tests/architecture_dag.rs) 在测试期守护依赖边界：

| Crate | 职责 | 边界约束 |
| :--- | :--- | :--- |
| [`meowoo`](crates/meowoo) | 客户端入口与 Tokio 后台 Actor，编排内核、平台能力与 UI 通道 | 不直接依赖 `rune` |
| [`meowoo-ui`](crates/meowoo-ui) | 全部 7 个主页面、Catppuccin 主题、菜单栏小窗、原生托盘与无头回归测试 | **唯一**允许依赖 `rune` 的 crate |
| [`meowoo-model`](crates/meowoo-model) | 纯领域类型、宽容 API 模型与内核监督状态机（`CoreMachine`） | 仅依赖 `serde`，零网络 / I/O / 异步 / UI 依赖 |
| [`meowoo-core-manager`](crates/meowoo-core-manager) | 版本化内核存储、配置生成、离线 URI 转换、进程监管与升级下载 | 不依赖 UI |
| [`meowoo-core-client`](crates/meowoo-core-client) | mihomo 兼容 REST 与 WebSocket 客户端（Unix Socket / Loopback TCP） | 不依赖 UI |
| [`meowoo-platform`](crates/meowoo-platform) | macOS 系统代理接管、钥匙串、开机自启、物理内存采样、Finder 与出口 IP 查询 | 平台抽象层 |
| [`meowoo-helper`](crates/meowoo-helper) | TUN 模式特权守护进程，负责归档 SHA-256 校验、配置白名单审查与内核启动 | 独立权限边界 |
| [`meowoo-helper-proto`](crates/meowoo-helper-proto) | `meowoo` 与 `meowoo-helper` 之间的版本化 IPC 协议 | 共享协议定义 |

更多设计规范与页面说明见 [docs/meowoo-design.md](docs/meowoo-design.md)。

---

## 测试与验证

```bash
# 运行完整本地检查（fmt + check + clippy -D warnings + workspace 测试 + 7 页 960x640 布局检查 + 隔离真内核 live-e2e）
./scripts/ci.sh

# 运行内核监督状态机的穷举 BFS 形式化模型检验
cargo test -p meowoo-model --test formal_core_machine -- --nocapture

# 查看全部内置 Rune 无头场景并导出截图
cargo build -p meowoo
target/debug/meowoo --list-scenes
target/debug/meowoo --scene overview --size 1280x820 --chrome --snap /tmp/overview.png
```

---

## 参与贡献与安全

- 欢迎提交 Issue 与 Pull Request，开发环境与提交前检查请参阅 [CONTRIBUTING.md](CONTRIBUTING.md)。
- 安全边界说明与漏洞私密报告方式请参阅 [SECURITY.md](SECURITY.md)。

---

## 开源许可

本项目采用 **MIT License** 开源，详见 [LICENSE](LICENSE)。
