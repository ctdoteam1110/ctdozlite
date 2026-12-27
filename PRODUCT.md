# Product

<!-- impeccable:product-schema 1 -->

## Platform

adaptive

## Users

Vietnamese desktop chat users who use Zalo daily and want a lightweight, native, nostalgic 2010 multi-window desktop messenger experience instead of heavy Electron web wrappers.

## Product Purpose

`ctdozlite-blood` is a native Windows desktop Zalo PC client built in Blood 0.0.25 (`pkg/ui` Direct3D 12 / DirectWrite, `pkg/http`, `pkg/image`, native Win32 FFI). It authenticates via real Zalo QR login, synchronizes real Zalo friends, groups, Cloud của tôi history, recent OA/DM threads, and live long-polling messages (`lp_chat`), sends real AES-CBC encrypted 1-1 and group messages, and protects user presence via client-side Privacy Guard (`typing` / `delivered` / `seen`) while faithfully recreating the classic 2010 desktop messenger experience.

## Positioning

True native multi-window **ctdozlite messenger** desktop client (separate narrow Buddy List window + separate IM Conversation window) powered by a real Zalo protocol/crypto engine in Blood, with zero Electron/Node runtime overhead and authentic Vista/Win7/XP desktop themes.

## Operating Context

Windows 10/11 desktop usage alongside work and browsing: a persistent narrow Buddy List (`~310px` wide) stays parked at the edge of the screen; clicking a contact opens or focuses a dedicated IM Conversation window (`~640x540`) without blocking the Buddy List. Closing the IM window leaves the Buddy List running; signing out returns cleanly to the QR Login window.

## Capabilities and Constraints

- **Confirmed live Zalo protocol**: QR login (`reqqr`, `chk_wait_scan`, `chk_wait_cfirm` with 512×512 PNG decode), `getLoginInfo` (`ParamCipher` v2 + `zpw_service_map_v3`), `getfriends` multi-host failover, `POST /api/message/sms`, typed JSON session persistence (`blood_session.json`), Privacy Guard config.
- **Confirmed demo preview mode**: Accessible directly from the QR Login window via a one-click preview action with nostalgic Vietnamese sample buddies, IM log lines, BUZZ, file/contact/photo items, and reversible via Sign Out.
- **Technical constraints**: Pure Blood 0.0.25 using `pkg/ui` (`ui.app.Runner` multi-window, `ui.Gradient`, `Window.upload_image` RGBA textures), `pkg/http`, and `pkg/image`. Must pass `blood check`, `blood test`, and build a standalone `ctdozlite-blood.exe`.
- **Undecided / future**: Real-time incoming WebSocket push loop, actual voice/video WebRTC media, and real file upload/download endpoints remain local UI affordances for now.

## Brand Commitments

- Branded exclusively as **ctdozlite messenger** (`C!` emblem, `ctdozlite messenger` title & header, `Contacts` / `Updates` tabs, `Video Call / Voice Call / Scenes / Activities / Photos` toolbar) with zero third-party trademarks.
- Built-in `Themes` switcher honoring the user's 5 reference screenshots: Blue Vista (YM 10/11 default), Silver Slate (YM 11), Sakura Pastel (YM 10), and Classic XP Purple (YM 7/8).

## Evidence on Hand

- 5 user-supplied reference screenshots of classic 2006–2011 multi-window desktop messenger clients.
- Live verified Zalo QR HTTPS smoke test (`512x512` PNG decode, `EXIT=0`), live multi-source sync test (`--sync-test`), and 8 passing offline unit/headless UI tests in `protocol_tests.blood`.

## Product Principles

1. **Two windows, one mental model**: The narrow Buddy List is home base; the IM Conversation window is an independent workspace opened on demand.
2. **Authentic retro desktop craft over modern SaaS clichés**: Line-by-line transcripts, recessed borders, glossy two-stop Vista gradients, procedural raster icons (no emoji stand-ins), and the dual right-hand avatar column.
3. **Real protocol, honest affordances**: Live Zalo QR login, contacts, encrypted send, and Privacy Guard remain first-class; preview/demo mode is clearly labeled and one click from real login.
4. **Fast, native, low-footprint**: Pure Blood compiled binary with zero Electron/Chromium processes.
