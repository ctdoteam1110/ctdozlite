# ctdozlite

**[Tiếng Việt](../../README.md)** · **[English](README_EN.md)** · **[한국어](README_KO.md)** · **[日本語](README_JA.md)** · **[简体中文](README_ZH.md)**

A lightweight, pure **Rust** Zalo Desktop client (`eframe`/`egui` + `ratatui`) communicating directly with Zalo Web/PC APIs and WebSockets — **zero Electron, zero Chromium, zero Node.js**.

- **Quick Links:** [Website](https://ctdozlite.ctdo.net/) · [GitHub Releases](https://github.com/ctdoteam1110/ctdozlite/releases) · [Install Guide](../CAI_DAT.md) · [Plugin Marketplace](../PLUGIN_MARKETPLACE.md) · [Security & `.ctdo` Guide](../BAO_MAT_VA_MA_HOA.md)
- **Before Opening an Issue:** [Features & Limits](../TINH_NANG.md) · [Known Issues](../DA_BIET.md) · [Troubleshooting](../KHAC_PHUC_SU_CO.md)

![Important Legal Disclaimer & IP Notice](../assets/warning-en.svg)

> [!CAUTION]
> **Disclaimer:** Developed strictly for educational and protocol-interoperability research. **100% non-commercial** (no fees, ads, or telemetry) and **not affiliated with VNG Corporation or Zalo**. Full legal & 72h takedown terms in [Legal & Acknowledgements](#-legal--acknowledgements).

![ctdozlite Native UI on Windows](../assets/demo-windows.png)

---

## What's New in v0.2.2-beta

- **Latest Pre-release ([`v0.2.2-beta`](https://github.com/ctdoteam1110/ctdozlite/releases/tag/v0.2.2-beta) — `eframe`/`egui 0.38.1`):**
  - **`.ctdo` AES-256-GCM Vault & Opt-in Pure-Rust SQLCipher History Encryption (`#446`):** Automatically seals sensitive JSON (`*_threads.json`, sync identity keys, `llm_api_key`) into `.ctdo` after verified writes; optional 4 KB page-level encryption for SQLite/FTS5/WAL with **zero external OpenSSL** and one-click decrypt back to `.db`.
  - **Zero-Bloat Community Plugin Marketplace (`#466`):** Per-OS `platform_packages` for sidecar plugins, semver/`min_app_version` checks, post-extract SHA-256 + manifest/tier/permission parity verification, Unix `chmod +x`, rollback-safe upgrades preserving `storage.json`, search/category UI filters, permission badges, and CI registry validator rejecting `.zip` commits ([Plugin Marketplace Guide](../PLUGIN_MARKETPLACE.md)).
  - **Optional P2P Board Games Plugin (`#392`, `#465`):** Caro, Xiangqi, and Chess gated behind `--features board-games` (OFF in `default = []`, **+0 KB** to release binaries), blocking group invites across all 3 layers with Linux CI coverage.
  - **Zalo PC Contact/Map Cards, Upload Progress Ring & Status Center (`#454`–`#458`):** Blue banner Contact cards with QR and Copy Phone/Message actions; full-bleed Map cards with `Maps ↗`, 2-line map viewer header + floating dock + `CARTO Voyager`/`OSM DE` tile fallbacks; FluentFlyout upload progress ring + title-bar Status Center; fixed Poll modal collapse, sidebar tabs, recent search history, and Right Info Drawer symmetry.
  - **Memory & Stability Fixes (`#445`, `#450`, `#459`, `#461`–`#463`):** Off-screen chat texture eviction + display-size decoding, unified `merge_thread_into`, restored clipped load-older pill, instant group avatar refresh, and caret placement after `@Name ` insertion. See [Changelog v0.2.2-beta](../../CHANGELOG.md#022-beta---2026-12-30).
- **Previous Official Releases ([`v0.2.1`](https://github.com/ctdoteam1110/ctdozlite/releases/tag/v0.2.1) · [`v0.2.0`](https://github.com/ctdoteam1110/ctdozlite/releases/tag/v0.2.0)):**
  - `v0.2.1`: 4-chunk parallel uploads with background MD5, pure-Rust `.jxl` decoding & PNG disk cache, CDN redirect handling (`dlfl.vn → flchat.vn`), thread-scoped pending attachments/voice notes, monotonic read watermark, sharper PIN Lock modal, Excel paste modes (`image`/`text`/`ask`), English UI expansion, and Linux X11 large-image clipboard fix. See [Changelog v0.2.1](../../CHANGELOG.md#021---2026-12-29).
  - `v0.2.0`: `egui 0.38.1` upgrade (cutting idle private RAM to **~10.6 – 12.9 MB**), Theme & Extension engine, RTF formatting (`Ctrl+Shift+X`), ~85 classic Zalo emoticons, Windows 11 WinRT Toasts (`#288`), Taskbar/Dock unread badges (`#354`), 5s message Undo bar, accent-insensitive FTS5 search, and native webcam streaming. Legacy `egui 0.29` is preserved on [`legacy/egui-0.29`](https://github.com/ctdoteam1110/ctdozlite/tree/legacy/egui-0.29). See [Changelog v0.2.0](../../CHANGELOG.md#020---2026-12-23).

## ⚡ Performance Snapshot (`v0.1.4` → `v0.2.2-beta`)

| Metric (Windows 11) | Official Electron Client | `ctdozlite` (Rust Native) |
| :--- | :--- | :--- |
| **Idle RAM (Private WS / Task Manager)** | 1,800 – 1,975 MB | **~10.6 – 12.9 MB** *(v0.2.0 `egui 0.38.1`; trims back to ~31 MB after use, ~96.7 MB peak scrolling media; `v0.2.2-beta` evicts off-screen textures `#445` — >95% less RAM)* |
| **Idle RAM (Total Working Set)** | 1,800 – 1,975 MB | **~25.7 – 30 MB** idle · **~70.7 MB** 30s avg *(v0.1.8: ~97 MB)* |
| **Background Processes** | 7 processes | **1 single native process** |
| **Binary Size** | ~136 MB | **~47.6 MB** *(~17.2 MB stripped)* |
| **Cold Window Startup** | 2.5 – 4.0 s | **~0.04 – 0.15 s** |
| **Runtime Dependencies** | Chromium + Node.js | **Pure native binary** (optional `ffmpeg` for video calls) |

---

## ✨ Key Highlights

- **Real-Time Messaging & Rich Media:** 1-on-1, Groups, My Cloud, quote-replies, forwarding, reactions (`❤️` hover bar), Group Polls, UTF-16 `@mention`, `Ctrl+V` / `Cmd+V` clipboard images, Vietnamese sticker auto-suggest, and built-in 40+ format PDF/SVG/Office/Archive/Code preview.
- **Dual Mobile History Sync:** Pure-Rust iOS Sync V2 ([#274](https://github.com/ctdoteam1110/ctdozlite/pull/274), no Wasmtime required by default) with automatic fallback to Android Sync V1 (RSA-2048 + AES-256 + LZMA2).
- **3-Tier Storage Manager & Multi-Account:** Per-account SQLite WAL (`accounts/<uin>_history.db`), separated **Media / Cache / System** storage breakdown, one-click cache cleanup, and storage folder relocation.
- **4-Digit PIN App Lock & System Tray:** Quick lock (`Ctrl+L`), idle/sleep auto-lock, redacted notifications, and native Windows/Linux system tray support.
- **Pure Rust 1-on-1 VoIP:** Native signaling, ZRTP handshake, `cpal` + `opus` audio, and H.264 RTP/RTCP video calls.
- **Zero-Bloat Plugin Marketplace & Themes:** Install community themes and OS-specific sidecar plugins from a SHA-256/manifest-verified registry without bloating the core binary — see [docs/PLUGIN_MARKETPLACE.md](../PLUGIN_MARKETPLACE.md).
- **GUI + TUI + Automation:** Desktop `egui` (Dark/Light) or terminal `ratatui` UI, local REST/MCP JSON-RPC 2.0 server, Rhai scripts, scheduled messages, and 2-way Telegram ↔ Zalo bridge.

---

## 📥 Installation & Quick Start

Download prebuilt packages from **[GitHub Releases](https://github.com/ctdoteam1110/ctdozlite/releases)**:

| OS | Package | Quick Start |
| :--- | :--- | :--- |
| **Windows** | `.exe` Setup / Portable `.exe` | Run installer or launch `ctdozlite.exe` directly |
| **macOS** | `.dmg` (`arm64`, `x86_64`, Universal) | Mount `.dmg` and drag `ctdozlite.app` to `/Applications` |
| **Linux** | `.deb`, `.rpm`, `.AppImage`, `.tar.gz` | Install via `apt`/`dnf` or `chmod +x` and run `.AppImage` |

| CLI Command | Description |
| :--- | :--- |
| `ctdozlite --gui` | Launch desktop GUI *(default)* |
| `ctdozlite --tui --qr` | Launch Terminal UI and request login QR immediately |
| `ctdozlite --data-dir <PATH> --gui` | Use a custom folder for session, DB, media, and cache |
| `ctdozlite --logout` | Clear saved local session and exit |

<details>
<summary><b>🛠️ Build from Source (Rust 1.75+ & CMake 3.15+)</b></summary>

```bash
git clone https://github.com/ctdoteam1110/ctdozlite.git
cd ctdozlite
CMAKE_POLICY_VERSION_MINIMUM=3.5 cargo build --release --locked --bin ctdozlite
# Optional P2P board games plugin (disabled by default to keep binaries lean):
# CMAKE_POLICY_VERSION_MINIMUM=3.5 cargo build --release --locked --features board-games --bin ctdozlite
```
</details>

---

## 🔒 Security & Data Privacy

![Security Warning — Session Credentials & Privacy](../assets/security-en.svg)

> [!CAUTION]
> - **Protect [`SESSION_SECURITY.md`](../../SESSION_SECURITY.md):** `session.json` (encrypted at rest from `v0.1.7` via `session_vault` — Windows DPAPI; OS Keychain / Secret Service AEAD on macOS/Linux) stores live tokens (`zpw_sek`, `zpw_enk`, IMEI) granting immediate session access. **Never share, attach to Issues, or commit** `session.json`, `*.ctdo*`, `*.db*`, `app_settings.json`, or `*.log`. If exposed, revoke the session immediately from Zalo Mobile (*Settings → Account & Security → Login History*).
> - **Local-First Privacy:** By default, `ctdozlite` connects only to official Zalo endpoints. Chat content is sent externally **only** if you explicitly enable the **AI Assistant** or **Telegram Bridge**.

### Local `.ctdo` Encryption (AES-256-GCM + Pure-Rust SQLCipher 4.21)

- **Automatic Sensitive JSON Vault (`accounts/<uin>_vault.ctdo` & `secrets.ctdo`):** Thread summaries, Sync V1/V2 identity keys, and `llm_api_key` are sealed with **AES-256-GCM** (fresh 256-bit DEK + 12-byte IV per save, UIN/purpose-bound AAD, wrapped via DPAPI / Keychain / Secret Service). Legacy plaintext files are removed only after read-back verification.
- **One-Click History Database Encryption (Opt-in):** Open **Settings (`⚙`) → Privacy → Local History Encryption (`.ctdo`)** and click **Enable `.ctdo` history encryption** to encrypt all messages, accent-insensitive Vietnamese **FTS5** search, and **WAL** using pure-Rust SQLCipher 4.21 (**zero external OpenSSL**), with one-click decrypt back to plain `.db` anytime.

<img src="../assets/ctdo-vault-settings.png" width="760" alt="ctdozlite local history encryption (.ctdo) setting">

👉 Full Vietnamese guide, integrity verification flow, and threat model: **[docs/BAO_MAT_VA_MA_HOA.md](../BAO_MAT_VA_MA_HOA.md)**.

---

## 🏆 Contributors

### 💻 PR & Code Contributors

Thanks to **35 contributors** who contributed **147 merged Pull Requests** to `ctdozlite`:

<a href="https://ctdozlite.ctdo.net/contributors.html#prs">
  <img src="../assets/pr-contributors.png" width="860" alt="ctdozlite PR and code contributors avatar wall">
</a>

### 🐛 Issue & Bug Report Contributors

Thanks to **94 contributors** who filed **205 Issues** to make `ctdozlite` more reliable:

<a href="https://ctdozlite.ctdo.net/contributors.html#issues">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../assets/issue-leaderboard-dark.png">
    <source media="(prefers-color-scheme: light)" srcset="../assets/issue-leaderboard-light.png">
    <img src="../assets/issue-leaderboard-light.png" width="860" alt="ctdozlite issue contributors leaderboard">
  </picture>
</a>

👉 Full searchable directory & live stats: **[Contributors Wall](https://ctdozlite.ctdo.net/contributors.html)**.

<details>
<summary><b>Key Contributors Details</b></summary>

| Contributor | GitHub | Key Contributions |
| :--- | :--- | :--- |
| **TIPC1110** | [@TIPC1110](https://github.com/TIPC1110) | Core architecture, VoIP engine, `egui` shell, Contacts/Feed, App Lock, 3-tier Storage Manager & releases |
| **Đỗ Trung Thành** | [@thanhdo1110](https://github.com/thanhdo1110) | Modular GUI, Atom One Dark, MCP/REST API, Message Scheduler, Auto-Updater & 25+ Issue fixes |
| **Thuong Tin** | [@thuongtin](https://github.com/thuongtin) | 10 PRs: `--data-dir`, macOS helpers, atomic session, media cache, updater, message identity & quote jump |
| **Community Core** | [@cuongdm75](https://github.com/cuongdm75) · [@Fin12n](https://github.com/Fin12n) · [@hoanglong149](https://github.com/hoanglong149) · [@ngxccc](https://github.com/ngxccc) · [@TraiNguyenVan](https://github.com/TraiNguyenVan) · [@ducseul](https://github.com/ducseul) · [@gr219](https://github.com/gr219) · [@GrootTheDeveloper](https://github.com/GrootTheDeveloper) · [@minhngoc2512](https://github.com/minhngoc2512) · [@Leoaxo098](https://github.com/Leoaxo098) · [@ziq3](https://github.com/ziq3) · [@NamGTitm](https://github.com/NamGTitm) · [@Keinamvy](https://github.com/Keinamvy) · [@NguyenThoaizippro](https://github.com/NguyenThoaizippro) · [@thanhtrieunguyen](https://github.com/thanhtrieunguyen) · [@teexiii](https://github.com/teexiii) · [@Trinity030-dev](https://github.com/Trinity030-dev) · [@bangpham9706](https://github.com/bangpham9706) · [@khonloi](https://github.com/khonloi) | Pure-Rust Sync V2 (`#274`), macOS `Cmd+V`/`NSImage` (`#273`), mute sync & `download_dir` (`#269`, `#275`), 25%-notch image zoom (`#282`), Sync V2 / TUI LLM Agent / Telegram bridge (`@hoanglong149`), quote/forward/file cards, Linux IME, multi-account, Tray, Twemoji & Polls |

</details>

---

## 🙏 Legal & Acknowledgements

We thank **VNG Corporation** and the **Zalo** team for building the platform serving millions of users.

- **Independent Reimplementation & Trademarks:** Written from scratch in Rust via static protocol study for interoperability research. We claim no rights to the `Zalo` name/logo (used descriptively only) and redistribute no Zalo binaries in releases.
- **Third-Party Assets:** UI test stickers in `src/assets/ami_fat_cat/` belong to their respective owners and will be **removed immediately** upon request. The legacy `web-bundle/` directory has been removed from this repository.
- **72-Hour Takedown Commitment:** Legitimate requests from VNG Corporation, Zalo representatives, or rights holders via **GitHub Issues** or maintainer email will receive a response and action within **72 hours**.

## 📜 License

Dual-licensed under **[MIT](../../LICENSE-MIT) OR [Apache-2.0](../../LICENSE-APACHE)** for educational and systems-engineering research.
