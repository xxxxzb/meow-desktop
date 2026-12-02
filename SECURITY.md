# 安全策略 (Security Policy)

## 支持的版本

目前项目处于 `0.1.x` 早期阶段，仅对最新发布的版本及 `main` 分支提供安全修复。

## 安全边界设计

Meow Desktop 在架构上对敏感数据与高权限操作设置了明确边界：

- **本地控制通道**：默认使用 Unix Domain Socket（`controller.sock`）配合 `0600` 权限生成的 Bearer Secret 与 `meow` 内核通信；敏感配置与订阅文件均采用 `0600` 原子写入。
- **离线订阅转换**：节点分享链接（`ss://`、`trojan://`、`vless://`、`vmess://`、`hysteria2://`、`hy2://`、`anytls://`）及 Base64 订阅全部在本地离线解析，不会向任何第三方转换服务发送节点凭据。
- **特权 TUN 守护进程（`meow-helper`）**：桌面端不向 Helper 传递任意可执行文件路径；Helper 仅接受 `.tar.gz` 发布归档，执行无符号链接检查、独立校验 SHA-256 与版本下限，并对 `allow-lan` 允许网段与 `listeners` 配置执行白名单约束。
- **全工作区零 `unsafe`**：Workspace 启用 `unsafe_code = "forbid"`。

## 报告安全漏洞

如果你发现了潜在的安全漏洞（尤其是涉及 `meow-helper` 提权边界、本地控制接口鉴权、系统代理配置或敏感凭据泄漏的问题），**请不要在公开 Issue 中披露细节**。

请通过以下方式私密反馈：

1. 使用 GitHub 仓库的 **Security → Advisories → Report a vulnerability**（Private Vulnerability Reporting）提交报告。
2. 在报告中尽量提供：受影响版本、复现步骤、潜在影响范围，以及（如有）建议修复方向。

我们会在收到报告后尽快确认并沟通修复时间表，修复发布前请协助保持保密。
