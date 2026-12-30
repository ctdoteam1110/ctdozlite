# ctdozlite

**[Tiếng Việt](../../README.md)** · **[English](README_EN.md)** · **[한국어](README_KO.md)** · **[日本語](README_JA.md)** · **[简体中文](README_ZH.md)**

Electron이나 Chromium 없이 순수 **Rust**(`eframe`/`egui` + `ratatui`)로 구현되어 Zalo Web/PC API 및 WebSocket과 직접 통신하는 초경량 데스크톱 클라이언트입니다.

- **빠른 링크:** [공식 웹사이트](https://ctdozlite.ctdo.net/) · [GitHub Releases](https://github.com/ctdoteam1110/ctdozlite/releases) · [설치 가이드](../CAI_DAT.md) · [플러그인 마켓](../PLUGIN_MARKETPLACE.md) · [보안 및 `.ctdo` 가이드](../BAO_MAT_VA_MA_HOA.md)
- **이슈 등록 전 확인:** [기능 및 제한 사항](../TINH_NANG.md) · [알려진 문제](../DA_BIET.md) · [문제 해결](../KHAC_PHUC_SU_CO.md)

![중요 법적 면책 조항 및 지식재산권 안내](../assets/warning-ko.svg)

> [!CAUTION]
> **면책 조항:** 본 프로젝트는 순수 교육 및 프로토콜 상호운용성 연구 목적으로 제작된 **100% 비상업적 오픈소스**이며, **VNG Corporation 및 Zalo와 어떠한 제휴 관계도 없습니다**. 72시간 내 삭제 정책은 [법적 고지 및 감사의 말](#-법적-고지-및-감사의-말)을 참고하십시오.

![Windows에서 실행 중인 ctdozlite 네이티브 UI](../assets/demo-windows.png)

---

## v0.2.2-beta 주요 업데이트

- **최신 프리릴리스 ([`v0.2.2-beta`](https://github.com/ctdoteam1110/ctdozlite/releases/tag/v0.2.2-beta) — `eframe`/`egui 0.38.1`):**
  - **`.ctdo` AES-256-GCM 금고 & 순수 Rust SQLCipher 기록 암호화(선택) (`#446`):** 민감한 JSON(`*_threads.json`, 동기화 키, `llm_api_key`)을 검증 후 `.ctdo`로 자동 봉인합니다. 외부 OpenSSL 없이 SQLite/FTS5/WAL 전체를 4 KB 페이지 단위로 암호화하는 옵션을 제공하며, 언제든 `.db`로 복호화할 수 있습니다.
  - **바이너리 비대화 없는 커뮤니티 플러그인 마켓 (`#466`):** 사이드카 플러그인용 OS별 `platform_packages`, semver/`min_app_version` 검사, 압축 해제 후 SHA-256 및 manifest/tier/권한 일치 검증, Linux/macOS `chmod +x`, `storage.json`을 보존하는 안전한 롤백, 검색/카테고리 필터/권한 배지 UI 및 `.zip` 커밋을 차단하는 CI 검증기를 제공합니다([플러그인 마켓 가이드](../PLUGIN_MARKETPLACE.md)).
  - **선택형 P2P 보드게임 플러그인 (`#392`, `#465`):** Caro, Xiangqi, Chess를 `--features board-games` 뒤에 격리(기본 `default = []` 비활성, 릴리스 바이너리 **+0 KB**). 3계층 모두에서 그룹 초대를 차단하며 Linux CI로 검증합니다.
  - **Zalo PC 연락처·지도 카드, 업로드 진행 링 & 상태 센터 (`#454`–`#458`):** 파란 배너·QR·전화번호 복사/메시지 버튼이 있는 연락처 카드, 전체 폭 지도 카드(`Maps ↗`), 2줄 지도 뷰어 헤더·플로팅 독 및 `CARTO Voyager`/`OSM DE` 타일 폴백, FluentFlyout 업로드 진행 링 및 타이틀바 상태 센터, 투표 모달·사이드바 탭·최근 검색·우측 정보 패널 정렬 수정.
  - **메모리 최적화 및 안정성 수정 (`#445`, `#450`, `#459`, `#461`–`#463`):** 화면 밖 채팅 텍스처 해제 및 표시 크기 디코딩, `merge_thread_into` 통합, 높이 0으로 잘리던 이전 메시지 로드 버튼 복구, 그룹 아바타 즉시 갱신, `@Name ` 삽입 후 커서 위치 보정. 상세 내역: [Changelog v0.2.2-beta](../../CHANGELOG.md#022-beta---2026-12-30).
- **이전 정식 릴리스 ([`v0.2.1`](https://github.com/ctdoteam1110/ctdozlite/releases/tag/v0.2.1) · [`v0.2.0`](https://github.com/ctdoteam1110/ctdozlite/releases/tag/v0.2.0)):**
  - `v0.2.1`: 4청크 병렬 업로드 및 백그라운드 MD5, 순수 Rust `.jxl` 디코딩 및 PNG 디스크 캐시, CDN 리다이렉트(`dlfl.vn → flchat.vn`), 대화별 대기 첨부/음성 격리, 단조 증가 읽음 기준, 선명해진 PIN 잠금 모달, Excel 붙여넣기 모드(`image`/`text`/`ask`), 영어 UI 확장 및 Linux X11 대용량 이미지 클립보드 수정([Changelog v0.2.1](../../CHANGELOG.md#021---2026-12-29)).
  - `v0.2.0`: `egui 0.38.1` 업그레이드(대기 Private RAM **~10.6 – 12.9 MB**), 테마 및 확장 엔진, RTF 서식(`Ctrl+Shift+X`), 클래식 Zalo 이모티콘 약 85종, Windows 11 WinRT 토스트(`#288`), 작업 표시줄/Dock 미읽음 배지(`#354`), 5초 실행 취소 바, 악센트 무시 FTS5 검색 및 네이티브 웹캠 스트리밍. 기존 `egui 0.29`는 [`legacy/egui-0.29`](https://github.com/ctdoteam1110/ctdozlite/tree/legacy/egui-0.29)에 보존됩니다([Changelog v0.2.0](../../CHANGELOG.md#020---2026-12-23)).

## ⚡ 성능 요약 (`v0.1.4` → `v0.2.2-beta`)

| 항목 (Windows 11) | 공식 Electron 앱 | `ctdozlite` (Rust Native) |
| :--- | :--- | :--- |
| **대기 RAM (Private WS / 작업 관리자)** | 1,800 – 1,975 MB | **~10.6 – 12.9 MB** *(v0.2.0 `egui 0.38.1`; 사용 후 ~31 MB로 축소, 미디어 스크롤 최고 ~96.7 MB; `v0.2.2-beta` 화면 밖 텍스처 해제 `#445` — 95% 이상 절감)* |
| **대기 RAM (Total Working Set)** | 1,800 – 1,975 MB | **~25.7 – 30 MB** 대기 · **~70.7 MB** 30초 평균 *(v0.1.8: ~97 MB)* |
| **백그라운드 프로세스** | 7개 프로세스 | **단일 네이티브 프로세스 (1개)** |
| **바이너리 크기** | ~136 MB | **~47.6 MB** *(strip 시 ~17.2 MB)* |
| **창 초기 구동 시간** | 2.5 – 4.0초 | **~0.04 – 0.15초** |
| **런타임 의존성** | Chromium + Node.js | **순수 네이티브 바이너리** (영상 통화 시 `ffmpeg` 선택) |

---

## ✨ 주요 기능

- **실시간 메시징 및 미디어:** 1:1 및 그룹 채팅, 마이 클라우드, 답장/전달, 리액션, 그룹 투표(Polls), `@멘션`, `Ctrl+V` / `Cmd+V` 이미지 붙여넣기, 베트남어 스티커 추천, 40+ 포맷 PDF/SVG/Office/압축/코드 내장 미리보기.
- **듀얼 모바일 대화 동기화:** 순수 Rust 기반 iOS Sync V2(`#274`, 기본 Wasmtime 불필요) 및 Android Sync V1(RSA-2048 + AES-256 + LZMA2) 자동 전환.
- **3단계 스토리지 매니저 및 다중 계정:** 계정별 분리된 SQLite WAL(`accounts/<uin>_history.db`), **미디어 / 캐시 / 시스템** 용량 분리 관리, 원클릭 캐시 정리 및 저장 폴더 이동.
- **4자리 PIN 앱 잠금 및 시스템 트레이:** 빠른 잠금(`Ctrl+L`), 유휴/절전 시 자동 잠금, 알림 내용 숨김, Windows/Linux 트레이 지원.
- **바이너리 비대화 없는 플러그인 마켓 & 테마:** SHA-256 및 manifest 검증을 거친 레지스트리에서 OS별 사이드카 플러그인과 테마를 설치할 수 있습니다 — [docs/PLUGIN_MARKETPLACE.md](../PLUGIN_MARKETPLACE.md) 참고.
- **순수 Rust 1:1 VoIP & 듀얼 UI:** ZRTP, Opus 오디오, H.264 영상 통화 및 데스크톱 GUI(`egui`) / 터미널 TUI(`ratatui`), 로컬 REST/MCP 서버, Rhai 스크립트, 텔레그램 양방향 브리지 지원.

---

## 📥 다운로드 및 빠른 실행

**[GitHub Releases](https://github.com/ctdoteam1110/ctdozlite/releases)**에서 운영체제별 패키지를 다운로드할 수 있습니다:

| 운영체제 | 패키지 | 실행 방법 |
| :--- | :--- | :--- |
| **Windows** | `.exe` 설치형 / 포터블 `.exe` | 설치 프로그램 실행 또는 `ctdozlite.exe` 바로 실행 |
| **macOS** | `.dmg` (`arm64`, `x86_64`, Universal) | `.dmg` 마운트 후 `ctdozlite.app`을 `/Applications`로 이동 |
| **Linux** | `.deb`, `.rpm`, `.AppImage`, `.tar.gz` | 패키지 매니저 설치 또는 `chmod +x` 후 `.AppImage` 실행 |

| 주요 CLI 옵션 | 설명 |
| :--- | :--- |
| `ctdozlite --gui` | 데스크톱 GUI 모드 실행 *(기본값)* |
| `ctdozlite --tui --qr` | 터미널(TUI) 모드 실행 및 즉시 로그인 QR 생성 |
| `ctdozlite --data-dir <PATH> --gui` | 세션, DB, 미디어, 캐시 저장 경로 직접 지정 |
| `ctdozlite --logout` | 저장된 로컬 세션 삭제 후 종료 |

<details>
<summary><b>🛠️ 소스 코드에서 빌드하기 (Rust 1.75+ & CMake 3.15+)</b></summary>

```bash
git clone https://github.com/ctdoteam1110/ctdozlite.git
cd ctdozlite
CMAKE_POLICY_VERSION_MINIMUM=3.5 cargo build --release --locked --bin ctdozlite
# 선택형 P2P 보드게임 플러그인 포함 빌드 (기본 비활성):
# CMAKE_POLICY_VERSION_MINIMUM=3.5 cargo build --release --locked --features board-games --bin ctdozlite
```
</details>

---

## 🔒 보안 및 개인정보 보호

![보안 경고 — 세션 인증키 및 개인정보 보호](../assets/security-ko.svg)

> [!CAUTION]
> - **세션 파일 유출 주의 ([`SESSION_SECURITY.md`](../../SESSION_SECURITY.md)):** `session.json`은 `v0.1.7`부터 `session_vault`로 디스크 암호화되며(Windows DPAPI; macOS/Linux 기기·사용자 결합 AEAD 키), 재로그인 없이 계정에 접근할 수 있는 `zpw_sek`, `zpw_enk` 키가 포함되어 있습니다. `session.json`, `*.ctdo*`, `*.db*`, `app_settings.json`, `*.log` 파일을 **절대 공유하거나 이슈에 첨부·Git에 커밋하지 마십시오**. 유출 시 즉시 모바일 Zalo 앱에서 원격 로그아웃하십시오.
> - **로컬 우선 프라이버시:** 기본적으로 공식 Zalo 서버에만 연결되며, 사용자가 **AI 어시스턴트** 또는 **텔레그램 브리지**를 직접 활성화한 경우에만 지정한 서비스로 데이터가 전달됩니다.

### 로컬 `.ctdo` 암호화 (AES-256-GCM + 순수 Rust SQLCipher 4.21)

- **민감한 JSON 자동 암호화 (`accounts/<uin>_vault.ctdo` & `secrets.ctdo`):** 대화 요약, Sync V1/V2 식별 키, `llm_api_key`를 **AES-256-GCM**(저장마다 새 256비트 DEK + 12바이트 IV, UIN/용도 결합 AAD, DPAPI / Keychain / Secret Service 보호)으로 봉인합니다. 기존 평문 파일은 다시 읽어 검증한 뒤에만 삭제됩니다.
- **원클릭 대화 기록 DB 암호화(선택):** **설정(`⚙`) → 개인정보 보호 → 로컬 기록 암호화(`.ctdo`)**에서 **`.ctdo` 기록 암호화 켜기**를 누르면 모든 메시지, 악센트 무시 베트남어 **FTS5** 검색, **WAL**이 순수 Rust SQLCipher 4.21(**외부 OpenSSL 없음**)로 암호화되며 언제든 일반 `.db`로 복호화할 수 있습니다.

<img src="../assets/ctdo-vault-settings.png" width="760" alt="ctdozlite 로컬 기록 암호화(.ctdo) 설정">

👉 상세 가이드(베트남어), 무결성 검증 절차 및 위협 모델: **[docs/BAO_MAT_VA_MA_HOA.md](../BAO_MAT_VA_MA_HOA.md)**.

---

## 🏆 기여자 (Contributors)

### 💻 PR 및 코드 기여자

`ctdozlite`에 **147개의 병합된 Pull Request**를 기여해 주신 **35명**께 감사드립니다:

<a href="https://ctdozlite.ctdo.net/contributors.html#prs">
  <img src="../assets/pr-contributors.png" width="860" alt="ctdozlite PR 및 코드 기여자 아바타 목록">
</a>

### 🐛 Issue 및 버그 제보 기여자

**205개의 Issue**로 버그를 제보하고 아이디어를 제안해 주신 **94명**께 감사드립니다:

<a href="https://ctdozlite.ctdo.net/contributors.html#issues">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../assets/issue-leaderboard-dark.png">
    <source media="(prefers-color-scheme: light)" srcset="../assets/issue-leaderboard-light.png">
    <img src="../assets/issue-leaderboard-light.png" width="860" alt="ctdozlite Issue 기여자 리더보드">
  </picture>
</a>

👉 전체 기여자 검색 및 상세 현황: **[기여자 명예의 전당](https://ctdozlite.ctdo.net/contributors.html)**.

<details>
<summary><b>주요 기여자 상세 (Key Contributors)</b></summary>

| 기여자 | GitHub | 주요 기여 내역 |
| :--- | :--- | :--- |
| **TIPC1110** | [@TIPC1110](https://github.com/TIPC1110) | 핵심 아키텍처, VoIP 엔진, `egui` 프레임워크, 연락처/피드, 앱 잠금, 3단계 스토리지 매니저 및 릴리스 |
| **Đỗ Trung Thành** | [@thanhdo1110](https://github.com/thanhdo1110) | 모듈형 GUI, Atom One Dark, MCP/REST API, 예약 메시지, 자동 업데이터 및 25+ 이슈 해결 |
| **Thuong Tin** | [@thuongtin](https://github.com/thuongtin) | 10개 PR: `--data-dir`, macOS 헬퍼, 원자적 세션 저장, 미디어 캐시, 메시지 고유 식별 및 인용 점프 |
| **커뮤니티 핵심 기여자** | [@cuongdm75](https://github.com/cuongdm75) · [@Fin12n](https://github.com/Fin12n) · [@hoanglong149](https://github.com/hoanglong149) · [@ngxccc](https://github.com/ngxccc) · [@TraiNguyenVan](https://github.com/TraiNguyenVan) · [@ducseul](https://github.com/ducseul) · [@gr219](https://github.com/gr219) · [@GrootTheDeveloper](https://github.com/GrootTheDeveloper) · [@minhngoc2512](https://github.com/minhngoc2512) · [@Leoaxo098](https://github.com/Leoaxo098) · [@ziq3](https://github.com/ziq3) · [@NamGTitm](https://github.com/NamGTitm) · [@Keinamvy](https://github.com/Keinamvy) · [@NguyenThoaizippro](https://github.com/NguyenThoaizippro) · [@thanhtrieunguyen](https://github.com/thanhtrieunguyen) · [@teexiii](https://github.com/teexiii) · [@Trinity030-dev](https://github.com/Trinity030-dev) · [@bangpham9706](https://github.com/bangpham9706) · [@khonloi](https://github.com/khonloi) | 순수 Rust Sync V2(`#274`), macOS `Cmd+V`/`NSImage`(`#273`), 음소거 동기화 및 `download_dir`(`#269`, `#275`), 이미지 줌 25% 개선(`#282`), Sync V2 / TUI LLM 에이전트 / 텔레그램 브리지(`@hoanglong149`), 파일 카드/전달, Linux IME, 다중 계정, 트레이, Twemoji 및 투표 |

</details>

---

## 🙏 법적 고지 및 감사의 말

수천만 명의 사용자를 위한 메신저 플랫폼을 구축한 **VNG Corporation** 및 **Zalo** 개발팀에 깊이 감사드립니다.

- **독자 구현 및 상표권 안내:** 모든 코드는 정적 프로토콜 분석을 바탕으로 Rust로 처음부터 독자 작성되었으며, 릴리스에 Zalo 원본 바이너리를 포함하지 않습니다. `Zalo` 명칭은 호환 대상 설명 목적으로만 사용됩니다.
- **제3자 자산 및 72시간 내 조치 약속:** 테스트용 `src/assets/ami_fat_cat/` 자산은 권리자의 요청 시 즉시 삭제되며(기존 `web-bundle/` 디렉터리는 저장소에서 완전히 제거됨), VNG/Zalo 또는 권리자의 모든 정당한 요청(**GitHub Issues** 또는 이메일)에 **72시간 이내 응답 및 조치**합니다.

## 📜 라이선스

교육 및 시스템 엔지니어링 연구 목적으로 **[MIT](../../LICENSE-MIT) OR [Apache-2.0](../../LICENSE-APACHE)** 듀얼 라이선스 하에 배포됩니다.
