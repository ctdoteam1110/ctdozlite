# ctdozlite

**[Tiếng Việt](../../README.md)** · **[English](README_EN.md)** · **[한국어](README_KO.md)** · **[日本語](README_JA.md)** · **[简体中文](README_ZH.md)**

纯 **Rust**（`eframe`/`egui` + `ratatui`）编写的超轻量 Zalo 桌面客户端，直接连接 Zalo Web/PC API 与 WebSocket —— **无 Electron、无 Chromium、无 Node.js**。

- **快捷入口：** [项目官网](https://ctdozlite.ctdo.net/) · [GitHub Releases](https://github.com/ctdoteam1110/ctdozlite/releases) · [安装指南](../CAI_DAT.md) · [插件市场](../PLUGIN_MARKETPLACE.md) · [安全与 `.ctdo` 指南](../BAO_MAT_VA_MA_HOA.md)
- **提交 Issue 前请查阅：** [功能与限制](../TINH_NANG.md) · [已知问题](../DA_BIET.md) · [故障排除](../KHAC_PHUC_SU_CO.md)

![重要声明 —— 免责条款与知识产权说明](../assets/warning-zh.svg)

> [!CAUTION]
> **免责声明：** 本项目仅用于技术学习与协议互操作性研究，**100% 非商业开源**（无收费、无广告、无遥测），且**与 VNG Corporation 或 Zalo 无任何关联**。72 小时响应下架承诺详见[法律声明与致谢](#-法律声明与致谢)。

![Windows 上的 ctdozlite 原生界面](../assets/demo-windows.png)

---

## v0.2.2-beta 更新亮点

- **最新预览版 ([`v0.2.2-beta`](https://github.com/ctdoteam1110/ctdozlite/releases/tag/v0.2.2-beta) — `eframe`/`egui 0.38.1`):**
  - **`.ctdo` AES-256-GCM 保险箱与可选纯 Rust SQLCipher 历史加密 (`#446`):** 在写入校验通过后自动将敏感 JSON（`*_threads.json`、同步密钥、`llm_api_key`）封装为 `.ctdo`；支持一键以 4 KB 页加密全部 SQLite/FTS5/WAL（**零外部 OpenSSL 依赖**，可随时解密回 `.db`）。
  - **零膨胀社区插件市场 (`#466`):** 为 sidecar 插件提供分平台 `platform_packages`、semver/`min_app_version` 校验、解压后 SHA-256 与 manifest/tier/权限一致性核验、Linux/macOS 自动 `chmod +x`、保留 `storage.json` 的安全回滚，以及搜索/分类筛选/权限徽章 UI 与拒绝提交 `.zip` 的 CI 校验脚本（[插件市场指南](../PLUGIN_MARKETPLACE.md)）。
  - **可选 P2P 桌游插件 (`#392`, `#465`):** Caro、中国象棋与国际象棋置于 `--features board-games` 下（`default = []` 默认关闭，发行二进制 **+0 KB**），在三层同时拦截群邀请并由 Linux CI 校验。
  - **Zalo PC 风格名片/地图卡片、上传进度环与状态中心 (`#454`–`#458`):** 蓝色横幅名片（含 QR 与发消息/复制号码）、全幅地图卡片（`Maps ↗`）、双行地图查看器头部＋浮动工具栏与 `CARTO Voyager`/`OSM DE` 瓦片备源；FluentFlyout 上传进度环与标题栏状态中心；修复投票弹窗塌陷、侧边栏标签、最近搜索与右侧群信息面板对齐。
  - **内存优化与稳定性修复 (`#445`, `#450`, `#459`, `#461`–`#463`):** 释放视口外聊天纹理并按显示尺寸解码、统一 `merge_thread_into`、修复高度被裁为 0 的加载更早消息按钮、即时刷新群头像及修复插入 `@Name ` 后的光标位置。详见 [Changelog v0.2.2-beta](../../CHANGELOG.md#022-beta---2026-12-30)。
- **此前正式版 ([`v0.2.1`](https://github.com/ctdoteam1110/ctdozlite/releases/tag/v0.2.1) · [`v0.2.0`](https://github.com/ctdoteam1110/ctdozlite/releases/tag/v0.2.0)):**
  - `v0.2.1`: 4 分片并发上传与后台 MD5、纯 Rust `.jxl` 解码与 PNG 磁盘缓存、CDN 重定向（`dlfl.vn → flchat.vn`）、按会话隔离待发附件/语音、单调已读水位、锐利 PIN 锁弹窗、Excel 粘贴模式（`image`/`text`/`ask`）、英文界面扩充与 Linux X11 大图剪贴板修复（[Changelog v0.2.1](../../CHANGELOG.md#021---2026-12-29)）。
  - `v0.2.0`: 升级至 `egui 0.38.1`（待机 Private RAM **~10.6 – 12.9 MB**）、主题与扩展引擎、RTF 格式（`Ctrl+Shift+X`）、约 85 个经典 Zalo 表情、Windows 11 WinRT 通知（`#288`）、任务栏/Dock 未读角标（`#354`）、5 秒撤回撤销栏、无音调 FTS5 搜索与原生摄像头推流。旧版 `egui 0.29` 保留于 [`legacy/egui-0.29`](https://github.com/ctdoteam1110/ctdozlite/tree/legacy/egui-0.29)（[Changelog v0.2.0](../../CHANGELOG.md#020---2026-12-23)）。

## ⚡ 实测性能对比 (`v0.1.4` → `v0.2.2-beta`)

| 指标 (Windows 11) | 官方 Electron 客户端 | `ctdozlite` (Rust 原生) |
| :--- | :--- | :--- |
| **待机内存 (Private WS / 任务管理器)** | 1,800 – 1,975 MB | **~10.6 – 12.9 MB** *(v0.2.0 `egui 0.38.1`; 操作后自动回落至 ~31 MB，浏览媒体峰值 ~96.7 MB; `v0.2.2-beta` 释放视口外纹理 `#445` — 节省 >95%)* |
| **待机内存 (Total Working Set)** | 1,800 – 1,975 MB | **~25.7 – 30 MB** 待机 · **~70.7 MB** 30 秒均值 *(v0.1.8: ~97 MB)* |
| **后台进程数** | 7 个进程 | **单一原生进程 (1 个)** |
| **二进制体积** | ~136 MB | **~47.6 MB** *(strip 后 ~17.2 MB)* |
| **窗口冷启动耗时** | 2.5 – 4.0 秒 | **~0.04 – 0.15 秒** |
| **运行时依赖** | Chromium + Node.js | **纯原生二进制**（仅视频通话可选依赖 `ffmpeg`） |

---

## ✨ 核心功能亮点

- **实时聊天与富媒体：** 单聊、群聊、我的云盘、引用回复、转发、表情回应、群投票（Polls）、UTF-16 `@提及`、`Ctrl+V` / `Cmd+V` 粘贴截图、越南语贴纸联想，以及内置 40+ 格式 PDF/SVG/Office/压缩包/代码预览。
- **双端历史消息同步：** 纯 Rust 实现的 iOS Sync V2（`#274`，默认无需 Wasmtime），超时自动回退至 Android Sync V1（RSA-2048 + AES-256 + LZMA2）。
- **三层存储管理与多账号：** 按账号隔离 SQLite WAL（`accounts/<uin>_history.db`），清晰拆分 **媒体 / 缓存 / 系统数据** 占用，支持一键清理缓存与迁移存储目录。
- **4 位 PIN 应用锁与系统托盘：** 快捷锁定（`Ctrl+L`）、空闲/休眠自动上锁、锁屏隐藏通知内容，支持 Windows 与 Linux 原生托盘。
- **零膨胀插件市场与主题：** 通过经 SHA-256 与 manifest 校验的注册表按需安装主题与分平台 sidecar 插件，不增大主程序体积 — 详见 [docs/PLUGIN_MARKETPLACE.md](../PLUGIN_MARKETPLACE.md)。
- **纯 Rust 音视频通话与双界面：** 原生 ZRTP、Opus 音频与 H.264 视频通话；同时提供 `egui` 桌面界面与 `ratatui` 终端界面、本地 REST/MCP 服务、Rhai 脚本及 Telegram 双向桥接。

---

## 📥 下载安装与常用命令

前往 **[GitHub Releases](https://github.com/ctdoteam1110/ctdozlite/releases)** 下载对应系统的预编译包：

| 操作系统 | 安装包类型 | 使用方式 |
| :--- | :--- | :--- |
| **Windows** | `.exe` 安装版 / 便携版 `.exe` | 运行安装程序或直接打开 `ctdozlite.exe` |
| **macOS** | `.dmg` (`arm64`, `x86_64`, Universal) | 打开 `.dmg`，将 `ctdozlite.app` 拖入 `/Applications` |
| **Linux** | `.deb`, `.rpm`, `.AppImage`, `.tar.gz` | 使用包管理器安装，或 `chmod +x` 后直接运行 `.AppImage` |

| 常用 CLI 参数 | 说明 |
| :--- | :--- |
| `ctdozlite --gui` | 启动桌面图形界面 *(默认)* |
| `ctdozlite --tui --qr` | 启动终端界面 (TUI) 并立即生成登录二维码 |
| `ctdozlite --data-dir <PATH> --gui` | 自定义会话、数据库、媒体与缓存目录 |
| `ctdozlite --logout` | 清除本地登录会话并退出 |

<details>
<summary><b>🛠️ 从源码编译 (Rust 1.75+ & CMake 3.15+)</b></summary>

```bash
git clone https://github.com/ctdoteam1110/ctdozlite.git
cd ctdozlite
CMAKE_POLICY_VERSION_MINIMUM=3.5 cargo build --release --locked --bin ctdozlite
# 可选包含 P2P 桌游插件（默认关闭以保持精简体积）：
# CMAKE_POLICY_VERSION_MINIMUM=3.5 cargo build --release --locked --features board-games --bin ctdozlite
```
</details>

---

## 🔒 安全与数据隐私

![安全警告 —— 会话密钥保护与本地数据隐私](../assets/security-zh.svg)

> [!CAUTION]
> - **保护会话凭证 ([`SESSION_SECURITY.md`](../../SESSION_SECURITY.md))：** 从 `v0.1.7` 起 `session.json` 由 `session_vault` 加密落盘（Windows DPAPI；macOS/Linux 绑定机器与用户的 AEAD 密钥），内含免密访问账号的 `zpw_sek`、`zpw_enk` 密钥。**严禁分享、附带至 Issue 或向 Git 提交** `session.json`、`*.ctdo*`、`*.db*`、`app_settings.json`、`*.log`。若意外泄露，请立即在手机端 Zalo 远程退出登录。
> - **本地优先隐私：** 默认仅连接 Zalo 官方服务器；仅当您主动启用 **AI 助手** 或 **Telegram 桥接** 时，对应数据才会发往您自行配置的服务。

### 本地 `.ctdo` 加密 (AES-256-GCM + 纯 Rust SQLCipher 4.21)

- **敏感 JSON 自动加密 (`accounts/<uin>_vault.ctdo` & `secrets.ctdo`)：** 会话摘要、Sync V1/V2 身份密钥与 `llm_api_key` 均使用 **AES-256-GCM**（每次保存新生成 256-bit DEK + 12B IV，绑定 UIN/用途 AAD，由 DPAPI / Keychain / Secret Service 保护）封装。旧明文文件仅在读回校验成功后才删除。
- **一键加密历史数据库（可选）：** 打开 **设置(`⚙`) → 隐私 → 本地历史加密(`.ctdo`)**，点击 **开启 `.ctdo` 历史加密**，即可用纯 Rust SQLCipher 4.21（**零外部 OpenSSL**）加密全部消息、无音调越南语 **FTS5** 索引与 **WAL**，并可随时解密回 `.db`。

<img src="../assets/ctdo-vault-settings.png" width="760" alt="ctdozlite 本地历史加密(.ctdo)设置">

👉 完整指南（越南语）、完整性校验流程与威胁模型：**[docs/BAO_MAT_VA_MA_HOA.md](../BAO_MAT_VA_MA_HOA.md)**。

---

## 🏆 贡献者 (Contributors)

### 💻 PR 与代码贡献者

感谢 **35 位贡献者** 为 `ctdozlite` 贡献了 **147 个已合并的 Pull Request**：

<a href="https://ctdozlite.ctdo.net/contributors.html#prs">
  <img src="../assets/pr-contributors.png" width="860" alt="ctdozlite PR 与代码贡献者头像墙">
</a>

### 🐛 Issue 与问题反馈贡献者

感谢 **94 位贡献者** 提交了 **205 个 Issue** 帮助改进 `ctdozlite`：

<a href="https://ctdozlite.ctdo.net/contributors.html#issues">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../assets/issue-leaderboard-dark.png">
    <source media="(prefers-color-scheme: light)" srcset="../assets/issue-leaderboard-light.png">
    <img src="../assets/issue-leaderboard-light.png" width="860" alt="ctdozlite Issue 贡献者排行榜">
  </picture>
</a>

👉 查看完整可搜索的贡献者目录：**[Contributors Wall](https://ctdozlite.ctdo.net/contributors.html)**。

<details>
<summary><b>核心贡献者详情 (Key Contributors)</b></summary>

| 贡献者 | GitHub | 主要贡献 |
| :--- | :--- | :--- |
| **TIPC1110** | [@TIPC1110](https://github.com/TIPC1110) | 核心协议架构、VoIP 引擎、`egui` 框架、通讯录/动态、PIN 应用锁、三层存储管理与版本发布 |
| **Đỗ Trung Thành** | [@thanhdo1110](https://github.com/thanhdo1110) | 模块化 GUI、Atom One Dark、MCP/REST API、定时消息、自动更新器及修复 25+ 项 Issue |
| **Thuong Tin** | [@thuongtin](https://github.com/thuongtin) | 10 项 PR：`--data-dir`、macOS 辅助组件、原子会话写入、媒体缓存、消息唯一标识去重与引用跳转 |
| **社区核心贡献** | [@cuongdm75](https://github.com/cuongdm75) · [@Fin12n](https://github.com/Fin12n) · [@hoanglong149](https://github.com/hoanglong149) · [@ngxccc](https://github.com/ngxccc) · [@TraiNguyenVan](https://github.com/TraiNguyenVan) · [@ducseul](https://github.com/ducseul) · [@gr219](https://github.com/gr219) · [@GrootTheDeveloper](https://github.com/GrootTheDeveloper) · [@minhngoc2512](https://github.com/minhngoc2512) · [@Leoaxo098](https://github.com/Leoaxo098) · [@ziq3](https://github.com/ziq3) · [@NamGTitm](https://github.com/NamGTitm) · [@Keinamvy](https://github.com/Keinamvy) · [@NguyenThoaizippro](https://github.com/NguyenThoaizippro) · [@thanhtrieunguyen](https://github.com/thanhtrieunguyen) · [@teexiii](https://github.com/teexiii) · [@Trinity030-dev](https://github.com/Trinity030-dev) · [@bangpham9706](https://github.com/bangpham9706) · [@khonloi](https://github.com/khonloi) | 纯 Rust Sync V2（`#274`）、macOS `Cmd+V`/`NSImage`（`#273`）、静音同步与 `download_dir`（`#269`、`#275`）、图片滚轮缩放步进修复（`#282`）、Sync V2 / TUI LLM 助手 / Telegram 桥接（`@hoanglong149`）、文件卡片/转发、Linux 输入法修复、多账号、托盘、Twemoji 与群投票 |

</details>

---

## 🙏 法律声明与致谢

衷心感谢 **VNG Corporation** 与 **Zalo** 团队打造了服务数千万用户的优秀即时通讯平台。

- **独立重写与商标声明：** 所有代码均基于公开协议学习，使用 Rust 从零独立实现，发布包中不含任何 Zalo 专有二进制文件。`Zalo` 名称仅作协议兼容性的描述性说明。
- **第三方素材与 72 小时处理承诺：** 测试贴纸 `src/assets/ami_fat_cat/` 归原权利人所有，如有要求将立即移除（旧版 `web-bundle/` 目录已从仓库彻底删除）；收到 VNG/Zalo 或权利人通过 **GitHub Issues** 或维护者邮箱提出的合法请求后，承诺在 **72 小时内响应并执行**。

## 📜 开源许可证

基于 **[MIT](../../LICENSE-MIT) OR [Apache-2.0](../../LICENSE-APACHE)** 双重许可证分发，仅供学术交流与系统工程研究。
