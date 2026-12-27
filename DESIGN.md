# Design System — ctdozlite messenger (Retro 2010 Desktop)

## Visual World

Nostalgic Windows Vista / Windows 7 **ctdozlite messenger** two-window desktop architecture rendered natively via Blood `pkg/ui` (Direct3D 12 + DirectWrite).

- **Multi-window topology**:
  - `WinId.BuddyList` (`320 × 680`, parked right at `x=860, y=70`): narrow vertical Login / Buddy List home base.
  - `WinId.Chat` (`670 × 550`, popped left at `x=160, y=120`): independent tabbed IM Conversation window; closing it preserves the Buddy List.
- **Material language**: Two-stop vertical glass gradients (`ui.Gradient`), pure `#FFFFFF` recessed list and chat paper framed by crisp `1px` steel borders (`#8EA8C6`), `2–4px` sharp classic radii, line-by-line chat transcripts (zero chat bubbles), right-hand `108px` dual `92×92` avatar rail, and bespoke procedural glossy RGBA raster icons (`ym_icons.blood`, zero unicode emoji stand-ins).

## Color Skins (`YmTheme`)

| Token | Vista Blue (Default, YM10/11) | Silver Slate (YM11) | Sakura Pastel (YM10) | Classic XP Purple (YM7/8) |
|---|---|---|---|---|
| Header Gradient | `#BED8F5 → #DDEBF9` | `#AEAFB8 → #DCDDE2` | `#FBCFAE → #FADBEA` | `#8F8AD1 → #5E58A6` |
| Active Tab Gradient | `#FFF1A8 → #F5C242` | `#FFFFFF → #D5D8E0` | `#D7F2B8 → #A6DC7C` | `#FFFFFF → #ECEBF5` |
| Idle Tab Gradient | `#EDF4FC → #CFE0F3` | `#ECEEF2 → #CFD2DA` | `#FBD6E4 → #F2B2CA` | `#DFDDF0 → #C8C5E3` |
| Send Button Gradient | `#E6F3FE → #B8D8F7` | `#F4F5F7 → #D2D5DD` | `#FCE8F2 → #F4C2DA` | `#EBE9F8 → #C6C2E8` |
| Chrome / Rail BG | `#DCE8F6` / `#D8E5F4` | `#DDDFE5` / `#D5D8DF` | `#FBEAEF` / `#F8E0EA` | `#E6E4F2` / `#DCD9EC` |
| Paper Surface | `#FFFFFF` | `#FFFFFF` | `#FFFFFF` | `#FFFFFF` |
| Group Heading / Link | `#1E5AA8` / `#1D5FB8` | `#334155` / `#1D4ED8` | `#8B2F68` / `#9D174D` | `#52308A` / `#2563EB` |
| Outgoing / Peer Nick | `#5B21B6` / `#1D4ED8` | `#4C1D95` / `#1E40AF` | `#9D174D` / `#4338CA` | `#6D28D9` / `#1D4ED8` |
| Sticky Pin Note | `#FFF9DB` (`#DEC05C`) | `#FFFBEB` (`#D9C270`) | `#FFF9DB` (`#E6C76A`) | `#FFF9DB` (`#DEC05C`) |
| BUZZ!!! Callout | `#E11D48` on `#FFF1F2` | `#DC2626` on `#FEF2F2` | `#E11D48` on `#FFF1F2` | `#E11D48` on `#FFF1F2` |

## Typography

DirectWrite system UI faces (`ui.FACE_REGULAR`, `ui.FACE_SEMIBOLD`, `ui.FACE_MONO` strictly for Wire Inspector telemetry):
- Header brand: `13.5–14.5pt` SemiBold
- Menu / Tabs / Buddy nick: `11.5–12.5pt` Regular/SemiBold
- IM transcript body: user-adjustable `13pt` / `15pt` / `17pt` (default `13pt`), Bold toggle supported
- Toolbar icon labels & timestamps: `10.5–11.0pt` Regular
- BUZZ!!! emphasis: `14.5pt` SemiBold Crimson

## Iconography (`ym_icons.blood`)

20 procedural anti-aliased RGBA bitmaps uploaded per native window via `ui.Window.upload_image`:
- Identity & status: `y_logo` (32px), `smiley_online` (32px), `smiley_offline` (32px), `badge_busy` (24px), `badge_idle` (24px), `avatar_self` (64px), `avatar_peer` (64px)
- IM toolbar & controls: `ic_video`, `ic_voice`, `ic_imv`, `ic_activities`, `ic_photos` (32px), `ic_add_user` (28px), `ic_search`, `ic_audible`, `ic_font_t`, `ic_buzz`, `ic_clip`, `ic_avatar_toggle`, `ic_shield` (24px).
