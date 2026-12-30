# ctdozlite

**[Tiếng Việt](../../README.md)** · **[English](README_EN.md)** · **[한국어](README_KO.md)** · **[日本語](README_JA.md)** · **[简体中文](README_ZH.md)**

ElectronやChromiumを一切使わず、純**Rust**（`eframe`/`egui` + `ratatui`）でZalo Web/PC APIおよびWebSocketと直接通信する超軽量デスクトップクライアントです。

- **クイックリンク:** [公式サイト](https://ctdozlite.ctdo.net/) · [GitHub Releases](https://github.com/ctdoteam1110/ctdozlite/releases) · [導入ガイド](../CAI_DAT.md) · [プラグインストア](../PLUGIN_MARKETPLACE.md) · [セキュリティと `.ctdo`](../BAO_MAT_VA_MA_HOA.md)
- **Issue作成前の確認:** [機能と制限](../TINH_NANG.md) · [既知の問題](../DA_BIET.md) · [トラブルシューティング](../KHAC_PHUC_SU_CO.md)

![重要なお知らせ — 免責事項および知的財産権](../assets/warning-ja.svg)

> [!CAUTION]
> **免責事項:** 本プロジェクトは学習およびプロトコル互換性研究のみを目的とした**完全非営利のオープンソース**であり、**VNG Corporation および Zalo とは一切関係ありません**。72時間以内の削除対応方針は[法的事項と謝辞](#-法的事項と謝辞)をご覧ください。

![Windows上のctdozliteネイティブUI](../assets/demo-windows.png)

---

## v0.2.2-beta の主な新機能

- **最新プレリリース ([`v0.2.2-beta`](https://github.com/ctdoteam1110/ctdozlite/releases/tag/v0.2.2-beta) — `eframe`/`egui 0.38.1`):**
  - **`.ctdo` AES-256-GCM Vault ＆ 純Rust SQLCipher 履歴暗号化(任意) (`#446`):** 機密 JSON（`*_threads.json`、同期鍵、`llm_api_key`）を書き込み検証後に `.ctdo` へ自動封入。外部 OpenSSL なしで SQLite/FTS5/WAL 全体を 4 KB ページ単位で暗号化でき、いつでも `.db` へ復号できます。
  - **バイナリ肥大化ゼロのコミュニティプラグインストア (`#466`):** サイドカープラグイン向けの OS 別 `platform_packages`、semver/`min_app_version` チェック、展開後の SHA-256・manifest/tier/権限一致検証、Linux/macOS の `chmod +x`、`storage.json` を保持するロールバック、検索・カテゴリフィルタ・権限バッジ UI、`.zip` コミットを拒否する CI バリデータを整備（[プラグインストアガイド](../PLUGIN_MARKETPLACE.md)）。
  - **任意の P2P ボードゲームプラグイン (`#392`, `#465`):** Caro・シャンチー・チェスを `--features board-games` で分離（既定 `default = []` でオフ、リリースバイナリ **+0 KB**）。3層すべてでグループ招待をブロックし Linux CI で検証します。
  - **Zalo PC 風連絡先・地図カード、アップロード進捗リング ＆ ステータスセンター (`#454`–`#458`):** 青バナー・QR・メッセージ/電話番号コピー付きの連絡先カード、フルブリード地図カード（`Maps ↗`）、2行ヘッダー＋フローティングドック＋`CARTO Voyager`/`OSM DE` フォールバック、FluentFlyout 風アップロード進捗リングとタイトルバーステータスセンター、投票モーダル・サイドバータブ・最近検索・右情報ドロワー整列を修正。
  - **メモリ最適化と安定性修正 (`#445`, `#450`, `#459`, `#461`–`#463`):** 画面外チャットテクスチャ解放と表示サイズデコード、`merge_thread_into` 統合、高さ 0 で切れていた過去ログ読込ボタン復旧、グループアバター即時更新、`@Name ` 挿入後のキャレット位置修正。詳細: [Changelog v0.2.2-beta](../../CHANGELOG.md#022-beta---2026-12-30)。
- **以前の正式リリース ([`v0.2.1`](https://github.com/ctdoteam1110/ctdozlite/releases/tag/v0.2.1) · [`v0.2.0`](https://github.com/ctdoteam1110/ctdozlite/releases/tag/v0.2.0)):**
  - `v0.2.1`: 4チャンク並列アップロード＆バックグラウンド MD5、純Rust `.jxl` デコード＆PNG ディスクキャッシュ、CDN リダイレクト（`dlfl.vn → flchat.vn`）、スレッド別添付/音声保持、単調増加既読基準、PIN ロックモーダル改善、Excel 貼付モード（`image`/`text`/`ask`）、英語 UI 拡充、Linux X11 大容量画像クリップボード修正（[Changelog v0.2.1](../../CHANGELOG.md#021---2026-12-29)）。
  - `v0.2.0`: `egui 0.38.1` 移行（待機 Private RAM **約 10.6 – 12.9 MB**）、テーマ＆拡張機能エンジン、RTF 書式（`Ctrl+Shift+X`）、クラシック Zalo 絵文字約 85 種、Windows 11 WinRT トースト（`#288`）、タスクバー/Dock 未読バッジ（`#354`）、5秒元に戻すバー、アクセント無視 FTS5 検索、ネイティブ Webカメラ配信。旧 `egui 0.29` は [`legacy/egui-0.29`](https://github.com/ctdoteam1110/ctdozlite/tree/legacy/egui-0.29) に保持（[Changelog v0.2.0](../../CHANGELOG.md#020---2026-12-23)）。

## ⚡ パフォーマンス比較 (`v0.1.4` → `v0.2.2-beta`)

| 指標 (Windows 11) | 公式 Electron 版 | `ctdozlite` (Rust Native) |
| :--- | :--- | :--- |
| **待機時 RAM (Private WS / タスクマネージャー)** | 1,800 – 1,975 MB | **約 10.6 – 12.9 MB** *(v0.2.0 `egui 0.38.1`; 操作後 ~31 MB に縮小、画像スクロール最大 ~96.7 MB; `v0.2.2-beta` で画面外テクスチャ解放 `#445` — 95%以上削減)* |
| **待機時 RAM (Total Working Set)** | 1,800 – 1,975 MB | **約 25.7 – 30 MB** 待機 · **約 70.7 MB** 30秒平均 *(v0.1.8: 約 97 MB)* |
| **常駐プロセス数** | 7 プロセス | **単一ネイティブプロセス (1個)** |
| **バイナリサイズ** | 約 136 MB | **約 47.6 MB** *(strip 時 約 17.2 MB)* |
| **ウィンドウ起動時間** | 2.5 – 4.0 秒 | **約 0.04 – 0.15 秒** |
| **ランタイム依存** | Chromium + Node.js | **純ネイティブバイナリ**（ビデオ通話のみ `ffmpeg` 任意） |

---

## ✨ 主な特徴

- **リアルタイムチャット＆メディア:** 1対1・グループ・My Cloud、引用返信、転送、リアクション、グループ投票（Polls）、UTF-16 `@メンション`、`Ctrl+V` / `Cmd+V` 画像貼り付け、スタンプ候補表示、40+形式の PDF/SVG/Office/圧縮/コード 内蔵プレビュー。
- **デュアル履歴同期 (Sync V2 / V1):** 純Rust製 iOS Sync V2（`#274`、デフォルトで Wasmtime 不要）と Android Sync V1（RSA-2048 + AES-256 + LZMA2）の自動フォールバック。
- **3層ストレージ管理＆マルチアカウント:** アカウント別 SQLite WAL（`accounts/<uin>_history.db`）、**メディア / キャッシュ / システム**容量の可視化・一括削除・保存先フォルダ移動。
- **4桁PINロック＆システムトレイ:** クイックロック（`Ctrl+L`）、アイドル/スリープ時の自動ロック、通知内容の秘匿、Windows/Linux トレイ常駐。
- **ゼロ肥大プラグインストア＆テーマ:** SHA-256 / manifest 検証済みレジストリから OS 別サイドカープラグインやテーマを本体を肥大化させずに導入できます — [docs/PLUGIN_MARKETPLACE.md](../PLUGIN_MARKETPLACE.md) を参照。
- **純Rust製 VoIP ＆ デュアルUI:** ZRTP・Opus音声・H.264映像通話、GUI（`egui`）/ TUI（`ratatui`）、ローカル REST/MCP サーバー、Rhai スクリプト、Telegram 双方向ブリッジ。

---

## 📥 インストールと使い方

**[GitHub Releases](https://github.com/ctdoteam1110/ctdozlite/releases)** から各OS向けのビルド済みパッケージを入手できます:

| OS | パッケージ | 導入手順 |
| :--- | :--- | :--- |
| **Windows** | `.exe` インストーラー / ポータブル `.exe` | インストーラー実行、または `ctdozlite.exe` を直接起動 |
| **macOS** | `.dmg` (`arm64`, `x86_64`, Universal) | `.dmg` を開き `ctdozlite.app` を `/Applications` へコピー |
| **Linux** | `.deb`, `.rpm`, `.AppImage`, `.tar.gz` | パッケージ導入、または `chmod +x` 後に `.AppImage` を実行 |

| 主な CLI オプション | 説明 |
| :--- | :--- |
| `ctdozlite --gui` | デスクトップ GUI で起動 *(デフォルト)* |
| `ctdozlite --tui --qr` | ターミナル UI で起動しログイン QR を表示 |
| `ctdozlite --data-dir <PATH> --gui` | セッション・DB・メディア・キャッシュの保存先を指定 |
| `ctdozlite --logout` | 保存済みセッションを削除して終了 |

<details>
<summary><b>🛠️ ソースコードからビルド (Rust 1.75+ & CMake 3.15+)</b></summary>

```bash
git clone https://github.com/ctdoteam1110/ctdozlite.git
cd ctdozlite
CMAKE_POLICY_VERSION_MINIMUM=3.5 cargo build --release --locked --bin ctdozlite
# 任意の P2P ボードゲームプラグイン付きビルド（既定ではオフ）:
# CMAKE_POLICY_VERSION_MINIMUM=3.5 cargo build --release --locked --features board-games --bin ctdozlite
```
</details>

---

## 🔒 セキュリティとプライバシー

![セキュリティ警告 — セッション鍵とローカルデータ保護](../assets/security-ja.svg)

> [!CAUTION]
> - **セッション鍵の厳重管理 ([`SESSION_SECURITY.md`](../../SESSION_SECURITY.md)):** `session.json`（`v0.1.7` より `session_vault` により暗号化保存 — Windows DPAPI / macOS・Linux 環境鍵）には再認証なしでアカウントへアクセスできる `zpw_sek` / `zpw_enk` が含まれます。`session.json`、`*.ctdo*`、`*.db*`、`app_settings.json`、`*.log` を**絶対に共有・Issue添付・Gitコミットしないでください**。漏洩時はスマホ版 Zalo から直ちにセッションを解除してください。
> - **ローカルファースト設計:** デフォルトの通信先は公式 Zalo サーバーのみです。**AIアシスタント**や **Telegram ブリッジ**をご自身で有効化した場合に限り、指定先へデータが送信されます。

### ローカル `.ctdo` 暗号化 (AES-256-GCM + 純Rust SQLCipher 4.21)

- **機密 JSON の自動暗号化 (`accounts/<uin>_vault.ctdo` & `secrets.ctdo`):** スレッド要約、Sync V1/V2 鍵、`llm_api_key` を **AES-256-GCM**（保存ごとに新規 256bit DEK + 12B IV、UIN/用途別 AAD、DPAPI / Keychain / Secret Service で保護）で封入します。旧平文ファイルは再読込検証後にのみ削除されます。
- **ワンクリック履歴 DB 暗号化（任意）:** **設定(`⚙`) → プライバシー → ローカル履歴暗号化(`.ctdo`)** で **`.ctdo` 履歴暗号化を有効化** をクリックすると、全メッセージ・アクセント無視ベトナム語 **FTS5** 検索・**WAL** を純Rust SQLCipher 4.21（**外部 OpenSSL 不要**）で暗号化でき、いつでも通常 `.db` へ復号できます。

<img src="../assets/ctdo-vault-settings.png" width="760" alt="ctdozlite ローカル履歴暗号化(.ctdo)設定">

👉 詳細ガイド（ベトナム語）・整合性検証手順・脅威モデル: **[docs/BAO_MAT_VA_MA_HOA.md](../BAO_MAT_VA_MA_HOA.md)**。

---

## 🏆 貢献者 (Contributors)

### 💻 PR・コード貢献者

`ctdozlite` へ **147件のマージ済み Pull Request** を貢献してくださった **35名** の皆様に感謝します：

<a href="https://ctdozlite.ctdo.net/contributors.html#prs">
  <img src="../assets/pr-contributors.png" width="860" alt="ctdozlite PR・コード貢献者アバター一覧">
</a>

### 🐛 Issue・バグ報告貢献者

**205件の Issue** で不具合報告・改善提案をしてくださった **94名** の皆様に感謝します：

<a href="https://ctdozlite.ctdo.net/contributors.html#issues">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../assets/issue-leaderboard-dark.png">
    <source media="(prefers-color-scheme: light)" srcset="../assets/issue-leaderboard-light.png">
    <img src="../assets/issue-leaderboard-light.png" width="860" alt="ctdozlite Issue 貢献者ランキング">
  </picture>
</a>

👉 全貢献者の検索・詳細一覧: **[Contributors Wall](https://ctdozlite.ctdo.net/contributors.html)**。

<details>
<summary><b>主な貢献者詳細 (Key Contributors)</b></summary>

| 貢献者 | GitHub | 主な貢献内容 |
| :--- | :--- | :--- |
| **TIPC1110** | [@TIPC1110](https://github.com/TIPC1110) | コア設計、VoIPエンジン、`egui` 基盤、連絡先/フィード、PINロック、3層ストレージ管理、リリース |
| **Đỗ Trung Thành** | [@thanhdo1110](https://github.com/thanhdo1110) | モジュラーGUI、Atom One Dark、MCP/REST API、予約送信、自動更新、25件以上のIssue修正 |
| **Thuong Tin** | [@thuongtin](https://github.com/thuongtin) | 10件のPR: `--data-dir`、macOSヘルパー、アトミック保存、メディアキャッシュ、メッセージID重複排除 |
| **コミュニティ主要貢献者** | [@cuongdm75](https://github.com/cuongdm75) · [@Fin12n](https://github.com/Fin12n) · [@hoanglong149](https://github.com/hoanglong149) · [@ngxccc](https://github.com/ngxccc) · [@TraiNguyenVan](https://github.com/TraiNguyenVan) · [@ducseul](https://github.com/ducseul) · [@gr219](https://github.com/gr219) · [@GrootTheDeveloper](https://github.com/GrootTheDeveloper) · [@minhngoc2512](https://github.com/minhngoc2512) · [@Leoaxo098](https://github.com/Leoaxo098) · [@ziq3](https://github.com/ziq3) · [@NamGTitm](https://github.com/NamGTitm) · [@Keinamvy](https://github.com/Keinamvy) · [@NguyenThoaizippro](https://github.com/NguyenThoaizippro) · [@thanhtrieunguyen](https://github.com/thanhtrieunguyen) · [@teexiii](https://github.com/teexiii) · [@Trinity030-dev](https://github.com/Trinity030-dev) · [@bangpham9706](https://github.com/bangpham9706) · [@khonloi](https://github.com/khonloi) | 純Rust Sync V2（`#274`）、macOS `Cmd+V`/`NSImage`（`#273`）、ミュート同期＆`download_dir`（`#269`, `#275`）、画像ズーム25%調整（`#282`）、Sync V2 / TUI LLMエージェント / Telegram連携（`@hoanglong149`）、ファイルカード/転送、Linux IME、マルチアカウント、トレイ、Twemoji＆投票 |

</details>

---

## 🙏 法的事項と謝辞

数千万人のユーザーを支えるプラットフォームを構築された **VNG Corporation** および **Zalo** 開発チームに深く敬意と感謝を表します。

- **独自実装と商標について:** すべてのコードはプロトコル互換性研究のため Rust でゼロから記述されており、リリース物に Zalo の固有バイナリは含まれません。`Zalo` の名称は互換対象を示す記述的用途にのみ使用しています。
- **第三者素材および72時間以内の対応:** テスト用スタンプ `src/assets/ami_fat_cat/` は権利者の要請があり次第直ちに削除し（旧 `web-bundle/` ディレクトリはリポジトリから完全削除済み）、VNG/Zalo や権利者からの正当な要請には **72時間以内に回答・対応**します。

## 📜 ライセンス

学習およびシステムエンジニアリング研究目的のもと、**[MIT](../../LICENSE-MIT) OR [Apache-2.0](../../LICENSE-APACHE)** のデュアルライセンスで配布されています。
