use super::*;

fn settings_btn_fill_secondary(pal: &ThemePalette) -> Color32 {
    if pal.is_dark {
        pal.bg_hover
    } else {
        pal.bg_input_track
    }
}

fn settings_btn_primary(
    ui: &mut egui::Ui,
    label: impl Into<String>,
    pal: &ThemePalette,
) -> egui::Response {
    let btn = egui::Button::new(
        RichText::new(label.into())
            .size(12.5)
            .color(pal.primary_fg)
            .strong(),
    )
    .fill(pal.primary)
    .stroke(Stroke::NONE)
    .corner_radius(CornerRadius::same(8))
    .wrap_mode(egui::TextWrapMode::Extend)
    .min_size(Vec2::new(0.0, 30.0));
    ui.add(btn).on_hover_cursor(CursorIcon::PointingHand)
}

fn settings_btn_secondary(
    ui: &mut egui::Ui,
    label: impl Into<String>,
    pal: &ThemePalette,
) -> egui::Response {
    let btn = egui::Button::new(
        RichText::new(label.into())
            .size(12.5)
            .color(pal.text_primary),
    )
    .fill(settings_btn_fill_secondary(pal))
    .stroke(Stroke::new(1.0_f32, pal.border))
    .corner_radius(CornerRadius::same(8))
    .wrap_mode(egui::TextWrapMode::Extend)
    .min_size(Vec2::new(0.0, 30.0));
    ui.add(btn).on_hover_cursor(CursorIcon::PointingHand)
}

fn settings_btn_accent(
    ui: &mut egui::Ui,
    label: impl Into<String>,
    pal: &ThemePalette,
) -> egui::Response {
    let accent_fg = if pal.is_dark {
        pal.primary_hover
    } else {
        pal.primary
    };
    let btn = egui::Button::new(
        RichText::new(label.into())
            .size(12.5)
            .color(accent_fg)
            .strong(),
    )
    .fill(pal.soft_tint(pal.primary))
    .stroke(Stroke::new(1.0_f32, pal.soft_stroke(pal.primary)))
    .corner_radius(CornerRadius::same(8))
    .wrap_mode(egui::TextWrapMode::Extend)
    .min_size(Vec2::new(0.0, 30.0));
    ui.add(btn).on_hover_cursor(CursorIcon::PointingHand)
}

fn settings_btn_danger(
    ui: &mut egui::Ui,
    label: impl Into<String>,
    pal: &ThemePalette,
) -> egui::Response {
    let btn = egui::Button::new(
        RichText::new(label.into())
            .size(12.5)
            .color(pal.danger_text)
            .strong(),
    )
    .fill(pal.soft_tint(pal.danger))
    .stroke(Stroke::new(1.0_f32, pal.soft_stroke(pal.danger)))
    .corner_radius(CornerRadius::same(8))
    .wrap_mode(egui::TextWrapMode::Extend)
    .min_size(Vec2::new(0.0, 30.0));
    ui.add(btn).on_hover_cursor(CursorIcon::PointingHand)
}

fn settings_pill_btn(
    ui: &mut egui::Ui,
    label: &str,
    selected: bool,
    pal: &ThemePalette,
) -> egui::Response {
    let sel_fg = if pal.is_dark {
        pal.primary_hover
    } else {
        pal.primary
    };
    let text = if selected {
        RichText::new(label)
            .size(11.5)
            .color(sel_fg)
            .strong()
    } else {
        RichText::new(label).size(11.5).color(pal.text_primary)
    };
    let btn = egui::Button::new(text)
        .fill(if selected {
            pal.bg_selected
        } else {
            settings_btn_fill_secondary(pal)
        })
        .stroke(Stroke::new(
            1.0_f32,
            if selected { pal.primary } else { pal.border },
        ))
        .corner_radius(CornerRadius::same(8))
        .wrap_mode(egui::TextWrapMode::Extend)
        .min_size(Vec2::new(0.0, 28.0));
    ui.add(btn).on_hover_cursor(CursorIcon::PointingHand)
}

fn settings_card_frame(pal: &ThemePalette) -> egui::Frame {
    egui::Frame::NONE
        .fill(pal.bg_elevated)
        .stroke(Stroke::new(
            1.0_f32,
            pal.border.gamma_multiply(if pal.is_dark { 0.85 } else { 0.78 }),
        ))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(16, 12))
}

fn settings_section_header(
    ui: &mut egui::Ui,
    width: f32,
    title: &str,
    subtitle: Option<&str>,
    right_badge: Option<&str>,
    pal: &ThemePalette,
) {
    ui.allocate_ui(Vec2::new(width, 20.0), |ui| {
        ui.set_width(width);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(title)
                    .color(pal.text_primary)
                    .size(12.5)
                    .strong(),
            );
            if let Some(badge) = right_badge {
                if !badge.is_empty() {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        egui::Frame::NONE
                            .fill(pal.bg_elevated)
                            .stroke(Stroke::new(1.0_f32, pal.border.gamma_multiply(0.8)))
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(Margin::symmetric(7, 2))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(badge).size(11.5).color(pal.text_muted),
                                );
                            });
                    });
                }
            }
        });
    });
    if let Some(sub) = subtitle {
        if !sub.is_empty() {
            ui.add_space(2.0);
            ui.label(RichText::new(sub).color(pal.text_muted).size(11.5));
        }
    }
    ui.add_space(6.0);
}

fn settings_row_divider(ui: &mut egui::Ui, width: f32, pal: &ThemePalette) {
    ui.add_space(6.0);
    let (r, _) = ui.allocate_exact_size(Vec2::new(width, 1.0), Sense::hover());
    ui.painter().line_segment(
        [r.left_center(), r.right_center()],
        Stroke::new(
            1.0_f32,
            pal.border.gamma_multiply(if pal.is_dark { 0.50 } else { 0.45 }),
        ),
    );
    ui.add_space(6.0);
}

fn settings_toggle_row(
    ui: &mut egui::Ui,
    card_w: f32,
    title: &str,
    subtitle: Option<&str>,
    value: &mut bool,
    pal: &ThemePalette,
) -> egui::Response {
    let text_w = (card_w - 56.0).max(140.0);
    let has_sub = subtitle.is_some_and(|s| !s.is_empty());
    let mut toggle_resp: Option<egui::Response> = None;
    ui.allocate_ui(Vec2::new(card_w, 22.0), |ui| {
        ui.set_width(card_w);
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_max_width(text_w);
                let lbl = if has_sub {
                    RichText::new(title).color(pal.text_primary).size(13.0).strong()
                } else {
                    RichText::new(title).color(pal.text_primary).size(13.0)
                };
                ui.label(lbl);
                if let Some(sub) = subtitle {
                    if !sub.is_empty() {
                        ui.add_space(2.0);
                        ui.label(RichText::new(sub).color(pal.text_muted).size(11.5));
                    }
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                toggle_resp = Some(render_toggle_switch(ui, value, pal));
            });
        });
    });
    toggle_resp.unwrap_or_else(|| ui.allocate_response(Vec2::ZERO, Sense::hover()))
}

fn settings_radio_row(
    ui: &mut egui::Ui,
    card_w: f32,
    selected: bool,
    title: &str,
    subtitle: Option<&str>,
    pal: &ThemePalette,
) -> bool {
    let text_w = (card_w - 42.0).max(140.0);
    let has_sub = subtitle.is_some_and(|s| !s.is_empty());
        let row_resp = clickable_full_row(ui, pal, |ui| {
        ui.set_width(card_w);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(10.0, 0.0);
            let (circle_r, _) = ui.allocate_exact_size(Vec2::new(18.0, 20.0), Sense::hover());
            let c = circle_r.center();
            if selected {
                ui.painter()
                    .circle_stroke(c, 7.0, Stroke::new(1.5_f32, pal.primary));
                ui.painter().circle_filled(c, 3.5, pal.primary);
            } else {
                ui.painter()
                    .circle_stroke(c, 7.0, Stroke::new(1.2_f32, pal.border));
            }
            if has_sub {
                ui.vertical(|ui| {
                    ui.set_max_width(text_w);
                    let title_rt = if selected {
                        RichText::new(title).color(pal.text_primary).size(13.0).strong()
                    } else {
                        RichText::new(title).color(pal.text_primary).size(13.0)
                    };
                    ui.label(title_rt);
                    if let Some(sub) = subtitle {
                        if !sub.is_empty() {
                            ui.add_space(2.0);
                            ui.label(RichText::new(sub).color(pal.text_muted).size(11.5));
                        }
                    }
                });
            } else {
                ui.add(
                    egui::Label::new(RichText::new(title).color(pal.text_primary).size(13.0))
                        .wrap(),
                );
            }
        });
    });
    row_resp.clicked()
}

fn settings_slider_row(
    ui: &mut egui::Ui,
    card_w: f32,
    title: &str,
    value: &mut f32,
    range: (f32, f32, f32),
    display_text: &str,
    pal: &ThemePalette,
) -> bool {
    let (min, max, step) = range;
    let mut changed = false;
    let enabled = ui.is_enabled();
    let (lo, hi) = if max > min { (min, max) } else { (min, min + 1.0) };
    let span = hi - lo;
    let t = ((*value - lo) / span).clamp(0.0, 1.0);
    ui.allocate_ui(Vec2::new(card_w, 26.0), |ui| {
        ui.set_width(card_w);
        ui.horizontal(|ui| {
            ui.label(RichText::new(title).color(pal.text_primary).size(12.5));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(10.0, 0.0);
                egui::Frame::NONE
                    .fill(pal.bg_input_track)
                    .stroke(Stroke::new(1.0_f32, pal.border.gamma_multiply(0.75)))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::symmetric(6, 3))
                    .show(ui, |ui| {
                        ui.add_sized(
                            Vec2::new(44.0, 16.0),
                            egui::Label::new(
                                RichText::new(display_text)
                                    .size(11.5)
                                    .strong()
                                    .color(if enabled {
                                        pal.text_secondary
                                    } else {
                                        pal.text_muted
                                    }),
                            ),
                        );
                    });

                let sense = if enabled {
                    Sense::click_and_drag()
                } else {
                    Sense::hover()
                };
                let (slider_rect, resp) = ui.allocate_exact_size(Vec2::new(164.0, 22.0), sense);
                let resp = if enabled {
                    resp.on_hover_cursor(CursorIcon::PointingHand)
                } else {
                    resp
                };
                let mut cur_t = t;
                if enabled && (resp.clicked() || resp.dragged()) {
                    if let Some(pos) = resp.interact_pointer_pos() {
                        let usable_w = (slider_rect.width() - 14.0).max(1.0);
                        let norm = ((pos.x - (slider_rect.left() + 7.0)) / usable_w).clamp(0.0, 1.0);
                        let raw = lo + norm * span;
                        let snapped = if step > 0.0 {
                            ((raw / step).round() * step).max(lo).min(hi)
                        } else {
                            raw.max(lo).min(hi)
                        };
                        if (snapped - *value).abs() > f32::EPSILON {
                            *value = snapped;
                            changed = true;
                        }
                        cur_t = ((*value - lo) / span).clamp(0.0, 1.0);
                    }
                }

                let track_h = 4.0_f32;
                let track_rect = Rect::from_min_max(
                    Pos2::new(slider_rect.left() + 7.0, slider_rect.center().y - track_h * 0.5),
                    Pos2::new(slider_rect.right() - 7.0, slider_rect.center().y + track_h * 0.5),
                );
                ui.painter()
                    .rect_filled(track_rect, CornerRadius::same(2), pal.bg_input_track);
                let fill_w = (track_rect.width() * cur_t).max(0.0);
                if fill_w > 0.5 {
                    let active_rect =
                        Rect::from_min_size(track_rect.min, Vec2::new(fill_w, track_h));
                    let fill_col = if !enabled {
                        pal.border
                    } else if resp.hovered() || resp.dragged() {
                        pal.primary_hover
                    } else {
                        pal.primary
                    };
                    ui.painter()
                        .rect_filled(active_rect, CornerRadius::same(2), fill_col);
                }
                let knob_x = track_rect.left() + fill_w;
                let knob_r = if enabled && (resp.hovered() || resp.dragged()) {
                    7.5_f32
                } else {
                    6.5_f32
                };
                let ring_col = if enabled { pal.primary } else { pal.border };
                ui.painter().circle_filled(
                    Pos2::new(knob_x, track_rect.center().y),
                    knob_r,
                    Color32::WHITE,
                );
                ui.painter().circle_stroke(
                    Pos2::new(knob_x, track_rect.center().y),
                    knob_r,
                    Stroke::new(1.5_f32, ring_col),
                );
            });
        });
    });
    changed
}

/// Compute corner popup height: full interactive card (`164.0`) vs locked compact card (`118.0`).
pub(super) fn popup_layout_height(allow_interact: bool) -> f32 {
    if allow_interact {
        164.0_f32
    } else {
        118.0_f32
    }
}

/// Clamp a download or sync progress fraction safely to `[0.0, 1.0]`.
pub fn clamp_progress_fraction(frac: f32) -> f32 {
    if frac.is_finite() {
        frac.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Returns `true` when `text` already opens with an emoji, status symbol, or Lucide icon.
pub fn toast_has_leading_icon(text: &str) -> bool {
    let Some(ch) = text.trim_start().chars().next() else {
        return false;
    };
    matches!(
        ch as u32,
        0x2139 | 0x2300..=0x27BF | 0x2B00..=0x2BFF | 0xE000..=0xF8FF | 0x1F000..=0x1FAFF
    )
}

/// Returns `true` when every active fetch key for the image viewer has exhausted retries.
pub fn image_viewer_fetch_exhausted(
    hd_key: Option<&str>,
    thumb_key: &str,
    failed: &HashMap<String, (u8, std::time::Instant)>,
) -> bool {
    let thumb_done = thumb_key.is_empty() || is_sticker_fetch_exhausted(failed, thumb_key);
    let hd_done = hd_key.map_or(true, |k| k.is_empty() || is_sticker_fetch_exhausted(failed, k));
    let has_any = !thumb_key.is_empty() || hd_key.is_some_and(|k| !k.is_empty());
    has_any && thumb_done && hd_done
}

/// Returns `true` when the image viewer should request its HD texture.
///
/// Independent of thumbnail texture availability or loading state so restoring from the tray
/// (or evicting the HD texture while the thumbnail remains) always reloads full resolution
/// without looping while already loading or blocked.
pub fn image_viewer_should_request_hd(
    hd_tex_key: Option<&str>,
    full_url: &str,
    sticker_textures: &HashMap<String, TextureHandle>,
    loading_stickers: &HashSet<String>,
    failed_stickers: &HashMap<String, (u8, std::time::Instant)>,
    now: std::time::Instant,
) -> bool {
    if full_url.is_empty() {
        return false;
    }
    match hd_tex_key {
        Some(hk) => {
            !sticker_textures.contains_key(hk)
                && !loading_stickers.contains(hk)
                && crate::gui::can_attempt_sticker_fetch(failed_stickers, hk, now)
        }
        None => true,
    }
}

/// Zoom change per wheel notch in the image viewer, the same step as the toolbar buttons.
pub const IMAGE_VIEWER_WHEEL_ZOOM_STEP: f32 = 0.25;

/// Applies one frame of wheel input to the image viewer zoom.
///
/// `scroll_y` is the raw wheel delta in points and `notch` the points one wheel notch
/// produces (`line_scroll_speed`). Each full notch moves the zoom by
/// [`IMAGE_VIEWER_WHEEL_ZOOM_STEP`] within 25%..800%; partial trackpad deltas are carried in
/// the returned accumulator until they add up to a notch (resetting at the clamp bounds).
pub fn image_viewer_wheel_zoom(zoom: f32, accum: f32, scroll_y: f32, notch: f32) -> (f32, f32) {
    let total = accum + scroll_y / notch.max(1.0);
    let steps = if total.abs() >= 1.0 - 1e-3 {
        (total + total.signum() * 1e-3).trunc()
    } else {
        0.0
    };
    let new_zoom = (zoom + steps * IMAGE_VIEWER_WHEEL_ZOOM_STEP).clamp(0.25, 8.0);
    let rem = total - steps;
    let next_accum = if (new_zoom <= 0.25 && total < 0.0)
        || (new_zoom >= 8.0 && total > 0.0)
        || rem.abs() <= 1e-3
    {
        0.0
    } else {
        rem
    };
    (new_zoom, next_accum)
}

/// Computes the 100%-zoom base size that fits a `tex_w x tex_h` texture inside
/// `max_stage_w x max_stage_h` (up to 1.5x upscale) while preserving aspect ratio.
pub fn image_viewer_fit_base_size(
    tex_w: usize,
    tex_h: usize,
    max_stage_w: f32,
    max_stage_h: f32,
) -> (f32, f32) {
    let tw_f = tex_w.max(1) as f32;
    let th_f = tex_h.max(1) as f32;
    let stage_w = max_stage_w.max(1.0);
    let stage_h = max_stage_h.max(1.0);
    let fit_scale = (stage_w / tw_f).min(stage_h / th_f).min(1.5);
    (tw_f * fit_scale, th_f * fit_scale)
}

/// Computes the aspect-ratio-preserving display size for the image viewer.
///
/// Scales `(base_w, base_h)` by `zoom` uniformly. If the larger side would fall
/// below `48.0` points, both dimensions are scaled up by the same factor so the
/// image remains visible without stretching either axis.
pub fn image_viewer_display_size(base_w: f32, base_h: f32, zoom: f32) -> (f32, f32) {
    if !base_w.is_finite() || !base_h.is_finite() || base_w <= 0.0 || base_h <= 0.0 {
        return (48.0, 48.0);
    }
    let z = if zoom.is_finite() && zoom > 0.0 {
        zoom
    } else {
        0.25
    };
    let raw_w = base_w * z;
    let raw_h = base_h * z;
    let max_side = raw_w.max(raw_h);
    if max_side < 48.0 && max_side > 0.0 {
        let lift = 48.0 / max_side;
        (raw_w * lift, raw_h * lift)
    } else {
        (raw_w, raw_h)
    }
}

/// Parses an optional due-date edit string for a saved message.
///
/// Empty or whitespace-only input returns `Ok(None)` (clear due date).
/// Resolves the recipient `(thread_id, thread_name, is_group)` shown in the schedule modal.
/// When editing an existing scheduled message (`editing_id == Some(id)`), always shows that
/// scheduled item's own recipient instead of the currently open chat (#386).
pub fn resolve_schedule_modal_target(
    editing_id: Option<i64>,
    scheduled_items: &[crate::scheduler::ScheduledMessage],
    current_thread: Option<&(String, String, bool)>,
) -> Option<(String, String, bool)> {
    if let Some(id) = editing_id {
        if let Some(item) = scheduled_items.iter().find(|it| it.id == id) {
            return Some((
                item.thread_id.clone(),
                item.thread_name.clone(),
                item.is_group,
            ));
        }
    }
    current_thread.cloned()
}

/// Valid schedule input returns `Ok(Some(ts))`.
/// Non-empty invalid input returns `Err(msg)`.
pub fn parse_saved_due_edit(raw: &str, now_ts: i64) -> Result<Option<i64>, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    crate::scheduler::parse_custom_schedule_input(trimmed, now_ts).map(Some)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PhoneSyncUiAction {
    None,
    Start,
    Resend,
    Cancel,
}

fn render_phone_sync_controls_ui(
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    lang: UiLang,
    phone_sync_progress: f32,
    phone_sync_status: &str,
    phone_sync_last_report: Option<&crate::history_sync::PhoneSyncReport>,
) -> PhoneSyncUiAction {
    let mut action = PhoneSyncUiAction::None;
    if crate::history_sync::PHONE_SYNC_RUNNING.load(std::sync::atomic::Ordering::Relaxed) {
        let live_snapshot = crate::sync_state::SyncSessionRegistry::global()
            .active_sync_id()
            .and_then(|sid| crate::sync_state::SyncSessionRegistry::global().snapshot(&sid));
        let safe_prog = if phone_sync_progress.is_finite() {
            phone_sync_progress.clamp(0.05, 1.0)
        } else {
            0.05
        };
        let pct = (safe_prog * 100.0).round() as u32;
        let prog_label = if lang.is_english() {
            format!("Sync progress: {pct}%")
        } else {
            format!("Tiến độ đồng bộ: {pct}%")
        };
        render_labeled_progress_bar(ui, safe_prog, &prog_label, pal);
        if let Some(snap) = live_snapshot.as_ref() {
            ui.add_space(6.0);
            let (step_label, step_color) = match &snap.step {
                crate::sync_state::SyncSessionStep::Idle
                | crate::sync_state::SyncSessionStep::Requested => (
                    "Đang gửi yêu cầu đồng bộ tới điện thoại…".to_string(),
                    pal.primary_hover,
                ),
                crate::sync_state::SyncSessionStep::WaitingConfirm => (
                    "Đang chờ xác nhận trên điện thoại — mở Zalo và bấm 'Đồng bộ ngay'"
                        .to_string(),
                    pal.warning,
                ),
                crate::sync_state::SyncSessionStep::Preparing => (
                    "Điện thoại đã xác nhận — đang chuẩn bị dữ liệu đồng bộ…".to_string(),
                    pal.primary_hover,
                ),
                crate::sync_state::SyncSessionStep::ReceivingBackup => (
                    "Đang nhận và giải mã gói tin nhắn từ điện thoại…".to_string(),
                    pal.accent_online,
                ),
                crate::sync_state::SyncSessionStep::Fulfilled => (
                    "Đã nhận đủ gói dữ liệu từ điện thoại — đang lưu trữ…".to_string(),
                    pal.accent_online,
                ),
                crate::sync_state::SyncSessionStep::FallbackV1 => (
                    "Đang chuyển sang đồng bộ dự phòng Sync V1…".to_string(),
                    pal.warning,
                ),
                crate::sync_state::SyncSessionStep::Cancelled => (
                    "Đang hủy phiên đồng bộ…".to_string(),
                    pal.text_secondary,
                ),
                crate::sync_state::SyncSessionStep::Rejected => (
                    "Điện thoại đã từ chối yêu cầu đồng bộ.".to_string(),
                    pal.danger_text,
                ),
                crate::sync_state::SyncSessionStep::Failed(reason) => {
                    (sync_failure_reason_label(reason), pal.danger_text)
                }
                crate::sync_state::SyncSessionStep::Released => (
                    "Đang hoàn tất phiên đồng bộ…".to_string(),
                    pal.text_secondary,
                ),
            };
            ui.label(
                RichText::new(step_label)
                    .color(step_color)
                    .size(12.5)
                    .strong(),
            );
            if snap.mobile_idle {
                ui.add_space(3.0);
                ui.label(
                    RichText::new(
                        "⏸ Điện thoại đang tạm nghỉ — giữ kết nối và tự tiếp tục khi điện thoại hoạt động lại…",
                    )
                    .color(pal.warning)
                    .size(12.0),
                );
            } else if matches!(
                snap.step,
                crate::sync_state::SyncSessionStep::Preparing
                    | crate::sync_state::SyncSessionStep::ReceivingBackup
            ) {
                ui.add_space(3.0);
                ui.label(
                    RichText::new("▶ Điện thoại đang hoạt động")
                        .color(pal.accent_online)
                        .size(11.8),
                );
            }
            if snap.received_batches > 0
                || snap.total_batches.is_some()
                || snap.imported_messages > 0
            {
                let batch_text = match snap.total_batches {
                    Some(total) if total > 0 => {
                        format!("Gói dữ liệu: {}/{}", snap.received_batches, total)
                    }
                    _ if snap.received_batches > 0 => {
                        format!("Đã nhận {} gói dữ liệu", snap.received_batches)
                    }
                    _ => String::new(),
                };
                let msg_text = if snap.imported_messages > 0 {
                    format!("Đã nhập {} tin nhắn", snap.imported_messages)
                } else {
                    String::new()
                };
                let detail = match (batch_text.is_empty(), msg_text.is_empty()) {
                    (false, false) => format!("{batch_text} · {msg_text}"),
                    (false, true) => batch_text,
                    (true, false) => msg_text,
                    (true, true) => String::new(),
                };
                if !detail.is_empty() {
                    ui.add_space(3.0);
                    ui.label(
                        RichText::new(detail)
                            .color(pal.text_secondary)
                            .size(12.0),
                    );
                }
            }
        }
        if !phone_sync_status.is_empty() {
            ui.add_space(4.0);
            ui.label(
                RichText::new(phone_sync_status)
                    .color(pal.text_primary)
                    .size(12.2),
            );
        }
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            if settings_btn_secondary(
                ui,
                format!("{} {}", lucide::REFRESH, lang.pick("Gửi lại yêu cầu", "Resend request")),
                pal,
            )
            .clicked()
            {
                action = PhoneSyncUiAction::Resend;
            }
            if settings_btn_danger(
                ui,
                lang.pick("Dừng đồng bộ điện thoại", "Stop phone sync"),
                pal,
            )
            .clicked()
            {
                action = PhoneSyncUiAction::Cancel;
            }
        });
    } else {
        if settings_btn_primary(
            ui,
            format!("{} {}", lucide::REFRESH, lang.sync_start_btn()),
            pal,
        )
        .clicked()
        {
            action = PhoneSyncUiAction::Start;
        }
        if !phone_sync_status.is_empty() {
            ui.add_space(6.0);
            let status_color = match phone_sync_last_report {
                Some(rep) if rep.failure_reason.is_some() || rep.error.is_some() => {
                    pal.danger_text
                }
                Some(rep) if !rep.warnings.is_empty() => pal.warning,
                Some(rep)
                    if matches!(
                        rep.protocol,
                        crate::history_sync::PhoneSyncProtocol::V2
                            | crate::history_sync::PhoneSyncProtocol::V1
                    ) =>
                {
                    pal.accent_online
                }
                _ => pal.text_secondary,
            };
            ui.label(
                RichText::new(phone_sync_status)
                    .color(status_color)
                    .size(12.0),
            );
        }
    }
    action
}

fn render_labeled_progress_bar(ui: &mut egui::Ui, frac: f32, label: &str, pal: &ThemePalette) {
    let safe_frac = clamp_progress_fraction(frac);
    ui.horizontal(|ui| {
        ui.add(egui::Spinner::new().size(13.0).color(pal.primary));
        ui.add_space(4.0);
        ui.label(RichText::new(label).size(12.0).color(pal.text_primary));
    });
    ui.add_space(4.0);
    ui.add(
        egui::ProgressBar::new(safe_frac)
            .desired_height(8.0)
            .fill(pal.primary),
    );
}

impl ZaloGuiApp {
    /// Floating 5-second undo bar shown after deleting or recalling a message.
    pub(super) fn render_pending_undo_bar(&mut self, ctx: &egui::Context, pal: &ThemePalette) {
        let Some((is_recall, expires_at)) = self
            .pending_message_action
            .as_ref()
            .map(|p| (p.is_recall, p.expires_at_ui_time))
        else {
            return;
        };
        let now_ui = ctx.input(|i| i.time);
        if now_ui >= expires_at {
            self.commit_pending_message_action();
            return;
        }
        let remaining = (expires_at - now_ui).ceil().clamp(1.0, 5.0) as u32;
        ctx.request_repaint_after(Duration::from_millis(200));

        let lang = self.ui_lang();
        let label = if is_recall {
            lang.pick("1 tin nhắn đã thu hồi", "1 message recalled")
        } else {
            lang.pick("1 tin nhắn đã xóa", "1 message deleted")
        };
        let restore_lbl = format!(
            "{} ({remaining})",
            lang.pick("Khôi phục", "Undo")
        );
        let mut do_restore = false;
        let mut do_commit = false;

        let screen = ctx.content_rect();
        let chat_left = if self.sidebar_collapsed {
            screen.left() + 56.0
        } else {
            (screen.left() + 356.0).min(screen.center().x)
        };
        let chat_right = if self.info_drawer_open {
            (screen.right() - 280.0).max(chat_left + 260.0)
        } else {
            screen.right()
        };
        let min_x = screen.left() + 160.0;
        let max_x = (screen.right() - 160.0).max(min_x);
        let bar_x = ((chat_left + chat_right) * 0.5).clamp(min_x, max_x);
        let bar_y = (screen.bottom() - 124.0).max(screen.top() + 110.0);

        egui::Area::new(Id::new("pending_msg_undo_bar"))
            .order(egui::Order::Foreground)
            .pivot(egui::Align2::CENTER_BOTTOM)
            .fixed_pos(Pos2::new(bar_x, bar_y))
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(pal.bg_elevated)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(14, 8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 12.0;
                            ui.label(
                                RichText::new(label)
                                    .size(13.0)
                                    .color(pal.text_primary)
                                    .strong(),
                            );
                            if ui
                                .add_sized(
                                    [108.0, 28.0],
                                    egui::Button::new(
                                        RichText::new(restore_lbl)
                                            .size(12.5)
                                            .color(Color32::WHITE)
                                            .strong(),
                                    )
                                    .fill(pal.primary)
                                    .corner_radius(CornerRadius::same(7)),
                                )
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                do_restore = true;
                            }
                            let (xr, xresp) =
                                ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
                            if xresp.hovered() {
                                ui.painter().rect_filled(
                                    xr,
                                    CornerRadius::same(6),
                                    pal.bg_hover,
                                );
                            }
                            ui.painter().text(
                                xr.center(),
                                egui::Align2::CENTER_CENTER,
                                lucide::X,
                                FontId::proportional(14.0),
                                pal.text_secondary,
                            );
                            if xresp
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                do_commit = true;
                            }
                        });
                    });
            });

        if do_restore {
            self.restore_pending_message_action();
        } else if do_commit {
            self.commit_pending_message_action();
        }
    }

    /// Centered Zalo-style "Thông tin tài khoản" popup modal (cover photo, overlapping avatar,
    /// gender, birthday, bio, and quick settings/refresh actions).
    pub(super) fn render_account_profile_modal(&mut self, ctx: &egui::Context, pal: &ThemePalette) {
        let card_rect_id = Id::new("account_profile_modal_card_rect");
        let opened_frame_id = Id::new("account_profile_modal_opened_frame");
        if !self.account_profile_modal_open {
            ctx.data_mut(|d| {
                d.remove::<Rect>(card_rect_id);
                d.remove::<u64>(opened_frame_id);
            });
            return;
        }
        let current_frame = ctx.cumulative_frame_nr();
        let opened_frame = ctx.data_mut(|d| {
            if let Some(f) = d.get_temp::<u64>(opened_frame_id) {
                f
            } else {
                d.insert_temp(opened_frame_id, current_frame);
                current_frame
            }
        });
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.account_profile_modal_open = false;
            ctx.data_mut(|d| {
                d.remove::<Rect>(card_rect_id);
                d.remove::<u64>(opened_frame_id);
            });
            return;
        }

        let lang = self.ui_lang();
        let screen = ctx.content_rect();
        let card_w = (screen.width() - 32.0).max(280.0).min(380.0);
        let mut close_modal = false;
        let mut refresh_now = false;
        let mut open_settings_account = false;

        let last_card_rect: Option<Rect> = ctx.data(|d| d.get_temp(card_rect_id));

        egui::Area::new(Id::new("account_profile_modal_backdrop"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .interactable(true)
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter().rect_filled(
                    rect,
                    CornerRadius::ZERO,
                    Color32::from_black_alpha(145),
                );
                if current_frame > opened_frame && resp.clicked() {
                    if let Some(pos) = resp.interact_pointer_pos() {
                        if last_card_rect.is_some_and(|r| !r.contains(pos)) {
                            close_modal = true;
                        }
                    }
                }
            });

        let prof_opt = self
            .feed_profile
            .as_ref()
            .filter(|p| p.uid == self.user_uin || self.user_uin.is_empty())
            .cloned();
        let display_name = prof_opt
            .as_ref()
            .map(|p| p.display_name.as_str())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(if self.user_name.is_empty() {
                "Người dùng Zalo"
            } else {
                self.user_name.as_str()
            })
            .to_string();
        let avatar_url = prof_opt
            .as_ref()
            .map(|p| p.avatar_url.as_str())
            .filter(|s| !s.trim().is_empty())
            .map(ToOwned::to_owned)
            .or_else(|| self.user_avatar.clone());
        let cover_url = prof_opt
            .as_ref()
            .map(|p| p.cover_url.as_str())
            .filter(|s| !s.trim().is_empty())
            .map(ToOwned::to_owned);
        let cover_key = cover_url.as_ref().map(|u| {
            let k = format!(
                "profile_cover_{}",
                crate::gui::avatar_cache_key(u).unwrap_or_else(|| "me".to_string())
            );
            queue_sticker_fetch(
                &self.sticker_textures,
                &mut self.loading_stickers,
                &self.failed_stickers,
                k.clone(),
                u.clone(),
            );
            k
        });
        let gender_text = match prof_opt.as_ref().map(|p| p.gender) {
            Some(0) => lang.pick("Nam", "Male"),
            Some(1) => lang.pick("Nữ", "Female"),
            _ => lang.pick("Chưa cập nhật", "Not set"),
        };
        let birthday_text = prof_opt
            .as_ref()
            .map(|p| p.sdob.trim())
            .filter(|s| !s.is_empty())
            .unwrap_or(lang.pick("Chưa cập nhật", "Not set"))
            .to_string();
        let bio_text = prof_opt
            .as_ref()
            .map(|p| p.status.trim())
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);

        let card_resp = egui::Area::new(Id::new("account_profile_modal_card"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .interactable(true)
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(pal.bg_elevated)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .corner_radius(CornerRadius::same(12))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 12],
                        blur: 28,
                        spread: 2,
                        color: Color32::from_black_alpha(140),
                    })
                    .inner_margin(Margin::ZERO)
                    .show(ui, |ui| {
                        ui.set_width(card_w);
                        egui::Frame::NONE
                            .inner_margin(Margin::symmetric(16, 11))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(lang.pick(
                                            "Thông tin tài khoản",
                                            "Account Information",
                                        ))
                                        .size(15.0)
                                        .strong()
                                        .color(pal.text_primary),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        let (xr, xresp) = ui.allocate_exact_size(
                                            Vec2::splat(26.0),
                                            Sense::click(),
                                        );
                                        if xresp.hovered() {
                                            ui.painter().rect_filled(
                                                xr,
                                                CornerRadius::same(6),
                                                pal.bg_hover,
                                            );
                                        }
                                        ui.painter().text(
                                            xr.center(),
                                            egui::Align2::CENTER_CENTER,
                                            lucide::X,
                                            FontId::proportional(15.0),
                                            pal.text_secondary,
                                        );
                                        if xresp
                                            .on_hover_cursor(CursorIcon::PointingHand)
                                            .clicked()
                                        {
                                            close_modal = true;
                                        }
                                    });
                                });
                            });

                        let cover_h = 144.0_f32;
                        let (cover_rect, _) =
                            ui.allocate_exact_size(Vec2::new(card_w, cover_h), Sense::hover());
                        if let Some(tex) = cover_key
                            .as_deref()
                            .and_then(|k| self.sticker_textures.get(k))
                        {
                            let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
                            ui.painter().image(tex.id(), cover_rect, uv, Color32::WHITE);
                        } else {
                            ui.painter().rect_filled(
                                cover_rect,
                                CornerRadius::ZERO,
                                pal.primary.linear_multiply(0.24),
                            );
                        }

                        let (header_row, _) =
                            ui.allocate_exact_size(Vec2::new(card_w, 52.0), Sense::hover());
                        let av_center =
                            Pos2::new(header_row.left() + 50.0, cover_rect.bottom() + 4.0);
                        ui.painter().circle_filled(av_center, 37.0, pal.bg_elevated);
                        paint_user_avatar(
                            ui.painter(),
                            av_center,
                            34.0,
                            &display_name,
                            false,
                            avatar_url.as_deref(),
                            &self.sticker_textures,
                            &mut self.loading_stickers,
                        );
                        ui.painter().circle_stroke(
                            av_center,
                            34.5,
                            Stroke::new(1.5, pal.border),
                        );
                        if self.settings.show_online_status {
                            let dot = Pos2::new(av_center.x + 24.0, av_center.y + 24.0);
                            ui.painter().circle_filled(dot, 7.0, pal.bg_elevated);
                            ui.painter().circle_filled(dot, 4.8, pal.accent_online);
                        }
                        ui.painter().text(
                            Pos2::new(header_row.left() + 98.0, header_row.top() + 22.0),
                            egui::Align2::LEFT_CENTER,
                            truncate_chars(&display_name, 26),
                            FontId::proportional(16.5),
                            pal.text_primary,
                        );

                        egui::Frame::NONE
                            .inner_margin(Margin::symmetric(16, 12))
                            .show(ui, |ui| {
                                ui.separator();
                                ui.add_space(10.0);
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(lang.pick(
                                            "Thông tin cá nhân",
                                            "Personal Information",
                                        ))
                                        .size(13.5)
                                        .strong()
                                        .color(pal.text_primary),
                                    );
                                    if self.account_profile_loading {
                                        ui.add_space(6.0);
                                        ui.label(
                                            RichText::new(lang.pick("Đang tải...", "Loading..."))
                                                .size(11.5)
                                                .color(pal.text_muted),
                                        );
                                    }
                                });
                                ui.add_space(8.0);

                                let label_w = 96.0_f32;
                                let mut rows: Vec<(&str, String)> = vec![
                                    (lang.pick("Giới tính", "Gender"), gender_text.to_string()),
                                    (lang.pick("Ngày sinh", "Birthday"), birthday_text),
                                ];
                                if !self.user_uin.is_empty() {
                                    rows.push(("Zalo UIN", self.user_uin.clone()));
                                }
                                if let Some(bio) = bio_text {
                                    rows.push((lang.pick("Giới thiệu", "Bio"), bio));
                                }

                                for (lbl, val) in rows {
                                    ui.horizontal_top(|ui| {
                                        ui.add_sized(
                                            [label_w, 20.0],
                                            egui::Label::new(
                                                RichText::new(lbl)
                                                    .size(13.0)
                                                    .color(pal.text_secondary),
                                            ),
                                        );
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(val)
                                                    .size(13.0)
                                                    .color(pal.text_primary),
                                            )
                                            .wrap(),
                                        );
                                    });
                                    ui.add_space(5.0);
                                }

                                if let Some(ref err) = self.feed_profile_error {
                                    ui.add_space(4.0);
                                    ui.label(
                                        RichText::new(format!("Lỗi tải hồ sơ: {err}"))
                                            .size(11.5)
                                            .color(pal.danger),
                                    );
                                }

                                ui.add_space(10.0);
                                ui.separator();
                                ui.add_space(10.0);

                                ui.horizontal(|ui| {
                                    let half_w = ((card_w - 40.0) * 0.5).max(110.0);
                                    if ui
                                        .add_sized(
                                            [half_w, 32.0],
                                            egui::Button::new(
                                                RichText::new(format!(
                                                    "{}  {}",
                                                    lucide::REFRESH,
                                                    lang.pick("Tải lại", "Refresh")
                                                ))
                                                .size(12.8)
                                                .color(pal.text_primary),
                                            )
                                            .fill(pal.bg_input)
                                            .stroke(Stroke::new(1.0, pal.border))
                                            .corner_radius(CornerRadius::same(8)),
                                        )
                                        .on_hover_cursor(CursorIcon::PointingHand)
                                        .clicked()
                                    {
                                        refresh_now = true;
                                    }
                                    if ui
                                        .add_sized(
                                            [half_w, 32.0],
                                            egui::Button::new(
                                                RichText::new(format!(
                                                    "{}  {}",
                                                    lucide::SETTINGS,
                                                    lang.pick("Cài đặt", "Settings")
                                                ))
                                                .size(12.8)
                                                .color(Color32::WHITE),
                                            )
                                            .fill(pal.primary)
                                            .corner_radius(CornerRadius::same(8)),
                                        )
                                        .on_hover_cursor(CursorIcon::PointingHand)
                                        .clicked()
                                    {
                                        open_settings_account = true;
                                    }
                                });
                            });
                    });
            });
        ctx.move_to_top(card_resp.response.layer_id);
        ctx.data_mut(|d| d.insert_temp(card_rect_id, card_resp.response.rect));

        if refresh_now {
            self.open_account_profile_modal(true);
        }
        if open_settings_account {
            self.account_profile_modal_open = false;
            self.settings_modal_open = true;
            self.settings_tab = SettingsTab::Account;
            ctx.data_mut(|d| {
                d.remove::<Rect>(card_rect_id);
                d.remove::<u64>(opened_frame_id);
            });
        } else if close_modal {
            self.account_profile_modal_open = false;
            ctx.data_mut(|d| {
                d.remove::<Rect>(card_rect_id);
                d.remove::<u64>(opened_frame_id);
            });
        }
    }

    pub(super) fn render_profile_popover(&mut self, ctx: &egui::Context, pal: &ThemePalette) {
        if !self.profile_menu_open {
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.profile_menu_open = false;
            return;
        }

        let lang = self.ui_lang();
        let mut close_menu = false;
        let mut do_logout = false;
        let mut switch_target: Option<String> = None;
        let mut add_account = false;
        let accounts = self.account_menu_accounts.clone();
        let row_w = 208.0_f32;

        let menu_row = |ui: &mut egui::Ui,
                        icon: &str,
                        label: &str,
                        shortcut: Option<&str>,
                        color: Color32,
                        hover_fill: Color32|
         -> bool {
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(row_w, 32.0), Sense::click());
            if resp.hovered() {
                ui.painter()
                    .rect_filled(rect, CornerRadius::same(8), hover_fill);
            }
            ui.painter().text(
                Pos2::new(rect.left() + 14.0, rect.center().y),
                egui::Align2::CENTER_CENTER,
                icon,
                FontId::proportional(13.5),
                color,
            );
            ui.painter().text(
                Pos2::new(rect.left() + 32.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                label,
                FontId::proportional(12.5),
                color,
            );
            if let Some(sc) = shortcut {
                ui.painter().text(
                    Pos2::new(rect.right() - 8.0, rect.center().y),
                    egui::Align2::RIGHT_CENTER,
                    sc,
                    FontId::proportional(11.0),
                    pal.text_muted,
                );
            }
            resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
        };

        let area_resp = egui::Area::new(Id::new("left_rail_profile_popover"))
            .order(egui::Order::Foreground)
            .fixed_pos(Pos2::new(68.0, 44.0))
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(pal.bg_elevated)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::same(8))
                    .show(ui, |ui| {
                        ui.set_width(row_w);
                        ui.spacing_mut().item_spacing.y = 2.0;

                        let display_user = if self.user_name.is_empty() {
                            lang.pick("Người dùng Zalo", "Zalo User")
                        } else {
                            &self.user_name
                        };
                        let (hdr_rect, hdr_resp) =
                            ui.allocate_exact_size(Vec2::new(row_w, 48.0), Sense::click());
                        if hdr_resp.hovered() {
                            ui.painter()
                                .rect_filled(hdr_rect, CornerRadius::same(8), pal.bg_hover);
                        }
                        let av_c = Pos2::new(hdr_rect.left() + 22.0, hdr_rect.center().y);
                        paint_user_avatar(
                            ui.painter(),
                            av_c,
                            16.0,
                            display_user,
                            false,
                            self.user_avatar.as_deref(),
                            &self.sticker_textures,
                            &mut self.loading_stickers,
                        );
                        if self.settings.show_online_status {
                            let dot = Pos2::new(av_c.x + 11.5, av_c.y + 11.5);
                            ui.painter().circle_filled(dot, 5.0, pal.bg_elevated);
                            ui.painter().circle_filled(dot, 3.5, pal.accent_online);
                        }
                        ui.painter().text(
                            Pos2::new(hdr_rect.left() + 46.0, hdr_rect.top() + 16.0),
                            egui::Align2::LEFT_CENTER,
                            truncate_chars(display_user, 18),
                            FontId::proportional(13.5),
                            pal.text_primary,
                        );
                        ui.painter().text(
                            Pos2::new(hdr_rect.left() + 46.0, hdr_rect.top() + 33.0),
                            egui::Align2::LEFT_CENTER,
                            lang.profile_active(),
                            FontId::proportional(11.5),
                            pal.text_secondary,
                        );
                        ui.painter().text(
                            Pos2::new(hdr_rect.right() - 8.0, hdr_rect.center().y),
                            egui::Align2::RIGHT_CENTER,
                            lucide::CHEVRON_RIGHT,
                            FontId::proportional(13.0),
                            if hdr_resp.hovered() {
                                pal.text_primary
                            } else {
                                pal.text_muted
                            },
                        );
                        if hdr_resp
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .on_hover_text(lang.pick(
                                "Xem thông tin tài khoản",
                                "View account information",
                            ))
                            .clicked()
                        {
                            self.open_account_profile_modal(false);
                            ctx.request_repaint();
                            close_menu = true;
                        }

                        if accounts.len() > 1 {
                            ui.add_space(4.0);
                            ui.separator();
                            ui.add_space(4.0);
                            for acc in &accounts {
                                let is_current = acc.uin == self.user_uin;
                                let (row, resp) = ui
                                    .allocate_exact_size(Vec2::new(row_w, 34.0), Sense::click());
                                if is_current {
                                    ui.painter().rect_filled(
                                        row,
                                        CornerRadius::same(8),
                                        pal.bg_selected,
                                    );
                                } else if resp.hovered() {
                                    ui.painter().rect_filled(
                                        row,
                                        CornerRadius::same(8),
                                        pal.bg_hover,
                                    );
                                }
                                let name = acc.display_name.as_str();
                                let avatar = acc
                                    .avatar
                                    .as_deref()
                                    .map(str::trim)
                                    .filter(|s| !s.is_empty());
                                paint_user_avatar(
                                    ui.painter(),
                                    Pos2::new(row.left() + 18.0, row.center().y),
                                    12.0,
                                    name,
                                    false,
                                    avatar,
                                    &self.sticker_textures,
                                    &mut self.loading_stickers,
                                );
                                ui.painter().text(
                                    Pos2::new(row.left() + 38.0, row.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    truncate_chars(name, 17),
                                    FontId::proportional(12.5),
                                    pal.text_primary,
                                );
                                let unread =
                                    self.background_unread.get(&acc.uin).copied().unwrap_or(0);
                                if is_current {
                                    ui.painter().text(
                                        Pos2::new(row.right() - 10.0, row.center().y),
                                        egui::Align2::RIGHT_CENTER,
                                        lucide::CHECK,
                                        FontId::proportional(13.0),
                                        pal.accent_online,
                                    );
                                } else if unread > 0 {
                                    let label = if unread > 99 {
                                        "99+".to_string()
                                    } else {
                                        unread.to_string()
                                    };
                                    let badge_w = if label.len() > 2 { 28.0 } else { 20.0 };
                                    let badge = Rect::from_center_size(
                                        Pos2::new(
                                            row.right() - 8.0 - badge_w / 2.0,
                                            row.center().y,
                                        ),
                                        Vec2::new(badge_w, 18.0),
                                    );
                                    ui.painter().rect_filled(
                                        badge,
                                        CornerRadius::same(9),
                                        pal.danger,
                                    );
                                    ui.painter().text(
                                        badge.center(),
                                        egui::Align2::CENTER_CENTER,
                                        label,
                                        FontId::proportional(10.5),
                                        Color32::WHITE,
                                    );
                                }
                                if !is_current
                                    && resp
                                        .on_hover_cursor(CursorIcon::PointingHand)
                                        .on_hover_text(lang.pick(
                                            "Chuyển sang tài khoản này",
                                            "Switch to this account",
                                        ))
                                        .clicked()
                                {
                                    switch_target = Some(acc.uin.clone());
                                }
                            }
                        }

                        ui.add_space(4.0);
                        ui.separator();
                        ui.add_space(4.0);

                        if menu_row(
                            ui,
                            lucide::USER,
                            lang.pick("Hồ sơ của bạn", "Your profile"),
                            None,
                            pal.text_primary,
                            pal.bg_hover,
                        ) {
                            self.open_account_profile_modal(false);
                            ctx.request_repaint();
                            close_menu = true;
                        }
                        if menu_row(
                            ui,
                            lucide::PLUS,
                            lang.pick("Thêm tài khoản", "Add account"),
                            None,
                            pal.text_primary,
                            pal.bg_hover,
                        ) {
                            add_account = true;
                        }
                        if menu_row(
                            ui,
                            lucide::SETTINGS,
                            lang.pick("Cài đặt", "Settings"),
                            None,
                            pal.text_primary,
                            pal.bg_hover,
                        ) {
                            self.settings_modal_open = true;
                            close_menu = true;
                        }

                        let has_upd = self
                            .update_info
                            .as_ref()
                            .map(|u| u.has_update)
                            .unwrap_or(false);
                        if has_upd {
                            let ver = self
                                .update_info
                                .as_ref()
                                .map(|u| u.latest_version.as_str())
                                .unwrap_or("");
                            let upd_lbl = format!(
                                "{} (v{ver})",
                                lang.pick("Cập nhật mới", "Update available")
                            );
                            if menu_row(
                                ui,
                                lucide::SPARKLES,
                                &upd_lbl,
                                None,
                                pal.accent_online,
                                pal.bg_hover,
                            ) {
                                self.settings_modal_open = true;
                                self.settings_tab = SettingsTab::Update;
                                close_menu = true;
                            }
                        }

                        if self.dev_mode {
                            let dev_lbl = if self.dev_panel_open {
                                "Đóng Dev Inspector"
                            } else {
                                "Mở Dev Inspector"
                            };
                            if menu_row(
                                ui,
                                lucide::SLIDERS,
                                dev_lbl,
                                None,
                                pal.warning,
                                pal.bg_hover,
                            ) {
                                self.dev_panel_open = !self.dev_panel_open;
                                if self.dev_panel_open {
                                    self.scanner_findings = logger::scan_logs();
                                }
                                close_menu = true;
                            }
                        }

                        ui.add_space(4.0);
                        ui.separator();
                        ui.add_space(4.0);

                        if menu_row(
                            ui,
                            lucide::LOG_OUT,
                            lang.pick("Đăng xuất", "Sign out"),
                            None,
                            pal.danger_text,
                            pal.soft_tint(pal.danger),
                        ) {
                            do_logout = true;
                            close_menu = true;
                        }
                        if menu_row(
                            ui,
                            lucide::X,
                            lang.pick("Thoát", "Quit"),
                            Some("Ctrl+Q"),
                            pal.text_secondary,
                            pal.bg_hover,
                        ) {
                            #[cfg(windows)]
                            self.begin_windows_quit(ctx);
                            #[cfg(not(windows))]
                            {
                                self.allow_quit = true;
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                std::process::exit(0);
                            }
                        }
                    });
            });

        let opened_frame = ctx
            .data(|d| d.get_temp::<u64>(Id::new("profile_menu_opened_frame")))
            .unwrap_or(0);
        if ctx.cumulative_frame_nr() > opened_frame
            && ctx.input(|i| i.pointer.any_click())
            && ctx
                .input(|i| i.pointer.interact_pos())
                .is_some_and(|p| {
                    !area_resp.response.rect.contains(p) && (p.x > 64.0 || p.y > 104.0)
                })
        {
            close_menu = true;
        }

        if do_logout {
            close_menu = true;
            self.logout_confirm_open = true;
        }
        if let Some(target_uin) = switch_target {
            self.switch_to_saved_account(target_uin);
            close_menu = true;
        }
        if add_account {
            self.begin_add_account();
            close_menu = true;
        }
        if close_menu {
            self.profile_menu_open = false;
        }
    }

    pub(super) fn trigger_phone_sync(&mut self, ctx: &egui::Context) {
        if crate::history_sync::PHONE_SYNC_RUNNING.load(std::sync::atomic::Ordering::Relaxed) {
            self.show_toast("⚠️ Tiến trình đồng bộ điện thoại đang chạy");
            ctx.request_repaint();
            return;
        }
        self.phone_sync_progress = 0.05;
        self.phone_sync_status = "📲 Đang gửi yêu cầu đồng bộ tin nhắn tới điện thoại…".into();
        self.phone_sync_last_report = None;
        let threads = self.threads.clone();
        if let Some(tx) = WORKER_TX.get() {
            let _ = tx.send(WorkerCmd::SyncPhoneMessages {
                threads,
                send_phone_prompt: true,
            });
        }
        self.show_toast("📲 Đang yêu cầu đồng bộ tin nhắn từ điện thoại…");
        ctx.request_repaint();
    }

    pub(super) fn trigger_resend_phone_sync(&mut self, ctx: &egui::Context) {
        let threads = self.threads.clone();
        if WORKER_TX
            .get()
            .is_some_and(|tx| tx.send(WorkerCmd::ResendPhoneSyncRequest { threads }).is_ok())
        {
            self.phone_sync_progress = 0.05;
            self.phone_sync_status =
                "📲 Đang gửi lại yêu cầu đồng bộ tin nhắn tới điện thoại…".into();
            self.phone_sync_last_report = None;
            self.show_toast("📲 Đang gửi lại yêu cầu đồng bộ tới điện thoại…");
        } else {
            self.show_toast(
                "⚠️ Tiến trình nền không khả dụng — không thể gửi lại yêu cầu đồng bộ",
            );
        }
        ctx.request_repaint();
    }

    pub(super) fn trigger_group_cloud_sync(&mut self, ctx: &egui::Context) {
        if crate::history_sync::RUNNING.load(std::sync::atomic::Ordering::Relaxed) {
            self.show_toast("⚠️ Tiến trình đồng bộ Nhóm & Cloud đang chạy");
            ctx.request_repaint();
            return;
        }
        let threads: Vec<(String, String, bool)> = self
            .threads
            .iter()
            .filter(|t| {
                t.is_group
                    || crate::chat::is_cloud_thread(t, &self.send2me_id)
                    || t.name.contains("Cloud của tôi")
            })
            .map(|t| (t.id.clone(), t.name.clone(), t.is_group))
            .collect();
        let n = threads.len();
        if let Some(tx) = WORKER_TX.get() {
            let _ = tx.send(WorkerCmd::SyncHistory { threads });
        }
        self.show_toast(format!("Bắt đầu đồng bộ lịch sử {n} hội thoại nhóm/Cloud…"));
        ctx.request_repaint();
    }

    pub(super) fn render_sync_popover(&mut self, ctx: &egui::Context, pal: &ThemePalette) {
        if !self.sync_popover_open {
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.sync_popover_open = false;
            return;
        }

        let lang = self.ui_lang();
        let phone_busy =
            crate::history_sync::PHONE_SYNC_RUNNING.load(std::sync::atomic::Ordering::Relaxed);
        let history_busy = crate::history_sync::RUNNING.load(std::sync::atomic::Ordering::Relaxed);
        if phone_busy || history_busy {
            ctx.request_repaint_after(Duration::from_millis(120));
        }

        let screen = ctx.content_rect();
        let pop_w = (screen.width() - 84.0).clamp(280.0, 360.0);
        let max_scroll_h = (screen.height() - 56.0).clamp(220.0, 560.0);
        let total_threads = self.threads.len();
        let total_msgs: usize = self.threads.iter().map(|t| t.messages.len()).sum();

        let (has_err, has_warn) = sync_report_has_issue(self.phone_sync_last_report.as_ref());
        let (badge_text, badge_color) = if phone_busy {
            let pct = (clamp_progress_fraction(self.phone_sync_progress) * 100.0).round() as u32;
            let s = if lang.is_english() {
                format!("Syncing {pct}%")
            } else {
                format!("Đang đồng bộ {pct}%")
            };
            (s, pal.accent_online)
        } else if history_busy {
            (lang.pick("Nhóm & Cloud", "Groups & Cloud").to_string(), pal.primary_hover)
        } else if has_err {
            (lang.pick("Lỗi gần nhất", "Last error").to_string(), pal.danger_text)
        } else if has_warn {
            (lang.pick("Cảnh báo", "Warning").to_string(), pal.warning)
        } else {
            (lang.pick("Sẵn sàng", "Ready").to_string(), pal.text_secondary)
        };

        let mut close_popover = false;
        let mut phone_action = PhoneSyncUiAction::None;
        let mut start_group_cloud = false;
        let mut stop_group_cloud = false;
        let mut refresh_threads = false;
        let mut open_full_settings = false;

        let area_resp = egui::Area::new(Id::new("left_rail_sync_popover"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::LEFT_BOTTOM, Vec2::new(68.0, -14.0))
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(pal.bg_elevated)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_width(pop_w);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(lang.sync_center_title())
                                    .size(14.0)
                                    .color(pal.text_primary)
                                    .strong(),
                            );
                            ui.add_space(4.0);
                            egui::Frame::NONE
                                .fill(pal.soft_tint(badge_color))
                                .stroke(Stroke::new(1.0_f32, pal.soft_stroke(badge_color)))
                                .corner_radius(CornerRadius::same(10))
                                .inner_margin(Margin::symmetric(7, 2))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(&badge_text)
                                            .size(11.0)
                                            .color(badge_color)
                                            .strong(),
                                    );
                                });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui
                                    .add_sized(
                                        Vec2::splat(24.0),
                                        egui::Button::new(
                                            RichText::new(lucide::X)
                                                .size(13.0)
                                                .color(pal.text_secondary),
                                        )
                                        .fill(Color32::TRANSPARENT)
                                        .corner_radius(CornerRadius::same(6)),
                                    )
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .on_hover_text(lang.pick("Đóng", "Close"))
                                    .clicked()
                                {
                                    close_popover = true;
                                }
                            });
                        });

                        ui.add_space(6.0);
                        ui.separator();
                        ui.add_space(6.0);

                        egui::ScrollArea::vertical()
                            .id_salt("left_rail_sync_popover_scroll")
                            .max_height(max_scroll_h)
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                ui.set_width(pop_w);
                                ui.label(
                                    RichText::new(lang.sync_from_phone_title())
                                        .size(13.0)
                                        .color(pal.text_primary)
                                        .strong(),
                                );
                                ui.add_space(3.0);
                                ui.label(
                                    RichText::new(lang.pick(
                                        "Cập nhật tin nhắn cá nhân và nhóm gần đây từ Zalo trên điện thoại (Sync V2/V1).",
                                        "Pull recent direct and group messages from Zalo on your phone (Sync V2/V1).",
                                    ))
                                    .size(11.8)
                                    .color(pal.text_secondary),
                                );
                                ui.add_space(8.0);
                                phone_action = render_phone_sync_controls_ui(
                                    ui,
                                    pal,
                                    lang,
                                    self.phone_sync_progress,
                                    &self.phone_sync_status,
                                    self.phone_sync_last_report.as_ref(),
                                );

                                ui.add_space(10.0);
                                ui.separator();
                                ui.add_space(8.0);

                                ui.label(
                                    RichText::new(lang.sync_groups_cloud_title())
                                        .size(13.0)
                                        .color(pal.text_primary)
                                        .strong(),
                                );
                                ui.add_space(3.0);
                                let saved_summary = if lang.is_english() {
                                    format!("Saved {total_threads} conversations ({total_msgs} messages) locally.")
                                } else {
                                    format!("Đã lưu {total_threads} hội thoại ({total_msgs} tin nhắn) trên máy.")
                                };
                                ui.label(
                                    RichText::new(saved_summary)
                                    .size(11.8)
                                    .color(pal.text_secondary),
                                );
                                ui.add_space(8.0);
                                if history_busy {
                                    ui.label(
                                        RichText::new(&self.status_msg)
                                            .color(pal.primary_hover)
                                            .size(12.2),
                                    );
                                    ui.add_space(6.0);
                                    if settings_btn_danger(ui, lang.pick("Dừng", "Stop"), pal).clicked() {
                                        stop_group_cloud = true;
                                    }
                                } else {
                                    ui.horizontal_wrapped(|ui| {
                                        if settings_btn_primary(
                                            ui,
                                            format!("{} {}", lucide::REFRESH, lang.sync_groups_cloud_btn()),
                                            pal,
                                        )
                                        .clicked()
                                        {
                                            start_group_cloud = true;
                                        }
                                        if settings_btn_secondary(ui, lang.sync_refresh_list_btn(), pal)
                                            .clicked()
                                        {
                                            refresh_threads = true;
                                        }
                                    });
                                }

                                ui.add_space(10.0);
                                ui.separator();
                                ui.add_space(6.0);

                                if settings_btn_accent(
                                    ui,
                                    format!("{} {}", lucide::SETTINGS, lang.sync_open_settings_btn()),
                                    pal,
                                )
                                .clicked()
                                {
                                    open_full_settings = true;
                                }
                            });
                    });
            });

        let clicked_sync_btn = ctx
            .input(|i| i.pointer.interact_pos())
            .is_some_and(|p| self.sync_btn_rect.is_some_and(|r| r.contains(p)));
        if ctx.input(|i| i.pointer.any_click())
            && !area_resp.response.hovered()
            && !clicked_sync_btn
        {
            close_popover = true;
        }

        match phone_action {
            PhoneSyncUiAction::None => {}
            PhoneSyncUiAction::Start => self.trigger_phone_sync(ctx),
            PhoneSyncUiAction::Resend => self.trigger_resend_phone_sync(ctx),
            PhoneSyncUiAction::Cancel => {
                crate::history_sync::PHONE_SYNC_CANCEL
                    .store(true, std::sync::atomic::Ordering::Relaxed);
                self.show_toast("Đang dừng đồng bộ tin nhắn từ điện thoại…");
            }
        }
        if start_group_cloud {
            self.trigger_group_cloud_sync(ctx);
        }
        if stop_group_cloud {
            crate::history_sync::CANCEL.store(true, std::sync::atomic::Ordering::Relaxed);
            self.show_toast("Đang dừng đồng bộ lịch sử Nhóm & Cloud…");
        }
        if refresh_threads {
            if let Some(tx) = WORKER_TX.get() {
                let _ = tx.send(WorkerCmd::RefreshThreads);
            }
            self.show_toast("Đang làm mới danh sách hội thoại…");
        }
        if open_full_settings {
            self.settings_modal_open = true;
            self.settings_tab = SettingsTab::Sync;
            close_popover = true;
        }
        if close_popover {
            self.sync_popover_open = false;
        }
    }

    pub(super) fn render_toast_overlay(&mut self, ctx: &egui::Context, pal: &ThemePalette) {
        let is_locked = self.app_locked;
        let mask_avatar = self.should_mask_notifications();
        let allow_interact = crate::app_lock::popup_allows_interaction(is_locked);
        fn get_desktop_bottom_right_pos(ctx: &egui::Context, popup_w: f32, popup_h: f32) -> Pos2 {
            #[cfg(target_os = "windows")]
            if let Some(work) = super::win32_frameless::active_window_work_area() {
                let scale = ctx.pixels_per_point().max(1.0);
                let left_pt = work.left as f32 / scale;
                let top_pt = work.top as f32 / scale;
                let right_pt = work.right as f32 / scale;
                let bottom_pt = work.bottom as f32 / scale;
                return Pos2::new(
                    (right_pt - popup_w - 14.0).max(left_pt + 14.0),
                    (bottom_pt - popup_h - 14.0).max(top_pt + 14.0),
                );
            }
            if let Some(mon) = ctx.input(|i| i.viewport().monitor_size) {
                if mon.x > popup_w && mon.y > popup_h {
                    return Pos2::new(
                        (mon.x - popup_w - 14.0).max(14.0),
                        (mon.y - popup_h - 48.0).max(14.0),
                    );
                }
            }
            Pos2::new(1120.0, 680.0)
        }
        let screen = ctx.content_rect();

        // 1. Native desktop corner mini popup (`show_viewport_immediate`, zero PowerShell latency)
        let mut jump_to_tid: Option<String> = None;
        let mut quick_reply_send: Option<(String, bool, String)> = None;
        let mut close_popup = false;

        if let Some(ref mut popup) = self.incoming_popup {
            let bubble_mode = self.settings.tray_bubble_mode;
            let popup_duration_ms: u64 = if bubble_mode == super::TrayBubbleMode::Simple {
                5000
            } else {
                6500
            };
            let elapsed_ms = popup.created_at.elapsed().as_millis() as u64;
            // Linux/macOS already get an OS banner (os_notify); the extra window lags on Wayland.
            if elapsed_ms >= popup_duration_ms
                || !self.settings.enable_notifications
                || bubble_mode == super::TrayBubbleMode::Off
                || cfg!(not(target_os = "windows"))
            {
                close_popup = true;
            } else if bubble_mode == super::TrayBubbleMode::Simple {
                const POPUP_TITLE: &str = "ctdozlite — Tin nhắn mới";
                ctx.request_repaint_after(Duration::from_millis(40));
                let popup_w = 244.0_f32;
                let popup_h = 44.0_f32;
                let corner_pos = get_desktop_bottom_right_pos(ctx, popup_w, popup_h);
                let vp_id = egui::ViewportId::from_hash_of("zalo_corner_notification_popup");
                let builder = egui::ViewportBuilder::default()
                    .with_title(POPUP_TITLE)
                    .with_decorations(false)
                    .with_always_on_top()
                    .with_taskbar(false)
                    .with_resizable(false)
                    .with_active(false)
                    .with_position(corner_pos)
                    .with_inner_size([popup_w, popup_h]);

                let tid_cl = popup.thread_id.clone();
                let global_unread = crate::unread::global_unread_badge_total(
                    &self.threads,
                    &self.unread_counts,
                    &self.settings.muted_threads,
                    crate::login::unix_now() as i64,
                );
                let simple_text = super::format_simple_tray_notification(
                    global_unread.max(popup.unread_total),
                );
                let mut paused = false;
                let anim_enabled = self.settings.animations_enabled;
                let anim_speed = self.settings.normalized_animation_speed();

                ctx.show_viewport_immediate(vp_id, builder, |vp_ctx, _class| {
                    #[cfg(target_os = "windows")]
                    if super::win32_frameless::sync_frameless_window_by_title(POPUP_TITLE, true) {
                        vp_ctx.request_repaint();
                    }
                    pal.apply_to_ctx_with_anim(vp_ctx, anim_enabled, anim_speed);
                    vp_ctx.request_repaint_after(Duration::from_millis(40));
                    if vp_ctx.input(|i| i.pointer.has_pointer()) {
                        paused = true;
                    }
                    if vp_ctx.input(|i| i.key_pressed(Key::Escape)) {
                        close_popup = true;
                    }
                    egui::CentralPanel::default()
                        .frame(
                            egui::Frame::NONE
                                .fill(pal.bg_elevated)
                                .stroke(Stroke::new(1.0_f32, pal.primary))
                                .corner_radius(CornerRadius::same(10))
                                .inner_margin(Margin::symmetric(12, 8)),
                        )
                        .show_inside(vp_ctx, |ui| {
                            let vp_ctx = ui.ctx().clone();
                            let full_rect = ui.max_rect();
                            ui.horizontal_centered(|ui| {
                                ui.label(
                                    RichText::new(lucide::BELL)
                                        .size(14.0)
                                        .color(pal.primary_hover),
                                );
                                ui.add_space(4.0);
                                let label_sense = if allow_interact {
                                    Sense::click()
                                } else {
                                    Sense::hover()
                                };
                                let mut text_resp = ui.add(
                                    egui::Label::new(
                                        RichText::new(&simple_text)
                                            .size(13.0)
                                            .strong()
                                            .color(pal.text_primary),
                                    )
                                    .sense(label_sense),
                                );
                                if allow_interact {
                                    text_resp = text_resp.on_hover_cursor(CursorIcon::PointingHand);
                                }
                                if allow_interact && text_resp.clicked() {
                                    jump_to_tid = Some(tid_cl.clone());
                                    close_popup = true;
                                }
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let dismiss_btn = ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(lucide::X)
                                                    .size(11.0)
                                                    .color(pal.text_muted),
                                            )
                                            .frame(false),
                                        )
                                        .on_hover_cursor(CursorIcon::PointingHand);
                                    if dismiss_btn.clicked() {
                                        close_popup = true;
                                    }
                                });
                            });
                            if allow_interact
                                && !close_popup
                                && vp_ctx.input(|i| i.pointer.primary_clicked())
                                && vp_ctx
                                    .input(|i| i.pointer.interact_pos())
                                    .map(|p| full_rect.contains(p))
                                    .unwrap_or(false)
                            {
                                jump_to_tid = Some(tid_cl.clone());
                                close_popup = true;
                            }
                        });
                });

                if paused {
                    popup.created_at = std::time::Instant::now();
                }
            } else {
                const POPUP_DURATION_MS: u64 = 6500;
                const POPUP_TITLE: &str = "ctdozlite — Tin nhắn mới";
                ctx.request_repaint_after(Duration::from_millis(40));
                let popup_w = 376.0_f32;
                // Fits header + one-line name + two-line preview + quick reply; the preview is
                // capped at two lines below so long messages cannot push the reply bar out.
                let popup_h = popup_layout_height(allow_interact);
                let corner_pos = get_desktop_bottom_right_pos(ctx, popup_w, popup_h);
                let vp_id = egui::ViewportId::from_hash_of("zalo_corner_notification_popup");
                let builder = egui::ViewportBuilder::default()
                    .with_title(POPUP_TITLE)
                    .with_decorations(false)
                    .with_always_on_top()
                    .with_taskbar(false)
                    .with_resizable(false)
                    .with_position(corner_pos)
                    .with_inner_size([popup_w, popup_h]);

                let tid_cl = popup.thread_id.clone();
                let s_name = popup.sender_name.clone();
                let p_text = popup.preview_text.clone();
                let is_grp = popup.is_group;
                let unread_cnt = popup.unread_total;
                let popup_hidden_locked = self
                    .threads
                    .iter()
                    .find(|t| t.id == tid_cl)
                    .is_some_and(|t| {
                        crate::app_lock::hidden_chat_requires_pin(
                            self.settings.hidden_chat_pin_enabled,
                            &self.settings.hidden_chat_pin_salt,
                            &self.settings.hidden_chat_pin_hash,
                        ) && (self.settings.hidden_threads.contains(&t.id)
                            || t.presentation.hidden)
                            && !self.unlocked_hidden_threads.contains(&t.id)
                    });
                let mask_popup_avatar = mask_avatar || popup_hidden_locked;
                let popup_avatar_url = crate::gui::resolve_popup_avatar_url(
                    mask_popup_avatar,
                    popup.avatar_url.as_deref(),
                    &tid_cl,
                    &self.threads,
                );
                let sticker_textures = &self.sticker_textures;
                let loading_stickers = &mut self.loading_stickers;
                let logo_tex = self.app_logo_texture.clone();
                let mut draft_local = popup.reply_draft.clone();
                let mut paused = !draft_local.trim().is_empty();
                let anim_enabled = self.settings.animations_enabled;
                let anim_speed = self.settings.normalized_animation_speed();

                ctx.show_viewport_immediate(vp_id, builder, |vp_ctx, _class| {
                    #[cfg(target_os = "windows")]
                    if super::win32_frameless::sync_frameless_window_by_title(POPUP_TITLE, true) {
                        vp_ctx.request_repaint();
                    }
                    pal.apply_to_ctx_with_anim(vp_ctx, anim_enabled, anim_speed);
                    vp_ctx.request_repaint_after(Duration::from_millis(40));
                    if vp_ctx.input(|i| i.pointer.has_pointer()) {
                        paused = true;
                    }
                    if vp_ctx.input(|i| i.key_pressed(Key::Escape)) {
                        close_popup = true;
                    }

                    let card_bg = pal.bg_elevated;
                    egui::CentralPanel::default()
                        .frame(
                            egui::Frame::NONE
                                .fill(card_bg)
                                .stroke(Stroke::new(1.0_f32, pal.border))
                                .corner_radius(CornerRadius::same(12))
                                .inner_margin(Margin::symmetric(14, 10)),
                        )
                        .show_inside(vp_ctx, |ui| {
                            let vp_ctx = ui.ctx().clone();
                            let full_rect = ui.max_rect();

                            ui.horizontal(|ui| {
                                if let Some(ref ltex) = logo_tex {
                                    ui.add(
                                        egui::Image::from_texture((ltex.id(), Vec2::splat(15.0)))
                                            .corner_radius(CornerRadius::same(6)),
                                    );
                                } else {
                                    let (dr, _) =
                                        ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                                    ui.painter().circle_filled(dr.center(), 4.0, pal.primary);
                                }
                                ui.label(
                                    RichText::new("ctdozlite · Tin nhắn mới")
                                        .size(11.5)
                                        .color(pal.text_secondary)
                                        .strong(),
                                );
                                if unread_cnt > 1 {
                                    egui::Frame::NONE
                                        .fill(pal.primary)
                                        .corner_radius(CornerRadius::same(11))
                                        .inner_margin(Margin::symmetric(6, 2))
                                        .show(ui, |ui| {
                                            ui.label(
                                                RichText::new(format!("{unread_cnt} chưa đọc"))
                                                    .size(10.5)
                                                    .color(Color32::WHITE)
                                                    .strong(),
                                            );
                                        });
                                }
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let close_btn = egui::Button::new(
                                            RichText::new(lucide::X)
                                                .size(12.5)
                                                .color(pal.text_muted),
                                        )
                                        .frame(false);
                                        if ui
                                            .add(close_btn)
                                            .on_hover_cursor(CursorIcon::PointingHand)
                                            .on_hover_text("Đóng thông báo (Esc)")
                                            .clicked()
                                        {
                                            close_popup = true;
                                        }
                                        if allow_interact {
                                            ui.add_space(4.0);
                                            let open_fg = if pal.is_dark {
                                                Color32::from_rgb(147, 197, 253)
                                            } else {
                                                pal.primary
                                            };
                                            let open_bg = if pal.is_dark {
                                                Color32::from_rgb(30, 58, 95)
                                            } else {
                                                Color32::from_rgb(232, 241, 255)
                                            };
                                            let open_btn = egui::Button::new(
                                                RichText::new("Mở chat")
                                                    .size(11.5)
                                                    .color(open_fg)
                                                    .strong(),
                                            )
                                            .fill(open_bg)
                                            .stroke(Stroke::NONE)
                                            .corner_radius(CornerRadius::same(6))
                                            .min_size(Vec2::new(62.0, 24.0));
                                            if ui
                                                .add(open_btn)
                                                .on_hover_cursor(CursorIcon::PointingHand)
                                                .clicked()
                                            {
                                                jump_to_tid = Some(tid_cl.clone());
                                                close_popup = true;
                                            }
                                        }
                                    },
                                );
                            });

                            ui.add_space(6.0);

                            // Body row: Avatar + Sender + Message Preview (clickable to jump to chat)
                            let body_resp = ui
                                .horizontal(|ui| {
                                    let (av_rect, _) =
                                        ui.allocate_exact_size(Vec2::splat(42.0), Sense::hover());
                                    if mask_popup_avatar {
                                        ui.painter().circle_filled(
                                            av_rect.center(),
                                            21.0,
                                            pal.bg_hover,
                                        );
                                        ui.painter().text(
                                            av_rect.center(),
                                            egui::Align2::CENTER_CENTER,
                                            lucide::LOCK,
                                            FontId::proportional(16.0),
                                            pal.text_secondary,
                                        );
                                    } else {
                                        paint_user_avatar(
                                            ui.painter(),
                                            av_rect.center(),
                                            21.0,
                                            &s_name,
                                            is_grp,
                                            popup_avatar_url.as_deref(),
                                            sticker_textures,
                                            loading_stickers,
                                        );
                                        let dot_pos =
                                            Pos2::new(av_rect.right() - 4.0, av_rect.bottom() - 4.0);
                                        ui.painter().circle_filled(dot_pos, 5.5, card_bg);
                                        ui.painter().circle_filled(dot_pos, 4.0, pal.accent_online);
                                    }

                                    ui.add_space(8.0);
                                    ui.vertical(|ui| {
                                        ui.set_max_width(popup_w - 86.0);
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(&s_name)
                                                    .size(13.5)
                                                    .color(pal.text_primary)
                                                    .strong(),
                                            )
                                            .truncate(),
                                        );
                                        ui.add_space(2.0);
                                        // At most two lines, ending in "…" when longer.
                                        let mut job = egui::text::LayoutJob::simple(
                                            p_text.clone(),
                                            FontId::proportional(12.0),
                                            pal.text_secondary,
                                            ui.available_width(),
                                        );
                                        job.wrap.max_rows = 2;
                                        ui.add(egui::Label::new(job).selectable(false));
                                    });
                                })
                                .response;

                            if allow_interact {
                                let body_click = ui.interact(
                                    body_resp.rect,
                                    Id::new("popup_body_jump_click"),
                                    Sense::click(),
                                );
                                if body_click.hovered() {
                                    vp_ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                if body_click.clicked() {
                                    jump_to_tid = Some(tid_cl.clone());
                                    close_popup = true;
                                }

                                ui.add_space(6.0);

                                // Quick Reply bar right inside the corner popup
                                ui.horizontal(|ui| {
                                    let input_w = (ui.available_width() - 58.0).max(160.0);
                                    let te_resp = ui.add_sized(
                                        [input_w, 29.0],
                                        egui::TextEdit::singleline(&mut draft_local)
                                            .hint_text(
                                                RichText::new("Trả lời nhanh… (Enter để gửi)")
                                                    .color(pal.text_muted),
                                            )
                                            .margin(Margin::symmetric(8, 5))
                                            .font(FontId::proportional(12.0)),
                                    );
                                    if te_resp.has_focus() {
                                        paused = true;
                                    }
                                    let enter_send = te_resp.lost_focus()
                                        && vp_ctx.input(|i| i.key_pressed(Key::Enter));
                                    let btn_send = ui
                                        .add_sized(
                                            [50.0, 29.0],
                                            egui::Button::new(
                                                RichText::new("Gửi")
                                                    .size(12.0)
                                                    .color(pal.primary_fg)
                                                    .strong(),
                                            )
                                            .fill(pal.primary)
                                            .stroke(Stroke::NONE)
                                            .corner_radius(CornerRadius::same(6)),
                                        )
                                        .on_hover_cursor(CursorIcon::PointingHand)
                                        .clicked();
                                    if (enter_send || btn_send) && !draft_local.trim().is_empty() {
                                        quick_reply_send = Some((
                                            tid_cl.clone(),
                                            is_grp,
                                            draft_local.trim().to_string(),
                                        ));
                                        draft_local.clear();
                                        close_popup = true;
                                    }
                                });
                            }

                            let frac = if paused {
                                1.0_f32
                            } else {
                                (1.0 - (elapsed_ms as f32 / POPUP_DURATION_MS as f32))
                                    .clamp(0.0, 1.0)
                            };
                            let bar_y = full_rect.bottom() + 5.0;
                            ui.painter().rect_filled(
                                Rect::from_min_size(
                                    Pos2::new(full_rect.left(), bar_y),
                                    Vec2::new(full_rect.width() * frac, 2.5),
                                ),
                                CornerRadius::same(1),
                                pal.primary,
                            );
                        });
                });

                popup.reply_draft = draft_local;
                if paused {
                    popup.created_at = std::time::Instant::now();
                }
            }
        }
        if close_popup {
            self.incoming_popup = None;
            ctx.request_repaint();
        }
        if allow_interact {
            if let Some((tid, is_group, text)) = quick_reply_send {
                let now_ts = crate::login::unix_now() as i64;
                let now_time = crate::ui::clock();
                if let Some(t) = self.threads.iter_mut().find(|t| t.id == tid) {
                    t.preview = format!("Bạn: {text}");
                    t.time = now_time.clone();
                    t.messages.push(ChatMessage {
                        id: format!("local_{now_ts}"),
                        sender: "Bạn".into(),
                        text: text.clone(),
                        time: now_time,
                        is_outgoing: true,
                        ts: now_ts,
                        ..Default::default()
                    });
                }
                if let Some(idx) = self.threads.iter().position(|t| t.id == tid) {
                    self.mark_thread_read_and_persist(idx, ctx, true);
                } else {
                    self.unread_counts.remove(&tid);
                    self.reaction_unread_counts.remove(&tid);
                }
                if let Some(tx) = WORKER_TX.get() {
                    let _ = tx.send(WorkerCmd::SendMessage {
                        to_id: tid,
                        text,
                        is_group,
                        mentions: Vec::new(),
                    });
                }
                self.show_toast(format!("{} Đã gửi trả lời nhanh", lucide::CHECK));
            }
            if let Some(tid) = jump_to_tid {
                if let Some(idx) = self.threads.iter().position(|t| t.id == tid) {
                    if self.switch_thread_with_draft(idx) {
                        self.user_engaged_active_thread = true;
                        self.mark_thread_read_and_persist(idx, ctx, true);
                    }
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            }
        }

        if screen.width() < 64.0 || screen.height() < 64.0 {
            return;
        }

        if !super::toast_overlay_allows_standard_toast(is_locked) {
            return;
        }
        let Some((ref text, ts)) = self.toast_notice else {
            return;
        };
        let text = text.clone();
        let reveal_path = if allow_interact {
            self.toast_reveal_path.clone()
        } else {
            None
        };
        // Longer messages and action toasts stay slightly longer; users can also dismiss via ✕.
        let lifetime = if reveal_path.is_some() {
            6000
        } else if text.chars().count() > 70 {
            4800
        } else {
            3200
        };
        let elapsed_ms = ts.elapsed().as_millis() as u64;
        if elapsed_ms > lifetime {
            self.toast_notice = None;
            self.toast_reveal_path = None;
            return;
        }
        let slide = if self.settings.animations_enabled {
            let dur = (0.18 / self.settings.normalized_animation_speed()).max(0.05);
            let raw = (ts.elapsed().as_secs_f32() / dur).clamp(0.0, 1.0);
            if raw < 1.0 {
                ctx.request_repaint();
            }
            self.anim_value(ctx, Id::new("floating_toast_slide"), raw, 0.08)
        } else {
            ctx.request_repaint_after(Duration::from_millis(60));
            1.0
        };
        let toast_w = (screen.width() - 32.0).clamp(240.0, 388.0);
        let slide_y = (1.0 - slide) * 10.0;
        // Clear the full top chrome: Windows custom titlebar (32px) + chat header (~68px) + 12px gap.
        let top_gap = if self.is_logged_in {
            if cfg!(target_os = "windows") {
                112.0
            } else {
                80.0
            }
        } else if cfg!(target_os = "windows") {
            46.0
        } else {
            18.0
        };
        let lower = text.to_lowercase();
        let (accent_col, badge_icon) = if text.contains('⚠')
            || lower.contains("thất bại")
            || lower.contains("không thể")
            || lower.contains("lỗi")
        {
            (pal.danger_text, lucide::BAN)
        } else if lower.contains("chưa đầy đủ") || lower.contains("chưa được") {
            (pal.warning, lucide::INFO)
        } else if text.contains('⏳') || text.contains("📲") || lower.starts_with("đang ") {
            (pal.primary_hover, lucide::REFRESH)
        } else {
            (pal.accent_online, lucide::CHECK)
        };
        // Strip redundant leading raw Unicode emoji since the tonal Lucide badge carries status.
        let clean_text = text
            .trim()
            .trim_start_matches(['✅', '⚠', '⏳', '📲', '🔔', '⏰', '🙈', '\u{fe0f}'])
            .trim_start();
        let display_text = if clean_text.is_empty() {
            text.as_str()
        } else {
            clean_text
        };
        // Split long multi-sentence notices into a crisp headline + muted detail line.
        let (headline, detail) = if display_text.chars().count() > 54 {
            if let Some((head, tail)) = display_text.split_once(". ") {
                let t = tail.trim();
                if !head.trim().is_empty() && !t.is_empty() {
                    (head.trim(), Some(t))
                } else {
                    (display_text, None)
                }
            } else {
                (display_text, None)
            }
        } else {
            (display_text, None)
        };
        let remaining_frac = (1.0 - (elapsed_ms as f32 / lifetime.max(1) as f32)).clamp(0.0, 1.0);
        let mut reveal_clicked = false;
        let mut dismiss_clicked = false;
        egui::Area::new(Id::new("floating_toast_notice"))
            .order(egui::Order::Tooltip)
            .anchor(egui::Align2::RIGHT_TOP, Vec2::new(-16.0, top_gap - slide_y))
            .interactable(true)
            .show(ctx, |ui| {
                let frame_resp = egui::Frame::NONE
                    .fill(pal.bg_elevated)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .corner_radius(CornerRadius::same(12))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 3],
                        blur: 10,
                        spread: 0,
                        color: Color32::from_black_alpha(if pal.is_dark { 90 } else { 28 }),
                    })
                    .inner_margin(Margin {
                        left: 12,
                        right: 10,
                        top: 10,
                        bottom: 12,
                    })
                    .show(ui, |ui| {
                        ui.set_max_width((toast_w - 22.0).max(180.0));
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = 10.0;
                            let (badge_rect, _) =
                                ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
                            ui.painter().rect_filled(
                                badge_rect,
                                CornerRadius::same(8),
                                accent_col.gamma_multiply(if pal.is_dark { 0.16 } else { 0.10 }),
                            );
                            ui.painter().rect_stroke(
                                badge_rect,
                                CornerRadius::same(8),
                                Stroke::new(
                                    1.0_f32,
                                    accent_col.gamma_multiply(if pal.is_dark { 0.34 } else { 0.28 }),
                                ),
                                egui::StrokeKind::Middle,
                            );
                            draw_lucide_icon(
                                ui.painter(),
                                badge_rect.center(),
                                badge_icon,
                                13.5,
                                accent_col,
                            );

                            let text_max_w = (toast_w - 94.0).max(120.0);
                            ui.allocate_ui_with_layout(
                                Vec2::new(text_max_w, 0.0),
                                Layout::top_down(Align::Min),
                                |ui| {
                                    ui.spacing_mut().item_spacing.y = 3.0;
                                    if detail.is_none() {
                                        ui.add_space(3.0);
                                    }
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(headline)
                                                .size(12.5)
                                                .color(pal.text_primary)
                                                .strong(),
                                        )
                                        .wrap()
                                        .selectable(false),
                                    );
                                    if let Some(sub) = detail {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(sub)
                                                    .size(11.5)
                                                    .color(pal.text_secondary),
                                            )
                                            .wrap()
                                            .selectable(false),
                                        );
                                    }
                                    if reveal_path.is_some() {
                                        ui.add_space(5.0);
                                        let btn = egui::Button::new(
                                            RichText::new(format!(
                                                "{} Mở thư mục",
                                                lucide::FOLDER_OPEN
                                            ))
                                            .size(11.5)
                                            .color(pal.text_primary),
                                        )
                                        .fill(pal.bg_app)
                                        .stroke(Stroke::new(1.0_f32, pal.border))
                                        .corner_radius(CornerRadius::same(6))
                                        .min_size(Vec2::new(98.0, 26.0));
                                        reveal_clicked = ui
                                            .add(btn)
                                            .on_hover_cursor(CursorIcon::PointingHand)
                                            .on_hover_text("Mở thư mục chứa tập tin vừa lưu")
                                            .clicked();
                                    }
                                },
                            );

                            let (x_rect, x_resp) =
                                ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
                            let x_hovered = x_resp.hovered();
                            if x_hovered {
                                ui.painter().rect_filled(
                                    x_rect,
                                    CornerRadius::same(6),
                                    pal.bg_hover,
                                );
                            }
                            draw_lucide_icon(
                                ui.painter(),
                                x_rect.center(),
                                lucide::X,
                                12.0,
                                if x_hovered {
                                    pal.text_primary
                                } else {
                                    pal.text_muted
                                },
                            );
                            if x_resp
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .on_hover_text("Đóng thông báo")
                                .clicked()
                            {
                                dismiss_clicked = true;
                            }
                        });
                    });

                // Quiet 2px auto-dismiss hairline tucked neatly along the bottom edge.
                let r = frame_resp.response.rect;
                let bar_w = (r.width() - 24.0).max(20.0);
                let bar_track = Rect::from_min_size(
                    Pos2::new(r.left() + 12.0, r.bottom() - 4.0),
                    Vec2::new(bar_w, 2.0),
                );
                ui.painter().rect_filled(
                    bar_track,
                    CornerRadius::same(1),
                    pal.border.linear_multiply(0.5),
                );
                let fill_w = (bar_w * remaining_frac).max(0.0);
                if fill_w > 0.5 {
                    ui.painter().rect_filled(
                        Rect::from_min_size(bar_track.min, Vec2::new(fill_w, 2.0)),
                        CornerRadius::same(1),
                        accent_col.linear_multiply(0.85),
                    );
                }
            });
        if dismiss_clicked {
            self.toast_notice = None;
            self.toast_reveal_path = None;
            return;
        }
        if let Some(path) = reveal_path {
            if reveal_clicked {
                // A saved folder (a whole album) opens itself; a saved file is selected inside
                // its parent folder. Checked on click only, never per frame.
                let opened = if std::path::Path::new(&path).is_dir() {
                    crate::storage_manager::try_open_in_file_manager(std::path::Path::new(&path))
                } else {
                    super::reveal_in_file_manager(&path);
                    Ok(())
                };
                self.toast_notice = None;
                self.toast_reveal_path = None;
                if let Err(e) = opened {
                    self.show_toast(e);
                }
                return;
            }
        }
        ctx.request_repaint_after(Duration::from_millis(60));
    }

    pub(super) fn render_phone_lookup_modal(&mut self, ctx: &egui::Context, pal: &ThemePalette) {
        if !self.phone_modal_open {
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.phone_modal_open = false;
            return;
        }

        let mut open = true;
        let mut trigger_lookup: Option<String> = None;
        let mut open_chat_user: Option<crate::chat::PhoneLookupResult> = None;
        let mut add_friend_user: Option<(String, String)> = None;

        egui::Window::new("Tìm kiếm Số điện thoại & Kết bạn Zalo")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .default_width((ctx.content_rect().width() * 0.78).clamp(280.0, 390.0))
            .frame(
                egui::Frame::window(&ctx.global_style())
                    .fill(pal.bg_elevated)
                    .corner_radius(CornerRadius::same(14))
                    .stroke(Stroke::new(1.2_f32, pal.primary))
                    .inner_margin(Margin::symmetric(20, 16)),
            )
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(
                        "Nhập số điện thoại để tìm tài khoản Zalo (VD: 0912345678 hoặc +84...):",
                    )
                    .size(12.2)
                    .color(pal.text_secondary),
                );
                ui.add_space(6.0);

                ui.horizontal(|ui| {
                    let te = egui::TextEdit::singleline(&mut self.phone_modal_input)
                        .hint_text("Số điện thoại Zalo...")
                        .margin(Margin::symmetric(10, 7))
                        .desired_width(250.0);
                    let resp = ui.add(te);
                    let enter = (resp.lost_focus() || resp.has_focus())
                        && ui.input(|i| i.key_pressed(Key::Enter));

                    let search_btn = egui::Button::new(
                        RichText::new("Tìm kiếm")
                            .size(12.8)
                            .color(Color32::WHITE)
                            .strong(),
                    )
                    .fill(pal.primary)
                    .corner_radius(CornerRadius::same(8))
                    .min_size(Vec2::new(88.0, 32.0));

                    if (ui
                        .add(search_btn)
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                        || enter)
                        && !self.phone_modal_input.trim().is_empty()
                    {
                        trigger_lookup = Some(self.phone_modal_input.trim().to_string());
                    }
                });

                ui.add_space(12.0);

                if self.phone_lookup_loading {
                    ui.vertical_centered(|ui| {
                        ui.add_space(16.0);
                        ui.spinner();
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new("Đang tra cứu hồ sơ Zalo theo số điện thoại…")
                                .size(12.5)
                                .color(pal.text_secondary),
                        );
                        ui.add_space(12.0);
                    });
                } else if let Some(ref err) = self.phone_lookup_error {
                    egui::Frame::NONE
                        .fill(pal.danger.linear_multiply(0.14))
                        .stroke(Stroke::new(1.0_f32, pal.danger))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::symmetric(12, 10))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(format!("Không tìm thấy: {err}"))
                                    .size(12.5)
                                    .color(pal.text_primary)
                                    .strong(),
                            );
                        });
                } else if let Some(ref prof) = self.phone_lookup_result {
                    egui::Frame::NONE
                        .fill(pal.bg_input)
                        .stroke(Stroke::new(1.0_f32, pal.border))
                        .corner_radius(CornerRadius::same(12))
                        .inner_margin(Margin::symmetric(14, 12))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let (av_rect, _) =
                                    ui.allocate_exact_size(Vec2::splat(54.0), Sense::hover());
                                paint_user_avatar(
                                    ui.painter(),
                                    av_rect.center(),
                                    27.0,
                                    &prof.display_name,
                                    false,
                                    Some(prof.avatar.as_str()),
                                    &self.sticker_textures,
                                    &mut self.loading_stickers,
                                );

                                ui.add_space(6.0);
                                ui.vertical(|ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(&prof.display_name)
                                                .size(15.0)
                                                .color(pal.text_primary)
                                                .strong(),
                                        );
                                        let (f_lbl, f_col) = match prof.friendship {
                                            crate::chat::FriendshipStatus::Friend => {
                                                (format!("{} Bạn bè", lucide::CHECK), pal.accent_online)
                                            }
                                            crate::chat::FriendshipStatus::IncomingPending => {
                                                ("Chờ bạn đồng ý".to_string(), pal.primary_hover)
                                            }
                                            crate::chat::FriendshipStatus::OutgoingPending => {
                                                ("Đã gửi lời mời".to_string(), pal.warning)
                                            }
                                            crate::chat::FriendshipStatus::Stranger => {
                                                ("Chưa kết bạn".to_string(), pal.stranger_fg())
                                            }
                                            crate::chat::FriendshipStatus::Unknown => {
                                                ("Đang kiểm tra…".to_string(), pal.text_muted)
                                            }
                                        };
                                        egui::Frame::NONE
                                            .fill(pal.soft_tint(f_col))
                                            .stroke(Stroke::new(1.0_f32, pal.soft_stroke(f_col)))
                                            .corner_radius(CornerRadius::same(5))
                                            .inner_margin(Margin::symmetric(6, 2))
                                            .show(ui, |ui| {
                                                ui.label(
                                                    RichText::new(f_lbl)
                                                        .size(10.5)
                                                        .color(f_col)
                                                        .strong(),
                                                );
                                            });
                                    });
                                    ui.label(
                                        RichText::new(format!(
                                            "SĐT: {} · UID: {}",
                                            prof.phone, prof.user_id
                                        ))
                                        .size(11.5)
                                        .color(pal.text_secondary),
                                    );
                                    if !prof.status.is_empty() {
                                        ui.label(
                                            RichText::new(&prof.status)
                                                .size(11.5)
                                                .color(pal.text_muted),
                                        );
                                    }
                                });
                            });

                            ui.add_space(12.0);
                            ui.horizontal(|ui| {
                                let chat_btn = egui::Button::new(
                                    RichText::new("Nhắn tin ngay")
                                        .size(12.5)
                                        .color(Color32::WHITE)
                                        .strong(),
                                )
                                .fill(pal.primary)
                                .corner_radius(CornerRadius::same(8))
                                .min_size(Vec2::new(155.0, 32.0));
                                if ui
                                    .add(chat_btn)
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    open_chat_user = Some(prof.clone());
                                }

                                match prof.friendship {
                                    crate::chat::FriendshipStatus::Friend => {
                                        let badge_btn = egui::Button::new(
                                            RichText::new(format!(
                                                "{} Đã là bạn bè",
                                                lucide::CHECK
                                            ))
                                            .size(12.2)
                                            .color(pal.accent_online)
                                            .strong(),
                                        )
                                        .fill(pal.soft_tint(pal.accent_online))
                                        .stroke(Stroke::new(1.0_f32, pal.soft_stroke(pal.accent_online)))
                                        .corner_radius(CornerRadius::same(8))
                                        .min_size(Vec2::new(155.0, 32.0));
                                        ui.add_enabled(false, badge_btn);
                                    }
                                    crate::chat::FriendshipStatus::OutgoingPending => {
                                        let pending_btn = egui::Button::new(
                                            RichText::new("Đã gửi lời mời")
                                                .size(12.2)
                                                .color(pal.warning)
                                                .strong(),
                                        )
                                        .fill(pal.soft_tint(pal.warning))
                                        .stroke(Stroke::new(1.0_f32, pal.soft_stroke(pal.warning)))
                                        .corner_radius(CornerRadius::same(8))
                                        .min_size(Vec2::new(155.0, 32.0));
                                        ui.add_enabled(false, pending_btn);
                                    }
                                    crate::chat::FriendshipStatus::IncomingPending => {
                                        let accept_btn = egui::Button::new(
                                            RichText::new(format!(
                                                "{} Đồng ý kết bạn",
                                                lucide::CHECK
                                            ))
                                            .size(12.5)
                                            .color(Color32::WHITE)
                                            .strong(),
                                        )
                                        .fill(pal.accent_online)
                                        .corner_radius(CornerRadius::same(8))
                                        .min_size(Vec2::new(155.0, 32.0));
                                        if ui
                                            .add(accept_btn)
                                            .on_hover_cursor(CursorIcon::PointingHand)
                                            .clicked()
                                        {
                                            add_friend_user = Some((
                                                prof.user_id.clone(),
                                                prof.display_name.clone(),
                                            ));
                                        }
                                    }
                                    _ => {
                                        let friend_btn = egui::Button::new(
                                            RichText::new(format!(
                                                "{} Kết bạn Zalo",
                                                lucide::USER_PLUS
                                            ))
                                            .size(12.5)
                                            .color(pal.accent_online)
                                            .strong(),
                                        )
                                        .fill(pal.soft_tint(pal.accent_online))
                                        .stroke(Stroke::new(1.0_f32, pal.soft_stroke(pal.accent_online)))
                                        .corner_radius(CornerRadius::same(8))
                                        .min_size(Vec2::new(155.0, 32.0));
                                        if ui
                                            .add(friend_btn)
                                            .on_hover_cursor(CursorIcon::PointingHand)
                                            .clicked()
                                        {
                                            add_friend_user = Some((
                                                prof.user_id.clone(),
                                                prof.display_name.clone(),
                                            ));
                                        }
                                    }
                                }
                            });
                        });
                }
            });

        if let Some(phone_q) = trigger_lookup {
            self.phone_lookup_loading = true;
            self.phone_lookup_error = None;
            self.phone_lookup_result = None;
            if let Some(tx) = WORKER_TX.get() {
                let _ = tx.send(WorkerCmd::LookupPhone { phone: phone_q });
            }
        }

        if let Some(prof) = open_chat_user {
            if let Some(idx) = self.threads.iter().position(|t| t.id == prof.user_id) {
                self.switch_thread_with_draft(idx);
            } else {
                let opened = Thread {
                    presentation: Default::default(),
                    unread: Default::default(),
                    id: prof.user_id.clone(),
                    name: prof.display_name.clone(),
                    preview: format!("SĐT: {}", prof.phone),
                    time: crate::ui::clock(),
                    avatar: if prof.avatar.is_empty() {
                        None
                    } else {
                        Some(prof.avatar)
                    },
                    is_group: false,
                    messages: Vec::new(),
                    // Khôi phục vanish đã lưu TRƯỚC khi persist: thread mới
                    // `vanish: None` + persist ngay sẽ ghi đè policy trong
                    // SQLite thành tắt → tin cũ ngừng tự xoá (#1260).
                    vanish: {
                        let db = crate::store::db_path_for_account(&self.user_uin);
                        crate::store::MessageStore::open(&db)
                            .ok()
                            .and_then(|st| st.load_thread_vanish(&prof.user_id))
                            .filter(|(d, _)| *d > 0)
                            .map(|(duration_sec, started_at_sec)| {
                                crate::chat::VanishSetting {
                                    duration_sec,
                                    started_at_sec,
                                }
                            })
                    },
                };
                // Đăng ký watch trước persist để sweep tick 2s không bỏ lỡ (#1260).
                if opened.vanish.as_ref().is_some_and(|v| v.enabled()) {
                    if let Ok(mut watch) = VANISH_THREADS.lock() {
                        if watch.0 == self.user_uin
                            && watch.1 == self.active_account_epoch
                            && !watch.2.contains(&opened.id)
                        {
                            watch.2.push(opened.id.clone());
                        }
                    }
                }
                let prev = self.selected_thread_index;
                let had_threads = !self.threads.is_empty();
                self.threads.insert(0, opened);
                if had_threads {
                    self.selected_thread_index = prev.saturating_add(1);
                }
                self.switch_thread_with_draft(0);
                self.persist_threads_async();
            }
            self.search_query.clear();
            self.phone_modal_open = false;
            self.show_toast(format!("Đã mở cuộc trò chuyện với {}", prof.display_name));
        }

        if let Some((uid, uname)) = add_friend_user {
            if let Some(tx) = WORKER_TX.get() {
                let _ = tx.send(WorkerCmd::AddFriend {
                    user_id: uid,
                    user_name: uname.clone(),
                });
            }
            self.show_toast(format!("Đang gửi lời mời kết bạn tới {uname}…"));
        }

        if !open {
            self.phone_modal_open = false;
        }
    }
    /// Apply a background Settings picker result to the active session.
    ///
    /// Callers must verify `(uin, account_epoch)` via `matches_account_activation` before
    /// invoking this method because migration branches write into `self.user_uin`'s store.
    pub(super) fn apply_settings_pick(&mut self, purpose: PickPurpose, pick: FolderPick) {
        let dir_path = match pick {
            FolderPick::Picked(p) => p,
            FolderPick::LaunchFailed(e) => {
                self.show_toast(format!("⚠️ {e}"));
                return;
            }
            FolderPick::Cancelled => return,
        };
        match purpose {
            PickPurpose::DownloadDir => {
                self.settings.download_dir = dir_path.display().to_string();
                self.settings.save();
                self.show_toast(format!(
                    "Đã đổi thư mục lưu file: {}",
                    self.settings.download_dir
                ));
            }
            PickPurpose::StorageRoot => {
                match crate::storage_manager::relocate_storage_root(&dir_path) {
                    Ok(()) => {
                        self.settings.storage_root = dir_path.display().to_string();
                        self.settings.save();
                        crate::storage_manager::trigger_scan();
                        self.show_toast(format!(
                            "✅ Đã chuyển vị trí lưu trữ sang: {}",
                            dir_path.display()
                        ));
                    }
                    Err(e) => self.show_toast(format!("⚠️ {e}")),
                }
            }
            PickPurpose::MigrateDir | PickPurpose::MigrateFile => {
                let db_path = crate::store::db_path_for_account(&self.user_uin);
                match crate::store::import_history_from_path(&dir_path, &db_path) {
                    Ok(summary) => {
                        let t_cnt = summary.threads_imported;
                        let m_cnt = summary.messages_imported;
                        crate::store::load_history_into_threads(
                            &db_path,
                            &mut self.threads,
                            crate::store::MessageStore::PRELOAD_MSGS,
                        );
                        self.persist_threads_async();
                        self.show_toast(format!(
                            "✅ Đã nhập {m_cnt} tin nhắn từ {t_cnt} hội thoại vào {db_path}"
                        ));
                    }
                    Err(e) => self.show_toast(format!("⚠️ Lỗi nhập lịch sử: {e}")),
                }
            }
        }
    }

    pub(super) fn render_settings_modal(&mut self, ctx: &egui::Context, pal: &ThemePalette) {
        if !self.settings_modal_open {
            self.app_lock_ui.reset_settings_drafts();
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.settings_modal_open = false;
            self.app_lock_ui.reset_settings_drafts();
            self.settings.save();
            return;
        }

        let lang = self.ui_lang();
        let mut open = true;
        let mut language_changed_to: Option<UiLang> = None;
        let screen = ctx.content_rect();
        let win_w = (screen.width() * 0.90)
            .min(screen.width() - 16.0)
            .clamp(280.0, 860.0);
        let win_h = (screen.height() * 0.88)
            .min(screen.height() - 16.0)
            .clamp(260.0, 640.0);
        let sidebar_w = if win_w < 600.0 { 154.0_f32 } else { 214.0_f32 };
        let content_pad_x = if win_w < 600.0 { 14.0_f32 } else { 24.0_f32 };
        let modal_rect = Rect::from_center_size(screen.center(), Vec2::new(win_w, win_h));

        egui::Area::new(Id::new("settings_modal_frosted_backdrop"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (bg_rect, bg_resp) =
                    ui.allocate_exact_size(screen.size(), Sense::click_and_drag());
                ui.painter().rect_filled(
                    bg_rect,
                    CornerRadius::ZERO,
                    if pal.is_dark {
                        Color32::from_rgba_unmultiplied(6, 9, 16, 178)
                    } else {
                        Color32::from_rgba_unmultiplied(15, 23, 42, 132)
                    },
                );
                if bg_resp.clicked() {
                    if let Some(pos) = bg_resp.interact_pointer_pos() {
                        if !modal_rect.contains(pos) {
                            open = false;
                        }
                    }
                }
            });

        let mut theme_switched = false;
        let mut trigger_sync = false;
        let mut trigger_phone_sync = false;
        let mut trigger_resend_phone_sync = false;
        let mut apply_proxy_now = false;
        let mut clear_proxy_now = false;
        let mut spawn_multi_zalo = false;
        let mut pick_dl_dir = false;
        let mut open_dl_dir = false;
        let mut pick_storage_root = false;
        let mut clear_cache_now = false;
        let mut open_storage_dir: Option<std::path::PathBuf> = None;
        let mut pick_migrate_file = false;
        let mut pick_migrate_dir = false;
        let mut export_theme_tpl = false;
        let mut reload_theme_json = false;
        let mut export_sticker_tpl = false;
        let mut reload_sticker_json = false;
        let mut export_autoreply_tpl = false;
        let mut do_logout = false;
        let mut lock_now_requested = false;
        let mut switch_to_uin: Option<String> = None;
        let mut add_new_account = false;

        egui::Window::new("settings_window_modal")
            .order(egui::Order::Foreground)
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size(Vec2::new(win_w, win_h))
            .frame(
                egui::Frame::NONE
                    .fill(pal.bg_chat_canvas)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .corner_radius(CornerRadius::same(12))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 14],
                        blur: 40,
                        spread: 6,
                        color: Color32::from_black_alpha(160),
                    })
                    .inner_margin(Margin::ZERO),
            )
            .show(ctx, |ui| {
                {
                    let v = ui.visuals_mut();
                    let r = CornerRadius::same(8);
                    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, pal.border);
                    v.widgets.inactive.bg_fill = pal.bg_input;
                    v.widgets.inactive.weak_bg_fill = settings_btn_fill_secondary(pal);
                    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, pal.text_primary);
                    v.widgets.hovered.bg_fill = pal.bg_hover;
                    v.widgets.hovered.weak_bg_fill = pal.bg_hover;
                    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, pal.primary);
                    v.widgets.active.bg_fill = pal.bg_selected;
                    v.widgets.active.weak_bg_fill = pal.bg_selected;
                    v.widgets.active.bg_stroke = Stroke::new(1.0_f32, pal.primary);
                    v.widgets.active.fg_stroke = Stroke::new(1.0_f32, pal.text_primary);
                    v.widgets.open.bg_fill = pal.bg_hover;
                    v.widgets.open.bg_stroke = Stroke::new(1.0_f32, pal.primary);
                    v.slider_trailing_fill = true;
                    v.widgets.inactive.corner_radius = r;
                    v.widgets.hovered.corner_radius = r;
                    v.widgets.active.corner_radius = r;
                    v.widgets.open.corner_radius = r;
                }
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    let header_h = 52.0_f32;
                    let footer_h = 48.0_f32;
                    let hairline_col = pal.border.gamma_multiply(0.65);

                    egui::Frame::NONE
                        .fill(pal.bg_sidebar)
                        .inner_margin(Margin::ZERO)
                        .show(ui, |ui| {
                            ui.set_width(sidebar_w);
                            ui.set_height(win_h);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::ZERO;
                                let (hdr_r, _) = ui.allocate_exact_size(
                                    Vec2::new(sidebar_w, header_h),
                                    Sense::hover(),
                                );
                                ui.painter().text(
                                    Pos2::new(hdr_r.left() + 18.0, hdr_r.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    lang.settings_title(),
                                    FontId::new(15.0, font_family_semibold()),
                                    pal.text_primary,
                                );
                                ui.painter().line_segment(
                                    [hdr_r.left_bottom(), hdr_r.right_bottom()],
                                    Stroke::new(1.0_f32, hairline_col),
                                );

                                let nav_scroll_h = (win_h - header_h - footer_h).max(120.0);
                                let tab_w = (sidebar_w - 20.0).max(120.0);
                                egui::ScrollArea::vertical()
                                    .id_salt("settings_sidebar_tabs_scroll")
                                    .max_width(sidebar_w)
                                    .max_height(nav_scroll_h)
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        egui::Frame::NONE
                                            .inner_margin(Margin::symmetric(10, 10))
                                            .show(ui, |ui| {
                                                ui.set_width(tab_w);
                                                let groups: [&[(SettingsTab, &str, &str)]; 3] = [
                                                    &[
                                                        (SettingsTab::General, lucide::SETTINGS, lang.settings_tab_general()),
                                                        (SettingsTab::Account, lucide::USER, lang.settings_tab_account()),
                                                        (SettingsTab::Privacy, lucide::LOCK, lang.settings_tab_privacy()),
                                                    ],
                                                    &[
                                                        (SettingsTab::Appearance, lucide::PAINTBRUSH, lang.settings_tab_appearance()),
                                                        (SettingsTab::Notifications, lucide::BELL, lang.settings_tab_notifications()),
                                                        (SettingsTab::Messages, lucide::MESSAGE_SQUARE, lang.settings_tab_messages()),
                                                        (SettingsTab::Utilities, lucide::SLIDERS, lang.settings_tab_utilities()),
                                                    ],
                                                    &[
                                                        (SettingsTab::Sync, lucide::REFRESH, lang.settings_tab_sync()),
                                                        (SettingsTab::DataStorage, lucide::FOLDER_OPEN, lang.settings_tab_data_storage()),
                                                        (SettingsTab::Update, lucide::SPARKLES, lang.settings_tab_update()),
                                                    ],
                                                ];
                                                let active_icon_col = if pal.is_dark {
                                                    pal.primary_hover
                                                } else {
                                                    pal.primary
                                                };
                                                for (g_idx, group) in groups.into_iter().enumerate() {
                                                    if g_idx > 0 {
                                                        settings_row_divider(
                                                            ui,
                                                            (tab_w - 8.0).max(80.0),
                                                            pal,
                                                        );
                                                    }
                                                    for &(tab, icon, title) in group {
                                                        let is_active = self.settings_tab == tab;
                                                        let (rect, resp) = ui.allocate_exact_size(
                                                            Vec2::new(tab_w, 32.0),
                                                            Sense::click(),
                                                        );
                                                        if is_active || resp.hovered() {
                                                            ui.painter().rect_filled(
                                                                rect,
                                                                CornerRadius::same(8),
                                                                if is_active {
                                                                    pal.bg_selected
                                                                } else {
                                                                    pal.bg_hover
                                                                },
                                                            );
                                                        }
                                                        if is_active {
                                                            let bar_rect = Rect::from_min_size(
                                                                Pos2::new(
                                                                    rect.left() + 2.0,
                                                                    rect.center().y - 8.0,
                                                                ),
                                                                Vec2::new(3.0, 16.0),
                                                            );
                                                            ui.painter().rect_filled(
                                                                bar_rect,
                                                                CornerRadius::same(2),
                                                                pal.primary,
                                                            );
                                                        }
                                                        let icon_col = if is_active {
                                                            active_icon_col
                                                        } else {
                                                            pal.text_secondary
                                                        };
                                                        let label_col = if is_active {
                                                            pal.text_primary
                                                        } else {
                                                            pal.text_secondary
                                                        };
                                                        let label_font = if is_active {
                                                            FontId::new(12.5, font_family_semibold())
                                                        } else {
                                                            FontId::proportional(12.5)
                                                        };
                                                        draw_lucide_icon(
                                                            ui.painter(),
                                                            Pos2::new(rect.left() + 18.0, rect.center().y),
                                                            icon,
                                                            14.0,
                                                            icon_col,
                                                        );
                                                        ui.painter().text(
                                                            Pos2::new(rect.left() + 36.0, rect.center().y),
                                                            egui::Align2::LEFT_CENTER,
                                                            title,
                                                            label_font,
                                                            label_col,
                                                        );
                                                        if resp
                                                            .on_hover_cursor(CursorIcon::PointingHand)
                                                            .clicked()
                                                        {
                                                            self.settings_tab = tab;
                                                            if tab == SettingsTab::DataStorage {
                                                                crate::storage_manager::trigger_scan();
                                                            }
                                                        }
                                                        ui.add_space(2.0);
                                                    }
                                                }
                                            });
                                    });

                                let (ftr_r, _) = ui.allocate_exact_size(
                                    Vec2::new(sidebar_w, footer_h),
                                    Sense::hover(),
                                );
                                ui.painter().line_segment(
                                    [ftr_r.left_top(), ftr_r.right_top()],
                                    Stroke::new(1.0_f32, hairline_col),
                                );
                                let lo_rect = Rect::from_center_size(
                                    ftr_r.center(),
                                    Vec2::new((sidebar_w - 20.0).max(100.0), 34.0),
                                );
                                let lo_resp = ui.interact(
                                    lo_rect,
                                    Id::new("settings_sidebar_logout_btn"),
                                    Sense::click(),
                                );
                                if lo_resp.hovered() {
                                    ui.painter().rect_filled(
                                        lo_rect,
                                        CornerRadius::same(8),
                                        pal.soft_tint(pal.danger),
                                    );
                                }
                                draw_lucide_icon(
                                    ui.painter(),
                                    Pos2::new(lo_rect.left() + 18.0, lo_rect.center().y),
                                    lucide::LOG_OUT,
                                    14.0,
                                    pal.danger_text,
                                );
                                ui.painter().text(
                                    Pos2::new(lo_rect.left() + 36.0, lo_rect.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    lang.settings_logout(),
                                    FontId::new(12.5, font_family_semibold()),
                                    pal.danger_text,
                                );
                                if lo_resp
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .on_hover_text(lang.settings_logout_tooltip())
                                    .clicked()
                                {
                                    do_logout = true;
                                }
                            });
                        });

                    let (div_r, _) =
                        ui.allocate_exact_size(Vec2::new(1.0, win_h), Sense::hover());
                    ui.painter().line_segment(
                        [div_r.center_top(), div_r.center_bottom()],
                        Stroke::new(1.0_f32, pal.border),
                    );

                    let content_w = (win_w - sidebar_w - 1.0).max(200.0);
                    egui::Frame::NONE
                        .fill(pal.bg_chat_canvas)
                        .inner_margin(Margin::ZERO)
                        .show(ui, |ui| {
                            {
                                let s = ui.spacing_mut();
                                s.item_spacing = Vec2::new(8.0, 6.0);
                                s.interact_size.y = 30.0;
                                s.button_padding = Vec2::new(10.0, 6.0);
                                s.slider_width = 160.0;
                            }
                            ui.set_width(content_w);
                            ui.set_height(win_h);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::ZERO;
                                let (chdr_r, _) = ui.allocate_exact_size(
                                    Vec2::new(content_w, header_h),
                                    Sense::hover(),
                                );
                                let tab_title = match self.settings_tab {
                                    SettingsTab::General => lang.settings_tab_general(),
                                    SettingsTab::Account => lang.settings_header_account(),
                                    SettingsTab::Privacy => lang.settings_tab_privacy(),
                                    SettingsTab::Sync => lang.settings_tab_sync(),
                                    SettingsTab::DataStorage => lang.settings_tab_data_storage(),
                                    SettingsTab::Appearance => lang.settings_tab_appearance(),
                                    SettingsTab::Notifications => lang.settings_tab_notifications(),
                                    SettingsTab::Messages => lang.settings_tab_messages(),
                                    SettingsTab::Utilities => lang.settings_tab_utilities(),
                                    SettingsTab::Update => lang.settings_tab_update(),
                                };
                                ui.painter().text(
                                    Pos2::new(chdr_r.left() + content_pad_x, chdr_r.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    tab_title,
                                    FontId::new(15.0, font_family_semibold()),
                                    pal.text_primary,
                                );
                                let close_r = Rect::from_center_size(
                                    Pos2::new(
                                        chdr_r.right() - content_pad_x - 14.0,
                                        chdr_r.center().y,
                                    ),
                                    Vec2::splat(28.0),
                                );
                                let c_resp = ui.interact(
                                    close_r,
                                    Id::new("settings_modal_close_x"),
                                    Sense::click(),
                                );
                                if c_resp.hovered() {
                                    ui.painter().rect_filled(
                                        close_r,
                                        CornerRadius::same(6),
                                        pal.bg_hover,
                                    );
                                }
                                draw_lucide_icon(
                                    ui.painter(),
                                    close_r.center(),
                                    lucide::X,
                                    14.0,
                                    if c_resp.hovered() {
                                        pal.text_primary
                                    } else {
                                        pal.text_secondary
                                    },
                                );
                                if c_resp
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    open = false;
                                }
                                ui.painter().line_segment(
                                    [chdr_r.left_bottom(), chdr_r.right_bottom()],
                                    Stroke::new(1.0_f32, hairline_col),
                                );

                                let body_h = (win_h - header_h).max(160.0);
                                let inner_w =
                                    (content_w - content_pad_x * 2.0 - 12.0).max(220.0);
                                let card_w = (inner_w - 32.0).max(180.0);
                                egui::ScrollArea::vertical()
                                    .id_salt(("settings_tab_scroll", self.settings_tab as u8))
                                    .max_width(content_w)
                                    .max_height(body_h)
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        egui::Frame::NONE
                                            .inner_margin(Margin {
                                                left: (content_pad_x).round() as i8,
                                                right: (content_pad_x).round() as i8,
                                                top: 16,
                                                bottom: 24,
                                            })
                                            .show(ui, |ui| {
                                                ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                                                ui.vertical(|ui| {
                                                    ui.set_min_width(inner_w);
                                                    ui.set_max_width(inner_w);
                                                    ui.style_mut().wrap_mode =
                                                        Some(egui::TextWrapMode::Wrap);
                                                    match self.settings_tab {
                                                        SettingsTab::General => {
                                                            settings_section_header(
                                                                ui,
                                                                inner_w,
                                                                lang.pick("Danh bạ", "Contacts"),
                                                                Some(lang.pick(
                                                                    "Tùy chọn danh sách liên hệ hiển thị trong danh bạ",
                                                                    "Choose which contacts appear in your Contacts list",
                                                                )),
                                                                None,
                                                                pal,
                                                            );
                                                            settings_card_frame(pal).show(ui, |ui| {
                                                                ui.set_min_width(card_w);
                                                                ui.set_max_width(card_w);
                                                                if settings_radio_row(
                                                                    ui,
                                                                    card_w,
                                                                    self.settings.show_all_contacts,
                                                                    lang.pick("Hiển thị tất cả danh bạ", "Show all contacts"),
                                                                    None,
                                                                    pal,
                                                                ) {
                                                                    self.settings.show_all_contacts = true;
                                                                    self.settings.save();
                                                                }
                                                                settings_row_divider(ui, card_w, pal);
                                                                if settings_radio_row(
                                                                    ui,
                                                                    card_w,
                                                                    !self.settings.show_all_contacts,
                                                                    lang.pick("Chỉ hiển thị bạn bè đang sử dụng Zalo", "Show only friends using Zalo"),
                                                                    None,
                                                                    pal,
                                                                ) {
                                                                    self.settings.show_all_contacts = false;
                                                                    self.settings.save();
                                                                }
                                                            });

                                                            ui.add_space(16.0);
                                                            settings_section_header(
                                                                ui,
                                                                inner_w,
                                                                lang.pick("Ngôn ngữ & Dịch thuật", "Language & Translation"),
                                                                None,
                                                                None,
                                                                pal,
                                                            );
                                                            settings_card_frame(pal).show(ui, |ui| {
                                                                ui.set_min_width(card_w);
                                                                ui.set_max_width(card_w);
                                                                ui.allocate_ui(Vec2::new(card_w, 30.0), |ui| {
                                                                    ui.set_width(card_w);
                                                                    ui.horizontal(|ui| {
                                                                        ui.label(
                                                                            RichText::new(lang.pick("Ngôn ngữ hiển thị", "Display language"))
                                                                                .color(pal.text_primary)
                                                                                .size(13.0),
                                                                        );
                                                                        ui.with_layout(
                                                                            Layout::right_to_left(Align::Center),
                                                                            |ui| {
                                                                                let prev_lang = self.settings.language.clone();
                                                                                egui::ComboBox::from_id_salt("setting_lang_combo")
                                                                                    .width(156.0)
                                                                                    .truncate()
                                                                                    .selected_text(lang.canonical_setting())
                                                                                    .show_ui(ui, |ui| {
                                                                                        ui.selectable_value(&mut self.settings.language, "Tiếng Việt".into(), "Tiếng Việt");
                                                                                        ui.selectable_value(&mut self.settings.language, "English".into(), "English");
                                                                                    });
                                                                                if self.settings.language != prev_lang {
                                                                                    let next_lang = UiLang::from_setting(&self.settings.language);
                                                                                    self.settings.language = next_lang.canonical_setting().to_owned();
                                                                                    self.settings.save();
                                                                                    language_changed_to = Some(next_lang);
                                                                                    ctx.request_repaint();
                                                                                }
                                                                            },
                                                                        );
                                                                    });
                                                                });
                                                                settings_row_divider(ui, card_w, pal);
                                                                ui.allocate_ui(Vec2::new(card_w, 30.0), |ui| {
                                                                    ui.set_width(card_w);
                                                                    ui.horizontal(|ui| {
                                                                        ui.label(
                                                                            RichText::new(lang.pick("Dịch tin nhắn sang ngôn ngữ", "Translate messages to"))
                                                                                .color(pal.text_primary)
                                                                                .size(13.0),
                                                                        );
                                                                        ui.with_layout(
                                                                            Layout::right_to_left(Align::Center),
                                                                            |ui| {
                                                                                let resp = ui.add_sized(
                                                                                    [68.0, 30.0],
                                                                                    egui::TextEdit::singleline(&mut self.settings.translate_target)
                                                                                        .vertical_align(Align::Center)
                                                                                        .hint_text("vi"),
                                                                                );
                                                                                if resp.lost_focus() {
                                                                                    let norm = self.settings.translate_target.trim().to_ascii_lowercase();
                                                                                    self.settings.translate_target = if norm.is_empty() { "vi".into() } else { norm };
                                                                                    self.settings.save();
                                                                                } else if resp.changed() {
                                                                                    self.settings.save();
                                                                                }
                                                                            },
                                                                        );
                                                                    });
                                                                });
                                                            });

                                                            ui.add_space(16.0);
                                                            settings_section_header(
                                                                ui,
                                                                inner_w,
                                                                lang.pick("Khởi động & Lưu trữ", "Startup & Storage"),
                                                                None,
                                                                None,
                                                                pal,
                                                            );
                                                            settings_card_frame(pal).show(ui, |ui| {
                                                                ui.set_min_width(card_w);
                                                                ui.set_max_width(card_w);
                                                                settings_toggle_row(
                                                                    ui,
                                                                    card_w,
                                                                    lang.pick("Khởi động Zalo khi mở máy", "Launch Zalo on system startup"),
                                                                    None,
                                                                    &mut self.settings.autostart_on_boot,
                                                                    pal,
                                                                );
                                                                settings_row_divider(ui, card_w, pal);
                                                                let previous_close_to_tray = self.settings.close_to_tray;
                                                                let close_to_tray_desc = if cfg!(target_os = "macos") {
                                                                    lang.pick(
                                                                        "Nhấn nút đóng (X) sẽ thu nhỏ ứng dụng xuống Dock thay vì thoát hoàn toàn (Ctrl+Q để thoát hẳn)",
                                                                        "Clicking Close (X) minimizes the app to the Dock instead of quitting (Ctrl+Q to quit)",
                                                                    )
                                                                } else if cfg!(target_os = "linux") {
                                                                    lang.pick(
                                                                        "Nhấn nút đóng (X) sẽ ẩn ứng dụng xuống khay hệ thống khi phiên làm việc hỗ trợ khay (X11); trên Wayland hoặc khi không có khay ứng dụng sẽ thoát (Ctrl+Q để thoát hẳn)",
                                                                        "Clicking Close (X) hides the app to the system tray on supported sessions (X11); on Wayland or without a tray it exits (Ctrl+Q to quit)",
                                                                    )
                                                                } else {
                                                                    lang.pick(
                                                                        "Nhấn nút đóng (X) sẽ ẩn ứng dụng xuống khay hệ thống thay vì thoát hoàn toàn (Ctrl+Q để thoát hẳn)",
                                                                        "Clicking Close (X) hides the app to the system tray instead of quitting (Ctrl+Q to quit)",
                                                                    )
                                                                };
                                                                settings_toggle_row(
                                                                    ui,
                                                                    card_w,
                                                                    lang.pick("Thu nhỏ xuống khay hệ thống khi đóng cửa sổ", "Minimize to system tray on close"),
                                                                    Some(close_to_tray_desc),
                                                                    &mut self.settings.close_to_tray,
                                                                    pal,
                                                                );
                                                                if self.settings.close_to_tray != previous_close_to_tray {
                                                                    self.settings.save();
                                                                }
                                                                settings_row_divider(ui, card_w, pal);
                                                                settings_toggle_row(
                                                                    ui,
                                                                    card_w,
                                                                    lang.pick("Ghi nhớ tài khoản đăng nhập lần trước", "Remember last signed-in account"),
                                                                    None,
                                                                    &mut self.settings.remember_login,
                                                                    pal,
                                                                );
                                                                settings_row_divider(ui, card_w, pal);
                                                                static DEFAULT_DL_DIR_LABEL: std::sync::OnceLock<String> =
                                                                    std::sync::OnceLock::new();
                                                                let trimmed_dl_dir = self.settings.download_dir.trim();
                                                                let display_dl_dir = if trimmed_dl_dir.is_empty() {
                                                                    DEFAULT_DL_DIR_LABEL
                                                                        .get_or_init(|| {
                                                                            crate::account_manager::os_downloads_dir()
                                                                                .display()
                                                                                .to_string()
                                                                        })
                                                                        .as_str()
                                                                } else {
                                                                    trimmed_dl_dir
                                                                };
                                                                ui.allocate_ui(Vec2::new(card_w, 36.0), |ui| {
                                                                    ui.set_width(card_w);
                                                                    ui.horizontal(|ui| {
                                                                        ui.vertical(|ui| {
                                                                            ui.set_max_width((card_w - 196.0).max(120.0));
                                                                            ui.label(
                                                                                RichText::new("Thư mục lưu tệp")
                                                                                    .color(pal.text_primary)
                                                                                    .size(13.0),
                                                                            );
                                                                            ui.add(
                                                                                egui::Label::new(
                                                                                    RichText::new(display_dl_dir)
                                                                                        .size(11.5)
                                                                                        .color(pal.text_muted),
                                                                                )
                                                                                .truncate(),
                                                                            )
                                                                            .on_hover_text(display_dl_dir);
                                                                        });
                                                                        ui.with_layout(
                                                                            Layout::right_to_left(Align::Center),
                                                                            |ui| {
                                                                                if settings_btn_secondary(ui, "Thay đổi", pal).clicked() {
                                                                                    pick_dl_dir = true;
                                                                                }
                                                                                if settings_btn_secondary(ui, "Mở thư mục", pal).clicked() {
                                                                                    open_dl_dir = true;
                                                                                }
                                                                            },
                                                                        );
                                                                    });
                                                                });
                                                            });

                                                            ui.add_space(16.0);
                                                            settings_section_header(
                                                                ui,
                                                                inner_w,
                                                                "Âm thanh & Video cuộc gọi",
                                                                None,
                                                                None,
                                                                pal,
                                                            );
                                                            settings_card_frame(pal).show(ui, |ui| {
                                                                ui.set_min_width(card_w);
                                                                ui.set_max_width(card_w);
                                                                let (mics, cams, devices_scanning) =
                                                                    crate::media::list_media_devices_nonblocking(false);
                                                                if devices_scanning {
                                                                    ctx.request_repaint_after(Duration::from_millis(120));
                                                                }
                                                                ui.allocate_ui(Vec2::new(card_w, 30.0), |ui| {
                                                                    ui.set_width(card_w);
                                                                    ui.horizontal(|ui| {
                                                                        ui.label(
                                                                            RichText::new(format!("{} Microphone", lucide::MIC))
                                                                                .color(pal.text_primary)
                                                                                .size(13.0),
                                                                        );
                                                                        ui.with_layout(
                                                                            Layout::right_to_left(Align::Center),
                                                                            |ui| {
                                                                                let cur_mic_lbl = if self.settings.selected_mic_device.is_empty() {
                                                                                    "Mặc định hệ thống"
                                                                                } else {
                                                                                    &self.settings.selected_mic_device
                                                                                };
                                                                                egui::ComboBox::from_id_salt("setting_mic_device_combo")
                                                                                    .width(220.0)
                                                                                    .truncate()
                                                                                    .selected_text(cur_mic_lbl)
                                                                                    .show_ui(ui, |ui| {
                                                                                        if ui.selectable_label(self.settings.selected_mic_device.is_empty(), "Mặc định hệ thống").clicked() {
                                                                                            self.settings.selected_mic_device.clear();
                                                                                            crate::media::set_selected_mic_device("");
                                                                                            self.settings.save();
                                                                                        }
                                                                                        for m in &mics {
                                                                                            if ui.selectable_label(self.settings.selected_mic_device == *m, m).clicked() {
                                                                                                self.settings.selected_mic_device = m.clone();
                                                                                                crate::media::set_selected_mic_device(m);
                                                                                                self.settings.save();
                                                                                            }
                                                                                        }
                                                                                    });
                                                                            },
                                                                        );
                                                                    });
                                                                });
                                                                settings_row_divider(ui, card_w, pal);
                                                                ui.allocate_ui(Vec2::new(card_w, 30.0), |ui| {
                                                                    ui.set_width(card_w);
                                                                    ui.horizontal(|ui| {
                                                                        ui.label(
                                                                            RichText::new(format!("{} Camera", lucide::VIDEO))
                                                                                .color(pal.text_primary)
                                                                                .size(13.0),
                                                                        );
                                                                        ui.with_layout(
                                                                            Layout::right_to_left(Align::Center),
                                                                            |ui| {
                                                                                let cur_cam_lbl = if self.settings.selected_camera_device.is_empty() {
                                                                                    cams.first().map(String::as_str).unwrap_or("Mặc định hệ thống")
                                                                                } else {
                                                                                    &self.settings.selected_camera_device
                                                                                };
                                                                                egui::ComboBox::from_id_salt("setting_cam_device_combo")
                                                                                    .width(220.0)
                                                                                    .truncate()
                                                                                    .selected_text(cur_cam_lbl)
                                                                                    .show_ui(ui, |ui| {
                                                                                        if ui.selectable_label(self.settings.selected_camera_device.is_empty(), "Tự động (Camera đầu tiên)").clicked() {
                                                                                            self.settings.selected_camera_device.clear();
                                                                                            crate::media::set_selected_camera_device("");
                                                                                            self.settings.save();
                                                                                        }
                                                                                        for c in &cams {
                                                                                            if ui.selectable_label(self.settings.selected_camera_device == *c, c).clicked() {
                                                                                                self.settings.selected_camera_device = c.clone();
                                                                                                crate::media::set_selected_camera_device(c);
                                                                                                self.settings.save();
                                                                                            }
                                                                                        }
                                                                                    });
                                                                            },
                                                                        );
                                                                    });
                                                                });
                                                                settings_row_divider(ui, card_w, pal);
                                                                let mut gain_f = self.settings.mic_gain_percent as f32;
                                                                let gain_lbl = format!("{}%", self.settings.mic_gain_percent);
                                                                if settings_slider_row(
                                                                    ui,
                                                                    card_w,
                                                                    "Âm lượng thu âm",
                                                                    &mut gain_f,
                                                                    (0.0, 200.0, 5.0),
                                                                    &gain_lbl,
                                                                    pal,
                                                                ) {
                                                                    let val = gain_f.round().clamp(0.0, 200.0) as u32;
                                                                    self.settings.mic_gain_percent = val;
                                                                    crate::media::set_mic_gain_percent(val);
                                                                    self.settings.save();
                                                                }
                                                                settings_row_divider(ui, card_w, pal);
                                                                ui.allocate_ui(Vec2::new(card_w, 22.0), |ui| {
                                                                    ui.set_width(card_w);
                                                                    ui.horizontal(|ui| {
                                                                        ui.label(
                                                                            RichText::new("Mức tín hiệu đầu vào")
                                                                                .color(pal.text_secondary)
                                                                                .size(12.5),
                                                                        );
                                                                        ui.with_layout(
                                                                            Layout::right_to_left(Align::Center),
                                                                            |ui| {
                                                                                let lvl = (crate::media::mic_level_permille() as f32 / 1000.0).clamp(0.0, 1.0);
                                                                                let (m_rect, _) = ui.allocate_exact_size(Vec2::new(220.0, 8.0), Sense::hover());
                                                                                ui.painter().rect_filled(m_rect, CornerRadius::same(4), pal.bg_input_track);
                                                                                if lvl > 0.005 {
                                                                                    let fill_w = (m_rect.width() * lvl).max(4.0);
                                                                                    let fill_col = if lvl > 0.85 {
                                                                                        pal.danger
                                                                                    } else if lvl > 0.6 {
                                                                                        pal.warning
                                                                                    } else {
                                                                                        pal.accent_online
                                                                                    };
                                                                                    ui.painter().rect_filled(
                                                                                        Rect::from_min_size(m_rect.min, Vec2::new(fill_w, m_rect.height())),
                                                                                        CornerRadius::same(4),
                                                                                        fill_col,
                                                                                    );
                                                                                }
                                                                            },
                                                                        );
                                                                    });
                                                                });
                                                                settings_row_divider(ui, card_w, pal);
                                                                ui.allocate_ui(Vec2::new(card_w, 30.0), |ui| {
                                                                    ui.set_width(card_w);
                                                                    ui.horizontal(|ui| {
                                                                        if settings_btn_secondary(
                                                                            ui,
                                                                            format!("{} Mẫu tin nhắn từ chối cuộc gọi →", lucide::MESSAGE_SQUARE),
                                                                            pal,
                                                                        )
                                                                        .clicked()
                                                                        {
                                                                            self.settings_tab = SettingsTab::Messages;
                                                                        }
                                                                        ui.with_layout(
                                                                            Layout::right_to_left(Align::Center),
                                                                            |ui| {
                                                                                let scan_label = if devices_scanning {
                                                                                    format!("{} Đang quét…", lucide::REFRESH)
                                                                                } else {
                                                                                    format!("{} Quét lại thiết bị", lucide::REFRESH)
                                                                                };
                                                                                if settings_btn_secondary(ui, scan_label, pal).clicked() {
                                                                                    let _ = crate::media::list_media_devices_nonblocking(true);
                                                                                    ctx.request_repaint_after(Duration::from_millis(120));
                                                                                }
                                                                            },
                                                                        );
                                                                    });
                                                                });
                                                            });

                                                            ui.add_space(16.0);
                                                            settings_section_header(
                                                                ui,
                                                                inner_w,
                                                                lang.pick("Máy chủ Proxy", "Proxy Server"),
                                                                Some(lang.pick(
                                                                    "Định tuyến kết nối mạng của ứng dụng qua máy chủ Proxy",
                                                                    "Route application network traffic through a proxy server",
                                                                )),
                                                                None,
                                                                pal,
                                                            );
                                                            settings_card_frame(pal).show(ui, |ui| {
                                                                ui.set_min_width(card_w);
                                                                ui.set_max_width(card_w);
                                                                ui.label(
                                                                    RichText::new(lang.pick("Địa chỉ Proxy", "Proxy Address"))
                                                                        .color(pal.text_primary)
                                                                        .size(12.5),
                                                                );
                                                                ui.add_space(4.0);
                                                                ui.horizontal(|ui| {
                                                                    ui.add_sized(
                                                                        [(card_w - 156.0).max(140.0), 30.0],
                                                                        egui::TextEdit::singleline(&mut self.settings.proxy_url)
                                                                            .vertical_align(Align::Center)
                                                                            .hint_text(lang.pick(
                                                                                "http://user:pass@ip:port hoặc socks5://127.0.0.1:1080",
                                                                                "http://user:pass@ip:port or socks5://127.0.0.1:1080",
                                                                            )),
                                                                    );
                                                                    if settings_btn_primary(ui, lang.pick("Áp dụng", "Apply"), pal).clicked() {
                                                                        apply_proxy_now = true;
                                                                    }
                                                                    if settings_btn_secondary(ui, lang.pick("Tắt", "Disable"), pal).clicked() {
                                                                        clear_proxy_now = true;
                                                                    }
                                                                });
                                                            });
                                                        }
                                                        SettingsTab::Account => {
                                                            settings_section_header(
                                                                ui,
                                                                inner_w,
                                                                lang.pick("Tài khoản đang đăng nhập", "Signed-in account"),
                                                                None,
                                                                None,
                                                                pal,
                                                            );
                                                            settings_card_frame(pal).show(ui, |ui| {
                                                                ui.set_min_width(card_w);
                                                                ui.set_max_width(card_w);
                                                                ui.horizontal(|ui| {
                                                                    let (av_r, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
                                                                    let user_disp = if self.user_name.is_empty() {
                                                                        "Người dùng Zalo"
                                                                    } else {
                                                                        &self.user_name
                                                                    };
                                                                    paint_user_avatar(
                                                                        ui.painter(),
                                                                        av_r.center(),
                                                                        22.0,
                                                                        user_disp,
                                                                        false,
                                                                        self.user_avatar.as_deref(),
                                                                        &self.sticker_textures,
                                                                        &mut self.loading_stickers,
                                                                    );
                                                                    ui.add_space(10.0);
                                                                    ui.vertical(|ui| {
                                                                        ui.label(
                                                                            RichText::new(user_disp)
                                                                                .size(13.5)
                                                                                .color(pal.text_primary)
                                                                                .strong(),
                                                                        );
                                                                        ui.add_space(2.0);
                                                                        ui.horizontal(|ui| {
                                                                            let (dr, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                                                                            ui.painter().circle_filled(dr.center(), 3.5, pal.accent_online);
                                                                            ui.label(RichText::new("Đang hoạt động").size(11.5).color(pal.accent_online));
                                                                            if !self.user_uin.is_empty() {
                                                                                ui.label(RichText::new(format!("· UIN {}", self.user_uin)).size(11.5).color(pal.text_muted));
                                                                            }
                                                                        });
                                                                    });
                                                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                                        if settings_btn_danger(ui, "Đăng xuất", pal).clicked() {
                                                                            do_logout = true;
                                                                        }
                                                                    });
                                                                });
                                                            });

                                                            ui.add_space(16.0);
                                                            ui.allocate_ui(Vec2::new(inner_w, 28.0), |ui| {
                                                                ui.set_width(inner_w);
                                                                ui.horizontal(|ui| {
                                                                    ui.label(
                                                                        RichText::new("Tài khoản đã lưu trên thiết bị")
                                                                            .color(pal.text_primary)
                                                                            .size(12.5)
                                                                            .strong(),
                                                                    );
                                                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                                        if settings_btn_accent(
                                                                            ui,
                                                                            format!("{} Thêm tài khoản", lucide::PLUS),
                                                                            pal,
                                                                        )
                                                                        .clicked()
                                                                        {
                                                                            add_new_account = true;
                                                                        }
                                                                    });
                                                                });
                                                            });
                                                            ui.add_space(2.0);
                                                            ui.label(
                                                                RichText::new("Chuyển đổi nhanh giữa các tài khoản Zalo đã lưu trên thiết bị")
                                                                    .size(11.5)
                                                                    .color(pal.text_muted),
                                                            );
                                                            ui.add_space(6.0);

                                                            let saved = crate::account_manager::list_saved_accounts(&self.user_uin);
                                                            let mut delete_target: Option<String> = None;

                                                            if saved.is_empty() {
                                                                settings_card_frame(pal).show(ui, |ui| {
                                                                    ui.set_min_width(card_w);
                                                                    ui.set_max_width(card_w);
                                                                    ui.label(
                                                                        RichText::new("Chưa có tài khoản khác được lưu trên thiết bị.")
                                                                            .size(12.5)
                                                                            .color(pal.text_muted),
                                                                    );
                                                                });
                                                            } else {
                                                                settings_card_frame(pal).show(ui, |ui| {
                                                                    ui.set_min_width(card_w);
                                                                    ui.set_max_width(card_w);
                                                                    for (idx, acc) in saved.iter().enumerate() {
                                                                        if idx > 0 {
                                                                            settings_row_divider(ui, card_w, pal);
                                                                        }
                                                                        let row_frame = if acc.is_current {
                                                                            egui::Frame::NONE
                                                                                .fill(pal.bg_selected)
                                                                                .corner_radius(CornerRadius::same(8))
                                                                                .inner_margin(Margin::symmetric(10, 8))
                                                                        } else {
                                                                            egui::Frame::NONE
                                                                                .inner_margin(Margin::symmetric(4, 4))
                                                                        };
                                                                        row_frame.show(ui, |ui| {
                                                                            let inner_row_w = if acc.is_current {
                                                                                (card_w - 20.0).max(160.0)
                                                                            } else {
                                                                                (card_w - 8.0).max(160.0)
                                                                            };
                                                                            ui.set_width(inner_row_w);
                                                                            ui.horizontal(|ui| {
                                                                                let (av_r, _) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
                                                                                paint_user_avatar(
                                                                                    ui.painter(),
                                                                                    av_r.center(),
                                                                                    17.0,
                                                                                    &acc.display_name,
                                                                                    false,
                                                                                    acc.avatar.as_deref(),
                                                                                    &self.sticker_textures,
                                                                                    &mut self.loading_stickers,
                                                                                );
                                                                                ui.add_space(8.0);
                                                                                ui.vertical(|ui| {
                                                                                    ui.label(RichText::new(&acc.display_name).size(13.0).color(pal.text_primary).strong());
                                                                                    ui.label(RichText::new(acc.subtitle()).size(11.5).color(pal.text_muted));
                                                                                });
                                                                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                                                    if acc.is_current {
                                                                                        ui.label(
                                                                                            RichText::new(format!("{} Đang sử dụng", lucide::CHECK))
                                                                                                .size(11.5)
                                                                                                .color(pal.accent_online)
                                                                                                .strong(),
                                                                                        );
                                                                                    } else {
                                                                                        let del_btn = egui::Button::new(
                                                                                            RichText::new(lucide::X).size(12.5).color(pal.text_muted),
                                                                                        )
                                                                                        .fill(settings_btn_fill_secondary(pal))
                                                                                        .stroke(Stroke::new(1.0_f32, pal.border))
                                                                                        .corner_radius(CornerRadius::same(6))
                                                                                        .min_size(Vec2::new(30.0, 30.0));
                                                                                        if ui
                                                                                            .add(del_btn)
                                                                                            .on_hover_cursor(CursorIcon::PointingHand)
                                                                                            .on_hover_text("Xóa tài khoản này khỏi danh sách lưu")
                                                                                            .clicked()
                                                                                        {
                                                                                            delete_target = Some(acc.uin.clone());
                                                                                        }
                                                                                        if settings_btn_accent(
                                                                                            ui,
                                                                                            format!("{} Chuyển sang", lucide::REFRESH),
                                                                                            pal,
                                                                                        )
                                                                                        .clicked()
                                                                                        {
                                                                                            switch_to_uin = Some(acc.uin.clone());
                                                                                        }
                                                                                    }
                                                                                });
                                                                            });
                                                                        });
                                                                    }
                                                                });
                                                            }

                                                            if let Some(target) = delete_target {
                                                                match crate::account_manager::delete_saved_account(&target) {
                                                                    Ok(()) => {
                                                                        self.show_toast("✅ Đã xóa tài khoản đã lưu khỏi thiết bị.");
                                                                    }
                                                                    Err(e) => {
                                                                        self.show_toast(format!(
                                                                            "⚠️ Không thể xóa hết dữ liệu tài khoản: {e}"
                                                                        ));
                                                                    }
                                                                }
                                                                self.refresh_saved_credentials_cache();
                                                            }

                                                            ui.add_space(16.0);
                                                            settings_section_header(
                                                                ui,
                                                                inner_w,
                                                                "Mở nhiều cửa sổ độc lập",
                                                                Some("Khởi chạy thêm một cửa sổ Zalo riêng biệt với hồ sơ dữ liệu độc lập"),
                                                                None,
                                                                pal,
                                                            );
                                                            settings_card_frame(pal).show(ui, |ui| {
                                                                ui.set_min_width(card_w);
                                                                ui.set_max_width(card_w);
                                                                ui.horizontal(|ui| {
                                                                    ui.label(
                                                                        RichText::new("Tên hồ sơ")
                                                                            .color(pal.text_secondary)
                                                                            .size(12.5),
                                                                    );
                                                                    ui.add_sized(
                                                                        [150.0, 30.0],
                                                                        egui::TextEdit::singleline(&mut self.settings.multi_profile_name)
                                                                            .vertical_align(Align::Center)
                                                                            .hint_text("acc2, work, shop…"),
                                                                    );
                                                                    ui.with_layout(
                                                                        Layout::right_to_left(Align::Center),
                                                                        |ui| {
                                                                            if settings_btn_primary(
                                                                                ui,
                                                                                format!("{} Mở cửa sổ mới", lucide::PLUS),
                                                                                pal,
                                                                            )
                                                                            .clicked()
                                                                            {
                                                                                spawn_multi_zalo = true;
                                                                            }
                                                                        },
                                                                    );
                                                                });
                                                            });
                                                        }
                                                        SettingsTab::Privacy => {
                                                            lock_now_requested |=
                                                                self.render_privacy_app_lock_section(ui, ctx, pal);
                                                            self.render_privacy_db_encryption_section(ui, ctx, pal);
                                                            ui.add_space(16.0);
                                                            settings_section_header(
                                                                ui,
                                                                inner_w,
                                                                lang.pick("Cá nhân", "Personal"),
                                                                None,
                                                                None,
                                                                pal,
                                                            );
                                                            settings_card_frame(pal).show(ui, |ui| {
                                                                ui.set_min_width(card_w);
                                                                ui.set_max_width(card_w);
                                                                ui.allocate_ui(Vec2::new(card_w, 30.0), |ui| {
                                                                    ui.set_width(card_w);
                                                                    ui.horizontal(|ui| {
                                                                        ui.label(RichText::new(lang.pick("Hiện ngày sinh", "Show birthday")).color(pal.text_primary).size(13.0));
                                                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                                            egui::ComboBox::from_id_salt("setting_bday_combo")
                                                                                .width(180.0)
                                                                                .truncate()
                                                                                .selected_text(&self.settings.show_birthday)
                                                                                .show_ui(ui, |ui| {
                                                                                    ui.selectable_value(&mut self.settings.show_birthday, "Không hiện".into(), "Không hiện");
                                                                                    ui.selectable_value(&mut self.settings.show_birthday, "Hiện ngày, tháng, năm".into(), "Hiện ngày, tháng, năm");
                                                                                    ui.selectable_value(&mut self.settings.show_birthday, "Hiện ngày, tháng".into(), "Hiện ngày, tháng");
                                                                                });
                                                                        });
                                                                    });
                                                                });
                                                                settings_row_divider(ui, card_w, pal);
                                                                settings_toggle_row(
                                                                    ui,
                                                                    card_w,
                                                                    "Hiển thị trạng thái truy cập",
                                                                    None,
                                                                    &mut self.settings.show_online_status,
                                                                    pal,
                                                                );
                                                            });

                                                            ui.add_space(16.0);
                                                            settings_section_header(
                                                                ui,
                                                                inner_w,
                                                                "Quyền riêng tư nâng cao",
                                                                None,
                                                                Some("Ctrl+Shift+P"),
                                                                pal,
                                                            );
                                                            settings_card_frame(pal).show(ui, |ui| {
                                                                ui.set_min_width(card_w);
                                                                ui.set_max_width(card_w);
                                                                let mut priv_changed = false;
                                                                if settings_toggle_row(
                                                                    ui,
                                                                    card_w,
                                                                    "Không gửi trạng thái \"Đang soạn tin\"",
                                                                    Some("Người khác sẽ không thấy khi bạn đang gõ phím (bạn vẫn thấy khi người khác soạn tin)"),
                                                                    &mut self.settings.block_typing,
                                                                    pal,
                                                                )
                                                                .changed()
                                                                {
                                                                    priv_changed = true;
                                                                }
                                                                settings_row_divider(ui, card_w, pal);
                                                                if settings_toggle_row(
                                                                    ui,
                                                                    card_w,
                                                                    "Không gửi trạng thái \"Đã nhận\"",
                                                                    Some("Không gửi xác nhận đã nhận tin nhắn về máy chủ"),
                                                                    &mut self.settings.block_delivered,
                                                                    pal,
                                                                )
                                                                .changed()
                                                                {
                                                                    priv_changed = true;
                                                                }
                                                                settings_row_divider(ui, card_w, pal);
                                                                if settings_toggle_row(
                                                                    ui,
                                                                    card_w,
                                                                    "Không gửi trạng thái \"Đã xem\"",
                                                                    Some("Xem tin nhắn mà không gửi thông báo đã xem cho người gửi"),
                                                                    &mut self.settings.block_seen,
                                                                    pal,
                                                                )
                                                                .changed()
                                                                {
                                                                    priv_changed = true;
                                                                }
                                                                if priv_changed {
                                                                    self.settings.show_seen_status = !self.settings.block_seen;
                                                                    crate::session::set_privacy_blocker(
                                                                        self.settings.block_typing,
                                                                        self.settings.block_delivered,
                                                                        self.settings.block_seen,
                                                                    );
                                                                    self.settings.save();
                                                                }
                                                            });

                                                            ui.add_space(16.0);
                                                            settings_section_header(
                                                                ui,
                                                                inner_w,
                                                                "Tin nhắn & Cuộc gọi",
                                                                None,
                                                                None,
                                                                pal,
                                                            );
                                                            settings_card_frame(pal).show(ui, |ui| {
                                                                ui.set_min_width(card_w);
                                                                ui.set_max_width(card_w);
                                                                settings_toggle_row(
                                                                    ui,
                                                                    card_w,
                                                                    "Hiện trạng thái \"Đã xem\"",
                                                                    None,
                                                                    &mut self.settings.show_seen_status,
                                                                    pal,
                                                                );
                                                                settings_row_divider(ui, card_w, pal);
                                                                ui.allocate_ui(Vec2::new(card_w, 30.0), |ui| {
                                                                    ui.set_width(card_w);
                                                                    ui.horizontal(|ui| {
                                                                        ui.label(RichText::new("Cho phép nhắn tin").color(pal.text_primary).size(13.0));
                                                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                                            egui::ComboBox::from_id_salt("setting_msg_stranger_combo")
                                                                                .width(180.0)
                                                                                .truncate()
                                                                                .selected_text(&self.settings.allow_message_from)
                                                                                .show_ui(ui, |ui| {
                                                                                    ui.selectable_value(&mut self.settings.allow_message_from, "Tất cả mọi người".into(), "Tất cả mọi người");
                                                                                    ui.selectable_value(&mut self.settings.allow_message_from, "Chỉ bạn bè".into(), "Chỉ bạn bè");
                                                                                });
                                                                        });
                                                                    });
                                                                });
                                                                settings_row_divider(ui, card_w, pal);
                                                                ui.allocate_ui(Vec2::new(card_w, 30.0), |ui| {
                                                                    ui.set_width(card_w);
                                                                    ui.horizontal(|ui| {
                                                                        ui.label(RichText::new("Cho phép gọi điện").color(pal.text_primary).size(13.0));
                                                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                                            egui::ComboBox::from_id_salt("setting_call_stranger_combo")
                                                                                .width(220.0)
                                                                                .truncate()
                                                                                .selected_text(&self.settings.allow_call_from)
                                                                                .show_ui(ui, |ui| {
                                                                                    ui.selectable_value(&mut self.settings.allow_call_from, "Bạn bè và người lạ từng liên hệ".into(), "Bạn bè và người lạ từng liên hệ");
                                                                                    ui.selectable_value(&mut self.settings.allow_call_from, "Tất cả mọi người".into(), "Tất cả mọi người");
                                                                                    ui.selectable_value(&mut self.settings.allow_call_from, "Chỉ bạn bè".into(), "Chỉ bạn bè");
                                                                                });
                                                                        });
                                                                    });
                                                                });
                                                            });

                                                            ui.add_space(16.0);
                                                            settings_section_header(
                                                                ui,
                                                                inner_w,
                                                                "Nguồn tìm kiếm & Kết bạn",
                                                                Some("Quản lý cách người khác tìm thấy và kết bạn với bạn"),
                                                                None,
                                                                pal,
                                                            );
                                                            settings_card_frame(pal).show(ui, |ui| {
                                                                ui.set_min_width(card_w);
                                                                ui.set_max_width(card_w);
                                                                settings_toggle_row(
                                                                    ui,
                                                                    card_w,
                                                                    "Cho phép tìm thấy qua số điện thoại",
                                                                    None,
                                                                    &mut self.settings.allow_search_by_phone,
                                                                    pal,
                                                                );
                                                                settings_row_divider(ui, card_w, pal);
                                                                settings_toggle_row(
                                                                    ui,
                                                                    card_w,
                                                                    "Qua mã QR của tôi",
                                                                    None,
                                                                    &mut self.settings.friend_src_qr,
                                                                    pal,
                                                                );
                                                                settings_row_divider(ui, card_w, pal);
                                                                settings_toggle_row(
                                                                    ui,
                                                                    card_w,
                                                                    "Qua nhóm chung",
                                                                    None,
                                                                    &mut self.settings.friend_src_group,
                                                                    pal,
                                                                );
                                                                settings_row_divider(ui, card_w, pal);
                                                                settings_toggle_row(
                                                                    ui,
                                                                    card_w,
                                                                    "Qua danh thiếp Zalo",
                                                                    None,
                                                                    &mut self.settings.friend_src_card,
                                                                    pal,
                                                                );
                                                            });
                                                        }
                                                        SettingsTab::Sync => {
                                                            settings_section_header(
                                                                ui,
                                                                inner_w,
                                                                lang.pick("Đồng bộ tin nhắn từ điện thoại", "Sync messages from phone"),
                                                                None,
                                                                None,
                                                                pal,
                                                            );
                                                            settings_card_frame(pal).show(ui, |ui| {
                                                                ui.set_min_width(card_w);
                                                                ui.set_max_width(card_w);
                                                                ui.label(
                                                                    RichText::new(lang.pick(
                                                                        "Gửi yêu cầu đến ứng dụng Zalo trên điện thoại để cập nhật tin nhắn cá nhân và nhóm gần đây về máy tính.",
                                                                        "Send a request to the Zalo mobile app to sync recent direct and group messages to this desktop.",
                                                                    ))
                                                                    .color(pal.text_primary)
                                                                    .size(13.0),
                                                                );
                                                                ui.add_space(4.0);
                                                                ui.label(
                                                                    RichText::new(lang.pick(
                                                                        "Điện thoại cần kết nối mạng và mở ứng dụng Zalo để xác nhận yêu cầu đồng bộ.",
                                                                        "Your phone needs an active connection with Zalo open to confirm the sync request.",
                                                                    ))
                                                                    .color(pal.text_muted)
                                                                    .size(11.5),
                                                                );
                                                                ui.add_space(10.0);
                                                                match render_phone_sync_controls_ui(
                                                                    ui,
                                                                    pal,
                                                                    lang,
                                                                    self.phone_sync_progress,
                                                                    &self.phone_sync_status,
                                                                    self.phone_sync_last_report.as_ref(),
                                                                ) {
                                                                    PhoneSyncUiAction::None => {}
                                                                    PhoneSyncUiAction::Start => {
                                                                        trigger_phone_sync = true;
                                                                    }
                                                                    PhoneSyncUiAction::Resend => {
                                                                        trigger_resend_phone_sync = true;
                                                                    }
                                                                    PhoneSyncUiAction::Cancel => {
                                                                        crate::history_sync::PHONE_SYNC_CANCEL.store(
                                                                            true,
                                                                            std::sync::atomic::Ordering::Relaxed,
                                                                        );
                                                                    }
                                                                }
                                                            });

                                                            ui.add_space(16.0);
                                                            settings_section_header(
                                                                ui,
                                                                inner_w,
                                                                "Đồng bộ lịch sử Nhóm & Cloud của tôi",
                                                                None,
                                                                None,
                                                                pal,
                                                            );
                                                            settings_card_frame(pal).show(ui, |ui| {
                                                                ui.set_min_width(card_w);
                                                                ui.set_max_width(card_w);
                                                                ui.label(
                                                                    RichText::new("Tải lịch sử tin nhắn nhóm và Cloud của tôi từ máy chủ Zalo (tối đa 1.000 tin nhắn mỗi cuộc trò chuyện).")
                                                                        .color(pal.text_primary)
                                                                        .size(13.0),
                                                                );
                                                                ui.add_space(4.0);
                                                                let total_msgs: usize = self.threads.iter().map(|t| t.messages.len()).sum();
                                                                ui.label(
                                                                    RichText::new(format!("Đã lưu {} cuộc trò chuyện ({total_msgs} tin nhắn) trên máy.", self.threads.len()))
                                                                        .color(pal.text_muted)
                                                                        .size(11.5),
                                                                );
                                                                ui.add_space(10.0);
                                                                if crate::history_sync::RUNNING.load(std::sync::atomic::Ordering::Relaxed) {
                                                                    let active_col = if pal.is_dark { pal.primary_hover } else { pal.primary };
                                                                    ui.label(RichText::new(&self.status_msg).color(active_col).size(12.5));
                                                                    ui.add_space(6.0);
                                                                    if settings_btn_danger(ui, "Dừng", pal).clicked() {
                                                                        crate::history_sync::CANCEL.store(true, std::sync::atomic::Ordering::Relaxed);
                                                                    }
                                                                } else if settings_btn_primary(
                                                                    ui,
                                                                    format!("{} Đồng bộ Nhóm & Cloud", lucide::REFRESH),
                                                                    pal,
                                                                )
                                                                .clicked()
                                                                {
                                                                    trigger_sync = true;
                                                                }
                                                            });

                                                            ui.add_space(16.0);
                                                            settings_section_header(
                                                                ui,
                                                                inner_w,
                                                                "Nhập lịch sử tin nhắn",
                                                                None,
                                                                None,
                                                                pal,
                                                            );
                                                            settings_card_frame(pal).show(ui, |ui| {
                                                                ui.set_min_width(card_w);
                                                                ui.set_max_width(card_w);
                                                                ui.label(
                                                                    RichText::new("Nhập dữ liệu tin nhắn từ tệp sao lưu (.db, .sqlite, .json) hoặc thư mục dữ liệu Zalo mà không làm mất tin nhắn hiện có.")
                                                                        .color(pal.text_secondary)
                                                                        .size(12.5),
                                                                );
                                                                ui.add_space(10.0);
                                                                ui.horizontal_wrapped(|ui| {
                                                                    if settings_btn_secondary(ui, "Chọn tệp sao lưu…", pal).clicked() {
                                                                        pick_migrate_file = true;
                                                                    }
                                                                    if settings_btn_secondary(ui, "Chọn thư mục dữ liệu Zalo…", pal).clicked() {
                                                                        pick_migrate_dir = true;
                                                                    }
                                                                });
                                                            });

                                                            ui.add_space(16.0);
                                                            settings_section_header(
                                                                ui,
                                                                inner_w,
                                                                "Nhập bản sao lưu Zalo Desktop (.zl.zip)",
                                                                Some("Đăng nhập đúng tài khoản đã tạo bản sao lưu; khóa UIN nội bộ chỉ dùng tại máy và không lưu lại"),
                                                                None,
                                                                pal,
                                                            );
                                                            settings_card_frame(pal).show(ui, |ui| {
                                                                ui.set_min_width(card_w);
                                                                ui.set_max_width(card_w);
                                                                ui.hyperlink_to(
                                                                    RichText::new("Hướng dẫn lấy UIN từ phiên Zalo đã đăng nhập").size(12.5),
                                                                    "https://imtien.com/software-development/decrypting-zalo-desktop-backups/",
                                                                );
                                                                ui.add_space(4.0);
                                                                ui.collapsing("Các bước lấy UIN thủ công trên Windows", |ui| {
                                                                    ui.label(RichText::new("1. Thoát hoàn toàn Zalo từ khay hệ thống. Mở Zalo.exe với --remote-debugging-address=127.0.0.1 --remote-debugging-port=9229.").size(11.5).color(pal.text_secondary));
                                                                    ui.label(RichText::new("2. Trong Chrome/Edge, mở chrome://inspect, kết nối localhost:9229, chọn trang Zalo chính để lấy UIN nội bộ.").size(11.5).color(pal.text_secondary));
                                                                    ui.label(RichText::new("3. Thoát phiên debugger, mở Zalo bình thường rồi nhập UIN vào ô bên dưới.").size(11.5).color(pal.text_secondary));
                                                                });
                                                                settings_row_divider(ui, card_w, pal);
                                                                let backup_busy = self.backup_operation.is_some();
                                                                let backup_ready = self.is_logged_in && !self.user_uin.is_empty() && !backup_busy;
                                                                ui.horizontal_wrapped(|ui| {
                                                                    ui.add_enabled_ui(backup_ready, |ui| {
                                                                        if settings_btn_secondary(ui, "Chọn bản sao lưu…", pal).clicked() {
                                                                            self.start_backup_operation("Đang chọn bản sao lưu…", |operation| WorkerCmd::PickDesktopBackup { operation });
                                                                        }
                                                                    });
                                                                    if let Some(path) = &self.backup_file {
                                                                        let fname = path
                                                                            .file_name()
                                                                            .map(|n| n.to_string_lossy().into_owned())
                                                                            .unwrap_or_default();
                                                                        ui.label(RichText::new(fname).size(12.5).color(pal.text_primary));
                                                                    }
                                                                });
                                                                ui.add_space(6.0);
                                                                ui.label(
                                                                    RichText::new("Thoát Zalo Desktop hoàn toàn từ khay hệ thống trước khi bấm Tự tìm khóa.")
                                                                        .size(11.5)
                                                                        .color(pal.text_muted),
                                                                );
                                                                ui.add_space(8.0);
                                                                ui.horizontal(|ui| {
                                                                    ui.add_sized(
                                                                        [(card_w - 150.0).max(160.0), 30.0],
                                                                        egui::TextEdit::singleline(&mut *self.backup_key)
                                                                            .vertical_align(Align::Center)
                                                                            .password(true)
                                                                            .hint_text("UIN nội bộ (32 ký tự)"),
                                                                    );
                                                                    let find_ready = backup_ready && self.backup_file.is_some();
                                                                    ui.add_enabled_ui(find_ready, |ui| {
                                                                        if settings_btn_secondary(ui, "Tự tìm khóa", pal).clicked() {
                                                                            if let Some(path) = self.backup_file.clone() {
                                                                                self.start_backup_operation("Đang mở Zalo và tìm khóa…", |operation| WorkerCmd::RecoverDesktopBackupKey { path, operation });
                                                                            }
                                                                        }
                                                                    });
                                                                });
                                                                ui.add_space(10.0);
                                                                ui.horizontal(|ui| {
                                                                    if let Some(operation) = &self.backup_operation {
                                                                        ui.spinner();
                                                                        ui.add_enabled_ui(!operation.is_cancelled(), |ui| {
                                                                            if settings_btn_danger(ui, "Dừng tác vụ", pal).clicked() {
                                                                                operation.cancel();
                                                                                self.backup_status = "Đang dừng tác vụ…".into();
                                                                            }
                                                                        });
                                                                    } else {
                                                                        let ready = backup_ready && self.backup_file.is_some() && self.backup_key.len() == 32;
                                                                        ui.add_enabled_ui(ready, |ui| {
                                                                            if settings_btn_primary(ui, "Nhập bản sao lưu", pal).clicked() {
                                                                                if let Some(path) = self.backup_file.clone() {
                                                                                    let key = zeroize::Zeroizing::new(std::mem::take(&mut *self.backup_key));
                                                                                    self.start_backup_operation("Đang nhập bản sao lưu…", |operation| WorkerCmd::ImportDesktopBackup { path, key, operation });
                                                                                }
                                                                            }
                                                                        });
                                                                    }
                                                                    if !self.backup_status.is_empty() {
                                                                        ui.label(RichText::new(&self.backup_status).color(pal.text_secondary).size(11.5));
                                                                    }
                                                                });
                                                            });
                                                        }
                                                        SettingsTab::DataStorage => {
                                                            if crate::storage_manager::latest_snapshot().is_none()
                                                                && !crate::storage_manager::is_scanning()
                                                            {
                                                                crate::storage_manager::trigger_scan();
                                                            }
                                                            let scanning = crate::storage_manager::is_scanning();
                                                            if scanning {
                                                                ctx.request_repaint_after(Duration::from_millis(120));
                                                            }
                                                            let snap = crate::storage_manager::latest_snapshot().unwrap_or_default();
                                                            let active_uin = if !self.user_uin.is_empty() {
                                                                self.user_uin.clone()
                                                            } else {
                                                                crate::account_manager::active_uin()
                                                            };

                                                            let zalo_col = pal.primary;
                                                            let other_col = pal.text_muted.gamma_multiply(0.55);

                                                            settings_section_header(
                                                                ui,
                                                                inner_w,
                                                                lang.pick("Tổng quan dung lượng", "Storage overview"),
                                                                None,
                                                                None,
                                                                pal,
                                                            );
                                                            settings_card_frame(pal).show(ui, |ui| {
                                                                ui.set_min_width(card_w);
                                                                ui.set_max_width(card_w);
                                                                let full_root = if snap.storage_root.as_os_str().is_empty() {
                                                                    crate::storage_manager::storage_root()
                                                                } else {
                                                                    snap.storage_root.clone()
                                                                };
                                                                let drive_lbl = if snap.drive_label.is_empty() {
                                                                    full_root.display().to_string()
                                                                } else {
                                                                    snap.drive_label.clone()
                                                                };
                                                                ui.horizontal(|ui| {
                                                                    ui.vertical(|ui| {
                                                                        ui.label(
                                                                            RichText::new("Dữ liệu Zalo đang dùng")
                                                                                .color(pal.text_secondary)
                                                                                .size(11.5),
                                                                        );
                                                                        ui.label(
                                                                            RichText::new(crate::storage_manager::format_bytes(snap.zalo_total_bytes))
                                                                                .color(zalo_col)
                                                                                .size(22.0)
                                                                                .strong(),
                                                                        );
                                                                    });
                                                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                                        if settings_btn_secondary(ui, "Thay đổi vị trí", pal)
                                                                            .on_hover_text(format!("Thư mục gốc hiện tại:\n{}", full_root.display()))
                                                                            .clicked()
                                                                        {
                                                                            pick_storage_root = true;
                                                                        }
                                                                    });
                                                                });
                                                                ui.add_space(4.0);
                                                                ui.label(
                                                                    RichText::new(format!("Vị trí lưu trữ: {drive_lbl}"))
                                                                        .color(pal.text_secondary)
                                                                        .size(11.5),
                                                                )
                                                                .on_hover_text(full_root.display().to_string());
                                                                ui.add_space(8.0);

                                                                let bar_w = card_w;
                                                                let (bar_rect, _) = ui.allocate_exact_size(Vec2::new(bar_w, 10.0), Sense::hover());
                                                                ui.painter().rect_filled(bar_rect, CornerRadius::same(5), pal.bg_input_track);
                                                                if snap.disk_total_bytes > 0 {
                                                                    let total_f = snap.disk_total_bytes as f32;
                                                                    let used_bytes = snap.disk_total_bytes.saturating_sub(snap.disk_free_bytes);
                                                                    let other_bytes = used_bytes.saturating_sub(snap.zalo_total_bytes);
                                                                    let zalo_w = if snap.zalo_total_bytes > 0 {
                                                                        ((snap.zalo_total_bytes as f32 / total_f) * bar_w)
                                                                            .clamp(4.0_f32.min(bar_w), bar_w)
                                                                    } else {
                                                                        0.0
                                                                    };
                                                                    let rem_w = (bar_w - zalo_w).max(0.0);
                                                                    let other_w = ((other_bytes as f32 / total_f) * bar_w).clamp(0.0, rem_w);
                                                                    if other_w > 0.5 {
                                                                        let used_rect = Rect::from_min_size(bar_rect.min, Vec2::new(zalo_w + other_w, bar_rect.height()));
                                                                        ui.painter().rect_filled(used_rect, CornerRadius::same(5), other_col);
                                                                    }
                                                                    if zalo_w > 0.5 {
                                                                        let z_rect = Rect::from_min_size(bar_rect.min, Vec2::new(zalo_w, bar_rect.height()));
                                                                        ui.painter().rect_filled(
                                                                            z_rect,
                                                                            CornerRadius {
                                                                                nw: 5,
                                                                                sw: 5,
                                                                                ne: if other_w <= 0.5 { 5 } else { 0 },
                                                                                se: if other_w <= 0.5 { 5 } else { 0 },
                                                                            },
                                                                            zalo_col,
                                                                        );
                                                                    }
                                                                }
                                                                ui.add_space(6.0);
                                                                ui.horizontal(|ui| {
                                                                    let (sq1, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                                                                    ui.painter().rect_filled(sq1, CornerRadius::same(2), zalo_col);
                                                                    ui.label(RichText::new("Zalo").color(pal.text_secondary).size(11.5));
                                                                    ui.add_space(10.0);
                                                                    let (sq2, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                                                                    ui.painter().rect_filled(sq2, CornerRadius::same(2), other_col);
                                                                    ui.label(RichText::new("Ứng dụng khác").color(pal.text_secondary).size(11.5));
                                                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                                        if snap.disk_total_bytes > 0 {
                                                                            ui.label(
                                                                                RichText::new(format!("{} trống", crate::storage_manager::format_bytes(snap.disk_free_bytes)))
                                                                                    .color(pal.text_muted)
                                                                                    .size(11.5),
                                                                            );
                                                                        }
                                                                    });
                                                                });
                                                            });

                                                            ui.add_space(16.0);
                                                            settings_section_header(
                                                                ui,
                                                                inner_w,
                                                                "Chi tiết dữ liệu lưu trên máy",
                                                                None,
                                                                None,
                                                                pal,
                                                            );

                                                            let paint_cylinder_icon = |painter: &egui::Painter, center: Pos2, col: Color32, with_badge: bool| {
                                                                let rx = 7.5_f32;
                                                                let ry = 2.6_f32;
                                                                let top_y = center.y - 5.5;
                                                                let bot_y = center.y + 5.5;
                                                                let stroke = Stroke::new(1.4_f32, col);
                                                                let pts_top: Vec<Pos2> = (0..=20)
                                                                    .map(|i| {
                                                                        let a = (i as f32 / 20.0) * std::f32::consts::TAU;
                                                                        Pos2::new(center.x + rx * a.cos(), top_y + ry * a.sin())
                                                                    })
                                                                    .collect();
                                                                painter.add(egui::Shape::line(pts_top, stroke));
                                                                painter.line_segment([Pos2::new(center.x - rx, top_y), Pos2::new(center.x - rx, bot_y)], stroke);
                                                                painter.line_segment([Pos2::new(center.x + rx, top_y), Pos2::new(center.x + rx, bot_y)], stroke);
                                                                for y in [center.y, bot_y] {
                                                                    let arc: Vec<Pos2> = (0..=12)
                                                                        .map(|i| {
                                                                            let a = (i as f32 / 12.0) * std::f32::consts::PI;
                                                                            Pos2::new(center.x + rx * a.cos(), y + ry * a.sin())
                                                                        })
                                                                        .collect();
                                                                    painter.add(egui::Shape::line(arc, stroke));
                                                                }
                                                                if with_badge {
                                                                    let bc = Pos2::new(center.x + 5.5, center.y + 5.5);
                                                                    painter.circle_filled(bc, 4.2, pal.bg_elevated);
                                                                    painter.circle_stroke(bc, 3.4, Stroke::new(1.3_f32, col));
                                                                }
                                                            };

                                                            settings_card_frame(pal).show(ui, |ui| {
                                                                ui.set_min_width(card_w);
                                                                ui.set_max_width(card_w);
                                                                let header_resp = clickable_full_row(ui, pal, |ui| {
                                                                    let (ic_r, _) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::hover());
                                                                    draw_lucide_icon(ui.painter(), ic_r.center(), lucide::IMAGE, 16.5, pal.text_secondary);
                                                                    ui.add_space(4.0);
                                                                    ui.vertical(|ui| {
                                                                        ui.set_max_width((card_w - 150.0).max(140.0));
                                                                        ui.label(RichText::new("Tin nhắn media").color(pal.text_primary).size(13.0).strong());
                                                                        ui.label(RichText::new("Ảnh, video, tệp và tin nhắn thoại lưu trên máy này").color(pal.text_muted).size(11.5));
                                                                    });
                                                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                                        let chev = if self.storage_media_expanded { lucide::CHEVRON_DOWN } else { lucide::CHEVRON_RIGHT };
                                                                        let (ch_r, _) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
                                                                        draw_lucide_icon(ui.painter(), ch_r.center(), chev, 14.5, pal.text_secondary);
                                                                        ui.add_space(6.0);
                                                                        ui.label(RichText::new(crate::storage_manager::format_bytes(snap.media_total_bytes)).color(pal.text_primary).size(13.5).strong());
                                                                    });
                                                                });
                                                                if header_resp.clicked() {
                                                                    self.storage_media_expanded = !self.storage_media_expanded;
                                                                }
                                                                if self.storage_media_expanded {
                                                                    settings_row_divider(ui, card_w, pal);
                                                                    let cats = [
                                                                        (crate::storage_manager::MediaCategory::Photos, lucide::IMAGE, snap.media_photos_bytes),
                                                                        (crate::storage_manager::MediaCategory::Videos, lucide::FILM, snap.media_videos_bytes),
                                                                        (crate::storage_manager::MediaCategory::Files, lucide::FILE_TEXT, snap.media_files_bytes),
                                                                        (crate::storage_manager::MediaCategory::Voices, lucide::MIC, snap.media_voices_bytes),
                                                                    ];
                                                                    for (c_idx, (cat, ic, bytes)) in cats.into_iter().enumerate() {
                                                                        if c_idx > 0 {
                                                                            ui.add_space(4.0);
                                                                        }
                                                                        ui.horizontal(|ui| {
                                                                            let (r, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
                                                                            draw_lucide_icon(ui.painter(), r.center(), ic, 13.5, pal.text_secondary);
                                                                            ui.label(RichText::new(cat.label_vi()).color(pal.text_primary).size(12.5));
                                                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                                                let open_btn = egui::Button::new(
                                                                                    RichText::new(format!("{} Mở", lucide::FOLDER_OPEN)).size(11.5).color(pal.text_primary),
                                                                                )
                                                                                .fill(settings_btn_fill_secondary(pal))
                                                                                .stroke(Stroke::new(1.0_f32, pal.border))
                                                                                .corner_radius(CornerRadius::same(6))
                                                                                .min_size(Vec2::new(66.0, 26.0));
                                                                                if ui.add(open_btn).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                                                                    open_storage_dir = Some(crate::storage_manager::ensure_media_category_dir(&active_uin, cat));
                                                                                }
                                                                                ui.add_space(8.0);
                                                                                ui.label(RichText::new(crate::storage_manager::format_bytes(bytes)).color(pal.text_secondary).size(12.5).strong());
                                                                            });
                                                                        });
                                                                    }
                                                                }
                                                            });

                                                            ui.add_space(10.0);
                                                            settings_card_frame(pal).show(ui, |ui| {
                                                                ui.set_min_width(card_w);
                                                                ui.set_max_width(card_w);
                                                                ui.horizontal(|ui| {
                                                                    let (ic_r, _) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::hover());
                                                                    paint_cylinder_icon(ui.painter(), ic_r.center(), pal.text_secondary, false);
                                                                    ui.add_space(4.0);
                                                                    ui.vertical(|ui| {
                                                                        ui.set_max_width((card_w - 150.0).max(140.0));
                                                                        ui.label(RichText::new("Bộ nhớ đệm").color(pal.text_primary).size(13.0).strong());
                                                                        ui.label(RichText::new("Dữ liệu tạm để tăng tốc ứng dụng, có thể dọn dẹp an toàn").color(pal.text_muted).size(11.5));
                                                                    });
                                                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                                        let (tr_r, tr_resp) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
                                                                        if tr_resp.hovered() {
                                                                            ui.painter().rect_filled(tr_r, CornerRadius::same(6), pal.soft_tint(pal.danger));
                                                                        }
                                                                        draw_lucide_icon(
                                                                            ui.painter(),
                                                                            tr_r.center(),
                                                                            lucide::TRASH_2,
                                                                            15.0,
                                                                            if tr_resp.hovered() { pal.danger_text } else { pal.text_secondary },
                                                                        );
                                                                        if tr_resp
                                                                            .on_hover_cursor(CursorIcon::PointingHand)
                                                                            .on_hover_text("Dọn dẹp bộ nhớ đệm")
                                                                            .clicked()
                                                                        {
                                                                            clear_cache_now = true;
                                                                        }
                                                                        ui.add_space(6.0);
                                                                        ui.label(RichText::new(crate::storage_manager::format_bytes(snap.cache_bytes)).color(pal.text_primary).size(13.5).strong());
                                                                    });
                                                                });
                                                            });

                                                            ui.add_space(10.0);
                                                            settings_card_frame(pal).show(ui, |ui| {
                                                                ui.set_min_width(card_w);
                                                                ui.set_max_width(card_w);
                                                                ui.horizontal(|ui| {
                                                                    let (ic_r, _) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::hover());
                                                                    paint_cylinder_icon(ui.painter(), ic_r.center(), pal.text_secondary, true);
                                                                    ui.add_space(4.0);
                                                                    ui.vertical(|ui| {
                                                                        ui.set_max_width((card_w - 140.0).max(140.0));
                                                                        ui.label(RichText::new("Dữ liệu hệ thống").color(pal.text_primary).size(13.0).strong());
                                                                        ui.label(RichText::new("Cơ sở dữ liệu tin nhắn và dữ liệu vận hành ứng dụng").color(pal.text_muted).size(11.5));
                                                                    });
                                                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                                        ui.add_space(6.0);
                                                                        ui.label(RichText::new(crate::storage_manager::format_bytes(snap.system_bytes)).color(pal.text_primary).size(13.5).strong());
                                                                    });
                                                                });
                                                            });

                                                            ui.add_space(10.0);
                                                            ui.horizontal(|ui| {
                                                                let ts_text = if scanning {
                                                                    "Đang tính toán dung lượng dữ liệu…".to_string()
                                                                } else if snap.updated_at_label.is_empty() {
                                                                    "Chưa cập nhật.".to_string()
                                                                } else {
                                                                    format!("Cập nhật lần cuối lúc {}.", snap.updated_at_label)
                                                                };
                                                                ui.label(RichText::new(ts_text).color(pal.text_muted).size(11.5));
                                                                if !scanning {
                                                                    let refresh_resp = ui.add(
                                                                        egui::Label::new(
                                                                            RichText::new("Làm mới").color(pal.link_text).size(11.5),
                                                                        )
                                                                        .sense(Sense::click()),
                                                                    );
                                                                    if refresh_resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                                                        crate::storage_manager::trigger_scan();
                                                                        ctx.request_repaint_after(Duration::from_millis(80));
                                                                    }
                                                                }
                                                            });
                                                        }
                                        SettingsTab::Appearance => {
                                            settings_section_header(
                                                ui,
                                                inner_w,
                                                lang.pick("Chế độ hiển thị", "Display Theme"),
                                                Some(lang.pick(
                                                    "Chọn chủ đề Sáng, Tối hoặc tự động theo hệ điều hành",
                                                    "Choose Light, Dark, or follow the system theme",
                                                )),
                                                None,
                                                pal,
                                            );
                                            settings_card_frame(pal).show(ui, |ui| {
                                                ui.set_min_width(card_w);
                                                ui.set_max_width(card_w);
                                                ui.horizontal(|ui| {
                                                    let col_w = ((card_w - 28.0) / 3.0)
                                                        .clamp(84.0, 148.0);
                                                    let gap = if col_w < 112.0 {
                                                        8.0_f32
                                                    } else {
                                                        14.0_f32
                                                    };
                                                    let total_w = col_w * 3.0 + gap * 2.0;
                                                    let left_pad = ((card_w - total_w) * 0.5).max(0.0);
                                                    if left_pad > 0.0 {
                                                        ui.add_space(left_pad);
                                                    }
                                                    ui.spacing_mut().item_spacing.x = gap;
                                                    for (mode_key, label, is_dark_val) in [
                                                        ("light", lang.pick("Sáng", "Light"), false),
                                                        ("dark", lang.pick("Tối", "Dark"), true),
                                                        ("system", lang.pick("Hệ thống", "System"), true),
                                                    ] {
                                                        let selected = self.settings.theme_mode == mode_key;
                                                        ui.allocate_ui_with_layout(
                                                            Vec2::new(col_w, 114.0),
                                                            Layout::top_down(Align::Center),
                                                            |ui| {
                                                                let (card_r, c_resp) =
                                                                    ui.allocate_exact_size(
                                                                        Vec2::new(col_w, 84.0),
                                                                        Sense::click(),
                                                                    );
                                                                let stroke_col = if selected {
                                                                    pal.primary
                                                                } else if c_resp.hovered() {
                                                                    pal.text_secondary
                                                                } else {
                                                                    pal.border
                                                                };
                                                                if mode_key == "system" {
                                                                    let left_half = Rect::from_min_max(
                                                                        card_r.min,
                                                                        Pos2::new(
                                                                            card_r.center().x,
                                                                            card_r.max.y,
                                                                        ),
                                                                    );
                                                                    let right_half = Rect::from_min_max(
                                                                        Pos2::new(
                                                                            card_r.center().x,
                                                                            card_r.min.y,
                                                                        ),
                                                                        card_r.max,
                                                                    );
                                                                    ui.painter().rect_filled(
                                                                        left_half,
                                                                        CornerRadius {
                                                                            nw: 8,
                                                                            sw: 8,
                                                                            ne: 0,
                                                                            se: 0,
                                                                        },
                                                                        Color32::from_rgb(241, 246, 255),
                                                                    );
                                                                    ui.painter().rect_filled(
                                                                        right_half,
                                                                        CornerRadius {
                                                                            nw: 0,
                                                                            sw: 0,
                                                                            ne: 8,
                                                                            se: 8,
                                                                        },
                                                                        Color32::from_rgb(26, 29, 35),
                                                                    );
                                                                } else {
                                                                    ui.painter().rect_filled(
                                                                        card_r,
                                                                        CornerRadius::same(8),
                                                                        if is_dark_val {
                                                                            Color32::from_rgb(26, 29, 35)
                                                                        } else {
                                                                            Color32::WHITE
                                                                        },
                                                                    );
                                                                }
                                                                ui.painter().rect_stroke(
                                                                    card_r,
                                                                    CornerRadius::same(8),
                                                                    Stroke::new(
                                                                        if selected { 1.8_f32 } else { 1.0_f32 },
                                                                        stroke_col,
                                                                    ),
                                                                    egui::StrokeKind::Middle,
                                                                );
                                                                ui.painter().circle_filled(
                                                                    Pos2::new(
                                                                        card_r.left() + 18.0,
                                                                        card_r.top() + 22.0,
                                                                    ),
                                                                    5.0,
                                                                    pal.primary,
                                                                );
                                                                let mock_in = Rect::from_min_size(
                                                                    Pos2::new(
                                                                        card_r.left() + 28.0,
                                                                        card_r.top() + 15.0,
                                                                    ),
                                                                    Vec2::new(58.0, 20.0),
                                                                );
                                                                ui.painter().rect_filled(
                                                                    mock_in,
                                                                    CornerRadius::same(4),
                                                                    if is_dark_val && mode_key != "light" {
                                                                        Color32::from_rgb(40, 45, 52)
                                                                    } else {
                                                                        Color32::from_rgb(232, 238, 246)
                                                                    },
                                                                );
                                                                let mock_out = Rect::from_min_size(
                                                                    Pos2::new(
                                                                        card_r.right() - 52.0,
                                                                        card_r.bottom() - 26.0,
                                                                    ),
                                                                    Vec2::new(42.0, 16.0),
                                                                );
                                                                ui.painter().rect_filled(
                                                                    mock_out,
                                                                    CornerRadius::same(4),
                                                                    pal.primary,
                                                                );

                                                                ui.add_space(6.0);
                                                                let (lbl_r, l_resp) = ui.allocate_exact_size(
                                                                    Vec2::new(col_w, 20.0),
                                                                    Sense::click(),
                                                                );
                                                                let dot_c = Pos2::new(
                                                                    lbl_r.center().x - 28.0,
                                                                    lbl_r.center().y,
                                                                );
                                                                if selected {
                                                                    ui.painter().circle_stroke(
                                                                        dot_c,
                                                                        6.0,
                                                                        Stroke::new(1.5_f32, pal.primary),
                                                                    );
                                                                    ui.painter().circle_filled(dot_c, 3.0, pal.primary);
                                                                } else {
                                                                    ui.painter().circle_stroke(
                                                                        dot_c,
                                                                        6.0,
                                                                        Stroke::new(1.2_f32, pal.border),
                                                                    );
                                                                }
                                                                ui.painter().text(
                                                                    Pos2::new(dot_c.x + 12.0, lbl_r.center().y),
                                                                    egui::Align2::LEFT_CENTER,
                                                                    label,
                                                                    FontId::new(
                                                                        12.0,
                                                                        if selected {
                                                                            font_family_semibold()
                                                                        } else {
                                                                            egui::FontFamily::Proportional
                                                                        },
                                                                    ),
                                                                    if selected {
                                                                        pal.primary
                                                                    } else {
                                                                        pal.text_primary
                                                                    },
                                                                );
                                                                if c_resp
                                                                    .on_hover_cursor(CursorIcon::PointingHand)
                                                                    .clicked()
                                                                    || l_resp
                                                                        .on_hover_cursor(CursorIcon::PointingHand)
                                                                        .clicked()
                                                                {
                                                                    self.settings.theme_mode = mode_key.into();
                                                                    crate::os_theme::set_system_active(
                                                                        self.settings.theme_mode == "system",
                                                                    );
                                                                    self.dark_mode = super::resolve_dark_mode(
                                                                        &self.settings.theme_mode,
                                                                        ui.ctx(),
                                                                    );
                                                                    theme_switched = true;
                                                                }
                                                            },
                                                        );
                                                    }
                                                });
                                            });
                                            ui.add_space(16.0);

                                            settings_section_header(
                                                ui,
                                                inner_w,
                                                "Chủ đề theo mùa & Theme Plugin",
                                                Some("Hỗ trợ Giáng Sinh, Tết và tự thêm plugin JSON trong thư mục themes/"),
                                                None,
                                                pal,
                                            );
                                            settings_card_frame(pal).show(ui, |ui| {
                                                ui.set_min_width(card_w);
                                                ui.set_max_width(card_w);
                                                let mut picked_theme_id: Option<(String, String)> = None;
                                                ui.horizontal_wrapped(|ui| {
                                                    ui.spacing_mut().item_spacing = Vec2::new(10.0, 10.0);
                                                    let pcard_w = ((card_w - 20.0) / 3.0).clamp(130.0, 210.0);
                                                    for entry in &self.theme_registry.plugins {
                                                        let is_sel = self.settings.active_theme_id == entry.manifest.id;
                                                        let (rect, resp) = ui.allocate_exact_size(
                                                            Vec2::new(pcard_w, 72.0),
                                                            Sense::click(),
                                                        );
                                                        let fill = if is_sel {
                                                            pal.soft_tint(pal.primary)
                                                        } else if resp.hovered() {
                                                            pal.bg_hover
                                                        } else {
                                                            pal.bg_input
                                                        };
                                                        let stroke = Stroke::new(
                                                            if is_sel { 1.8_f32 } else { 1.0_f32 },
                                                            if is_sel { pal.primary } else { pal.border },
                                                        );
                                                        ui.painter().rect_filled(rect, CornerRadius::same(10), fill);
                                                        ui.painter().rect_stroke(
                                                            rect,
                                                            CornerRadius::same(10),
                                                            stroke,
                                                            egui::StrokeKind::Inside,
                                                        );
                                                        let mut dot_x = rect.left() + 14.0;
                                                        let dot_y = rect.top() + 18.0;
                                                        for hex in entry.manifest.preview_colors.iter().take(3) {
                                                            let c = parse_hex_color(hex).unwrap_or(pal.primary);
                                                            ui.painter().circle_filled(Pos2::new(dot_x, dot_y), 6.0, c);
                                                            ui.painter().circle_stroke(
                                                                Pos2::new(dot_x, dot_y),
                                                                6.0,
                                                                Stroke::new(0.8_f32, pal.border),
                                                            );
                                                            dot_x += 16.0;
                                                        }
                                                        let badge = if entry.builtin { "Tích hợp" } else { "Plugin" };
                                                        ui.painter().text(
                                                            Pos2::new(rect.right() - 10.0, dot_y),
                                                            egui::Align2::RIGHT_CENTER,
                                                            badge,
                                                            FontId::proportional(10.0),
                                                            pal.text_muted,
                                                        );
                                                        ui.painter().text(
                                                            Pos2::new(rect.left() + 10.0, rect.top() + 40.0),
                                                            egui::Align2::LEFT_CENTER,
                                                            truncate_chars(&entry.manifest.name, 20),
                                                            FontId::new(13.0, font_family_semibold()),
                                                            if is_sel { pal.primary_hover } else { pal.text_primary },
                                                        );
                                                        let sub = if entry.manifest.description.is_empty() {
                                                            entry.manifest.id.as_str()
                                                        } else {
                                                            entry.manifest.description.as_str()
                                                        };
                                                        ui.painter().text(
                                                            Pos2::new(rect.left() + 10.0, rect.top() + 58.0),
                                                            egui::Align2::LEFT_CENTER,
                                                            truncate_chars(sub, 24),
                                                            FontId::proportional(10.5),
                                                            pal.text_secondary,
                                                        );
                                                        let tip = if entry.manifest.description.is_empty() {
                                                            entry.manifest.name.clone()
                                                        } else {
                                                            format!(
                                                                "{} ({})\n{}",
                                                                entry.manifest.name,
                                                                entry.manifest.author,
                                                                entry.manifest.description
                                                            )
                                                        };
                                                        if resp
                                                            .on_hover_cursor(CursorIcon::PointingHand)
                                                            .on_hover_text(tip)
                                                            .clicked()
                                                        {
                                                            picked_theme_id = Some((
                                                                entry.manifest.id.clone(),
                                                                entry.manifest.name.clone(),
                                                            ));
                                                        }
                                                    }
                                                });
                                                if let Some((tid, tname)) = picked_theme_id {
                                                    self.settings.active_theme_id = tid;
                                                    self.settings.custom_primary_color = None;
                                                    self.settings.custom_accent_color = None;
                                                    self.settings.custom_bubble_out_bg = None;
                                                    self.settings.custom_bubble_in_bg = None;
                                                    self.theme_dirty = true;
                                                    self.settings.save();
                                                    self.show_toast(format!("Đã áp dụng chủ đề \"{tname}\""));
                                                }
                                                ui.add_space(10.0);
                                                let prev_fx = self.settings.theme_effects_enabled;
                                                settings_toggle_row(
                                                    ui,
                                                    card_w,
                                                    "Hiệu ứng nền theo mùa (tuyết rơi, hoa mai/đào…)",
                                                    Some("Tự dừng khi cửa sổ ẩn hoặc tắt chuyển động (0% CPU nền)"),
                                                    &mut self.settings.theme_effects_enabled,
                                                    pal,
                                                );
                                                if self.settings.theme_effects_enabled != prev_fx {
                                                    self.settings.save();
                                                }
                                                ui.add_space(8.0);
                                                ui.horizontal_wrapped(|ui| {
                                                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                                                    if settings_btn_secondary(ui, "Tải lại plugin/theme/", pal).clicked() {
                                                        let theme_dir = crate::data_dir::plugin_theme_dir();
                                                        let ext_dir = crate::data_dir::plugin_extension_dir();
                                                        self.theme_registry = crate::theme_plugin::ThemeRegistry::load_from_dirs(&[
                                                            &theme_dir,
                                                            &ext_dir,
                                                        ]);
                                                        self.theme_dirty = true;
                                                        self.show_toast(format!(
                                                            "Đã nạp {} chủ đề (cảnh báo: {})",
                                                            self.theme_registry.plugins.len(),
                                                            self.theme_registry.warnings.len()
                                                        ));
                                                    }
                                                    if settings_btn_secondary(ui, "Xuất plugin mẫu", pal).clicked() {
                                                        let base = self
                                                            .theme_registry
                                                            .find_or_default(&self.settings.active_theme_id)
                                                            .map(|e| e.manifest.clone())
                                                            .unwrap_or_else(|| {
                                                                crate::theme_plugin::builtin_manifests()
                                                                    .into_iter()
                                                                    .next()
                                                                    .unwrap_or(crate::theme_plugin::ThemePluginManifest {
                                                                        schema_version: 1,
                                                                        id: "custom-theme".into(),
                                                                        name: "Custom Theme".into(),
                                                                        author: "Community".into(),
                                                                        version: "1.0.0".into(),
                                                                        description: String::new(),
                                                                        preview_colors: Vec::new(),
                                                                        palette: Default::default(),
                                                                        ambient: Default::default(),
                                                                        decorations: Vec::new(),
                                                                    })
                                                            });
                                                        let theme_dir = crate::data_dir::plugin_theme_dir();
                                                        let ext_dir = crate::data_dir::plugin_extension_dir();
                                                        match crate::theme_plugin::ThemeRegistry::export_template(
                                                            &theme_dir,
                                                            &base,
                                                            "my-custom-theme",
                                                            "Chủ đề của tôi",
                                                        ) {
                                                            Ok(p) => {
                                                                self.theme_registry =
                                                                    crate::theme_plugin::ThemeRegistry::load_from_dirs(&[
                                                                        &theme_dir,
                                                                        &ext_dir,
                                                                    ]);
                                                                self.show_toast(format!(
                                                                    "Đã xuất plugin mẫu tại {}",
                                                                    p.display()
                                                                ));
                                                            }
                                                            Err(e) => self.show_toast(format!(
                                                                "Không thể xuất plugin mẫu: {e}"
                                                            )),
                                                        }
                                                    }
                                                    if settings_btn_secondary(ui, "Mở thư mục plugin/theme/", pal).clicked() {
                                                        let dir = crate::data_dir::plugin_theme_dir();
                                                        let _ = std::fs::create_dir_all(&dir);
                                                        if let Ok(abs) = std::fs::canonicalize(&dir) {
                                                            let _ = open_external_url(
                                                                &abs.to_string_lossy(),
                                                            );
                                                        }
                                                    }
                                                });
                                                if !self.theme_registry.warnings.is_empty() {
                                                    ui.add_space(6.0);
                                                    for w in self.theme_registry.warnings.iter().take(3) {
                                                        ui.label(
                                                            RichText::new(format!("⚠ {w}"))
                                                                .size(11.0)
                                                                .color(pal.warning),
                                                        );
                                                    }
                                                }
                                            });
                                            ui.add_space(16.0);

                                            settings_section_header(
                                                ui,
                                                inner_w,
                                                "Tiện ích mở rộng (Extensions & App Modules)",
                                                Some("Mô hình Chrome/Obsidian thuần Rust: cài/bật/tắt tiện ích (Telegram, Quick Replies, Theme) trong plugin/extension/"),
                                                None,
                                                pal,
                                            );
                                            let mut ext_action: Option<super::extension_ui::ExtensionUiAction> = None;
                                            settings_card_frame(pal).show(ui, |ui| {
                                                ext_action = super::extension_ui::render_extensions_manager_section(
                                                    ui,
                                                    card_w,
                                                    &self.extension_registry,
                                                    &self.extension_statuses,
                                                    super::extension_ui::ExtensionStoreUiState {
                                                        index: self.extension_store_index.as_ref(),
                                                        loading: self.extension_store_loading,
                                                        error: self.extension_store_error.as_deref(),
                                                        search: &mut self.extension_store_search,
                                                        category: &mut self.extension_store_category,
                                                        installing_ids: &self.extension_installing_ids,
                                                    },
                                                    pal,
                                                );
                                            });
                                            if let Some(act) = ext_action {
                                                match act {
                                                    super::extension_ui::ExtensionUiAction::ReloadAll => {
                                                        let ext_dir = crate::data_dir::plugin_extension_dir();
                                                        let theme_dir = crate::data_dir::plugin_theme_dir();
                                                        self.extension_registry =
                                                            crate::extension_manifest::ExtensionRegistry::discover(
                                                                &ext_dir,
                                                                &theme_dir,
                                                                &mut self.extension_state,
                                                            );
                                                        self.theme_registry =
                                                            crate::theme_plugin::ThemeRegistry::load_from_dirs(&[
                                                                &theme_dir,
                                                                &ext_dir,
                                                            ]);
                                                        let _ = self.extension_state.save(
                                                            std::path::Path::new("extensions_state.json"),
                                                        );
                                                        self.show_toast(format!(
                                                            "Đã tải {} tiện ích mở rộng",
                                                            self.extension_registry.extensions.len()
                                                        ));
                                                    }
                                                    super::extension_ui::ExtensionUiAction::OpenExtensionsFolder => {
                                                        let dir = crate::data_dir::plugin_extension_dir();
                                                        let _ = std::fs::create_dir_all(&dir);
                                                        if let Ok(abs) = std::fs::canonicalize(&dir) {
                                                            let _ = open_external_url(&abs.to_string_lossy());
                                                        }
                                                    }
                                                    super::extension_ui::ExtensionUiAction::FetchStoreIndex => {
                                                        self.extension_store_error = None;
                                                        self.extension_store_loading = true;
                                                        let tx = self.extension_store_tx.clone();
                                                        let repaint_ctx = ui.ctx().clone();
                                                        std::thread::spawn(move || {
                                                            let res = tokio::runtime::Builder::new_current_thread()
                                                                .enable_all()
                                                                .build()
                                                                .map_err(|e| format!("{e}"))
                                                                .and_then(|rt| {
                                                                    let client = crate::extension_store::build_cookieless_store_client()?;
                                                                    rt.block_on(crate::extension_store::fetch_store_index(
                                                                        &client,
                                                                        crate::extension_store::DEFAULT_STORE_REGISTRY_URL,
                                                                    ))
                                                                });
                                                            let _ = tx.send(res);
                                                            repaint_ctx.request_repaint();
                                                        });
                                                    }
                                                    super::extension_ui::ExtensionUiAction::OpenExternalUrl(url) => {
                                                        if crate::extension_store::is_allowed_store_url(&url) {
                                                            let _ = open_external_url(&url);
                                                        }
                                                    }
                                                    super::extension_ui::ExtensionUiAction::InstallFromStore { entry_id } => {
                                                        if self.extension_installing_ids.contains(&entry_id) {
                                                        } else if let Some(entry) = self
                                                            .extension_store_index
                                                            .as_ref()
                                                            .and_then(|idx| idx.extensions.iter().find(|e| e.id == entry_id))
                                                            .cloned()
                                                        {
                                                            if !crate::extension_store::app_version_satisfies_min(
                                                                env!("CARGO_PKG_VERSION"),
                                                                &entry.min_app_version,
                                                            ) {
                                                                self.show_toast(format!(
                                                                    "Tiện ích \"{}\" yêu cầu ctdozlite v{}+",
                                                                    entry.name, entry.min_app_version
                                                                ));
                                                            } else if let Some((download_url, _)) =
                                                                entry.resolve_package_for_current_platform()
                                                            {
                                                                let download_url = download_url.to_string();
                                                                self.extension_installing_ids.insert(entry_id.clone());
                                                                self.show_toast(format!("⏳ Đang tải tiện ích \"{}\"…", entry.name));
                                                                let tx = self.extension_install_tx.clone();
                                                                let repaint_ctx = ui.ctx().clone();
                                                                std::thread::spawn(move || {
                                                                    let res = tokio::runtime::Builder::new_current_thread()
                                                                        .enable_all()
                                                                        .build()
                                                                        .map_err(|e| format!("{e}"))
                                                                        .and_then(|rt| {
                                                                            let client = crate::extension_store::build_cookieless_store_client()?;
                                                                            let bytes = rt.block_on(
                                                                                crate::extension_store::fetch_bounded_store_bytes(
                                                                                    &client,
                                                                                    &download_url,
                                                                                    crate::extension_store::MAX_EXTENSION_ARCHIVE_BYTES,
                                                                                ),
                                                                            )?;
                                                                            let ext_dir = crate::data_dir::plugin_extension_dir();
                                                                            crate::extension_store::install_extension_archive(
                                                                                &ext_dir,
                                                                                &entry,
                                                                                &bytes,
                                                                            )?;
                                                                            Ok(entry.name.clone())
                                                                        });
                                                                    let _ = tx.send((entry_id, res));
                                                                    repaint_ctx.request_repaint();
                                                                });
                                                            } else {
                                                                self.show_toast(format!(
                                                                    "Tiện ích \"{}\" chưa có gói cho nền tảng {}",
                                                                    entry.name,
                                                                    crate::extension_store::current_platform_key()
                                                                ));
                                                            }
                                                        }
                                                    }
                                                    super::extension_ui::ExtensionUiAction::RequestConsent { ext_id } => {
                                                        self.extension_consent_pending = Some(ext_id);
                                                    }
                                                    super::extension_ui::ExtensionUiAction::ToggleEnable { ext_id, enable } => {
                                                        let mut should_save = true;
                                                        if enable {
                                                            if let Some(ext) = self
                                                                .extension_registry
                                                                .extensions
                                                                .iter_mut()
                                                                .find(|e| e.manifest.id == ext_id)
                                                            {
                                                                self.extension_state
                                                                    .grant_and_enable(&ext_id, &ext.manifest.permissions);
                                                                ext.enabled = true;
                                                                ext.needs_reconsent = false;
                                                            }
                                                        } else {
                                                            let block_disable = !self.prepare_disable_board_games(&ext_id);
                                                            if block_disable {
                                                                should_save = false;
                                                            }
                                                            if !block_disable {
                                                                self.extension_state.disable(&ext_id);
                                                                if let Some(host) = &self.extension_host {
                                                                    host.stop_extension(&ext_id);
                                                                }
                                                                if self
                                                                    .extension_active_tab
                                                                    .as_ref()
                                                                    .is_some_and(|(eid, _)| eid == &ext_id)
                                                                {
                                                                    self.extension_active_tab = None;
                                                                }
                                                                if let Some(ext) = self
                                                                    .extension_registry
                                                                    .extensions
                                                                    .iter_mut()
                                                                    .find(|e| e.manifest.id == ext_id)
                                                                {
                                                                    ext.enabled = false;
                                                                }
                                                            }
                                                        }
                                                        if should_save {
                                                            let _ = self.extension_state.save(
                                                                std::path::Path::new("extensions_state.json"),
                                                            );
                                                        }
                                                    }
                                                    super::extension_ui::ExtensionUiAction::RestartSidecar { ext_id } => {
                                                        if let Some(host) = &self.extension_host {
                                                            host.stop_extension(&ext_id);
                                                        }
                                                        self.extension_ui_trees
                                                            .retain(|(eid, _), _| eid != &ext_id);
                                                        self.show_toast(format!("Đã khởi động lại tiện ích \"{ext_id}\""));
                                                    }
                                                    super::extension_ui::ExtensionUiAction::Uninstall { ext_id } => {
                                                        if let Some(host) = &self.extension_host {
                                                            host.stop_extension(&ext_id);
                                                        }
                                                        if self
                                                            .extension_active_tab
                                                            .as_ref()
                                                            .is_some_and(|(eid, _)| eid == &ext_id)
                                                        {
                                                            self.extension_active_tab = None;
                                                        }
                                                        let ext_dir = crate::data_dir::plugin_extension_dir();
                                                        let theme_dir = crate::data_dir::plugin_theme_dir();
                                                        match crate::extension_store::uninstall_extension(
                                                            &ext_dir,
                                                            &ext_id,
                                                        ) {
                                                            Ok(()) => {
                                                                self.extension_state.entries.remove(&ext_id);
                                                                let _ = self.extension_state.save(
                                                                    std::path::Path::new("extensions_state.json"),
                                                                );
                                                                self.extension_registry =
                                                                    crate::extension_manifest::ExtensionRegistry::discover(
                                                                        &ext_dir,
                                                                        &theme_dir,
                                                                        &mut self.extension_state,
                                                                    );
                                                                self.theme_registry =
                                                                    crate::theme_plugin::ThemeRegistry::load_from_dirs(&[
                                                                        &theme_dir,
                                                                        &ext_dir,
                                                                    ]);
                                                                self.show_toast(format!("Đã gỡ tiện ích \"{ext_id}\""));
                                                            }
                                                            Err(e) => self.show_toast(format!("Không gỡ được: {e}")),
                                                        }
                                                    }
                                                }
                                            }
                                            if let Some(pending_id) = self.extension_consent_pending.clone() {
                                                if let Some(ext) = self
                                                    .extension_registry
                                                    .extensions
                                                    .iter()
                                                    .find(|e| e.manifest.id == pending_id)
                                                    .cloned()
                                                {
                                                    if let Some(approved) =
                                                        super::extension_ui::render_permission_consent_modal(
                                                            ui.ctx(),
                                                            &ext,
                                                            pal,
                                                        )
                                                    {
                                                        self.extension_consent_pending = None;
                                                        if approved {
                                                            self.extension_state.grant_and_enable(
                                                                &pending_id,
                                                                &ext.manifest.permissions,
                                                            );
                                                            let _ = self.extension_state.save(
                                                                std::path::Path::new("extensions_state.json"),
                                                            );
                                                            if let Some(e) = self
                                                                .extension_registry
                                                                .extensions
                                                                .iter_mut()
                                                                .find(|x| x.manifest.id == pending_id)
                                                            {
                                                                e.enabled = true;
                                                                e.needs_reconsent = false;
                                                            }
                                                            self.show_toast(format!(
                                                                "Đã bật tiện ích \"{}\"",
                                                                ext.manifest.name
                                                            ));
                                                        }
                                                    }
                                                } else {
                                                    self.extension_consent_pending = None;
                                                }
                                            }
                                            ui.add_space(16.0);

                                            settings_section_header(
                                                ui,
                                                inner_w,
                                                "Phông chữ & Kích thước hiển thị",
                                                Some("Tối ưu hóa hiển thị ký tự tiếng Việt và tỷ lệ giao diện"),
                                                None,
                                                pal,
                                            );
                                            settings_card_frame(pal).show(ui, |ui| {
                                                ui.set_min_width(card_w);
                                                ui.set_max_width(card_w);
                                                let mut font_changed = false;
                                                let mut scale_changed = false;

                                                ui.allocate_ui(Vec2::new(card_w, 28.0), |ui| {
                                                    ui.set_width(card_w);
                                                    ui.horizontal(|ui| {
                                                        ui.vertical(|ui| {
                                                            ui.set_max_width((card_w - 210.0).max(140.0));
                                                            ui.label(
                                                                RichText::new("Phông chữ hiển thị")
                                                                    .color(pal.text_primary)
                                                                    .size(13.0)
                                                                    .strong(),
                                                            );
                                                            ui.label(
                                                                RichText::new("Hỗ trợ đầy đủ dấu tiếng Việt")
                                                                    .color(pal.text_muted)
                                                                    .size(11.5),
                                                            );
                                                        });
                                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                            let current_label = match self.settings.font_family.as_str() {
                                                                "segoe_ui" | "segoe" => "Segoe UI",
                                                                "arial" => "Arial",
                                                                "tahoma" => "Tahoma",
                                                                "open_sans" => "Open Sans",
                                                                _ => "Mặc định (Be Vietnam Pro)",
                                                            };
                                                            egui::ComboBox::from_id_salt("appearance_font_family_combo")
                                                                .selected_text(current_label)
                                                                .width(196.0)
                                                                .truncate()
                                                                .show_ui(ui, |ui| {
                                                                    if ui.selectable_value(&mut self.settings.font_family, "default".into(), "Mặc định (Be Vietnam Pro)").changed() {
                                                                        font_changed = true;
                                                                    }
                                                                    if ui.selectable_value(&mut self.settings.font_family, "open_sans".into(), "Open Sans").changed() {
                                                                        font_changed = true;
                                                                    }
                                                                    if ui.selectable_value(&mut self.settings.font_family, "segoe_ui".into(), "Segoe UI").changed() {
                                                                        font_changed = true;
                                                                    }
                                                                    if ui.selectable_value(&mut self.settings.font_family, "arial".into(), "Arial").changed() {
                                                                        font_changed = true;
                                                                    }
                                                                    if ui.selectable_value(&mut self.settings.font_family, "tahoma".into(), "Tahoma").changed() {
                                                                        font_changed = true;
                                                                    }
                                                                });
                                                        });
                                                    });
                                                });

                                                settings_row_divider(ui, card_w, pal);

                                                ui.horizontal(|ui| {
                                                    ui.vertical(|ui| {
                                                        ui.set_max_width((card_w - 240.0).max(120.0));
                                                        ui.label(
                                                            RichText::new("Thu phóng giao diện")
                                                                .color(pal.text_primary)
                                                                .size(13.0)
                                                                .strong(),
                                                        );
                                                        ui.label(
                                                            RichText::new("Điều chỉnh kích thước chữ và biểu tượng")
                                                                .color(pal.text_muted)
                                                                .size(11.5),
                                                        );
                                                    });
                                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                        ui.spacing_mut().item_spacing.x = 6.0;
                                                        for (pct_str, factor) in [
                                                            ("125%", 1.25_f32),
                                                            ("110%", 1.10_f32),
                                                            ("100%", 1.00_f32),
                                                            ("90%", 0.90_f32),
                                                        ] {
                                                            let is_sel = (self.settings.font_scale - factor).abs() < 0.01;
                                                            if settings_pill_btn(ui, pct_str, is_sel, pal).clicked() {
                                                                self.settings.font_scale = factor;
                                                                scale_changed = true;
                                                            }
                                                        }
                                                    });
                                                });
                                                ui.add_space(6.0);
                                                let mut pct = (self.settings.font_scale * 100.0).round();
                                                let pct_txt = format!("{pct:.0}%");
                                                if settings_slider_row(
                                                    ui,
                                                    card_w,
                                                    "Tỷ lệ tùy chỉnh",
                                                    &mut pct,
                                                    (80.0, 140.0, 5.0),
                                                    &pct_txt,
                                                    pal,
                                                ) {
                                                    self.settings.font_scale = (pct / 100.0 * 100.0).round() / 100.0;
                                                    scale_changed = true;
                                                }

                                                if font_changed {
                                                    crate::gui::theme::setup_custom_fonts_with_choice(ui.ctx(), &self.settings.font_family);
                                                    self.settings.save();
                                                    ui.ctx().request_repaint();
                                                }
                                                if scale_changed {
                                                    ui.ctx().set_zoom_factor(self.settings.normalized_font_scale());
                                                    self.settings.save();
                                                    ui.ctx().request_repaint();
                                                }
                                            });
                                            ui.add_space(16.0);

                                            settings_section_header(
                                                ui,
                                                inner_w,
                                                "Hiệu ứng chuyển động",
                                                None,
                                                None,
                                                pal,
                                            );
                                            settings_card_frame(pal).show(ui, |ui| {
                                                ui.set_min_width(card_w);
                                                ui.set_max_width(card_w);
                                                let mut anim_changed = false;
                                                if settings_toggle_row(
                                                    ui,
                                                    card_w,
                                                    "Bật hiệu ứng chuyển động",
                                                    Some("Làm mượt hiệu ứng chuyển cảnh và tương tác giao diện"),
                                                    &mut self.settings.animations_enabled,
                                                    pal,
                                                )
                                                .changed()
                                                {
                                                    anim_changed = true;
                                                }
                                                settings_row_divider(ui, card_w, pal);
                                                ui.add_enabled_ui(self.settings.animations_enabled, |ui| {
                                                    ui.horizontal(|ui| {
                                                        ui.label(
                                                            RichText::new("Mức tốc độ nhanh")
                                                                .color(pal.text_secondary)
                                                                .size(12.5),
                                                        );
                                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                            ui.spacing_mut().item_spacing.x = 6.0;
                                                            for (lbl, spd) in [
                                                                ("1.5x Nhanh", 1.5_f32),
                                                                ("1.0x Chuẩn", 1.0_f32),
                                                                ("0.75x Chậm", 0.75_f32),
                                                            ] {
                                                                let is_sel = (self.settings.animation_speed - spd).abs() < 0.05;
                                                                if settings_pill_btn(ui, lbl, is_sel, pal).clicked() {
                                                                    self.settings.animation_speed = spd;
                                                                    anim_changed = true;
                                                                }
                                                            }
                                                        });
                                                    });
                                                    ui.add_space(6.0);
                                                    let mut spd = self.settings.normalized_animation_speed();
                                                    let spd_txt = format!("{spd:.2}x");
                                                    if settings_slider_row(
                                                        ui,
                                                        card_w,
                                                        "Tốc độ chuyển động",
                                                        &mut spd,
                                                        (0.5, 2.0, 0.05),
                                                        &spd_txt,
                                                        pal,
                                                    ) {
                                                        self.settings.animation_speed = (spd * 20.0).round() / 20.0;
                                                        anim_changed = true;
                                                    }
                                                });
                                                if anim_changed {
                                                    self.settings.animation_speed = self.settings.normalized_animation_speed();
                                                    pal.apply_to_ctx_with_anim(
                                                        ui.ctx(),
                                                        self.settings.animations_enabled,
                                                        self.settings.animation_speed,
                                                    );
                                                    self.theme_dirty = true;
                                                    self.settings.save();
                                                    ui.ctx().request_repaint();
                                                }
                                            });
                                            ui.add_space(16.0);

                                            settings_section_header(
                                                ui,
                                                inner_w,
                                                "Tùy biến màu sắc giao diện & Tin nhắn",
                                                None,
                                                None,
                                                pal,
                                            );
                                            settings_card_frame(pal).show(ui, |ui| {
                                                ui.set_min_width(card_w);
                                                ui.set_max_width(card_w);
                                                let mut color_changed = false;

                                                ui.label(
                                                    RichText::new("Bảng màu gợi ý")
                                                        .color(pal.text_secondary)
                                                        .size(12.0)
                                                        .strong(),
                                                );
                                                ui.add_space(6.0);
                                                ui.horizontal_wrapped(|ui| {
                                                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                                                    let swatches = [
                                                        ("Zalo Blue", "#0068FF", Color32::from_rgb(0, 104, 255)),
                                                        ("Atom Blue", "#528BFF", Color32::from_rgb(82, 139, 255)),
                                                        ("Emerald", "#059669", Color32::from_rgb(5, 150, 105)),
                                                        ("Teal", "#0D9488", Color32::from_rgb(13, 148, 136)),
                                                        ("Violet", "#7C3AED", Color32::from_rgb(124, 58, 237)),
                                                        ("Rose", "#E11D48", Color32::from_rgb(225, 29, 72)),
                                                        ("Crimson", "#C81E3A", Color32::from_rgb(200, 30, 58)),
                                                        ("Amber", "#D97706", Color32::from_rgb(217, 119, 6)),
                                                        ("Gold", "#EAB308", Color32::from_rgb(234, 179, 8)),
                                                        ("Slate", "#475569", Color32::from_rgb(71, 85, 105)),
                                                    ];
                                                    for (name, hex, col) in swatches {
                                                        let is_active = self.settings.custom_primary_color.as_deref() == Some(hex);
                                                        let (btn_rect, btn_resp) =
                                                            ui.allocate_exact_size(Vec2::new(98.0, 30.0), Sense::click());
                                                        let fill_c = if is_active {
                                                            pal.bg_selected
                                                        } else if btn_resp.hovered() {
                                                            pal.bg_hover
                                                        } else {
                                                            pal.bg_input
                                                        };
                                                        let stroke_c = if is_active {
                                                            pal.primary
                                                        } else if btn_resp.hovered() {
                                                            pal.text_secondary
                                                        } else {
                                                            pal.border
                                                        };
                                                        ui.painter().rect_filled(btn_rect, CornerRadius::same(8), fill_c);
                                                        ui.painter().rect_stroke(
                                                            btn_rect,
                                                            CornerRadius::same(8),
                                                            Stroke::new(
                                                                if is_active { 1.5_f32 } else { 1.0_f32 },
                                                                stroke_c,
                                                            ),
                                                            egui::StrokeKind::Middle,
                                                        );
                                                        let circle_center = Pos2::new(btn_rect.left() + 14.0, btn_rect.center().y);
                                                        ui.painter().circle_filled(circle_center, 6.0, col);
                                                        ui.painter().text(
                                                            Pos2::new(btn_rect.left() + 26.0, btn_rect.center().y),
                                                            egui::Align2::LEFT_CENTER,
                                                            name,
                                                            FontId::new(
                                                                11.5,
                                                                if is_active {
                                                                    font_family_semibold()
                                                                } else {
                                                                    egui::FontFamily::Proportional
                                                                },
                                                            ),
                                                            if is_active { pal.primary } else { pal.text_primary },
                                                        );
                                                        if btn_resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                                            self.settings.custom_primary_color = Some(hex.to_string());
                                                            color_changed = true;
                                                        }
                                                    }
                                                });

                                                settings_row_divider(ui, card_w, pal);

                                                ui.label(
                                                    RichText::new("Tùy chỉnh màu chi tiết")
                                                        .color(pal.text_secondary)
                                                        .size(12.0)
                                                        .strong(),
                                                );
                                                ui.add_space(6.0);

                                                let mut cur_primary = self
                                                    .settings
                                                    .custom_primary_color
                                                    .as_deref()
                                                    .and_then(crate::gui::theme::parse_hex_color)
                                                    .unwrap_or(pal.primary);
                                                ui.horizontal(|ui| {
                                                    ui.label(RichText::new("Màu chủ đạo").color(pal.text_primary).size(12.5));
                                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                        if self.settings.custom_primary_color.is_some() {
                                                            let rst = egui::Button::new(
                                                                RichText::new(lucide::REFRESH)
                                                                    .size(12.0)
                                                                    .color(pal.text_primary),
                                                            )
                                                            .fill(settings_btn_fill_secondary(pal))
                                                            .stroke(Stroke::new(1.0_f32, pal.border))
                                                            .corner_radius(CornerRadius::same(6))
                                                            .min_size(Vec2::splat(28.0));
                                                            if ui
                                                                .add(rst)
                                                                .on_hover_cursor(CursorIcon::PointingHand)
                                                                .on_hover_text("Khôi phục mặc định")
                                                                .clicked()
                                                            {
                                                                self.settings.custom_primary_color = None;
                                                                color_changed = true;
                                                            }
                                                        }
                                                        ui.label(
                                                            RichText::new(crate::gui::theme::format_hex_color(cur_primary))
                                                                .color(pal.text_secondary)
                                                                .monospace()
                                                                .size(11.5),
                                                        );
                                                        if ui.color_edit_button_srgba(&mut cur_primary).changed() {
                                                            self.settings.custom_primary_color =
                                                                Some(crate::gui::theme::format_hex_color(cur_primary));
                                                            color_changed = true;
                                                        }
                                                    });
                                                });
                                                ui.add_space(6.0);

                                                let mut cur_accent = self
                                                    .settings
                                                    .custom_accent_color
                                                    .as_deref()
                                                    .and_then(crate::gui::theme::parse_hex_color)
                                                    .unwrap_or(pal.accent_online);
                                                ui.horizontal(|ui| {
                                                    ui.label(RichText::new("Màu điểm nhấn & trạng thái").color(pal.text_primary).size(12.5));
                                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                        if self.settings.custom_accent_color.is_some() {
                                                            let rst = egui::Button::new(
                                                                RichText::new(lucide::REFRESH)
                                                                    .size(12.0)
                                                                    .color(pal.text_primary),
                                                            )
                                                            .fill(settings_btn_fill_secondary(pal))
                                                            .stroke(Stroke::new(1.0_f32, pal.border))
                                                            .corner_radius(CornerRadius::same(6))
                                                            .min_size(Vec2::splat(28.0));
                                                            if ui
                                                                .add(rst)
                                                                .on_hover_cursor(CursorIcon::PointingHand)
                                                                .on_hover_text("Khôi phục mặc định")
                                                                .clicked()
                                                            {
                                                                self.settings.custom_accent_color = None;
                                                                color_changed = true;
                                                            }
                                                        }
                                                        ui.label(
                                                            RichText::new(crate::gui::theme::format_hex_color(cur_accent))
                                                                .color(pal.text_secondary)
                                                                .monospace()
                                                                .size(11.5),
                                                        );
                                                        if ui.color_edit_button_srgba(&mut cur_accent).changed() {
                                                            self.settings.custom_accent_color =
                                                                Some(crate::gui::theme::format_hex_color(cur_accent));
                                                            color_changed = true;
                                                        }
                                                    });
                                                });
                                                ui.add_space(6.0);

                                                let mut cur_bubble_out = self
                                                    .settings
                                                    .custom_bubble_out_bg
                                                    .as_deref()
                                                    .and_then(crate::gui::theme::parse_hex_color)
                                                    .unwrap_or(pal.bubble_out_bg);
                                                ui.horizontal(|ui| {
                                                    ui.label(RichText::new("Bong bóng tin nhắn gửi đi").color(pal.text_primary).size(12.5));
                                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                        if self.settings.custom_bubble_out_bg.is_some() {
                                                            let rst = egui::Button::new(
                                                                RichText::new(lucide::REFRESH)
                                                                    .size(12.0)
                                                                    .color(pal.text_primary),
                                                            )
                                                            .fill(settings_btn_fill_secondary(pal))
                                                            .stroke(Stroke::new(1.0_f32, pal.border))
                                                            .corner_radius(CornerRadius::same(6))
                                                            .min_size(Vec2::splat(28.0));
                                                            if ui
                                                                .add(rst)
                                                                .on_hover_cursor(CursorIcon::PointingHand)
                                                                .on_hover_text("Khôi phục mặc định")
                                                                .clicked()
                                                            {
                                                                self.settings.custom_bubble_out_bg = None;
                                                                color_changed = true;
                                                            }
                                                        }
                                                        ui.label(
                                                            RichText::new(crate::gui::theme::format_hex_color(cur_bubble_out))
                                                                .color(pal.text_secondary)
                                                                .monospace()
                                                                .size(11.5),
                                                        );
                                                        if ui.color_edit_button_srgba(&mut cur_bubble_out).changed() {
                                                            self.settings.custom_bubble_out_bg =
                                                                Some(crate::gui::theme::format_hex_color(cur_bubble_out));
                                                            color_changed = true;
                                                        }
                                                    });
                                                });
                                                ui.add_space(6.0);

                                                let mut cur_bubble_in = self
                                                    .settings
                                                    .custom_bubble_in_bg
                                                    .as_deref()
                                                    .and_then(crate::gui::theme::parse_hex_color)
                                                    .unwrap_or(pal.bubble_in_bg);
                                                ui.horizontal(|ui| {
                                                    ui.label(RichText::new("Bong bóng tin nhắn nhận").color(pal.text_primary).size(12.5));
                                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                        if self.settings.custom_bubble_in_bg.is_some() {
                                                            let rst = egui::Button::new(
                                                                RichText::new(lucide::REFRESH)
                                                                    .size(12.0)
                                                                    .color(pal.text_primary),
                                                            )
                                                            .fill(settings_btn_fill_secondary(pal))
                                                            .stroke(Stroke::new(1.0_f32, pal.border))
                                                            .corner_radius(CornerRadius::same(6))
                                                            .min_size(Vec2::splat(28.0));
                                                            if ui
                                                                .add(rst)
                                                                .on_hover_cursor(CursorIcon::PointingHand)
                                                                .on_hover_text("Khôi phục mặc định")
                                                                .clicked()
                                                            {
                                                                self.settings.custom_bubble_in_bg = None;
                                                                color_changed = true;
                                                            }
                                                        }
                                                        ui.label(
                                                            RichText::new(crate::gui::theme::format_hex_color(cur_bubble_in))
                                                                .color(pal.text_secondary)
                                                                .monospace()
                                                                .size(11.5),
                                                        );
                                                        if ui.color_edit_button_srgba(&mut cur_bubble_in).changed() {
                                                            self.settings.custom_bubble_in_bg =
                                                                Some(crate::gui::theme::format_hex_color(cur_bubble_in));
                                                            color_changed = true;
                                                        }
                                                    });
                                                });

                                                settings_row_divider(ui, card_w, pal);

                                                ui.label(
                                                    RichText::new("Xem trước")
                                                        .color(pal.text_secondary)
                                                        .size(12.0)
                                                        .strong(),
                                                );
                                                ui.add_space(6.0);
                                                egui::Frame::NONE
                                                    .fill(pal.bg_chat_canvas)
                                                    .stroke(Stroke::new(1.0_f32, pal.border))
                                                    .corner_radius(CornerRadius::same(8))
                                                    .inner_margin(Margin::symmetric(12, 10))
                                                    .show(ui, |ui| {
                                                        ui.set_min_width((card_w - 24.0).max(160.0));
                                                        ui.horizontal(|ui| {
                                                            let lum_in = 0.299 * (cur_bubble_in.r() as f32)
                                                                + 0.587 * (cur_bubble_in.g() as f32)
                                                                + 0.114 * (cur_bubble_in.b() as f32);
                                                            let in_text_col = if lum_in > 140.0 {
                                                                Color32::from_rgb(15, 23, 42)
                                                            } else {
                                                                Color32::from_rgb(215, 218, 224)
                                                            };
                                                            let in_meta_col = if lum_in > 140.0 {
                                                                Color32::from_rgb(100, 116, 139)
                                                            } else {
                                                                Color32::from_rgb(142, 150, 165)
                                                            };
                                                            egui::Frame::NONE
                                                                .fill(cur_bubble_in)
                                                                .stroke(Stroke::new(1.0_f32, pal.bubble_in_border))
                                                                .corner_radius(CornerRadius::same(8))
                                                                .inner_margin(Margin::symmetric(10, 8))
                                                                .show(ui, |ui| {
                                                                    ui.vertical(|ui| {
                                                                        ui.label(
                                                                            RichText::new("Chào bạn! Màu sắc và phông chữ mới hiển thị thế nào?")
                                                                                .color(in_text_col)
                                                                                .size(12.5),
                                                                        );
                                                                        ui.label(RichText::new("10:45").color(in_meta_col).size(10.5));
                                                                    });
                                                                });
                                                        });
                                                        ui.add_space(6.0);
                                                        ui.horizontal(|ui| {
                                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                                let lum_out = 0.299 * (cur_bubble_out.r() as f32)
                                                                    + 0.587 * (cur_bubble_out.g() as f32)
                                                                    + 0.114 * (cur_bubble_out.b() as f32);
                                                                let out_text_col = if lum_out > 140.0 {
                                                                    Color32::from_rgb(15, 23, 42)
                                                                } else {
                                                                    Color32::from_rgb(235, 240, 246)
                                                                };
                                                                let out_meta_col = if lum_out > 140.0 {
                                                                    Color32::from_rgb(71, 92, 122)
                                                                } else {
                                                                    Color32::from_rgb(154, 171, 192)
                                                                };
                                                                egui::Frame::NONE
                                                                    .fill(cur_bubble_out)
                                                                    .corner_radius(CornerRadius::same(8))
                                                                    .inner_margin(Margin::symmetric(10, 8))
                                                                    .show(ui, |ui| {
                                                                        ui.vertical(|ui| {
                                                                            ui.label(
                                                                                RichText::new("Rất rõ ràng, giao diện cập nhật tức thì!")
                                                                                    .color(out_text_col)
                                                                                    .size(12.5),
                                                                            );
                                                                            ui.label(RichText::new("10:46 · Đã gửi").color(out_meta_col).size(10.5));
                                                                        });
                                                                    });
                                                            });
                                                        });
                                                    });

                                                ui.add_space(10.0);
                                                ui.horizontal(|ui| {
                                                    if settings_btn_secondary(ui, "Khôi phục mặc định", pal).clicked() {
                                                        self.settings.font_family = "default".into();
                                                        self.settings.font_scale = 1.0;
                                                        self.settings.custom_primary_color = None;
                                                        self.settings.custom_accent_color = None;
                                                        self.settings.custom_bubble_out_bg = None;
                                                        self.settings.custom_bubble_in_bg = None;
                                                        ui.ctx().set_zoom_factor(1.0);
                                                        crate::gui::theme::setup_custom_fonts_with_choice(ui.ctx(), "default");
                                                        self.theme_dirty = true;
                                                        self.settings.save();
                                                        ui.ctx().request_repaint();
                                                        self.show_toast("Đã khôi phục cài đặt phông chữ và màu sắc về mặc định");
                                                    }
                                                });

                                                if color_changed {
                                                    self.theme_dirty = true;
                                                    self.settings.save();
                                                    ui.ctx().request_repaint();
                                                }
                                            });
                                            ui.add_space(16.0);

                                            settings_section_header(
                                                ui,
                                                inner_w,
                                                "Hình nền trò chuyện",
                                                None,
                                                None,
                                                pal,
                                            );
                                            settings_card_frame(pal).show(ui, |ui| {
                                                ui.set_min_width(card_w);
                                                ui.set_max_width(card_w);
                                                if settings_toggle_row(
                                                    ui,
                                                    card_w,
                                                    "Dùng ảnh đại diện làm hình nền trò chuyện",
                                                    None,
                                                    &mut self.settings.use_avatar_as_wallpaper,
                                                    pal,
                                                )
                                                .changed()
                                                {
                                                    self.settings.save();
                                                }
                                            });
                                            ui.add_space(16.0);

                                            settings_section_header(
                                                ui,
                                                inner_w,
                                                "Chủ đề & Bộ nhãn dán tùy chỉnh",
                                                Some("Tùy biến giao diện qua tệp chủ đề hoặc nạp thêm bộ nhãn dán ngoài"),
                                                None,
                                                pal,
                                            );
                                            settings_card_frame(pal).show(ui, |ui| {
                                                ui.set_min_width(card_w);
                                                ui.set_max_width(card_w);
                                                ui.horizontal_wrapped(|ui| {
                                                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                                                    if settings_btn_secondary(ui, "Xuất mẫu theme.json", pal).clicked() {
                                                        export_theme_tpl = true;
                                                    }
                                                    if settings_btn_secondary(ui, "Tải lại theme.json", pal).clicked() {
                                                        reload_theme_json = true;
                                                    }
                                                    if settings_btn_secondary(ui, "Xuất mẫu nhãn dán JSON", pal).clicked() {
                                                        export_sticker_tpl = true;
                                                    }
                                                    if settings_btn_secondary(ui, "Nạp lại bộ nhãn dán", pal).clicked() {
                                                        reload_sticker_json = true;
                                                    }
                                                });
                                            });
                                        }
                                        SettingsTab::Notifications => {
                                            #[cfg(target_os = "macos")]
                                            {
                                                settings_section_header(
                                                    ui,
                                                    inner_w,
                                                    "Quyền thông báo macOS",
                                                    Some("Cho phép gửi thông báo trực tiếp qua hệ thống macOS"),
                                                    None,
                                                    pal,
                                                );
                                                settings_card_frame(pal).show(ui, |ui| {
                                                    ui.set_min_width(card_w);
                                                    ui.set_max_width(card_w);
                                                    let authorization = &self.notification_authorization;
                                                    let auth_label = if authorization.pending.is_some() {
                                                        "Đang kiểm tra quyền…".to_owned()
                                                    } else {
                                                        match &authorization.result {
                                                            Some(Ok(status)) => status.label().to_owned(),
                                                            Some(Err(error)) => error.to_string(),
                                                            None => "Chưa kiểm tra quyền thông báo".to_owned(),
                                                        }
                                                    };
                                                    ui.label(
                                                        RichText::new(auth_label)
                                                            .color(pal.text_primary)
                                                            .size(12.5)
                                                            .strong(),
                                                    );
                                                    ui.add_space(8.0);
                                                    let ready = authorization.pending.is_none();
                                                    ui.horizontal(|ui| {
                                                        let refresh = ui
                                                            .add_enabled_ui(ready, |ui| {
                                                                settings_btn_secondary(ui, "Đọc lại quyền", pal)
                                                            })
                                                            .inner
                                                            .clicked();
                                                        let request = ui
                                                            .add_enabled_ui(ready, |ui| {
                                                                settings_btn_primary(ui, "Yêu cầu quyền macOS", pal)
                                                            })
                                                            .inner
                                                            .clicked();
                                                        if refresh || request {
                                                            if let Some(request_id) = self.notification_authorization.begin() {
                                                                let command = if request {
                                                                    WorkerCmd::RequestNotificationAuthorization { request_id }
                                                                } else {
                                                                    WorkerCmd::ReadNotificationAuthorization { request_id }
                                                                };
                                                                if worker::WORKER_TX.get().map(|tx| tx.send(command).is_ok()) != Some(true) {
                                                                    self.notification_authorization.finish(request_id, Err(crate::native_notifications::NotificationError::Io));
                                                                }
                                                            }
                                                        }
                                                    });
                                                });
                                                ui.add_space(16.0);
                                            }

                                            settings_section_header(
                                                ui,
                                                inner_w,
                                                lang.pick("Thông báo tin nhắn mới", "New Message Notifications"),
                                                Some(lang.pick(
                                                    "Hiển thị thông báo nổi trên màn hình khi có tin nhắn mới",
                                                    "Show popup notifications when new messages arrive",
                                                )),
                                                None,
                                                pal,
                                            );
                                            settings_card_frame(pal).show(ui, |ui| {
                                                ui.set_min_width(card_w);
                                                ui.set_max_width(card_w);
                                                ui.horizontal(|ui| {
                                                    let col_w = ((card_w - 28.0) * 0.5).clamp(116.0, 168.0);
                                                    let gap = 18.0_f32;
                                                    let total_w = col_w * 2.0 + gap;
                                                    let left_pad = ((card_w - total_w) * 0.5).max(0.0);
                                                    if left_pad > 0.0 {
                                                        ui.add_space(left_pad);
                                                    }
                                                    ui.spacing_mut().item_spacing.x = gap;
                                                    for (en_val, label) in [
                                                        (true, lang.pick("Bật", "On")),
                                                        (false, lang.pick("Tắt", "Off")),
                                                    ] {
                                                        let selected = self.settings.enable_notifications == en_val;
                                                        ui.allocate_ui_with_layout(
                                                            Vec2::new(col_w, 118.0),
                                                            Layout::top_down(Align::Center),
                                                            |ui| {
                                                                let (lap_r, l_resp) = ui.allocate_exact_size(
                                                                    Vec2::new(152.0, 90.0),
                                                                    Sense::click(),
                                                                );
                                                                let bg_c = if selected {
                                                                    pal.bg_selected
                                                                } else if l_resp.hovered() {
                                                                    pal.bg_hover
                                                                } else {
                                                                    pal.bg_input
                                                                };
                                                                let stroke_c = if selected {
                                                                    pal.primary
                                                                } else if l_resp.hovered() {
                                                                    pal.text_secondary
                                                                } else {
                                                                    pal.border
                                                                };
                                                                ui.painter().rect_filled(lap_r, CornerRadius::same(8), bg_c);
                                                                ui.painter().rect_stroke(
                                                                    lap_r,
                                                                    CornerRadius::same(8),
                                                                    Stroke::new(
                                                                        if selected { 1.5_f32 } else { 1.0_f32 },
                                                                        stroke_c,
                                                                    ),
                                                                    egui::StrokeKind::Middle,
                                                                );
                                                                let scr_r = Rect::from_min_max(
                                                                    Pos2::new(lap_r.left() + 18.0, lap_r.top() + 10.0),
                                                                    Pos2::new(lap_r.right() - 18.0, lap_r.bottom() - 20.0),
                                                                );
                                                                ui.painter().rect_stroke(
                                                                    scr_r,
                                                                    CornerRadius::same(4),
                                                                    Stroke::new(1.4_f32, stroke_c),
                                                                    egui::StrokeKind::Middle,
                                                                );
                                                                let base_r = Rect::from_min_max(
                                                                    Pos2::new(lap_r.left() + 10.0, lap_r.bottom() - 19.0),
                                                                    Pos2::new(lap_r.right() - 10.0, lap_r.bottom() - 11.0),
                                                                );
                                                                ui.painter().rect_stroke(
                                                                    base_r,
                                                                    CornerRadius::same(3),
                                                                    Stroke::new(1.4_f32, stroke_c),
                                                                    egui::StrokeKind::Middle,
                                                                );
                                                                if en_val {
                                                                    let toast_r = Rect::from_min_size(
                                                                        Pos2::new(scr_r.right() - 56.0, scr_r.top() + 8.0),
                                                                        Vec2::new(48.0, 18.0),
                                                                    );
                                                                    ui.painter().rect_filled(
                                                                        toast_r,
                                                                        CornerRadius::same(3),
                                                                        pal.primary,
                                                                    );
                                                                }
                                                                ui.add_space(6.0);
                                                                let (lbl_r, r_resp) = ui.allocate_exact_size(
                                                                    Vec2::new(col_w, 20.0),
                                                                    Sense::click(),
                                                                );
                                                                let dot_c = Pos2::new(
                                                                    lbl_r.center().x - 18.0,
                                                                    lbl_r.center().y,
                                                                );
                                                                if selected {
                                                                    ui.painter().circle_stroke(
                                                                        dot_c,
                                                                        6.0,
                                                                        Stroke::new(1.5_f32, pal.primary),
                                                                    );
                                                                    ui.painter().circle_filled(dot_c, 3.0, pal.primary);
                                                                } else {
                                                                    ui.painter().circle_stroke(
                                                                        dot_c,
                                                                        6.0,
                                                                        Stroke::new(1.2_f32, pal.border),
                                                                    );
                                                                }
                                                                ui.painter().text(
                                                                    Pos2::new(dot_c.x + 12.0, lbl_r.center().y),
                                                                    egui::Align2::LEFT_CENTER,
                                                                    label,
                                                                    FontId::new(
                                                                        12.5,
                                                                        if selected {
                                                                            font_family_semibold()
                                                                        } else {
                                                                            egui::FontFamily::Proportional
                                                                        },
                                                                    ),
                                                                    if selected { pal.primary } else { pal.text_primary },
                                                                );
                                                                if l_resp
                                                                    .on_hover_cursor(CursorIcon::PointingHand)
                                                                    .clicked()
                                                                    || r_resp
                                                                        .on_hover_cursor(CursorIcon::PointingHand)
                                                                        .clicked()
                                                                {
                                                                    self.settings.enable_notifications = en_val;
                                                                }
                                                            },
                                                        );
                                                    }
                                                });
                                            });
                                            ui.add_space(16.0);

                                            settings_section_header(
                                                ui,
                                                inner_w,
                                                "Âm thanh thông báo",
                                                None,
                                                None,
                                                pal,
                                            );
                                            settings_card_frame(pal).show(ui, |ui| {
                                                ui.set_min_width(card_w);
                                                ui.set_max_width(card_w);
                                                settings_toggle_row(
                                                    ui,
                                                    card_w,
                                                    "Phát âm thanh khi có tin nhắn mới",
                                                    None,
                                                    &mut self.settings.play_notification_sound,
                                                    pal,
                                                );
                                                #[cfg(target_os = "windows")]
                                                {
                                                    settings_row_divider(ui, card_w, pal);
                                                    let prev_native =
                                                        self.settings.use_windows_native_toast;
                                                    settings_toggle_row(
                                                        ui,
                                                        card_w,
                                                        "Thông báo Windows 11 gốc (Native Toast + Quick Reply)",
                                                        Some("Hiển thị trong Notification Center, tôn trọng Do Not Disturb và trả lời nhanh ngay trên thông báo"),
                                                        &mut self.settings.use_windows_native_toast,
                                                        pal,
                                                    );
                                                    if self.settings.use_windows_native_toast
                                                        != prev_native
                                                    {
                                                        if self.settings.use_windows_native_toast {
                                                            self.incoming_popup = None;
                                                        }
                                                        self.settings.save();
                                                    }
                                                    settings_row_divider(ui, card_w, pal);
                                                    let prev_hotkey =
                                                        self.settings.screenshot_hotkey_enabled;
                                                    settings_toggle_row(
                                                        ui,
                                                        card_w,
                                                        "Phím tắt chụp màn hình toàn cục (Ctrl+Alt+S)",
                                                        Some("Chỉ hoạt động khi đã đăng nhập và mở khoá; tắt để nhường phím cho ứng dụng khác"),
                                                        &mut self.settings.screenshot_hotkey_enabled,
                                                        pal,
                                                    );
                                                    if self.settings.screenshot_hotkey_enabled
                                                        != prev_hotkey
                                                    {
                                                        self.settings.save();
                                                    }
                                                }
                                            });
                                            ui.add_space(16.0);

                                            settings_section_header(
                                                ui,
                                                inner_w,
                                                "Bong bóng chat ở khay hệ thống",
                                                Some("Chọn cách hiển thị thông báo nổi khi có tin nhắn mới ở khay hệ thống"),
                                                None,
                                                pal,
                                            );
                                            settings_card_frame(pal).show(ui, |ui| {
                                                ui.set_min_width(card_w);
                                                ui.set_max_width(card_w);
                                                let modes = [
                                                    super::TrayBubbleMode::Full,
                                                    super::TrayBubbleMode::Simple,
                                                    super::TrayBubbleMode::Off,
                                                ];
                                                for (idx, mode) in modes.into_iter().enumerate() {
                                                    if idx > 0 {
                                                        settings_row_divider(ui, card_w, pal);
                                                    }
                                                    let selected = self.settings.tray_bubble_mode == mode;
                                                    if settings_radio_row(
                                                        ui,
                                                        card_w,
                                                        selected,
                                                        mode.label(),
                                                        Some(mode.description()),
                                                        pal,
                                                    ) {
                                                        self.settings.tray_bubble_mode = mode;
                                                        if mode == super::TrayBubbleMode::Off {
                                                            self.incoming_popup = None;
                                                        }
                                                        self.settings.save();
                                                    }
                                                }
                                            });
                                        }
                                        SettingsTab::Messages => {
                                            settings_section_header(
                                                ui,
                                                inner_w,
                                                lang.pick("Tổ chức & Soạn thảo nhanh", "Organization & Quick Compose"),
                                                None,
                                                None,
                                                pal,
                                            );
                                            settings_card_frame(pal).show(ui, |ui| {
                                                ui.set_min_width(card_w);
                                                ui.set_max_width(card_w);
                                                if settings_toggle_row(
                                                    ui,
                                                    card_w,
                                                    lang.pick("Tin nhắn nhanh", "Quick messages"),
                                                    Some(lang.pick(
                                                        "Cho phép chèn nhanh các câu trả lời đã lưu từ thanh soạn thảo",
                                                        "Quickly insert saved replies from the composer bar",
                                                    )),
                                                    &mut self.settings.quick_messages_enabled,
                                                    pal,
                                                )
                                                .changed()
                                                {
                                                    self.settings.save();
                                                }
                                                settings_row_divider(ui, card_w, pal);
                                                if settings_toggle_row(
                                                    ui,
                                                    card_w,
                                                    lang.pick("Chia mục Ưu tiên và Khác", "Split Priority and Other tabs"),
                                                    Some(lang.pick(
                                                        "Tách danh sách trò chuyện thành hai thẻ Ưu tiên và Khác",
                                                        "Split conversations into Priority and Other inbox tabs",
                                                    )),
                                                    &mut self.settings.split_priority_inbox,
                                                    pal,
                                                )
                                                .changed()
                                                {
                                                    let enabled = self.settings.split_priority_inbox;
                                                    self.on_split_priority_inbox_toggled(enabled, !enabled);
                                                }
                                                settings_row_divider(ui, card_w, pal);
                                                if settings_toggle_row(
                                                    ui,
                                                    card_w,
                                                    lang.pick(
                                                        "Hiện tìm kiếm gần đây khi bấm vào ô tìm kiếm",
                                                        "Show recent searches when focusing search",
                                                    ),
                                                    Some(lang.pick(
                                                        "Tạm ẩn danh sách hội thoại để hiện liên hệ và từ khóa vừa tìm giống Zalo PC",
                                                        "Temporarily show recent searched contacts and keywords like Zalo PC",
                                                    )),
                                                    &mut self.settings.show_recent_searches_on_focus,
                                                    pal,
                                                )
                                                .changed()
                                                {
                                                    if !self.settings.show_recent_searches_on_focus {
                                                        self.sidebar_search_mode = false;
                                                    }
                                                    self.settings.save();
                                                }
                                            });
                                            ui.add_space(16.0);

                                            ui.allocate_ui(Vec2::new(inner_w, 22.0), |ui| {
                                                ui.set_width(inner_w);
                                                ui.horizontal(|ui| {
                                                    ui.vertical(|ui| {
                                                        ui.set_max_width((inner_w - 154.0).max(160.0));
                                                        ui.label(
                                                            RichText::new("Phản hồi nhanh khi từ chối cuộc gọi")
                                                                .color(pal.text_primary)
                                                                .size(12.5)
                                                                .strong(),
                                                        );
                                                        ui.label(
                                                            RichText::new("Từ chối cuộc gọi đến kèm tin nhắn soạn sẵn (tối đa 5 mẫu)")
                                                                .color(pal.text_muted)
                                                                .size(11.5),
                                                        );
                                                    });
                                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                        if settings_btn_secondary(ui, "Khôi phục mặc định", pal).clicked() {
                                                            self.settings.quick_reply_items =
                                                                crate::gui::default_quick_reply_items();
                                                            self.settings.save();
                                                        }
                                                    });
                                                });
                                            });
                                            ui.add_space(6.0);
                                            settings_card_frame(pal).show(ui, |ui| {
                                                ui.set_min_width(card_w);
                                                ui.set_max_width(card_w);
                                                settings_toggle_row(
                                                    ui,
                                                    card_w,
                                                    "Bật tính năng phản hồi nhanh",
                                                    None,
                                                    &mut self.settings.quick_reply_enabled,
                                                    pal,
                                                );
                                                settings_row_divider(ui, card_w, pal);

                                                let mut remove_idx: Option<usize> = None;
                                                let mut qr_changed = false;
                                                let row_gap = ui.spacing().item_spacing.x;
                                                let del_w = 30.0_f32;
                                                let input_w = (card_w - del_w - row_gap).max(120.0);
                                                for (idx, item) in
                                                    self.settings.quick_reply_items.iter_mut().enumerate()
                                                {
                                                    ui.horizontal(|ui| {
                                                        if ui
                                                            .add_sized(
                                                                [input_w, 30.0],
                                                                egui::TextEdit::singleline(item)
                                                                    .vertical_align(Align::Center)
                                                                    .char_limit(120),
                                                            )
                                                            .changed()
                                                        {
                                                            qr_changed = true;
                                                        }
                                                        if ui
                                                            .add(
                                                                egui::Button::new(
                                                                    RichText::new(lucide::X)
                                                                        .color(pal.danger_text)
                                                                        .size(13.0),
                                                                )
                                                                .fill(pal.soft_tint(pal.danger))
                                                                .stroke(Stroke::new(1.0_f32, pal.soft_stroke(pal.danger)))
                                                                .corner_radius(CornerRadius::same(6))
                                                                .min_size(Vec2::new(del_w, 30.0)),
                                                            )
                                                            .on_hover_cursor(CursorIcon::PointingHand)
                                                            .on_hover_text("Xóa mẫu này")
                                                            .clicked()
                                                        {
                                                            remove_idx = Some(idx);
                                                        }
                                                    });
                                                    ui.add_space(4.0);
                                                }
                                                if qr_changed {
                                                    self.settings.save();
                                                }
                                                if let Some(ri) = remove_idx {
                                                    if ri < self.settings.quick_reply_items.len() {
                                                        self.settings.quick_reply_items.remove(ri);
                                                        self.settings.save();
                                                    }
                                                }
                                                if self.settings.quick_reply_items.len() < 5 {
                                                    let add_w = 78.0_f32;
                                                    let draft_w = (card_w - add_w - row_gap).max(120.0);
                                                    ui.horizontal(|ui| {
                                                        let resp = ui.add_sized(
                                                            [draft_w, 30.0],
                                                            egui::TextEdit::singleline(
                                                                &mut self.settings.quick_reply_draft,
                                                            )
                                                            .vertical_align(Align::Center)
                                                            .hint_text("Nhập mẫu phản hồi nhanh mới…")
                                                            .char_limit(120),
                                                        );
                                                        let enter = resp.lost_focus()
                                                            && ui.input(|i| i.key_pressed(Key::Enter));
                                                        let add_btn = egui::Button::new(
                                                            RichText::new("+ Thêm")
                                                                .size(12.5)
                                                                .color(pal.primary_fg)
                                                                .strong(),
                                                        )
                                                        .fill(pal.primary)
                                                        .stroke(Stroke::NONE)
                                                        .corner_radius(CornerRadius::same(8))
                                                        .min_size(Vec2::new(add_w, 30.0));
                                                        if (ui
                                                            .add(add_btn)
                                                            .on_hover_cursor(CursorIcon::PointingHand)
                                                            .clicked()
                                                            || enter)
                                                            && !self
                                                                .settings
                                                                .quick_reply_draft
                                                                .trim()
                                                                .is_empty()
                                                        {
                                                            let text = self
                                                                .settings
                                                                .quick_reply_draft
                                                                .trim()
                                                                .chars()
                                                                .take(120)
                                                                .collect::<String>();
                                                            self.settings.quick_reply_items.push(text);
                                                            self.settings.quick_reply_draft.clear();
                                                            self.settings.save();
                                                        }
                                                    });
                                                }
                                            });
                                            ui.add_space(16.0);

                                            settings_section_header(
                                                ui,
                                                inner_w,
                                                "Thiết lập ẩn trò chuyện",
                                                Some("Bảo vệ các cuộc trò chuyện riêng tư bằng mã PIN 4 số riêng biệt"),
                                                None,
                                                pal,
                                            );
                                            settings_card_frame(pal).show(ui, |ui| {
                                                ui.set_min_width(card_w);
                                                ui.set_max_width(card_w);
                                                if self.settings.has_hidden_chat_pin() {
                                                    let hidden_cnt = self.settings.hidden_threads.len();
                                                    ui.horizontal_wrapped(|ui| {
                                                        ui.label(
                                                            RichText::new(lucide::LOCK)
                                                                .color(pal.accent_online)
                                                                .size(13.0),
                                                        );
                                                        ui.label(
                                                            RichText::new("Đang bật · Đã thiết lập mã PIN 4 số")
                                                                .color(pal.accent_online)
                                                                .size(13.0)
                                                                .strong(),
                                                        );
                                                    });
                                                    ui.add_space(2.0);
                                                    ui.label(
                                                        RichText::new(format!(
                                                            "Đang ẩn {hidden_cnt} cuộc trò chuyện · Gõ mã PIN hoặc tên vào ô Tìm kiếm để mở lại."
                                                        ))
                                                        .color(pal.text_muted)
                                                        .size(11.5),
                                                    );
                                                    ui.add_space(10.0);
                                                    ui.horizontal_wrapped(|ui| {
                                                        if settings_btn_secondary(ui, "Đổi mã PIN", pal).clicked() {
                                                            self.open_hidden_pin_modal(HiddenPinAction::Change);
                                                        }
                                                        if !self.unlocked_hidden_threads.is_empty()
                                                            && settings_btn_secondary(ui, "Khoá lại ngay", pal).clicked()
                                                        {
                                                            self.unlocked_hidden_threads.clear();
                                                            let cur_hidden = self
                                                                .threads
                                                                .get(self.selected_thread_index)
                                                                .is_some_and(|t| {
                                                                    self.is_thread_hidden(&t.id, t.presentation.hidden)
                                                                });
                                                            if cur_hidden {
                                                                if let Some(next_idx) = self.threads.iter().position(|t| {
                                                                    !self.is_thread_hidden(&t.id, t.presentation.hidden)
                                                                }) {
                                                                    self.switch_thread_with_draft(next_idx);
                                                                }
                                                            }
                                                            self.thread_list_cache = None;
                                                            self.show_toast("Đã khoá lại các cuộc trò chuyện ẩn");
                                                        }
                                                        if settings_btn_danger(ui, "Tắt mã PIN", pal).clicked() {
                                                            self.open_hidden_pin_modal(HiddenPinAction::Disable);
                                                        }
                                                        if settings_btn_secondary(ui, "Quên mã PIN", pal).clicked() {
                                                            self.open_hidden_pin_modal(HiddenPinAction::ResetAll);
                                                        }
                                                    });
                                                } else {
                                                    ui.horizontal(|ui| {
                                                        ui.vertical(|ui| {
                                                            ui.set_max_width((card_w - 180.0).max(140.0));
                                                            ui.label(
                                                                RichText::new("Chưa thiết lập mã PIN ẩn trò chuyện")
                                                                    .color(pal.text_secondary)
                                                                    .size(12.5),
                                                            );
                                                        });
                                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                            if settings_btn_primary(ui, "Thiết lập mã PIN 4 số", pal).clicked() {
                                                                self.open_hidden_pin_modal(HiddenPinAction::Setup);
                                                            }
                                                        });
                                                    });
                                                }
                                            });
                                            ui.add_space(16.0);

                                            settings_section_header(
                                                ui,
                                                inner_w,
                                                "Hiển thị nội dung file Excel",
                                                Some("Định dạng hiển thị khi dán dữ liệu bảng tính vào khung chat"),
                                                None,
                                                pal,
                                            );
                                            settings_card_frame(pal).show(ui, |ui| {
                                                ui.set_min_width(card_w);
                                                ui.set_max_width(card_w);
                                                for (idx, (val, lbl)) in [
                                                    ("image", "Dạng hình ảnh"),
                                                    ("text", "Dạng văn bản"),
                                                    ("ask", "Luôn hỏi khi dán"),
                                                ]
                                                .into_iter()
                                                .enumerate()
                                                {
                                                    if idx > 0 {
                                                        settings_row_divider(ui, card_w, pal);
                                                    }
                                                    if settings_radio_row(
                                                        ui,
                                                        card_w,
                                                        self.settings.excel_paste_mode == val,
                                                        lbl,
                                                        None,
                                                        pal,
                                                    ) {
                                                        self.settings.excel_paste_mode = val.into();
                                                    }
                                                }
                                            });
                                            ui.add_space(16.0);

                                            settings_section_header(
                                                ui,
                                                inner_w,
                                                "Phím tắt gửi tin nhắn",
                                                None,
                                                None,
                                                pal,
                                            );
                                            settings_card_frame(pal).show(ui, |ui| {
                                                ui.set_min_width(card_w);
                                                ui.set_max_width(card_w);
                                                for (idx, (val, lbl)) in [
                                                    ("enter", "Enter để gửi (Shift + Enter để xuống dòng)"),
                                                    ("cmd_enter", "Ctrl + Enter để gửi (Enter để xuống dòng)"),
                                                ]
                                                .into_iter()
                                                .enumerate()
                                                {
                                                    if idx > 0 {
                                                        settings_row_divider(ui, card_w, pal);
                                                    }
                                                    if settings_radio_row(
                                                        ui,
                                                        card_w,
                                                        self.settings.send_message_key == val,
                                                        lbl,
                                                        None,
                                                        pal,
                                                    ) {
                                                        self.settings.send_message_key = val.into();
                                                    }
                                                }
                                            });
                                            ui.add_space(16.0);

                                            settings_section_header(
                                                ui,
                                                inner_w,
                                                "Cài đặt soạn thảo & Cuộn",
                                                None,
                                                None,
                                                pal,
                                            );
                                            settings_card_frame(pal).show(ui, |ui| {
                                                ui.set_min_width(card_w);
                                                ui.set_max_width(card_w);
                                                if settings_toggle_row(
                                                    ui,
                                                    card_w,
                                                    "Hỗ trợ định dạng văn bản Markdown",
                                                    None,
                                                    &mut self.settings.render_markdown,
                                                    pal,
                                                )
                                                .changed()
                                                {
                                                    self.settings.save();
                                                }
                                                settings_row_divider(ui, card_w, pal);
                                                if settings_toggle_row(
                                                    ui,
                                                    card_w,
                                                    "Quy tắc Zalo: *văn bản* để in đậm",
                                                    None,
                                                    &mut self.settings.zalo_single_star_bold,
                                                    pal,
                                                )
                                                .changed()
                                                {
                                                    self.settings.save();
                                                }
                                                settings_row_divider(ui, card_w, pal);
                                                if settings_toggle_row(
                                                    ui,
                                                    card_w,
                                                    "Nhấp đúp chuột vào tin nhắn để trả lời nhanh",
                                                    None,
                                                    &mut self.settings.double_click_to_reply,
                                                    pal,
                                                )
                                                .changed()
                                                {
                                                    self.settings.save();
                                                }
                                                settings_row_divider(ui, card_w, pal);
                                                if settings_toggle_row(
                                                    ui,
                                                    card_w,
                                                    "Hiển thị khi người khác đang soạn tin nhắn",
                                                    None,
                                                    &mut self.settings.show_typing_indicator,
                                                    pal,
                                                )
                                                .changed()
                                                {
                                                    self.settings.save();
                                                }
                                                settings_row_divider(ui, card_w, pal);
                                                let spd_txt = format!("{:.1}x", self.settings.scroll_speed);
                                                if settings_slider_row(
                                                    ui,
                                                    card_w,
                                                    "Tốc độ cuộn chuột",
                                                    &mut self.settings.scroll_speed,
                                                    (0.5, 4.0, 0.1),
                                                    &spd_txt,
                                                    pal,
                                                ) {
                                                    self.settings.save();
                                                }
                                            });
                                        }
                                        SettingsTab::Utilities => {
                                            settings_section_header(
                                                ui,
                                                inner_w,
                                                lang.pick("Gợi ý nhãn dán", "Sticker Suggestions"),
                                                None,
                                                None,
                                                pal,
                                            );
                                            settings_card_frame(pal).show(ui, |ui| {
                                                ui.set_min_width(card_w);
                                                ui.set_max_width(card_w);
                                                settings_toggle_row(
                                                    ui,
                                                    card_w,
                                                    lang.pick(
                                                        "Gợi ý nhãn dán phù hợp khi soạn tin nhắn",
                                                        "Suggest matching stickers while typing",
                                                    ),
                                                    None,
                                                    &mut self.settings.suggest_stickers_while_typing,
                                                    pal,
                                                );
                                            });
                                            ui.add_space(16.0);

                                            settings_section_header(
                                                ui,
                                                inner_w,
                                                lang.pick("Gợi ý khi soạn tin nhắn", "Compose Suggestions"),
                                                None,
                                                None,
                                                pal,
                                            );
                                            let util_label_w = (card_w - 94.0).max(140.0);
                                            settings_card_frame(pal).show(ui, |ui| {
                                                ui.set_min_width(card_w);
                                                ui.set_max_width(card_w);
                                                ui.horizontal(|ui| {
                                                    let (b_rect, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
                                                    ui.painter().rect_filled(
                                                        b_rect,
                                                        CornerRadius::same(8),
                                                        pal.soft_tint(pal.danger),
                                                    );
                                                    draw_lucide_icon(
                                                        ui.painter(),
                                                        b_rect.center(),
                                                        lucide::USER,
                                                        15.0,
                                                        pal.danger_text,
                                                    );
                                                    ui.vertical(|ui| {
                                                        ui.set_max_width(util_label_w);
                                                        ui.label(
                                                            RichText::new("Gợi ý nhắc tên")
                                                                .color(pal.text_primary)
                                                                .size(13.0)
                                                                .strong(),
                                                        );
                                                        ui.label(
                                                            RichText::new("Gợi ý thành viên khi gõ @")
                                                                .color(pal.text_muted)
                                                                .size(11.5),
                                                        );
                                                    });
                                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                        render_toggle_switch(ui, &mut self.settings.suggest_mentions, pal);
                                                    });
                                                });
                                                settings_row_divider(ui, card_w, pal);
                                                ui.horizontal(|ui| {
                                                    let (b_rect, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
                                                    ui.painter().rect_filled(
                                                        b_rect,
                                                        CornerRadius::same(8),
                                                        pal.soft_tint(pal.primary),
                                                    );
                                                    ui.painter().text(
                                                        b_rect.center(),
                                                        egui::Align2::CENTER_CENTER,
                                                        "GIF",
                                                        FontId::new(10.0, font_family_semibold()),
                                                        pal.primary_hover,
                                                    );
                                                    ui.vertical(|ui| {
                                                        ui.set_max_width(util_label_w);
                                                        ui.label(
                                                            RichText::new("Tìm kiếm ảnh động GIF")
                                                                .color(pal.text_primary)
                                                                .size(13.0)
                                                                .strong(),
                                                        );
                                                        ui.label(
                                                            RichText::new("Gợi ý và tìm kiếm ảnh động theo từ khóa")
                                                                .color(pal.text_muted)
                                                                .size(11.5),
                                                        );
                                                    });
                                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                        if render_toggle_switch(ui, &mut self.settings.enable_gif_search, pal).changed() {
                                                            if !self.settings.enable_gif_search
                                                                && self.sticker_tab == StickerTab::Gif
                                                            {
                                                                self.sticker_tab = StickerTab::Popular;
                                                            }
                                                            self.settings.save();
                                                        }
                                                    });
                                                });
                                                settings_row_divider(ui, card_w, pal);
                                                ui.horizontal(|ui| {
                                                    let (b_rect, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
                                                    ui.painter().rect_filled(
                                                        b_rect,
                                                        CornerRadius::same(8),
                                                        pal.soft_tint(pal.accent_online),
                                                    );
                                                    draw_lucide_icon(
                                                        ui.painter(),
                                                        b_rect.center(),
                                                        lucide::SMILE,
                                                        15.0,
                                                        pal.accent_online,
                                                    );
                                                    ui.vertical(|ui| {
                                                        ui.set_max_width(util_label_w);
                                                        ui.label(
                                                            RichText::new("Tìm nhãn dán theo từ khóa")
                                                                .color(pal.text_primary)
                                                                .size(13.0)
                                                                .strong(),
                                                        );
                                                        ui.label(
                                                            RichText::new("Gợi ý và tìm kiếm nhãn dán nhanh")
                                                                .color(pal.text_muted)
                                                                .size(11.5),
                                                        );
                                                    });
                                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                        render_toggle_switch(
                                                            ui,
                                                            &mut self.settings.enable_sticker_keyword_search,
                                                            pal,
                                                        );
                                                    });
                                                });
                                            });
                                            ui.add_space(16.0);

                                            settings_section_header(
                                                ui,
                                                inner_w,
                                                "Tự động trả lời & Tích hợp trợ lý AI",
                                                None,
                                                None,
                                                pal,
                                            );
                                            settings_card_frame(pal).show(ui, |ui| {
                                                ui.set_min_width(card_w);
                                                ui.set_max_width(card_w);
                                                let rules = crate::api_mcp::load_autoreply_rules();
                                                let active_cnt = rules.iter().filter(|r| r.enabled).count();
                                                ui.label(
                                                    RichText::new(format!(
                                                        "Quy tắc trả lời tự động: {active_cnt}/{} đang hoạt động",
                                                        rules.len()
                                                    ))
                                                    .color(pal.text_primary)
                                                    .size(12.5)
                                                    .strong(),
                                                );
                                                ui.add_space(4.0);
                                                ui.label(
                                                    RichText::new("Hỗ trợ kết nối cổng API cục bộ và giao thức MCP để tích hợp với các trợ lý AI (Claude, Cursor…).")
                                                        .color(pal.text_muted)
                                                        .size(11.5),
                                                );
                                                ui.add_space(10.0);
                                                if settings_btn_secondary(ui, "Xuất tệp mẫu quy tắc trả lời (JSON)", pal).clicked() {
                                                    export_autoreply_tpl = true;
                                                }
                                            });
                                            ui.add_space(16.0);

                                            settings_section_header(
                                                ui,
                                                inner_w,
                                                "Cấu hình mô hình AI",
                                                None,
                                                None,
                                                pal,
                                            );
                                            settings_card_frame(pal).show(ui, |ui| {
                                                ui.set_min_width(card_w);
                                                ui.set_max_width(card_w);
                                                if let Some((mref, url)) = crate::llm::opencode_model_info() {
                                                    egui::Frame::NONE
                                                        .fill(pal.bg_input)
                                                        .stroke(Stroke::new(1.0_f32, pal.border))
                                                        .corner_radius(CornerRadius::same(8))
                                                        .inner_margin(Margin::symmetric(12, 10))
                                                        .show(ui, |ui| {
                                                            ui.set_min_width((card_w - 24.0).max(160.0));
                                                            ui.label(
                                                                RichText::new(format!("opencode đang dùng: {mref}"))
                                                                    .color(pal.text_primary)
                                                                    .size(12.0)
                                                                    .strong(),
                                                            );
                                                            ui.label(
                                                                RichText::new(format!("Endpoint: {url}"))
                                                                    .color(pal.text_muted)
                                                                    .size(11.5),
                                                            );
                                                            ui.add_space(8.0);
                                                            if settings_btn_secondary(ui, "Đồng bộ model từ opencode", pal).clicked() {
                                                                let (prov_model, base) = (mref.clone(), url.clone());
                                                                let id = crate::llm::parse_opencode_model(&prov_model)
                                                                    .map(|(_, m)| m)
                                                                    .unwrap_or_default();
                                                                self.settings.llm_base_url = base;
                                                                if self.settings.llm_model.trim().is_empty() {
                                                                    self.settings.llm_model = id;
                                                                }
                                                                self.settings.save();
                                                                self.show_toast("Đã đồng bộ endpoint từ opencode");
                                                            }
                                                        });
                                                    ui.add_space(10.0);
                                                }
                                                ui.label(RichText::new("Base URL (tương thích OpenAI)").color(pal.text_primary).size(12.2));
                                                ui.add_space(2.0);
                                                ui.add_sized(
                                                    [card_w, 30.0],
                                                    egui::TextEdit::singleline(&mut self.settings.llm_base_url)
                                                        .vertical_align(Align::Center)
                                                        .hint_text("https://.../v1 — trống = theo opencode.json"),
                                                );
                                                ui.add_space(8.0);
                                                ui.label(RichText::new("API key").color(pal.text_primary).size(12.2));
                                                ui.add_space(2.0);
                                                ui.add_sized(
                                                    [card_w, 30.0],
                                                    egui::TextEdit::singleline(&mut self.settings.llm_api_key)
                                                        .vertical_align(Align::Center)
                                                        .hint_text("sk-... (biến CTDOZ_API_KEY ưu tiên hơn)")
                                                        .password(true),
                                                );
                                                ui.add_space(8.0);
                                                ui.label(RichText::new("Tên Model").color(pal.text_primary).size(12.2));
                                                ui.add_space(2.0);
                                                ui.add_sized(
                                                    [card_w, 30.0],
                                                    egui::TextEdit::singleline(&mut self.settings.llm_model)
                                                        .vertical_align(Align::Center)
                                                        .hint_text("agnes-2.0-flash — trống = theo opencode.json"),
                                                );
                                                ui.add_space(10.0);
                                                ui.horizontal(|ui| {
                                                    if settings_btn_primary(ui, "Lưu", pal).clicked() {
                                                        self.settings.save();
                                                        self.show_toast("Đã lưu cấu hình AI");
                                                    }
                                                    if settings_btn_secondary(ui, "Kiểm tra kết nối", pal).clicked() {
                                                        let ep = crate::llm::UnifiedProvider::from_settings(
                                                            &self.settings.llm_base_url.clone(),
                                                            &self.settings.llm_api_key.clone(),
                                                            &self.settings.llm_model.clone(),
                                                        )
                                                        .ep;
                                                        self.llm_test_result = Some(format!("{} · {}", ep.source, ep.model));
                                                        self.llm_test_pending = true;
                                                    }
                                                    if let Some(ref r) = self.llm_test_result {
                                                        ui.label(RichText::new(format!("→ {r}")).color(pal.text_secondary).size(11.5));
                                                    }
                                                });
                                                ui.add_space(4.0);
                                                ui.label(
                                                    RichText::new("Biến môi trường CTDOZ_BASE_URL / CTDOZ_API_KEY / CTDOZ_MODEL luôn được ưu tiên.")
                                                        .color(pal.text_muted)
                                                        .size(11.0),
                                                );
                                            });
                                        }
                                        SettingsTab::Update => {
                                            let cur_ver = env!("CARGO_PKG_VERSION");
                                            let info_opt = self.update_info.clone();
                                            let has_update = info_opt
                                                .as_ref()
                                                .map(|u| u.has_update)
                                                .unwrap_or(false);
                                            let border_col = if has_update {
                                                pal.accent_online
                                            } else {
                                                pal.border
                                            };

                                            settings_section_header(
                                                ui,
                                                inner_w,
                                                lang.pick("Phiên bản ứng dụng", "App Version"),
                                                None,
                                                None,
                                                pal,
                                            );
                                            egui::Frame::NONE
                                                .fill(pal.bg_elevated)
                                                .stroke(Stroke::new(1.0_f32, border_col))
                                                .corner_radius(CornerRadius::same(12))
                                                .inner_margin(Margin::symmetric(16, 12))
                                                .show(ui, |ui| {
                                                    ui.set_min_width(card_w);
                                                    ui.set_max_width(card_w);

                                                    ui.horizontal(|ui| {
                                                        let (icon_r, _) = ui.allocate_exact_size(
                                                            Vec2::splat(44.0),
                                                            Sense::hover(),
                                                        );
                                                        if let Some(ref logo) = self.app_logo_texture {
                                                            ui.painter().image(
                                                                logo.id(),
                                                                icon_r,
                                                                Rect::from_min_max(
                                                                    Pos2::ZERO,
                                                                    Pos2::new(1.0, 1.0),
                                                                ),
                                                                Color32::WHITE,
                                                            );
                                                        } else {
                                                            ui.painter().rect_filled(
                                                                icon_r,
                                                                CornerRadius::same(11),
                                                                pal.soft_tint(pal.primary),
                                                            );
                                                            draw_lucide_icon(
                                                                ui.painter(),
                                                                icon_r.center(),
                                                                lucide::SPARKLES,
                                                                20.0,
                                                                pal.primary_hover,
                                                            );
                                                        }

                                                        ui.add_space(8.0);
                                                        ui.vertical(|ui| {
                                                            ui.horizontal(|ui| {
                                                                ui.label(
                                                                    RichText::new("ctdozlite")
                                                                        .size(15.0)
                                                                        .color(pal.text_primary)
                                                                        .strong(),
                                                                );
                                                                egui::Frame::NONE
                                                                    .fill(pal.soft_tint(pal.primary))
                                                                    .stroke(Stroke::new(1.0_f32, pal.soft_stroke(pal.primary)))
                                                                    .corner_radius(CornerRadius::same(6))
                                                                    .inner_margin(Margin::symmetric(7, 2))
                                                                    .show(ui, |ui| {
                                                                        ui.label(
                                                                            RichText::new(format!("v{cur_ver}"))
                                                                                .size(11.5)
                                                                                .color(pal.primary_hover)
                                                                                .strong(),
                                                                        );
                                                                    });
                                                            });
                                                            ui.add_space(2.0);
                                                            let sub_txt = if self.update_checking {
                                                                "Đang kiểm tra bản cập nhật mới…".to_string()
                                                            } else if let Some(ref info) = info_opt {
                                                                if info.has_update {
                                                                    let mb = (info.asset_size as f64) / (1024.0 * 1024.0);
                                                                    if mb > 0.1 {
                                                                        format!(
                                                                            "Đã có bản cập nhật mới v{} ({mb:.1} MB)",
                                                                            info.latest_version
                                                                        )
                                                                    } else {
                                                                        format!(
                                                                            "Đã có bản cập nhật mới v{}",
                                                                            info.latest_version
                                                                        )
                                                                    }
                                                                } else {
                                                                    "Bạn đang sử dụng phiên bản mới nhất".to_string()
                                                                }
                                                            } else {
                                                                "Tự động kiểm tra và nhận bản cập nhật mới".to_string()
                                                            };
                                                            let sub_col = if has_update {
                                                                pal.accent_online
                                                            } else {
                                                                pal.text_secondary
                                                            };
                                                            ui.label(
                                                                RichText::new(sub_txt)
                                                                    .size(12.2)
                                                                    .color(sub_col),
                                                            );
                                                        });

                                                        ui.with_layout(
                                                            Layout::right_to_left(Align::Center),
                                                            |ui| {
                                                                if let Some(ref info) = info_opt {
                                                                    if info.has_update {
                                                                        if let (Some(dl_url), Some(asset_name)) = (
                                                                            info.download_url.clone(),
                                                                            info.asset_name.clone(),
                                                                        ) {
                                                                            let upd_lbl = if self.update_downloading {
                                                                                "Đang cập nhật…".to_string()
                                                                            } else {
                                                                                format!("Cập nhật v{}", info.latest_version)
                                                                            };
                                                                            let upd_btn = egui::Button::new(
                                                                                RichText::new(upd_lbl)
                                                                                    .size(12.5)
                                                                                    .color(pal.primary_fg)
                                                                                    .strong(),
                                                                            )
                                                                            .fill(pal.accent_online)
                                                                            .stroke(Stroke::NONE)
                                                                            .corner_radius(CornerRadius::same(8))
                                                                            .min_size(Vec2::new(132.0, 30.0));
                                                                            if ui
                                                                                .add_enabled(!self.update_downloading, upd_btn)
                                                                                .on_hover_cursor(CursorIcon::PointingHand)
                                                                                .clicked()
                                                                            {
                                                                                self.update_downloading = true;
                                                                                self.update_progress = Some((0, info.asset_size));
                                                                                if let Some(tx) = WORKER_TX.get() {
                                                                                    let _ = tx.send(
                                                                                        WorkerCmd::DownloadAndApplyUpdate {
                                                                                            download_url: dl_url,
                                                                                            asset_name,
                                                                                            target_version: info.latest_version.clone(),
                                                                                            expected_sha256: info.expected_sha256.clone(),
                                                                                        },
                                                                                    );
                                                                                }
                                                                            }
                                                                            return;
                                                                        }
                                                                    }
                                                                }

                                                                let chk_lbl = if self.update_checking {
                                                                    "Đang kiểm tra…".to_string()
                                                                } else {
                                                                    format!("{} Kiểm tra cập nhật", lucide::REFRESH)
                                                                };
                                                                let chk_btn = egui::Button::new(
                                                                    RichText::new(chk_lbl)
                                                                        .size(12.5)
                                                                        .color(pal.text_primary),
                                                                )
                                                                .fill(settings_btn_fill_secondary(pal))
                                                                .stroke(Stroke::new(1.0_f32, pal.border))
                                                                .corner_radius(CornerRadius::same(8))
                                                                .min_size(Vec2::new(146.0, 30.0));
                                                                if ui
                                                                    .add_enabled(
                                                                        !self.update_checking && !self.update_downloading,
                                                                        chk_btn,
                                                                    )
                                                                    .on_hover_cursor(CursorIcon::PointingHand)
                                                                    .clicked()
                                                                {
                                                                    self.update_checking = true;
                                                                    self.update_status.clear();
                                                                    if let Some(tx) = WORKER_TX.get() {
                                                                        let _ = tx.send(WorkerCmd::CheckForUpdates {
                                                                            silent: false,
                                                                        });
                                                                    }
                                                                }
                                                            },
                                                        );
                                                    });

                                                    if self.update_downloading {
                                                        ui.add_space(12.0);
                                                        let (dl_bytes, tot_bytes) = self.update_progress.unwrap_or((0, 0));
                                                        let frac = if tot_bytes > 0 {
                                                            (dl_bytes as f32 / tot_bytes as f32).clamp(0.0, 1.0)
                                                        } else {
                                                            0.35
                                                        };
                                                        let dl_mb = dl_bytes as f64 / (1024.0 * 1024.0);
                                                        let tot_mb = tot_bytes as f64 / (1024.0 * 1024.0);
                                                        let p_txt = if tot_bytes > 0 {
                                                            format!(
                                                                "Đang tải gói cập nhật: {dl_mb:.1} / {tot_mb:.1} MB ({:.0}%)",
                                                                frac * 100.0
                                                            )
                                                        } else {
                                                            format!("Đang tải gói cập nhật: {dl_mb:.1} MB…")
                                                        };
                                                        render_labeled_progress_bar(ui, frac, &p_txt, pal);
                                                        ui.add_space(4.0);
                                                        ui.label(
                                                            RichText::new("Ứng dụng sẽ tự động cập nhật và khởi động lại sau khi tải xong.")
                                                                .size(11.5)
                                                                .color(pal.text_muted),
                                                        );
                                                    } else if self.update_status.starts_with("Lỗi")
                                                        || self.update_status.starts_with("⚠️")
                                                    {
                                                        ui.add_space(10.0);
                                                        ui.label(
                                                            RichText::new(&self.update_status)
                                                                .size(12.0)
                                                                .color(pal.danger),
                                                        );
                                                    }

                                                    if let Some(ref info) = info_opt {
                                                        let bullets = extract_concise_changelog(&info.release_notes);
                                                        if !bullets.is_empty() {
                                                            ui.add_space(12.0);
                                                            egui::Frame::NONE
                                                                .fill(pal.bg_input)
                                                                .stroke(Stroke::new(1.0_f32, pal.border))
                                                                .corner_radius(CornerRadius::same(8))
                                                                .inner_margin(Margin::symmetric(12, 10))
                                                                .show(ui, |ui| {
                                                                    ui.set_min_width((card_w - 24.0).max(160.0));
                                                                    ui.set_max_width((card_w - 24.0).max(160.0));
                                                                    let hdr = format!(
                                                                        "Thông tin bản cập nhật v{}:",
                                                                        info.latest_version
                                                                    );
                                                                    ui.label(
                                                                        RichText::new(hdr)
                                                                            .size(12.2)
                                                                            .color(pal.text_primary)
                                                                            .strong(),
                                                                    );
                                                                    ui.add_space(4.0);
                                                                    for b in bullets.iter().take(16) {
                                                                        if let Some(e) = render_markdown_bullet_line(
                                                                            ui,
                                                                            b,
                                                                            11.8,
                                                                            pal.primary_hover,
                                                                            pal.text_secondary,
                                                                            pal,
                                                                        ) {
                                                                            self.show_toast(format!("Lỗi: {e}"));
                                                                        }
                                                                        ui.add_space(3.0);
                                                                    }
                                                                });
                                                        }

                                                        ui.add_space(10.0);
                                                        ui.horizontal(|ui| {
                                                            if !info.published_at.is_empty() {
                                                                ui.label(
                                                                    RichText::new(format!("Phát hành: {}", info.published_at))
                                                                        .size(11.5)
                                                                        .color(pal.text_muted),
                                                                );
                                                            }
                                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                                let link_resp = ui.add(
                                                                    egui::Label::new(
                                                                        RichText::new(format!(
                                                                            "Chi tiết bản phát hành {}",
                                                                            lucide::EXTERNAL_LINK
                                                                        ))
                                                                        .size(11.5)
                                                                        .color(pal.primary_hover),
                                                                    )
                                                                    .sense(Sense::click()),
                                                                );
                                                                if link_resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                                                    if let Err(e) = open_external_url(&info.html_url) {
                                                                        self.show_toast(format!("Lỗi: {e}"));
                                                                    }
                                                                }
                                                            });
                                                        });
                                                    }
                                                });
                                            ui.add_space(16.0);

                                            settings_section_header(
                                                ui,
                                                inner_w,
                                                "Kênh cập nhật",
                                                None,
                                                None,
                                                pal,
                                            );
                                            settings_card_frame(pal).show(ui, |ui| {
                                                ui.set_min_width(card_w);
                                                ui.set_max_width(card_w);
                                                if settings_toggle_row(
                                                    ui,
                                                    card_w,
                                                    "Nhận bản cập nhật thử nghiệm",
                                                    Some("Bao gồm các bản dựng thử nghiệm trước khi phát hành chính thức"),
                                                    &mut self.settings.receive_beta_updates,
                                                    pal,
                                                )
                                                .changed()
                                                {
                                                    worker::set_receive_beta_updates(
                                                        self.settings.receive_beta_updates,
                                                    );
                                                    self.settings.save();
                                                    self.update_info = None;
                                                    self.update_status.clear();
                                                    self.update_checking = WORKER_TX.get().is_some_and(|tx| {
                                                        tx.send(WorkerCmd::CheckForUpdates { silent: true })
                                                            .is_ok()
                                                    });
                                                }
                                            });
                                        }
                                                    }
                                                });
                                            });
                                    });
                            });
                        });
                });
            });

        if let Some(next_lang) = language_changed_to {
            self.show_toast(next_lang.pick(
                "Đã chuyển ngôn ngữ hiển thị sang Tiếng Việt",
                "Display language switched to English",
            ));
        }
        if do_logout {
            self.settings_modal_open = false;
            self.logout_confirm_open = true;
        }
        if lock_now_requested
            && self.app_lock_config.enabled
            && (self.is_logged_in || crate::account_manager::has_any_saved_credentials())
        {
            self.settings_modal_open = false;
            self.lock_now(ctx);
        }
        if let Some(target) = switch_to_uin {
            self.settings_modal_open = false;
            self.switch_to_saved_account(target);
        }
        if add_new_account {
            self.settings_modal_open = false;
            self.begin_add_account();
        }
        if theme_switched {
            self.theme_dirty = true;
            self.settings.save();
            let msg = if self.settings.theme_mode == "system" {
                lang.pick(
                    "Đã chuyển sang giao diện theo hệ thống",
                    "Theme switched to follow the system",
                )
            } else if self.dark_mode {
                lang.pick("Đã chuyển sang giao diện Tối", "Switched to Dark theme")
            } else {
                lang.pick("Đã chuyển sang giao diện Sáng", "Switched to Light theme")
            };
            self.show_toast(msg);
        }
        if trigger_sync {
            self.trigger_group_cloud_sync(ctx);
        }
        if trigger_phone_sync {
            self.trigger_phone_sync(ctx);
        }
        if trigger_resend_phone_sync {
            self.trigger_resend_phone_sync(ctx);
        }
        if apply_proxy_now {
            let proxy_url = self.settings.proxy_url.trim().to_string();
            if let Some(tx) = WORKER_TX.get() {
                let _ = tx.send(WorkerCmd::SetProxy { proxy_url });
            }
        }
        if clear_proxy_now {
            self.settings.proxy_url.clear();
            self.settings.save();
            if let Some(tx) = WORKER_TX.get() {
                let _ = tx.send(WorkerCmd::SetProxy {
                    proxy_url: String::new(),
                });
            }
        }
        if spawn_multi_zalo {
            let profile = self.settings.multi_profile_name.trim().to_string();
            if profile.is_empty() {
                self.show_toast("⚠️ Vui lòng nhập tên Profile (ví dụ: acc2)");
            } else if let Ok(exe) = std::env::current_exe() {
                let mut cmd = std::process::Command::new(exe);
                cmd.arg("--gui").arg("--profile").arg(&profile);
                if !self.settings.proxy_url.trim().is_empty() {
                    cmd.arg("--proxy").arg(self.settings.proxy_url.trim());
                }
                match cmd.spawn() {
                    Ok(_) => {
                        self.settings.save();
                        self.show_toast(format!("🚀 Đã mở cửa sổ Zalo mới (Profile: {profile})"));
                    }
                    Err(e) => {
                        self.show_toast(format!("⚠️ Không mở được cửa sổ mới: {e}"));
                    }
                }
            }
        }
        if pick_dl_dir && !self.settings_pick_in_flight {
            self.settings_pick_in_flight = true;
            let tx = GuiTx::new(self.event_tx.clone(), ctx.clone());
            let uin = self.user_uin.clone();
            let epoch = crate::account_manager::account_epoch();
            std::thread::spawn(move || {
                let pick = pick_native_folder_dialog_result("Chọn thư mục lưu file tải về");
                let _ = tx.send(GuiEvent::SettingsPathPicked {
                    uin,
                    epoch,
                    purpose: PickPurpose::DownloadDir,
                    pick,
                });
            });
        }
        if open_dl_dir {
            match crate::storage_manager::ensure_user_download_dir(&self.settings.download_dir)
                .and_then(|dir| crate::storage_manager::try_open_in_file_manager(&dir))
            {
                Ok(()) => {}
                Err(e) => self.show_toast(e),
            }
        }
        if pick_storage_root && !self.settings_pick_in_flight {
            self.settings_pick_in_flight = true;
            let tx = GuiTx::new(self.event_tx.clone(), ctx.clone());
            let uin = self.user_uin.clone();
            let epoch = crate::account_manager::account_epoch();
            std::thread::spawn(move || {
                let pick = pick_native_folder_dialog_result("Chọn vị trí lưu trữ dữ liệu Zalo (Media & Bộ nhớ đệm)");
                let _ = tx.send(GuiEvent::SettingsPathPicked {
                    uin,
                    epoch,
                    purpose: PickPurpose::StorageRoot,
                    pick,
                });
            });
        }
        if clear_cache_now {
            let freed = crate::storage_manager::clear_all_caches();
            crate::storage_manager::trigger_scan();
            self.show_toast(format!(
                "🗑 Đã dọn bộ nhớ đệm (giải phóng {})",
                crate::storage_manager::format_bytes(freed)
            ));
        }
        if let Some(dir) = open_storage_dir {
            crate::storage_manager::open_in_file_manager(&dir);
        }

        if pick_migrate_file && !self.settings_pick_in_flight {
            self.settings_pick_in_flight = true;
            let tx = GuiTx::new(self.event_tx.clone(), ctx.clone());
            let uin = self.user_uin.clone();
            let epoch = crate::account_manager::account_epoch();
            std::thread::spawn(move || {
                let pick = match super::attachments::pick_single_file() {
                    Some(p) => FolderPick::Picked(p),
                    None => FolderPick::Cancelled,
                };
                let _ = tx.send(GuiEvent::SettingsPathPicked {
                    uin,
                    epoch,
                    purpose: PickPurpose::MigrateFile,
                    pick,
                });
            });
        }

        if pick_migrate_dir && !self.settings_pick_in_flight {
            self.settings_pick_in_flight = true;
            let tx = GuiTx::new(self.event_tx.clone(), ctx.clone());
            let uin = self.user_uin.clone();
            let epoch = crate::account_manager::account_epoch();
            std::thread::spawn(move || {
                let pick = pick_native_folder_dialog_result("Chọn thư mục dữ liệu Zalo để nhập");
                let _ = tx.send(GuiEvent::SettingsPathPicked {
                    uin,
                    epoch,
                    purpose: PickPurpose::MigrateDir,
                    pick,
                });
            });
        }
        if export_theme_tpl {
            match ThemePalette::export_template("theme.json") {
                Ok(_) => self.show_toast("Đã xuất mẫu theme.json tại thư mục ứng dụng"),
                Err(e) => self.show_toast(format!("Lỗi xuất theme.json: {e}")),
            }
        }
        if reload_theme_json {
            self.theme_dirty = true;
            self.show_toast("Đã áp dụng lại bảng màu từ theme.json");
        }
        if export_sticker_tpl {
            match export_custom_stickers_template("custom_stickers.json") {
                Ok(_) => self.show_toast("Đã xuất mẫu custom_stickers.json tại thư mục ứng dụng"),
                Err(e) => self.show_toast(format!("Lỗi xuất custom_stickers.json: {e}")),
            }
        }
        if reload_sticker_json {
            let n = self.reload_custom_sticker_packs();
            self.show_toast(format!(
                "Đã nạp {n} bộ Sticker Pack tùy chỉnh từ custom_stickers.json"
            ));
        }
        if export_autoreply_tpl {
            let mut rules = crate::api_mcp::load_autoreply_rules();
            if rules.is_empty() {
                rules.push(crate::api_mcp::AutoReplyRule {
                    id: "default_busy".into(),
                    keyword: "/busy".into(),
                    match_mode: "contains".into(),
                    reply_text: "Hiện mình đang bận, mình sẽ phản hồi sớm nhé!".into(),
                    enabled: false,
                    scope: "direct".into(),
                });
            }
            let _ = crate::api_mcp::save_autoreply_rules(&rules);
            self.show_toast("Đã lưu cấu hình mẫu autoreply_rules.json");
        }

        if !open {
            self.settings_modal_open = false;
            self.settings.save();
        }
        if !self.settings_modal_open || self.settings_tab != SettingsTab::Privacy {
            self.app_lock_ui.reset_settings_drafts();
        }
    }

    pub(super) fn render_hidden_pin_modal(&mut self, ctx: &egui::Context, pal: &ThemePalette) {
        let Some(mut st) = self.hidden_pin_modal.take() else {
            return;
        };
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            return;
        }

        let mut close = false;
        let screen = ctx.content_rect();
        egui::Area::new(Id::new("hidden_pin_modal_scrim"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter().rect_filled(
                    rect,
                    CornerRadius::ZERO,
                    Color32::from_black_alpha(if pal.is_dark { 170 } else { 110 }),
                );
                if resp.clicked() {
                    close = true;
                }
            });

        let sanitize_pin4 = |buf: &mut String| {
            buf.retain(|c| c.is_ascii_digit());
            if buf.len() > 4 {
                buf.truncate(4);
            }
        };

        let title = match &st.action {
            HiddenPinAction::Setup => "Thiết lập mã PIN ẩn trò chuyện",
            HiddenPinAction::Change => "Đổi mã PIN ẩn trò chuyện",
            HiddenPinAction::Disable => "Tắt mã PIN ẩn trò chuyện",
            HiddenPinAction::ResetAll => "Quên mã PIN ẩn trò chuyện?",
            HiddenPinAction::UnlockThread { .. } => "Mở khoá cuộc trò chuyện ẩn",
            HiddenPinAction::UnhideThread { .. } => "Bỏ ẩn cuộc trò chuyện",
        };

        let mw = (screen.width() - 32.0).clamp(260.0, 360.0);
        egui::Window::new("hidden_pin_modal_win")
            .id(Id::new("hidden_pin_modal_win"))
            .order(egui::Order::Foreground)
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size(Vec2::new(mw, 0.0))
            .frame(
                egui::Frame::NONE
                    .fill(pal.bg_elevated)
                    .stroke(Stroke::new(1.2_f32, pal.border))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::same(18)),
            )
            .show(ctx, |ui| {
                let iw = (mw - 36.0).max(200.0);
                ui.set_min_width(iw);
                ui.set_max_width(iw);

                ui.horizontal(|ui| {
                    ui.label(RichText::new(title).size(15.0).color(pal.text_primary).strong());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let (cr, c_resp) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
                        if c_resp.hovered() {
                            ui.painter().rect_filled(cr, CornerRadius::same(6), pal.bg_hover);
                        }
                        draw_lucide_icon(ui.painter(), cr.center(), lucide::X, 14.0, pal.text_secondary);
                        if c_resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                            close = true;
                        }
                    });
                });
                ui.add_space(6.0);

                let subtitle = match &st.action {
                    HiddenPinAction::Setup => {
                        "Nhập mã PIN gồm 4 chữ số để khoá riêng các cuộc trò chuyện đã ẩn."
                    }
                    HiddenPinAction::Change => {
                        "Xác nhận mã PIN hiện tại rồi nhập mã PIN 4 chữ số mới."
                    }
                    HiddenPinAction::Disable => {
                        "Nhập mã PIN hiện tại để tắt bảo vệ mã PIN cho các cuộc trò chuyện ẩn."
                    }
                    HiddenPinAction::ResetAll => {
                        "Thao tác này sẽ xoá mã PIN hiện tại và bỏ ẩn toàn bộ các cuộc trò chuyện đang ẩn trên thiết bị. Lịch sử tin nhắn vẫn được giữ nguyên."
                    }
                    HiddenPinAction::UnlockThread { .. } => {
                        "Nhập mã PIN 4 số để xem nội dung cuộc trò chuyện này."
                    }
                    HiddenPinAction::UnhideThread { .. } => {
                        "Nhập mã PIN 4 số để xác nhận bỏ ẩn cuộc trò chuyện này."
                    }
                };
                ui.label(RichText::new(subtitle).size(12.2).color(pal.text_secondary));
                ui.add_space(10.0);

                let mut enter_pressed = false;
                let need_current = matches!(
                    st.action,
                    HiddenPinAction::Change
                        | HiddenPinAction::Disable
                        | HiddenPinAction::UnlockThread { .. }
                        | HiddenPinAction::UnhideThread { .. }
                );
                let need_new = matches!(st.action, HiddenPinAction::Setup | HiddenPinAction::Change);

                if need_current {
                    let cur_lbl = match st.action {
                        HiddenPinAction::UnlockThread { .. } | HiddenPinAction::UnhideThread { .. } => {
                            "Mã PIN (4 chữ số)"
                        }
                        _ => "Mã PIN hiện tại",
                    };
                    ui.label(RichText::new(cur_lbl).size(12.0).color(pal.text_primary));
                    let resp = ui.add_sized(
                        [iw, 30.0],
                        egui::TextEdit::singleline(&mut st.current_pin)
                            .password(true)
                            .vertical_align(Align::Center)
                            .hint_text("••••"),
                    );
                    if st.focus_pending {
                        resp.request_focus();
                        st.focus_pending = false;
                    }
                    if resp.changed() {
                        sanitize_pin4(&mut st.current_pin);
                        st.error = None;
                    }
                    if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                        enter_pressed = true;
                    }
                    ui.add_space(8.0);
                }

                if need_new {
                    ui.label(RichText::new("Mã PIN mới (4 chữ số)").size(12.0).color(pal.text_primary));
                    let resp_new = ui.add_sized(
                        [iw, 30.0],
                        egui::TextEdit::singleline(&mut st.new_pin)
                            .password(true)
                            .vertical_align(Align::Center)
                            .hint_text("••••"),
                    );
                    if st.focus_pending {
                        resp_new.request_focus();
                        st.focus_pending = false;
                    }
                    if resp_new.changed() {
                        sanitize_pin4(&mut st.new_pin);
                        st.error = None;
                    }
                    ui.add_space(8.0);

                    ui.label(RichText::new("Xác nhận mã PIN").size(12.0).color(pal.text_primary));
                    let resp_cfm = ui.add_sized(
                        [iw, 30.0],
                        egui::TextEdit::singleline(&mut st.confirm_pin)
                            .password(true)
                            .vertical_align(Align::Center)
                            .hint_text("••••"),
                    );
                    if resp_cfm.changed() {
                        sanitize_pin4(&mut st.confirm_pin);
                        st.error = None;
                    }
                    if resp_cfm.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                        enter_pressed = true;
                    }
                    ui.add_space(8.0);
                }

                if let Some(ref err) = st.error {
                    ui.label(RichText::new(err).size(12.0).color(pal.danger_text));
                    ui.add_space(6.0);
                }

                let mut submit = enter_pressed;
                ui.horizontal(|ui| {
                    let confirm_btn = match st.action {
                        HiddenPinAction::Setup => settings_btn_primary(ui, "Lưu mã PIN", pal),
                        HiddenPinAction::Change => settings_btn_primary(ui, "Đổi mã PIN", pal),
                        HiddenPinAction::Disable => settings_btn_danger(ui, "Tắt mã PIN", pal),
                        HiddenPinAction::ResetAll => {
                            settings_btn_danger(ui, "Xoá PIN & bỏ ẩn tất cả", pal)
                        }
                        HiddenPinAction::UnlockThread { .. } => settings_btn_primary(ui, "Mở khoá", pal),
                        HiddenPinAction::UnhideThread { .. } => settings_btn_primary(ui, "Bỏ ẩn", pal),
                    };
                    if confirm_btn.clicked() {
                        submit = true;
                    }
                    if settings_btn_secondary(ui, "Huỷ", pal).clicked() {
                        close = true;
                    }
                    if matches!(
                        st.action,
                        HiddenPinAction::UnlockThread { .. } | HiddenPinAction::UnhideThread { .. }
                    ) {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Label::new(
                                        RichText::new("Quên mã PIN?").size(11.8).color(pal.link_text),
                                    )
                                    .sense(Sense::click()),
                                )
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                st.action = HiddenPinAction::ResetAll;
                                st.current_pin.clear();
                                st.error = None;
                            }
                        });
                    }
                });

                if submit && !close {
                    match st.action.clone() {
                        HiddenPinAction::Setup => {
                            if let Err(msg) = crate::app_lock::validate_passcode(
                                crate::app_lock::PasscodeMode::Pin4,
                                &st.new_pin,
                            ) {
                                st.error = Some(msg.to_string());
                            } else if st.new_pin != st.confirm_pin {
                                st.error = Some("Mã PIN xác nhận không khớp".to_string());
                            } else {
                                match crate::app_lock::create_hidden_pin_digest(&st.new_pin) {
                                    Ok((salt, hash)) => {
                                        self.settings.hidden_chat_pin_enabled = true;
                                        self.settings.hidden_chat_pin_salt = salt;
                                        self.settings.hidden_chat_pin_hash = hash;
                                        self.unlocked_hidden_threads.clear();
                                        self.hidden_pin_search_cache = (String::new(), false);
                                        self.thread_list_cache = None;
                                        self.settings.save();
                                        self.show_toast("🔒 Đã bật mã PIN bảo vệ cuộc trò chuyện ẩn");
                                        close = true;
                                    }
                                    Err(e) => st.error = Some(e.to_string()),
                                }
                            }
                        }
                        HiddenPinAction::Change => {
                            if !crate::app_lock::verify_hidden_pin_digest(
                                &st.current_pin,
                                &self.settings.hidden_chat_pin_salt,
                                &self.settings.hidden_chat_pin_hash,
                            ) {
                                st.error = Some("Mã PIN hiện tại không đúng".to_string());
                            } else if let Err(msg) = crate::app_lock::validate_passcode(
                                crate::app_lock::PasscodeMode::Pin4,
                                &st.new_pin,
                            ) {
                                st.error = Some(msg.to_string());
                            } else if st.new_pin != st.confirm_pin {
                                st.error = Some("Mã PIN mới xác nhận không khớp".to_string());
                            } else {
                                match crate::app_lock::create_hidden_pin_digest(&st.new_pin) {
                                    Ok((salt, hash)) => {
                                        self.settings.hidden_chat_pin_enabled = true;
                                        self.settings.hidden_chat_pin_salt = salt;
                                        self.settings.hidden_chat_pin_hash = hash;
                                        self.unlocked_hidden_threads.clear();
                                        self.hidden_pin_search_cache = (String::new(), false);
                                        self.thread_list_cache = None;
                                        self.settings.save();
                                        self.show_toast("✅ Đã đổi mã PIN ẩn trò chuyện");
                                        close = true;
                                    }
                                    Err(e) => st.error = Some(e.to_string()),
                                }
                            }
                        }
                        HiddenPinAction::Disable => {
                            if !crate::app_lock::verify_hidden_pin_digest(
                                &st.current_pin,
                                &self.settings.hidden_chat_pin_salt,
                                &self.settings.hidden_chat_pin_hash,
                            ) {
                                st.error = Some("Mã PIN hiện tại không đúng".to_string());
                            } else {
                                self.settings.hidden_chat_pin_enabled = false;
                                self.settings.hidden_chat_pin_salt.clear();
                                self.settings.hidden_chat_pin_hash.clear();
                                self.unlocked_hidden_threads.clear();
                                self.hidden_pin_search_cache = (String::new(), false);
                                self.thread_list_cache = None;
                                self.settings.save();
                                self.show_toast("Đã tắt mã PIN bảo vệ trò chuyện ẩn");
                                close = true;
                            }
                        }
                        HiddenPinAction::ResetAll => {
                            let hidden_ids: Vec<(String, bool)> = self
                                .threads
                                .iter()
                                .filter(|t| self.is_thread_hidden(&t.id, t.presentation.hidden))
                                .map(|t| (t.id.clone(), t.is_group))
                                .collect();
                            self.settings.hidden_chat_pin_enabled = false;
                            self.settings.hidden_chat_pin_salt.clear();
                            self.settings.hidden_chat_pin_hash.clear();
                            self.settings.hidden_threads.clear();
                            self.unlocked_hidden_threads.clear();
                            self.hidden_pin_search_cache = (String::new(), false);
                            for t in &mut self.threads {
                                t.presentation.hidden = false;
                            }
                            self.thread_list_cache = None;
                            self.settings.save();
                            self.persist_threads_async();
                            if let Some(tx) = WORKER_TX.get() {
                                for (tid, is_group) in hidden_ids {
                                    let _ = tx.send(WorkerCmd::HideThread {
                                        thread_id: tid,
                                        is_group,
                                        hide: false,
                                    });
                                }
                            }
                            self.show_toast("Đã xoá mã PIN và bỏ ẩn tất cả cuộc trò chuyện");
                            close = true;
                        }
                        HiddenPinAction::UnlockThread {
                            idx,
                            thread_id,
                            is_group,
                        } => {
                            if !crate::app_lock::verify_hidden_pin_digest(
                                &st.current_pin,
                                &self.settings.hidden_chat_pin_salt,
                                &self.settings.hidden_chat_pin_hash,
                            ) {
                                st.error = Some("Mã PIN không đúng".to_string());
                            } else {
                                self.unlocked_hidden_threads.insert(thread_id.clone());
                                let resolved_idx = self
                                    .threads
                                    .iter()
                                    .position(|t| t.id == thread_id)
                                    .unwrap_or(idx);
                                let opened = self.selected_thread_index == resolved_idx
                                    || self.switch_thread_with_draft(resolved_idx);
                                if opened {
                                    self.user_engaged_active_thread = true;
                                    self.mark_thread_read_and_persist(resolved_idx, ctx, true);
                                    if let Some(t) = self.threads.get_mut(resolved_idx) {
                                        if (is_group || t.name.contains("Cloud của tôi"))
                                            && t.messages.is_empty()
                                        {
                                            if let Some(tx) = WORKER_TX.get() {
                                                let _ = tx.send(WorkerCmd::LoadGroupHistory {
                                                    group_id: thread_id,
                                                    is_group,
                                                    have: 0,
                                                    user_initiated: false,
                                                });
                                            }
                                        }
                                    }
                                }
                                self.thread_list_cache = None;
                                close = true;
                            }
                        }
                        HiddenPinAction::UnhideThread {
                            thread_id,
                            is_group,
                        } => {
                            if !crate::app_lock::verify_hidden_pin_digest(
                                &st.current_pin,
                                &self.settings.hidden_chat_pin_salt,
                                &self.settings.hidden_chat_pin_hash,
                            ) {
                                st.error = Some("Mã PIN không đúng".to_string());
                            } else {
                                self.apply_hide_thread(thread_id, is_group, false);
                                close = true;
                            }
                        }
                    }
                }
            });

        if !close {
            self.hidden_pin_modal = Some(st);
        }
    }

    pub(super) fn render_update_notification_modal(
        &mut self,
        ctx: &egui::Context,
        pal: &ThemePalette,
    ) {
        if !self.update_modal_open {
            return;
        }
        let Some(info) = self.update_info.clone().filter(|u| u.has_update) else {
            self.update_modal_open = false;
            return;
        };
        if ctx.input(|i| i.key_pressed(Key::Escape)) && !self.update_downloading {
            self.update_modal_open = false;
            return;
        }

        let mut open = true;
        let mut trigger_download = false;
        let mut skip_this_version = false;
        let mut remind_later = false;

        let screen = ctx.content_rect();
        egui::Area::new(Id::new("update_modal_backdrop"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (r, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter().rect_filled(
                    r,
                    CornerRadius::ZERO,
                    Color32::from_rgba_unmultiplied(0, 0, 0, if pal.is_dark { 155 } else { 95 }),
                );
                if resp.clicked() && !self.update_downloading {
                    open = false;
                }
            });

        let card_w = (screen.width() - 32.0).max(280.0).min(600.0);
        let compact_card = card_w < 520.0;
        let pad_x: i8 = if compact_card { 16 } else { 22 };
        let pad_y: i8 = if compact_card { 14 } else { 18 };
        egui::Area::new(Id::new("update_modal_card"))
            .order(egui::Order::Tooltip)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(pal.bg_elevated)
                    .corner_radius(CornerRadius::same(14))
                    .stroke(Stroke::new(1.2_f32, pal.border))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 12],
                        blur: 32,
                        spread: 0,
                        color: Color32::from_rgba_unmultiplied(0, 0, 0, 130),
                    })
                    .inner_margin(Margin::symmetric(pad_x, pad_y))
                    .show(ui, |ui| {
                        let inner_w = card_w - (pad_x as f32) * 2.0;
                        ui.set_width(inner_w);

                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!(
                                    "{}  Có bản cập nhật mới từ GitHub Releases",
                                    lucide::SPARKLES
                                ))
                                .size(15.5)
                                .color(pal.text_primary)
                                .strong(),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let (x_r, x_resp) =
                                    ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
                                if x_resp.hovered() {
                                    ui.painter().rect_filled(
                                        x_r,
                                        CornerRadius::same(6),
                                        pal.bg_hover,
                                    );
                                }
                                draw_lucide_icon(
                                    ui.painter(),
                                    x_r.center(),
                                    lucide::X,
                                    15.0,
                                    if x_resp.hovered() {
                                        pal.text_primary
                                    } else {
                                        pal.text_secondary
                                    },
                                );
                                if x_resp
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .on_hover_text("Đóng (Esc)")
                                    .clicked()
                                    && !self.update_downloading
                                {
                                    open = false;
                                }
                            });
                        });

                        ui.add_space(8.0);
                        ui.separator();
                        ui.add_space(10.0);

                        // 2. App Logo + Release Title + Version Transition Pill + Metadata
                        ui.horizontal(|ui| {
                            let (icon_r, _) =
                                ui.allocate_exact_size(Vec2::splat(46.0), Sense::hover());
                            if let Some(ref logo) = self.app_logo_texture {
                                ui.painter().image(
                                    logo.id(),
                                    icon_r,
                                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                    Color32::WHITE,
                                );
                            } else {
                                ui.painter().rect_filled(
                                    icon_r,
                                    CornerRadius::same(11),
                                    pal.primary.linear_multiply(0.20),
                                );
                            }
                            ui.add_space(8.0);
                            ui.vertical(|ui| {
                                ui.set_max_width((inner_w - 62.0).max(200.0));
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&info.release_title)
                                            .size(14.2)
                                            .color(pal.text_primary)
                                            .strong(),
                                    )
                                    .wrap(),
                                );
                                ui.add_space(5.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    egui::Frame::NONE
                                        .fill(pal.primary.linear_multiply(0.18))
                                        .stroke(Stroke::new(
                                            1.0_f32,
                                            pal.primary.linear_multiply(0.45),
                                        ))
                                        .corner_radius(CornerRadius::same(6))
                                        .inner_margin(Margin::symmetric(8, 2))
                                        .show(ui, |ui| {
                                            ui.label(
                                                RichText::new(format!(
                                                    "v{}  ->  v{}",
                                                    info.current_version, info.latest_version
                                                ))
                                                .size(11.5)
                                                .color(pal.primary_hover)
                                                .strong(),
                                            );
                                        });

                                    let mut meta_parts = Vec::new();
                                    if !info.published_at.is_empty() {
                                        meta_parts.push(format!("Phát hành: {}", info.published_at));
                                    }
                                    if info.asset_size > 0 {
                                        let mb = (info.asset_size as f64) / (1024.0 * 1024.0);
                                        meta_parts.push(format!("Dung lượng: {mb:.1} MB"));
                                    }
                                    if info.expected_sha256.is_some() {
                                        meta_parts.push(format!(
                                            "{} Đã xác thực SHA-256",
                                            lucide::SHIELD_CHECK
                                        ));
                                    } else {
                                        meta_parts.push(
                                            "⚠️ Thiếu mã SHA-256 (không thể tự cập nhật)".to_string(),
                                        );
                                    }
                                    if !meta_parts.is_empty() {
                                        ui.label(
                                            RichText::new(meta_parts.join("  ·  "))
                                                .size(11.5)
                                                .color(pal.text_secondary),
                                        );
                                    }
                                });
                            });
                        });

                        // 3. Scrollable Release Notes Box (padded top & bottom so text is never clipped)
                        let bullets = extract_concise_changelog(&info.release_notes);
                        if !bullets.is_empty() {
                            ui.add_space(12.0);
                            egui::Frame::NONE
                                .fill(pal.bg_input)
                                .stroke(Stroke::new(1.0_f32, pal.border))
                                .corner_radius(CornerRadius::same(10))
                                .inner_margin(Margin::symmetric(14, 12))
                                .show(ui, |ui| {
                                    ui.set_width(inner_w - 28.0);
                                    ui.label(
                                        RichText::new(format!(
                                            "Chi tiết cập nhật & sửa lỗi trong v{} (từ GitHub Releases API):",
                                            info.latest_version
                                        ))
                                        .size(12.2)
                                        .color(pal.text_primary)
                                        .strong(),
                                    );
                                    ui.add_space(8.0);
                                    let notes_max_h = (screen.height() - 340.0).clamp(72.0, 215.0);
                                    egui::ScrollArea::vertical()
                                        .id_salt("update_modal_notes_scroll")
                                        .max_height(notes_max_h)
                                        .auto_shrink([false, false])
                                        .show(ui, |ui| {
                                            ui.add_space(2.0);
                                            for b in bullets.iter().take(20) {
                                                if let Some(e) = render_markdown_bullet_line(
                                                    ui,
                                                    b,
                                                    12.2,
                                                    pal.accent_online,
                                                    pal.text_secondary,
                                                    pal,
                                                ) {
                                                    self.show_toast(format!("⚠️ {e}"));
                                                }
                                                ui.add_space(6.0);
                                            }
                                            ui.add_space(2.0);
                                        });
                                });
                        }

                        if self.update_downloading {
                            ui.add_space(12.0);
                            let (dl_bytes, tot_bytes) = self.update_progress.unwrap_or((0, 0));
                            let frac = if tot_bytes > 0 {
                                (dl_bytes as f32 / tot_bytes as f32).clamp(0.0, 1.0)
                            } else {
                                0.35
                            };
                            let dl_mb = dl_bytes as f64 / (1024.0 * 1024.0);
                            let tot_mb = tot_bytes as f64 / (1024.0 * 1024.0);
                            let p_txt = if tot_bytes > 0 {
                                format!(
                                    "Đang tải bản cập nhật: {dl_mb:.1} / {tot_mb:.1} MB ({:.0}%)",
                                    frac * 100.0
                                )
                            } else {
                                format!("Đang tải bản cập nhật: {dl_mb:.1} MB…")
                            };
                            render_labeled_progress_bar(ui, frac, &p_txt, pal);
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(
                                    "Ứng dụng sẽ tự động xác thực SHA-256 và khởi động lại ngay khi tải xong.",
                                )
                                .size(11.2)
                                .color(pal.text_muted),
                            );
                        } else if self.update_status.starts_with("Lỗi")
                            || self.update_status.starts_with("⚠️")
                        {
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new(&self.update_status)
                                    .size(12.0)
                                    .color(pal.danger),
                            );
                        }

                        // 4. Bottom Action Bar (Crisp high-contrast emerald primary button)
                        ui.add_space(if compact_card { 10.0 } else { 14.0 });
                        let has_direct_dl =
                            info.download_url.is_some() && info.asset_name.is_some();
                        let upd_btn_lbl = if self.update_downloading {
                            "Đang cập nhật…".to_string()
                        } else {
                            format!("Cập nhật ngay (v{})", info.latest_version)
                        };
                        let gh_btn_lbl = format!("{}  Xem trên GitHub", lucide::GLOBE);
                        let stacked_two_rows = inner_w < 530.0;
                        if stacked_two_rows {
                            let gap = 8.0_f32;
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = gap;
                                if has_direct_dl {
                                    let primary_w = ((inner_w - gap) * 0.56).max(150.0);
                                    let gh_w = (inner_w - gap - primary_w).max(110.0);
                                    let upd_btn = egui::Button::new(
                                        RichText::new(&upd_btn_lbl)
                                            .size(12.4)
                                            .color(Color32::WHITE)
                                            .strong(),
                                    )
                                    .fill(Color32::from_rgb(22, 163, 74))
                                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(34, 197, 94)))
                                    .corner_radius(CornerRadius::same(8))
                                    .min_size(Vec2::new(primary_w, 34.0));
                                    if ui
                                        .add_enabled(!self.update_downloading, upd_btn)
                                        .on_hover_cursor(CursorIcon::PointingHand)
                                        .clicked()
                                    {
                                        trigger_download = true;
                                    }
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(&gh_btn_lbl)
                                                    .size(12.0)
                                                    .color(pal.text_primary),
                                            )
                                            .fill(pal.bg_input)
                                            .stroke(Stroke::new(1.0_f32, pal.border))
                                            .corner_radius(CornerRadius::same(8))
                                            .min_size(Vec2::new(gh_w, 34.0)),
                                        )
                                        .on_hover_cursor(CursorIcon::PointingHand)
                                        .clicked()
                                    {
                                        if let Err(e) = open_external_url(&info.html_url) {
                                            self.show_toast(format!("⚠️ {e}"));
                                        }
                                    }
                                } else if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(&gh_btn_lbl)
                                                .size(12.2)
                                                .color(pal.text_primary),
                                        )
                                        .fill(pal.bg_input)
                                        .stroke(Stroke::new(1.0_f32, pal.border))
                                        .corner_radius(CornerRadius::same(8))
                                        .min_size(Vec2::new(inner_w, 34.0)),
                                    )
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    if let Err(e) = open_external_url(&info.html_url) {
                                        self.show_toast(format!("⚠️ {e}"));
                                    }
                                }
                            });
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = gap;
                                let half_w = ((inner_w - gap) * 0.5).max(96.0);
                                if ui
                                    .add_enabled(
                                        !self.update_downloading,
                                        egui::Button::new(
                                            RichText::new("Bỏ qua bản này")
                                                .size(11.8)
                                                .color(pal.text_secondary),
                                        )
                                        .fill(Color32::TRANSPARENT)
                                        .stroke(Stroke::new(
                                            1.0_f32,
                                            pal.border.linear_multiply(0.6),
                                        ))
                                        .corner_radius(CornerRadius::same(8))
                                        .min_size(Vec2::new(half_w, 32.0)),
                                    )
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    skip_this_version = true;
                                }
                                if ui
                                    .add_enabled(
                                        !self.update_downloading,
                                        egui::Button::new(
                                            RichText::new("Để sau")
                                                .size(12.0)
                                                .color(pal.text_primary),
                                        )
                                        .fill(pal.bg_input)
                                        .stroke(Stroke::new(1.0_f32, pal.border))
                                        .corner_radius(CornerRadius::same(8))
                                        .min_size(Vec2::new(half_w, 32.0)),
                                    )
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    remind_later = true;
                                }
                            });
                        } else {
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                                if has_direct_dl {
                                    let upd_btn = egui::Button::new(
                                        RichText::new(&upd_btn_lbl)
                                            .size(12.8)
                                            .color(Color32::WHITE)
                                            .strong(),
                                    )
                                    .fill(Color32::from_rgb(22, 163, 74))
                                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(34, 197, 94)))
                                    .corner_radius(CornerRadius::same(8))
                                    .min_size(Vec2::new(168.0, 36.0));
                                    if ui
                                        .add_enabled(!self.update_downloading, upd_btn)
                                        .on_hover_cursor(CursorIcon::PointingHand)
                                        .clicked()
                                    {
                                        trigger_download = true;
                                    }
                                }

                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(&gh_btn_lbl)
                                                .size(12.2)
                                                .color(pal.text_primary),
                                        )
                                        .fill(pal.bg_input)
                                        .stroke(Stroke::new(1.0_f32, pal.border))
                                        .corner_radius(CornerRadius::same(8))
                                        .min_size(Vec2::new(134.0, 36.0)),
                                    )
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    if let Err(e) = open_external_url(&info.html_url) {
                                        self.show_toast(format!("⚠️ {e}"));
                                    }
                                }

                                if ui
                                    .add_enabled(
                                        !self.update_downloading,
                                        egui::Button::new(
                                            RichText::new("Bỏ qua bản này")
                                                .size(11.8)
                                                .color(pal.text_secondary),
                                        )
                                        .fill(Color32::TRANSPARENT)
                                        .stroke(Stroke::new(
                                            1.0_f32,
                                            pal.border.linear_multiply(0.5),
                                        ))
                                        .corner_radius(CornerRadius::same(8))
                                        .min_size(Vec2::new(104.0, 36.0)),
                                    )
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    skip_this_version = true;
                                }

                                if ui
                                    .add_enabled(
                                        !self.update_downloading,
                                        egui::Button::new(
                                            RichText::new("Để sau")
                                                .size(12.2)
                                                .color(pal.text_primary),
                                        )
                                        .fill(pal.bg_input)
                                        .stroke(Stroke::new(1.0_f32, pal.border))
                                        .corner_radius(CornerRadius::same(8))
                                        .min_size(Vec2::new(68.0, 36.0)),
                                    )
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    remind_later = true;
                                }
                            });
                        }
                    });
            });
        if trigger_download {
            if let (Some(dl_url), Some(asset_name)) =
                (info.download_url.clone(), info.asset_name.clone())
            {
                self.update_downloading = true;
                self.update_progress = Some((0, info.asset_size));
                if let Some(tx) = WORKER_TX.get() {
                    let _ = tx.send(WorkerCmd::DownloadAndApplyUpdate {
                        download_url: dl_url,
                        asset_name,
                        target_version: info.latest_version.clone(),
                        expected_sha256: info.expected_sha256.clone(),
                    });
                }
            }
        }
        if skip_this_version {
            self.settings.skipped_update_version = info.latest_version;
            self.settings.save();
            self.update_modal_open = false;
            self.update_banner_dismissed = true;
        }
        if remind_later || !open {
            self.update_modal_open = false;
        }
    }

    pub(super) fn render_schedule_modal(&mut self, ctx: &egui::Context, pal: &ThemePalette) {
        if !self.schedule_modal_open {
            self.schedule_draft_seeded = false;
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.schedule_modal_open = false;
            self.schedule_editing_id = None;
            self.schedule_draft_text.clear();
            self.schedule_draft_seeded = false;
            return;
        }
        if !self.schedule_draft_seeded {
            self.schedule_draft_seeded = true;
            if self.schedule_editing_id.is_none()
                && self.schedule_draft_text.trim().is_empty()
                && !self.input_message.trim().is_empty()
            {
                self.schedule_draft_text = self.input_message.clone();
            }
        }

        let mut open = true;
        let cur_thread = self
            .threads
            .get(self.selected_thread_index)
            .map(|t| (t.id.clone(), t.name.clone(), t.is_group));
        let modal_target = resolve_schedule_modal_target(
            self.schedule_editing_id,
            &self.scheduled_items,
            cur_thread.as_ref(),
        );
        let now_ts = crate::login::unix_now() as i64;
        let mut schedule_at: Option<i64> = None;
        let mut action_send_now: Option<crate::scheduler::ScheduledMessage> = None;
        let mut action_cancel: Option<i64> = None;
        let mut action_edit: Option<crate::scheduler::ScheduledMessage> = None;

        let screen = ctx.content_rect();
        let mut backdrop_clicked_pos: Option<Pos2> = None;
        egui::Area::new(Id::new("schedule_modal_backdrop"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (r, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter().rect_filled(
                    r,
                    CornerRadius::ZERO,
                    Color32::from_rgba_unmultiplied(0, 0, 0, if pal.is_dark { 155 } else { 95 }),
                );
                if resp.clicked() {
                    backdrop_clicked_pos = resp.interact_pointer_pos();
                }
            });

        let card_w = (screen.width() - 48.0).clamp(380.0, 520.0);
        let card_area = egui::Area::new(Id::new("schedule_modal_card"))
            .order(egui::Order::Tooltip)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(pal.bg_elevated)
                    .corner_radius(CornerRadius::same(14))
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 8],
                        blur: 24,
                        spread: 0,
                        color: Color32::from_black_alpha(if pal.is_dark { 120 } else { 40 }),
                    })
                    .inner_margin(Margin::symmetric(20, 16))
                    .show(ui, |ui| {
                        let inner_w = card_w - 40.0;
                        ui.set_width(inner_w);

                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("🕒 Hẹn giờ gửi tin nhắn & Nhắc hẹn")
                                    .size(15.5)
                                    .color(pal.text_primary)
                                    .strong(),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let (close_r, close_resp) =
                                    ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
                                if close_resp.hovered() {
                                    ui.painter().rect_filled(
                                        close_r,
                                        CornerRadius::same(7),
                                        pal.bg_hover,
                                    );
                                }
                                draw_lucide_icon(
                                    ui.painter(),
                                    close_r.center(),
                                    lucide::X,
                                    14.0,
                                    if close_resp.hovered() {
                                        pal.text_primary
                                    } else {
                                        pal.text_secondary
                                    },
                                );
                                if close_resp
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .on_hover_text("Đóng (Esc)")
                                    .clicked()
                                {
                                    open = false;
                                }
                            });
                        });

                        ui.add_space(6.0);
                        ui.separator();
                        ui.add_space(8.0);

                        // Notice Banner: Client-side scheduling only (no remote server)
                        let (warn_bg, warn_border, warn_fg) = if pal.is_dark {
                            (
                                Color32::from_rgb(52, 41, 22),
                                Color32::from_rgb(245, 158, 11),
                                Color32::from_rgb(254, 243, 199),
                            )
                        } else {
                            (
                                Color32::from_rgb(255, 251, 235),
                                Color32::from_rgb(217, 119, 6),
                                Color32::from_rgb(146, 64, 14),
                            )
                        };
                        egui::Frame::NONE
                            .fill(warn_bg)
                            .stroke(Stroke::new(1.2_f32, warn_border))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(Margin::symmetric(12, 9))
                            .show(ui, |ui| {
                                ui.set_width(inner_w - 24.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(
                                            "⚠ Lưu ý: Hiện tại ứng dụng không sử dụng máy chủ trung gian, nên chức năng hẹn giờ gửi tin nhắn chỉ khả dụng khi đang chạy ctdozlite.",
                                        )
                                        .size(12.5)
                                        .color(warn_fg)
                                        .strong(),
                                    )
                                    .wrap(),
                                );
                            });
                        ui.add_space(8.0);

                        if let Some((_, ref tname, is_grp)) = modal_target {
                            egui::Frame::NONE
                                .fill(pal.bg_input)
                                .stroke(Stroke::new(1.0_f32, pal.border))
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::symmetric(12, 7))
                                .show(ui, |ui| {
                                    ui.set_width(inner_w - 24.0);
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(if is_grp {
                                                "👥 Nhóm đích:"
                                            } else {
                                                "👤 Người nhận:"
                                            })
                                            .size(12.0)
                                            .color(pal.text_secondary),
                                        );
                                        ui.label(
                                            RichText::new(truncate_chars(tname, 38))
                                                .size(12.8)
                                                .color(pal.primary_hover)
                                                .strong(),
                                        );
                                        if self.schedule_editing_id.is_some() {
                                            ui.label(
                                                RichText::new("(đang sửa lịch)")
                                                    .size(11.0)
                                                    .color(pal.text_muted),
                                            );
                                        }
                                    });
                                });
                            ui.add_space(10.0);
                        }

                        ui.label(
                            RichText::new("Nội dung tin nhắn sẽ gửi:")
                                .size(12.2)
                                .color(pal.text_secondary)
                                .strong(),
                        );
                        ui.add_space(4.0);
                        egui::Frame::NONE
                            .fill(pal.bg_input)
                            .stroke(Stroke::new(1.0_f32, pal.border))
                            .corner_radius(CornerRadius::same(9))
                            .inner_margin(Margin::symmetric(10, 8))
                            .show(ui, |ui| {
                                ui.add(
                                    egui::TextEdit::multiline(&mut self.schedule_draft_text)
                                        .desired_rows(3)
                                        .frame(egui::Frame::NONE)
                                        .desired_width(inner_w - 20.0)
                                        .hint_text(
                                            "Nhập nội dung tin nhắn hẹn giờ hoặc lời nhắc...",
                                        ),
                                );
                            });

                        ui.add_space(12.0);
                        ui.label(
                            RichText::new("Chọn mốc thời gian nhanh:")
                                .size(12.2)
                                .color(pal.text_secondary)
                                .strong(),
                        );
                        ui.add_space(5.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            let btn_w = (inner_w - 18.0) / 4.0;
                            for preset in [
                                crate::scheduler::SchedulePreset::In15Minutes,
                                crate::scheduler::SchedulePreset::In1Hour,
                                crate::scheduler::SchedulePreset::Today18h,
                                crate::scheduler::SchedulePreset::Tomorrow08h,
                            ] {
                                let short_lbl = preset.short_label_at(now_ts);
                                let hover_lbl = preset.label_at(now_ts);
                                let btn = egui::Button::new(
                                    RichText::new(short_lbl)
                                        .size(12.0)
                                        .color(pal.text_primary)
                                        .strong(),
                                )
                                .fill(pal.bg_input)
                                .stroke(Stroke::new(1.0_f32, pal.border))
                                .corner_radius(CornerRadius::same(8))
                                .min_size(Vec2::new(btn_w, 32.0));
                                if ui
                                    .add(btn)
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .on_hover_text(hover_lbl)
                                    .clicked()
                                {
                                    schedule_at = Some(preset.resolve_unix_ts(now_ts));
                                }
                            }
                        });

                        ui.add_space(12.0);
                        ui.label(
                            RichText::new("Hoặc nhập giờ tùy chỉnh:")
                                .size(12.2)
                                .color(pal.text_secondary)
                                .strong(),
                        );
                        ui.add_space(5.0);
                        ui.horizontal(|ui| {
                            let action_btn_w = 114.0_f32;
                            let custom_w = (inner_w - action_btn_w - 8.0).max(160.0);
                            let te_resp = ui.add_sized(
                                [custom_w, 34.0],
                                egui::TextEdit::singleline(&mut self.schedule_custom_input)
                                    .hint_text("VD: +30m, 18:30, 25/12/2026 09:00")
                                    .margin(Margin::symmetric(10, 7)),
                            );
                            let enter_custom = te_resp.lost_focus()
                                && ui.input(|i| i.key_pressed(Key::Enter));
                            let sub_btn = egui::Button::new(
                                RichText::new(if self.schedule_editing_id.is_some() {
                                    "Cập nhật lịch"
                                } else {
                                    "🕒 Đặt lịch"
                                })
                                .size(12.5)
                                .color(Color32::WHITE)
                                .strong(),
                            )
                            .fill(pal.primary)
                            .corner_radius(CornerRadius::same(8))
                            .min_size(Vec2::new(action_btn_w, 34.0));
                            if ui
                                .add(sub_btn)
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                                || enter_custom
                            {
                                match crate::scheduler::parse_custom_schedule_input(
                                    &self.schedule_custom_input,
                                    now_ts,
                                ) {
                                    Ok(ts) => schedule_at = Some(ts),
                                    Err(e) => self.show_toast(format!("⚠️ {e}")),
                                }
                            }
                        });

                        if !self.scheduled_items.is_empty() {
                            let failed_items: Vec<&crate::scheduler::ScheduledMessage> = self
                                .scheduled_items
                                .iter()
                                .filter(|it| it.status == "failed")
                                .collect();
                            let active_items: Vec<&crate::scheduler::ScheduledMessage> = self
                                .scheduled_items
                                .iter()
                                .filter(|it| it.status != "failed")
                                .collect();
                            let err_color = Color32::from_rgb(239, 68, 68);
                            ui.add_space(12.0);
                            ui.separator();
                            ui.add_space(6.0);
                            egui::ScrollArea::vertical()
                                .max_height(190.0)
                                .show(ui, |ui| {
                                    if !failed_items.is_empty() {
                                        ui.label(
                                            RichText::new(format!(
                                                "⚠ Gửi thất bại ({})",
                                                failed_items.len()
                                            ))
                                            .size(12.5)
                                            .color(err_color)
                                            .strong(),
                                        );
                                        ui.add_space(4.0);
                                        for item in &failed_items {
                                            egui::Frame::NONE
                                                .fill(pal.bg_input)
                                                .stroke(Stroke::new(1.0_f32, err_color))
                                                .corner_radius(CornerRadius::same(8))
                                                .inner_margin(Margin::symmetric(10, 7))
                                                .show(ui, |ui| {
                                                    ui.set_width(inner_w - 20.0);
                                                    ui.horizontal(|ui| {
                                                        ui.vertical(|ui| {
                                                            ui.label(
                                                                RichText::new(format!(
                                                                    "{} · ⚠ Thất bại ({})",
                                                                    truncate_chars(
                                                                        &item.thread_name,
                                                                        22
                                                                    ),
                                                                    crate::scheduler::format_schedule_time(
                                                                        item.deliver_at
                                                                    )
                                                                ))
                                                                .size(11.5)
                                                                .color(err_color)
                                                                .strong(),
                                                            );
                                                            ui.label(
                                                                RichText::new(truncate_chars(
                                                                    &item.text, 42,
                                                                ))
                                                                .size(12.0)
                                                                .color(pal.text_primary),
                                                            );
                                                            let reason =
                                                                if item.error_msg.trim().is_empty()
                                                                {
                                                                    "Không gửi được tin nhắn"
                                                                } else {
                                                                    item.error_msg.trim()
                                                                };
                                                            ui.label(
                                                                RichText::new(format!(
                                                                    "Lý do: {}",
                                                                    truncate_chars(reason, 60)
                                                                ))
                                                                .size(11.2)
                                                                .color(err_color),
                                                            );
                                                        });
                                                        ui.with_layout(
                                                            Layout::right_to_left(Align::Center),
                                                            |ui| {
                                                                if ui.small_button("Hủy").clicked()
                                                                {
                                                                    action_cancel = Some(item.id);
                                                                }
                                                                if ui.small_button("Sửa").clicked()
                                                                {
                                                                    action_edit =
                                                                        Some((*item).clone());
                                                                }
                                                                if ui
                                                                    .small_button("Thử lại")
                                                                    .clicked()
                                                                {
                                                                    action_send_now =
                                                                        Some((*item).clone());
                                                                }
                                                            },
                                                        );
                                                    });
                                                });
                                            ui.add_space(4.0);
                                        }
                                        if !active_items.is_empty() {
                                            ui.add_space(6.0);
                                        }
                                    }
                                    if !active_items.is_empty() {
                                        ui.label(
                                            RichText::new(format!(
                                                "Danh sách tin nhắn đang chờ gửi ({})",
                                                active_items.len()
                                            ))
                                            .size(12.5)
                                            .color(pal.text_primary)
                                            .strong(),
                                        );
                                        ui.add_space(4.0);
                                        for item in &active_items {
                                            let is_sending = item.status == "sending";
                                            egui::Frame::NONE
                                                .fill(pal.bg_input)
                                                .stroke(Stroke::new(1.0_f32, pal.border))
                                                .corner_radius(CornerRadius::same(8))
                                                .inner_margin(Margin::symmetric(10, 7))
                                                .show(ui, |ui| {
                                                    ui.set_width(inner_w - 20.0);
                                                    ui.horizontal(|ui| {
                                                        ui.vertical(|ui| {
                                                            let suffix = if is_sending {
                                                                " · Đang gửi…"
                                                            } else {
                                                                ""
                                                            };
                                                            ui.label(
                                                                RichText::new(format!(
                                                                    "{} · 🕒 {}{}",
                                                                    truncate_chars(
                                                                        &item.thread_name,
                                                                        24
                                                                    ),
                                                                    crate::scheduler::format_schedule_time(
                                                                        item.deliver_at
                                                                    ),
                                                                    suffix
                                                                ))
                                                                .size(11.5)
                                                                .color(pal.primary_hover)
                                                                .strong(),
                                                            );
                                                            ui.label(
                                                                RichText::new(truncate_chars(
                                                                    &item.text, 42,
                                                                ))
                                                                .size(12.0)
                                                                .color(pal.text_primary),
                                                            );
                                                        });
                                                        ui.with_layout(
                                                            Layout::right_to_left(Align::Center),
                                                            |ui| {
                                                                if is_sending {
                                                                    ui.label(
                                                                        RichText::new("Đang gửi…")
                                                                            .size(11.5)
                                                                            .color(pal.text_muted),
                                                                    );
                                                                } else {
                                                                    if ui
                                                                        .small_button("Hủy")
                                                                        .clicked()
                                                                    {
                                                                        action_cancel =
                                                                            Some(item.id);
                                                                    }
                                                                    if ui
                                                                        .small_button("Sửa")
                                                                        .clicked()
                                                                    {
                                                                        action_edit =
                                                                            Some((*item).clone());
                                                                    }
                                                                    if ui
                                                                        .small_button("Gửi ngay")
                                                                        .clicked()
                                                                    {
                                                                        action_send_now =
                                                                            Some((*item).clone());
                                                                    }
                                                                }
                                                            },
                                                        );
                                                    });
                                                });
                                            ui.add_space(4.0);
                                        }
                                    }
                                });
                        }
                    });
            });
        if let Some(pos) = backdrop_clicked_pos {
            if !card_area.response.rect.contains(pos) {
                open = false;
            }
        }
        let sched_db = crate::store::db_path_for_account(&self.user_uin);
        if let Some(target_ts) = schedule_at {
            let text = self.schedule_draft_text.trim().to_string();
            if text.is_empty() {
                self.show_toast("Vui lòng nhập nội dung tin nhắn trước khi hẹn giờ");
            } else if let Some(edit_id) = self.schedule_editing_id.take() {
                match crate::scheduler::update_scheduled_message(
                    &sched_db,
                    edit_id,
                    &text,
                    target_ts,
                ) {
                    Ok(true) => {
                        self.schedule_draft_text.clear();
                        self.refresh_scheduled_items();
                        self.show_toast(format!(
                            "✅ Đã cập nhật lịch gửi lúc {}",
                            crate::scheduler::format_schedule_time(target_ts)
                        ));
                    }
                    Ok(false) => {
                        self.refresh_scheduled_items();
                        self.show_toast(
                            "⚠️ Không thể cập nhật: tin nhắn đang gửi hoặc không còn trong hàng đợi.",
                        );
                    }
                    Err(e) => {
                        self.show_toast(format!("⚠️ Lỗi cập nhật lịch hẹn: {e}"));
                    }
                }
            } else if let Some((tid, tname, is_group)) = modal_target {
                match crate::scheduler::schedule_message(
                    &sched_db,
                    &tid,
                    &tname,
                    is_group,
                    &text,
                    target_ts,
                    now_ts,
                ) {
                    Ok(_) => {
                        self.schedule_draft_text.clear();
                        if self.input_message.trim() == text {
                            self.input_message.clear();
                        }
                        self.refresh_scheduled_items();
                        self.show_toast(format!(
                            "✅ Đã hẹn giờ gửi tới {tname} lúc {}",
                            crate::scheduler::format_schedule_time(target_ts)
                        ));
                    }
                    Err(e) => {
                        self.show_toast(format!("⚠️ Lỗi đặt lịch hẹn giờ: {e}"));
                    }
                }
            }
        }
        if let Some(id) = action_cancel {
            let cancelled = crate::scheduler::cancel_scheduled_message(&sched_db, id);
            if self.schedule_editing_id == Some(id) {
                self.schedule_editing_id = None;
                self.schedule_draft_text.clear();
            }
            self.refresh_scheduled_items();
            self.show_toast(crate::scheduler::cancel_result_message(&cancelled));
        }
        if let Some(item) = action_edit {
            self.schedule_draft_text = item.text;
            self.schedule_editing_id = Some(item.id);
            self.schedule_custom_input = crate::scheduler::format_schedule_time(item.deliver_at);
        }
        if let Some(item) = action_send_now {
            if self.schedule_editing_id == Some(item.id) {
                self.schedule_editing_id = None;
                self.schedule_draft_text.clear();
            }
            self.trigger_send_scheduled_now(item.id);
        }
        if !open {
            self.schedule_modal_open = false;
            self.schedule_editing_id = None;
            self.schedule_draft_text.clear();
            self.schedule_draft_seeded = false;
        }
    }
    /// Lịch sử sửa tin (WaveA3): các bản text cũ theo thời gian + bản hiện tại.
    pub(super) fn render_edit_history_modal(&mut self, ctx: &egui::Context, pal: &ThemePalette) {
        let Some((msg_id, current)) = self.edit_history_open.clone() else {
            return;
        };
        let screen = ctx.content_rect();
        let mut open = true;
        egui::Window::new("Lịch sử sửa")
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_size([
                (screen.width() - 24.0).clamp(260.0, 420.0),
                (screen.height() - 32.0).clamp(220.0, 320.0),
            ])
            .show(ctx, |ui| {
                let items = self.edit_history_cache.get(&msg_id).cloned().unwrap_or_default();
                if items.is_empty() {
                    ui.label(
                        egui::RichText::new("Không tìm thấy bản cũ (có thể DB đã xóa).")
                            .size(12.5)
                            .color(pal.text_muted),
                    );
                } else {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        for (i, rec) in items.iter().enumerate() {
                            ui.label(
                                egui::RichText::new(super::edit_history_entry_label(
                                    i,
                                    rec.edited_at,
                                ))
                                    .size(11.5)
                                    .color(pal.text_muted)
                                    .strong(),
                            );
                            ui.label(
                                egui::RichText::new(&rec.old_text)
                                    .size(13.0)
                                    .color(pal.text_secondary),
                            );
                            ui.add_space(6.0);
                        }
                    });
                }
                ui.separator();
                ui.label(
                    egui::RichText::new("Bản hiện tại:")
                        .size(11.5)
                        .color(pal.text_muted)
                        .strong(),
                );
                ui.label(egui::RichText::new(&current).size(13.0).color(pal.text_primary));
            });
        if !open {
            self.edit_history_open = None;
        }
    }

    /// Quản lý Chat Folders (WaveA3): thêm/xóa/đổi tên + rule lọc.
    pub(super) fn render_folder_modal(&mut self, ctx: &egui::Context, pal: &ThemePalette) {
        let card_rect_id = Id::new("folder_modal_card_rect");
        let opened_frame_id = Id::new("folder_modal_opened_frame");
        if !self.folder_modal_open {
            ctx.data_mut(|d| {
                d.remove::<Rect>(card_rect_id);
                d.remove::<u64>(opened_frame_id);
            });
            return;
        }
        let current_frame = ctx.cumulative_frame_nr();
        let opened_frame = ctx.data_mut(|d| {
            if let Some(f) = d.get_temp::<u64>(opened_frame_id) {
                f
            } else {
                d.insert_temp(opened_frame_id, current_frame);
                current_frame
            }
        });
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.folder_modal_open = false;
            ctx.data_mut(|d| {
                d.remove::<Rect>(card_rect_id);
                d.remove::<u64>(opened_frame_id);
            });
            return;
        }

        let mut open = true;
        let mut changed = false;
        let mut delete_idx: Option<usize> = None;
        let screen = ctx.content_rect();
        let card_w = (screen.width() - 32.0).max(300.0).min(460.0);
        let max_list_h = (screen.height() - 230.0).max(140.0).min(340.0);
        let last_card_rect: Option<Rect> = ctx.data(|d| d.get_temp(card_rect_id));

        egui::Area::new(Id::new("folder_modal_backdrop"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .interactable(true)
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter().rect_filled(
                    rect,
                    CornerRadius::ZERO,
                    Color32::from_black_alpha(145),
                );
                if current_frame > opened_frame && resp.clicked() {
                    if let Some(pos) = resp.interact_pointer_pos() {
                        if last_card_rect.is_some_and(|r| !r.contains(pos)) {
                            open = false;
                        }
                    }
                }
            });

        let card_resp = egui::Area::new(Id::new("folder_modal_card"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .interactable(true)
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(pal.bg_elevated)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .corner_radius(CornerRadius::same(14))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 8],
                        blur: 24,
                        spread: 0,
                        color: Color32::from_black_alpha(95),
                    })
                    .inner_margin(egui::Margin::same(18))
                    .show(ui, |ui| {
                        ui.set_width(card_w - 36.0);
                        let inner_w = ui.available_width();

                        ui.horizontal(|ui| {
                            let (badge_rect, _) =
                                ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
                            ui.painter().rect_filled(
                                badge_rect,
                                CornerRadius::same(8),
                                Color32::from_rgba_unmultiplied(
                                    pal.primary.r(),
                                    pal.primary.g(),
                                    pal.primary.b(),
                                    32,
                                ),
                            );
                            draw_lucide_icon(
                                ui.painter(),
                                badge_rect.center(),
                                lucide::FOLDER_OPEN,
                                15.0,
                                pal.primary,
                            );
                            ui.add_space(4.0);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                ui.label(
                                    egui::RichText::new("Quản lý thư mục chat")
                                        .size(15.0)
                                        .strong()
                                        .color(pal.text_primary),
                                );
                                ui.label(
                                    egui::RichText::new(
                                        "Phân nhóm hội thoại thành tab lọc nhanh trên thanh bên",
                                    )
                                    .size(11.5)
                                    .color(pal.text_secondary),
                                );
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let (x_rect, x_resp) =
                                        ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
                                    if x_resp.hovered() {
                                        ui.painter().rect_filled(
                                            x_rect,
                                            CornerRadius::same(8),
                                            pal.bg_hover,
                                        );
                                    }
                                    draw_lucide_icon(
                                        ui.painter(),
                                        x_rect.center(),
                                        lucide::X,
                                        15.0,
                                        if x_resp.hovered() {
                                            pal.text_primary
                                        } else {
                                            pal.text_secondary
                                        },
                                    );
                                    if x_resp
                                        .on_hover_cursor(CursorIcon::PointingHand)
                                        .on_hover_text("Đóng (Esc)")
                                        .clicked()
                                    {
                                        open = false;
                                    }
                                },
                            );
                        });

                        ui.add_space(12.0);

                        let mut name = ui
                            .ctx()
                            .data_mut(|d| d.get_temp::<String>(Id::new("folder_new_name")))
                            .unwrap_or_default();
                        let name_trim = name.trim().to_string();
                        let dup = !name_trim.is_empty()
                            && self.settings.chat_folders.iter().any(|f| f.name == name_trim);
                        let can_add = !name_trim.is_empty() && !dup;
                        let mut submit_add = false;

                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            let btn_w = 88.0_f32;
                            let input_w = (inner_w - btn_w - 8.0).max(140.0);
                            egui::Frame::NONE
                                .fill(pal.bg_input)
                                .stroke(Stroke::new(1.0_f32, pal.border))
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(egui::Margin::symmetric(10, 6))
                                .show(ui, |ui| {
                                    ui.set_width((input_w - 20.0).max(100.0));
                                    let resp = ui.add(
                                        egui::TextEdit::singleline(&mut name)
                                            .frame(egui::Frame::NONE)
                                            .desired_width(f32::INFINITY)
                                            .hint_text("Tên thư mục mới…"),
                                    );
                                    if resp.lost_focus()
                                        && ui.input(|i| i.key_pressed(Key::Enter))
                                        && can_add
                                    {
                                        submit_add = true;
                                    }
                                });
                            let add_btn = egui::Button::new(
                                egui::RichText::new("+ Thêm").size(13.0).strong().color(
                                    if can_add {
                                        Color32::WHITE
                                    } else {
                                        pal.text_muted
                                    },
                                ),
                            )
                            .fill(if can_add { pal.primary } else { pal.bg_elevated })
                            .stroke(if can_add {
                                Stroke::NONE
                            } else {
                                Stroke::new(1.0_f32, pal.border)
                            })
                            .corner_radius(CornerRadius::same(8))
                            .min_size(Vec2::new(btn_w, 32.0));
                            let btn_resp = ui.add_enabled(can_add, add_btn);
                            if can_add && btn_resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
                            {
                                submit_add = true;
                            }
                        });

                        if submit_add && can_add {
                            self.settings.chat_folders.push(ChatFolder {
                                name: name_trim,
                                ..Default::default()
                            });
                            name.clear();
                            changed = true;
                        }
                        ui.ctx().data_mut(|d| {
                            d.insert_temp(Id::new("folder_new_name"), name);
                        });
                        if dup {
                            ui.add_space(4.0);
                            ui.label(
                                egui::RichText::new("Tên thư mục này đã tồn tại.")
                                    .size(11.5)
                                    .color(pal.danger),
                            );
                        }

                        ui.add_space(12.0);
                        let (sep_rect, _) =
                            ui.allocate_exact_size(Vec2::new(inner_w, 1.0), Sense::hover());
                        ui.painter().rect_filled(sep_rect, CornerRadius::ZERO, pal.border);
                        ui.add_space(12.0);

                        if self.settings.chat_folders.is_empty() {
                            egui::Frame::NONE
                                .fill(pal.bg_sidebar)
                                .stroke(Stroke::new(1.0_f32, pal.border))
                                .corner_radius(CornerRadius::same(10))
                                .inner_margin(egui::Margin::symmetric(16, 22))
                                .show(ui, |ui| {
                                    ui.set_width((inner_w - 32.0).max(160.0));
                                    ui.vertical_centered(|ui| {
                                        let (ic_rect, _) = ui.allocate_exact_size(
                                            Vec2::splat(26.0),
                                            Sense::hover(),
                                        );
                                        draw_lucide_icon(
                                            ui.painter(),
                                            ic_rect.center(),
                                            lucide::FOLDER_OPEN,
                                            22.0,
                                            pal.text_muted,
                                        );
                                        ui.add_space(6.0);
                                        ui.label(
                                            egui::RichText::new("Chưa có thư mục nào")
                                                .size(13.0)
                                                .strong()
                                                .color(pal.text_secondary),
                                        );
                                        ui.add_space(2.0);
                                        ui.label(
                                            egui::RichText::new(
                                                "Nhập tên ở trên rồi nhấn Thêm để tạo tab lọc đầu tiên.",
                                            )
                                            .size(11.5)
                                            .color(pal.text_muted),
                                        );
                                    });
                                });
                            return;
                        }

                        egui::ScrollArea::vertical()
                            .max_height(max_list_h)
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                let folders = self.settings.chat_folders.clone();
                                for (i, f) in folders.iter().enumerate() {
                                    egui::Frame::NONE
                                        .fill(pal.bg_sidebar)
                                        .stroke(Stroke::new(1.0_f32, pal.border))
                                        .corner_radius(CornerRadius::same(10))
                                        .inner_margin(egui::Margin::symmetric(12, 10))
                                        .outer_margin(egui::Margin {
                                            left: 0,
                                            right: 0,
                                            top: 0,
                                            bottom: 8,
                                        })
                                        .show(ui, |ui| {
                                            ui.set_width((inner_w - 26.0).max(180.0));
                                            ui.horizontal(|ui| {
                                                let (fic, _) = ui.allocate_exact_size(
                                                    Vec2::splat(18.0),
                                                    Sense::hover(),
                                                );
                                                draw_lucide_icon(
                                                    ui.painter(),
                                                    fic.center(),
                                                    lucide::FOLDER_OPEN,
                                                    14.0,
                                                    pal.primary,
                                                );
                                                ui.label(
                                                    egui::RichText::new(&f.name)
                                                        .size(13.5)
                                                        .strong()
                                                        .color(pal.text_primary),
                                                );
                                                ui.label(
                                                    egui::RichText::new(format!(
                                                        "· {} hội thoại",
                                                        f.thread_ids.len()
                                                    ))
                                                    .size(11.0)
                                                    .color(pal.text_muted),
                                                );
                                                ui.with_layout(
                                                    egui::Layout::right_to_left(egui::Align::Center),
                                                    |ui| {
                                                        let (del_rect, del_resp) =
                                                            ui.allocate_exact_size(
                                                                Vec2::splat(26.0),
                                                                Sense::click(),
                                                            );
                                                        if del_resp.hovered() {
                                                            ui.painter().rect_filled(
                                                                del_rect,
                                                                CornerRadius::same(6),
                                                                Color32::from_rgba_unmultiplied(
                                                                    pal.danger.r(),
                                                                    pal.danger.g(),
                                                                    pal.danger.b(),
                                                                    32,
                                                                ),
                                                            );
                                                        }
                                                        draw_lucide_icon(
                                                            ui.painter(),
                                                            del_rect.center(),
                                                            lucide::TRASH_2,
                                                            13.5,
                                                            if del_resp.hovered() {
                                                                pal.danger
                                                            } else {
                                                                pal.text_muted
                                                            },
                                                        );
                                                        if del_resp
                                                            .on_hover_cursor(
                                                                CursorIcon::PointingHand,
                                                            )
                                                            .on_hover_text("Xóa thư mục")
                                                            .clicked()
                                                        {
                                                            delete_idx = Some(i);
                                                        }
                                                    },
                                                );
                                            });
                                            ui.add_space(6.0);
                                            let mut fo = f.clone();
                                            let mut fo_changed = false;
                                            ui.horizontal_wrapped(|ui| {
                                                ui.spacing_mut().item_spacing.x = 12.0;
                                                if ui
                                                    .checkbox(&mut fo.only_direct, "Chỉ 1-1")
                                                    .changed()
                                                {
                                                    fo_changed = true;
                                                }
                                                if ui
                                                    .checkbox(&mut fo.only_groups, "Chỉ nhóm")
                                                    .changed()
                                                {
                                                    fo_changed = true;
                                                }
                                                if ui
                                                    .checkbox(&mut fo.only_unread, "Chỉ chưa đọc")
                                                    .changed()
                                                {
                                                    fo_changed = true;
                                                }
                                            });
                                            ui.add_space(4.0);
                                            let mut labels_str = fo.labels.join(", ");
                                            ui.horizontal(|ui| {
                                                ui.label(
                                                    egui::RichText::new("Nhãn:")
                                                        .size(11.5)
                                                        .color(pal.text_secondary),
                                                );
                                                let lbl_w = (ui.available_width() - 4.0).max(120.0);
                                                egui::Frame::NONE
                                                    .fill(pal.bg_input)
                                                    .stroke(Stroke::new(1.0_f32, pal.border))
                                                    .corner_radius(CornerRadius::same(6))
                                                    .inner_margin(egui::Margin::symmetric(8, 4))
                                                    .show(ui, |ui| {
                                                        ui.set_width((lbl_w - 16.0).max(100.0));
                                                        if ui
                                                            .add(
                                                                egui::TextEdit::singleline(
                                                                    &mut labels_str,
                                                                )
                                                                .frame(egui::Frame::NONE)
                                                                .desired_width(f32::INFINITY)
                                                                .hint_text(
                                                                    "vd: cong-viec, gia-dinh",
                                                                ),
                                                            )
                                                            .changed()
                                                        {
                                                            fo.labels = labels_str
                                                                .split(',')
                                                                .map(|s| s.trim().to_string())
                                                                .filter(|s| !s.is_empty())
                                                                .collect();
                                                            fo_changed = true;
                                                        }
                                                    });
                                            });
                                            if fo_changed {
                                                if let Some(dst) =
                                                    self.settings.chat_folders.get_mut(i)
                                                {
                                                    *dst = fo;
                                                    changed = true;
                                                }
                                            }
                                        });
                                }
                            });
                    });
            });
        ctx.data_mut(|d| d.insert_temp(card_rect_id, card_resp.response.rect));

        if let Some(i) = delete_idx {
            if i < self.settings.chat_folders.len() {
                let gone = self.settings.chat_folders.remove(i);
                if self.settings.active_chat_folder == gone.name {
                    self.settings.active_chat_folder.clear();
                }
                changed = true;
            }
        }
        if changed {
            self.thread_list_cache = None;
            self.settings.save();
        }
        if !open {
            self.folder_modal_open = false;
            ctx.data_mut(|d| {
                d.remove::<Rect>(card_rect_id);
                d.remove::<u64>(opened_frame_id);
            });
        }
    }

    /// Confirmation dialog shown before unpinning a message in a 1-1 or group chat (#434).
    pub(super) fn render_unpin_confirm_modal(&mut self, ctx: &egui::Context, pal: &ThemePalette) {
        #[derive(Clone, Copy)]
        enum UnpinConfirmChoice {
            Confirm,
            Cancel,
        }

        let card_rect_id = Id::new("unpin_confirm_modal_card_rect");
        let opened_frame_id = Id::new("unpin_confirm_modal_opened_frame");
        if self.pending_unpin_confirm.is_none() {
            ctx.data_mut(|d| {
                d.remove::<Rect>(card_rect_id);
                d.remove::<u64>(opened_frame_id);
            });
            return;
        }

        let current_frame = ctx.cumulative_frame_nr();
        let opened_frame = ctx.data_mut(|d| {
            if let Some(f) = d.get_temp::<u64>(opened_frame_id) {
                f
            } else {
                d.insert_temp(opened_frame_id, current_frame);
                current_frame
            }
        });

        let mut choice: Option<UnpinConfirmChoice> = None;
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            choice = Some(UnpinConfirmChoice::Cancel);
        }

        let Some(ref pending) = self.pending_unpin_confirm else {
            return;
        };
        let preview_text = truncate_chars(&pending.preview, 140).into_owned();
        let subtitle = if pending.is_group {
            "Tin nhắn sẽ bị gỡ khỏi bảng ghim của nhóm cho mọi thành viên."
        } else {
            "Tin nhắn sẽ bị gỡ khỏi danh sách ghim của cuộc trò chuyện này."
        };

        let screen = ctx.content_rect();
        let card_w = (screen.width() - 32.0).max(280.0).min(420.0);
        let last_card_rect: Option<Rect> = ctx.data(|d| d.get_temp(card_rect_id));

        egui::Area::new(Id::new("unpin_confirm_modal_backdrop"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .interactable(true)
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter().rect_filled(
                    rect,
                    CornerRadius::ZERO,
                    Color32::from_black_alpha(145),
                );
                if current_frame > opened_frame && resp.clicked() {
                    if let Some(pos) = resp.interact_pointer_pos() {
                        if last_card_rect.is_some_and(|r| !r.contains(pos)) {
                            choice = Some(UnpinConfirmChoice::Cancel);
                        }
                    }
                }
            });

        let card_resp = egui::Area::new(Id::new("unpin_confirm_modal_card"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .interactable(true)
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(pal.bg_elevated)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .corner_radius(CornerRadius::same(14))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 8],
                        blur: 24,
                        spread: 0,
                        color: Color32::from_black_alpha(95),
                    })
                    .inner_margin(egui::Margin::same(18))
                    .show(ui, |ui| {
                        ui.set_width((card_w - 36.0).max(220.0));
                        let inner_w = ui.available_width();

                        ui.horizontal(|ui| {
                            let (badge_rect, _) =
                                ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
                            ui.painter().rect_filled(
                                badge_rect,
                                CornerRadius::same(8),
                                pal.soft_tint(pal.danger),
                            );
                            draw_lucide_icon(
                                ui.painter(),
                                badge_rect.center(),
                                lucide::PIN,
                                15.0,
                                pal.danger,
                            );
                            ui.add_space(4.0);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                ui.label(
                                    egui::RichText::new("Bỏ ghim tin nhắn?")
                                        .size(15.0)
                                        .strong()
                                        .color(pal.text_primary),
                                );
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(subtitle)
                                            .size(11.5)
                                            .color(pal.text_secondary),
                                    )
                                    .wrap(),
                                );
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let (x_rect, x_resp) =
                                        ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
                                    if x_resp.hovered() {
                                        ui.painter().rect_filled(
                                            x_rect,
                                            CornerRadius::same(8),
                                            pal.bg_hover,
                                        );
                                    }
                                    draw_lucide_icon(
                                        ui.painter(),
                                        x_rect.center(),
                                        lucide::X,
                                        15.0,
                                        pal.text_secondary,
                                    );
                                    if x_resp
                                        .on_hover_cursor(CursorIcon::PointingHand)
                                        .clicked()
                                    {
                                        choice = Some(UnpinConfirmChoice::Cancel);
                                    }
                                },
                            );
                        });

                        ui.add_space(12.0);
                        egui::Frame::NONE
                            .fill(pal.bg_sidebar)
                            .stroke(Stroke::new(1.0_f32, pal.border))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(egui::Margin::symmetric(12, 8))
                            .show(ui, |ui| {
                                ui.set_width((inner_w - 24.0).max(160.0));
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(preview_text)
                                            .size(12.5)
                                            .color(pal.text_primary),
                                    )
                                    .wrap(),
                                );
                            });

                        ui.add_space(14.0);
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                if settings_btn_danger(ui, "Bỏ ghim", pal).clicked() {
                                    choice = Some(UnpinConfirmChoice::Confirm);
                                }
                                if settings_btn_secondary(ui, "Hủy", pal).clicked() {
                                    choice = Some(UnpinConfirmChoice::Cancel);
                                }
                            },
                        );
                    });
            });
        ctx.data_mut(|d| d.insert_temp(card_rect_id, card_resp.response.rect));

        if let Some(selected) = choice {
            match selected {
                UnpinConfirmChoice::Cancel => {
                    self.pending_unpin_confirm = None;
                }
                UnpinConfirmChoice::Confirm => {
                    if let Some(pending) = self.pending_unpin_confirm.take() {
                        let mut unpin_msg = pending.msg;
                        let mut delta = None;
                        if let Some(t) =
                            self.threads.iter_mut().find(|t| t.id == pending.thread_id)
                        {
                            let updated = t
                                .messages
                                .iter_mut()
                                .find(|real| {
                                    (!unpin_msg.id.is_empty() && real.id == unpin_msg.id)
                                        || (!unpin_msg.client_message_id.is_empty()
                                            && real.client_message_id
                                                == unpin_msg.client_message_id)
                                        || (!pending.topic_id.is_empty()
                                            && real.board_topic_id == pending.topic_id)
                                })
                                .map(|real| {
                                    real.is_pinned = false;
                                    real.clone()
                                });
                            if let Some(u) = updated {
                                unpin_msg = u.clone();
                                delta = Some(t.delta_clone(vec![u]));
                            }
                        }
                        if let Some(list) =
                            self.board_pins_by_thread.get_mut(&pending.thread_id)
                        {
                            list.retain(|topic| {
                                !((!pending.topic_id.is_empty() && topic.id == pending.topic_id)
                                    || (!unpin_msg.id.is_empty()
                                        && topic.msg_ids.iter().any(|id| id == &unpin_msg.id)))
                            });
                        }
                        self.status_msg = "Đang bỏ ghim tin nhắn…".into();
                        if let Some(tx) = WORKER_TX.get() {
                            let _ = tx.send(WorkerCmd::PinMessage {
                                epoch: self.active_account_epoch,
                                thread_id: pending.thread_id,
                                is_group: pending.is_group,
                                msg: unpin_msg,
                                pin: false,
                                topic_id: pending.topic_id,
                            });
                        }
                        if let Some(d) = delta {
                            self.persist_message_delta_async(vec![d]);
                        }
                        self.persist_threads_async();
                    }
                }
            }
        }
    }

    pub(super) fn render_excel_paste_modal(&mut self, ctx: &egui::Context, pal: &ThemePalette) {
        #[derive(Clone, Copy)]
        enum ExcelPasteChoice {
            Text,
            Image,
            Cancel,
        }

        let card_rect_id = Id::new("excel_paste_modal_card_rect");
        let opened_frame_id = Id::new("excel_paste_modal_opened_frame");
        if self.pending_excel_paste.is_none() {
            ctx.data_mut(|d| {
                d.remove::<Rect>(card_rect_id);
                d.remove::<u64>(opened_frame_id);
            });
            return;
        }

        let current_frame = ctx.cumulative_frame_nr();
        let opened_frame = ctx.data_mut(|d| {
            if let Some(f) = d.get_temp::<u64>(opened_frame_id) {
                f
            } else {
                d.insert_temp(opened_frame_id, current_frame);
                current_frame
            }
        });

        let mut choice: Option<ExcelPasteChoice> = None;
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            choice = Some(ExcelPasteChoice::Cancel);
        }

        let Some(ref pending) = self.pending_excel_paste else {
            return;
        };
        let line_count = pending.text.lines().count().max(1);
        let first_line_preview =
            truncate_chars(pending.text.lines().next().unwrap_or(""), 44).into_owned();
        let img_w = pending.image_width;
        let img_h = pending.image_height;

        let screen = ctx.content_rect();
        let card_w = (screen.width() - 32.0).max(280.0).min(420.0);
        let last_card_rect: Option<Rect> = ctx.data(|d| d.get_temp(card_rect_id));

        egui::Area::new(Id::new("excel_paste_modal_backdrop"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .interactable(true)
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter().rect_filled(
                    rect,
                    CornerRadius::ZERO,
                    Color32::from_black_alpha(145),
                );
                if current_frame > opened_frame && resp.clicked() {
                    if let Some(pos) = resp.interact_pointer_pos() {
                        if last_card_rect.is_some_and(|r| !r.contains(pos)) {
                            choice = Some(ExcelPasteChoice::Cancel);
                        }
                    }
                }
            });

        let card_resp = egui::Area::new(Id::new("excel_paste_modal_card"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .interactable(true)
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(pal.bg_elevated)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .corner_radius(CornerRadius::same(14))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 8],
                        blur: 24,
                        spread: 0,
                        color: Color32::from_black_alpha(95),
                    })
                    .inner_margin(egui::Margin::same(18))
                    .show(ui, |ui| {
                        ui.set_width((card_w - 36.0).max(220.0));
                        let inner_w = ui.available_width();

                        ui.horizontal(|ui| {
                            let (badge_rect, _) =
                                ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
                            ui.painter().rect_filled(
                                badge_rect,
                                CornerRadius::same(8),
                                Color32::from_rgba_unmultiplied(
                                    pal.primary.r(),
                                    pal.primary.g(),
                                    pal.primary.b(),
                                    32,
                                ),
                            );
                            draw_lucide_icon(
                                ui.painter(),
                                badge_rect.center(),
                                lucide::COPY,
                                15.0,
                                pal.primary,
                            );
                            ui.add_space(4.0);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                ui.label(
                                    egui::RichText::new("Dán nội dung Excel")
                                        .size(15.0)
                                        .strong()
                                        .color(pal.text_primary),
                                );
                                ui.label(
                                    egui::RichText::new(
                                        "Chọn định dạng muốn dán vào ô soạn tin",
                                    )
                                    .size(11.5)
                                    .color(pal.text_secondary),
                                );
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let (x_rect, x_resp) =
                                        ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
                                    if x_resp.hovered() {
                                        ui.painter().rect_filled(
                                            x_rect,
                                            CornerRadius::same(8),
                                            pal.bg_hover,
                                        );
                                    }
                                    draw_lucide_icon(
                                        ui.painter(),
                                        x_rect.center(),
                                        lucide::X,
                                        15.0,
                                        pal.text_secondary,
                                    );
                                    if x_resp
                                        .on_hover_cursor(CursorIcon::PointingHand)
                                        .clicked()
                                    {
                                        choice = Some(ExcelPasteChoice::Cancel);
                                    }
                                },
                            );
                        });

                        ui.add_space(12.0);
                        egui::Frame::NONE
                            .fill(pal.bg_sidebar)
                            .stroke(Stroke::new(1.0_f32, pal.border))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(egui::Margin::symmetric(12, 8))
                            .show(ui, |ui| {
                                ui.set_width((inner_w - 24.0).max(160.0));
                                let text_summary = if first_line_preview.is_empty() {
                                    format!("{} Văn bản: {} dòng", lucide::FILE_TEXT, line_count)
                                } else {
                                    format!(
                                        "{} Văn bản: {} dòng ({})",
                                        lucide::FILE_TEXT,
                                        line_count,
                                        first_line_preview
                                    )
                                };
                                ui.label(
                                    egui::RichText::new(text_summary)
                                        .size(12.0)
                                        .color(pal.text_primary),
                                );
                                ui.add_space(2.0);
                                ui.label(
                                    egui::RichText::new(format!(
                                        "{} Hình ảnh: {} × {} px",
                                        lucide::IMAGE,
                                        img_w,
                                        img_h
                                    ))
                                    .size(12.0)
                                    .color(pal.text_secondary),
                                );
                            });

                        ui.add_space(14.0);
                        ui.horizontal(|ui| {
                            if settings_btn_secondary(
                                ui,
                                format!("{} Dán dạng văn bản", lucide::FILE_TEXT),
                                pal,
                            )
                            .clicked()
                            {
                                choice = Some(ExcelPasteChoice::Text);
                            }
                            if settings_btn_primary(
                                ui,
                                format!("{} Dán dạng ảnh", lucide::IMAGE),
                                pal,
                            )
                            .clicked()
                            {
                                choice = Some(ExcelPasteChoice::Image);
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if settings_btn_secondary(ui, "Hủy", pal).clicked() {
                                        choice = Some(ExcelPasteChoice::Cancel);
                                    }
                                },
                            );
                        });
                    });
            });
        ctx.data_mut(|d| d.insert_temp(card_rect_id, card_resp.response.rect));

        if let Some(selected) = choice {
            if let Some(pending) = self.pending_excel_paste.take() {
                match selected {
                    ExcelPasteChoice::Text => {
                        let _ = std::fs::remove_file(&pending.image_path);
                        if let Some(ref tid) = pending.thread_id {
                            let composer_id = Id::new(("chat_composer_input", tid));
                            if let Some(mut st) = egui::TextEdit::load_state(ctx, composer_id) {
                                let selection = st.cursor.char_range().map(|cr| {
                                    let [lo, hi] = cr.sorted_cursors();
                                    (usize::from(lo.index), usize::from(hi.index))
                                });
                                let next_char = insert_text_replacing_selection(
                                    &mut self.input_message,
                                    selection,
                                    &pending.text,
                                );
                                let next_c = egui::text::CCursor::new(next_char);
                                st.cursor.set_char_range(Some(
                                    egui::text::CCursorRange::one(next_c),
                                ));
                                st.store(ctx, composer_id);
                            } else {
                                insert_text_replacing_selection(
                                    &mut self.input_message,
                                    None,
                                    &pending.text,
                                );
                            }
                        } else {
                            insert_text_replacing_selection(
                                &mut self.input_message,
                                None,
                                &pending.text,
                            );
                        }
                        self.composer_last_selection = None;
                        self.composer_focus_pending = true;
                        ensure_cjk_font(ctx, std::iter::once(self.input_message.as_str()));
                    }
                    ExcelPasteChoice::Image => {
                        self.queue_decoded_image(
                            ctx,
                            pending.image_path,
                            pending.image_width,
                            pending.image_height,
                            pending.image_preview,
                        );
                        self.composer_focus_pending = true;
                    }
                    ExcelPasteChoice::Cancel => {
                        let _ = std::fs::remove_file(&pending.image_path);
                    }
                }
            }
            ctx.data_mut(|d| {
                d.remove::<Rect>(card_rect_id);
                d.remove::<u64>(opened_frame_id);
            });
        }
    }

    pub(super) fn render_saved_modal(&mut self, ctx: &egui::Context, pal: &ThemePalette) {
        if !self.saved_modal_open {
            return;
        }
        let mut open = true;
        let mut jump_to: Option<(usize, String)> = None;
        let mut unsave: Option<String> = None;
        let mut save_note: Option<(String, String, String, i64)> = None;
        let mut due_error: Option<String> = None;
        let screen = ctx.content_rect();
        egui::Window::new("Đã lưu")
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_size([
                (screen.width() - 24.0).clamp(260.0, 460.0),
                (screen.height() - 32.0).clamp(240.0, 520.0),
            ])
            .show(ctx, |ui| {
                ui.label(
                    egui::RichText::new("Tin đã lưu (mọi hội thoại). Star = lưu, đồng bộ 2 chiều.")
                        .size(11.5)
                        .color(pal.text_secondary),
                );
                ui.add_space(6.0);
                if self.saved_items.is_empty() {
                    ui.vertical_centered(|ui| {
                        ui.add_space(30.0);
                        ui.label(egui::RichText::new("Chưa có tin nào. Bấm ⋯ trên tin nhắn → Lưu tin nhắn.").size(13.0).color(pal.text_muted));
                    });
                    return;
                }
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for item in self.saved_items.clone() {
                        egui::Frame::NONE
                            .fill(pal.bg_input)
                            .stroke(egui::Stroke::new(1.0_f32, pal.border))
                            .corner_radius(egui::CornerRadius::same(8))
                            .inner_margin(egui::Margin::symmetric(10, 8))
                            .outer_margin(egui::Margin::symmetric(2, 4))
                            .show(ui, |ui| {
                                let title = if item.thread_name.is_empty() { item.thread_id.clone() } else { item.thread_name.clone() };
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new(format!("★ {}", title)).size(12.5).strong().color(pal.text_primary));
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if ui
                                            .add_enabled(
                                                !self.account_switch_in_flight,
                                                egui::Button::new("Bỏ lưu").small(),
                                            )
                                            .clicked()
                                        {
                                            unsave = Some(item.msg_id.clone());
                                        }
                                        if ui.small_button("Nhảy tới ➜").clicked() {
                                            if let Some(idx) = self.threads.iter().position(|t| t.id == item.thread_id) {
                                                jump_to = Some((idx, item.msg_id.clone()));
                                            } else {
                                                self.show_toast("Hội thoại chưa tải trong RAM");
                                            }
                                        }
                                    });
                                });
                                let snippet = if item.text.chars().count() > 140 {
                                    format!("{}…", item.text.chars().take(140).collect::<String>())
                                } else { item.text.clone() };
                                ui.label(egui::RichText::new(snippet).size(12.5).color(pal.text_primary));
                                if !item.sender_name.is_empty() {
                                    ui.label(egui::RichText::new(format!("— {}", item.sender_name)).size(10.5).color(pal.text_muted));
                                }
                                if !item.note.is_empty() {
                                    ui.label(egui::RichText::new(format!("📝 {}", item.note)).size(11.5).color(pal.text_secondary));
                                }
                                if item.due_at > 0 {
                                    let now = chrono::Local::now().timestamp();
                                    let late = item.due_at <= now;
                                    ui.label(egui::RichText::new(format!("⏰ {} {}", if late { "TỚI HẠN" } else { "Hạn" }, crate::scheduler::format_schedule_time(item.due_at))).size(11.0).color(if late { egui::Color32::RED } else { pal.primary_hover }));
                                }
                                ui.horizontal(|ui| {
                                    let mut draft = self.saved_note_drafts.get(&item.msg_id).cloned().unwrap_or_else(|| item.note.clone());
                                    let te = ui.add(egui::TextEdit::singleline(&mut draft).hint_text("Ghi chú…").desired_width(200.0));
                                    if te.changed() {
                                        self.saved_note_drafts.insert(item.msg_id.clone(), draft.clone());
                                    }
                                    let mut due_s = self.saved_due_drafts.get(&item.msg_id).cloned().unwrap_or_default();
                                    let due_te = ui.add(egui::TextEdit::singleline(&mut due_s).hint_text("Hạn YYYY-MM-DD HH:MM").desired_width(150.0));
                                    if due_te.changed() {
                                        self.saved_due_drafts.insert(item.msg_id.clone(), due_s.clone());
                                    }
                                    if ui
                                        .add_enabled(
                                            !self.account_switch_in_flight,
                                            egui::Button::new("Lưu").small(),
                                        )
                                        .clicked()
                                    {
                                        let note = self.saved_note_drafts.get(&item.msg_id).cloned().unwrap_or_else(|| item.note.clone());
                                        let due_res = match self.saved_due_drafts.get(&item.msg_id) {
                                            Some(due_raw) => parse_saved_due_edit(
                                                due_raw,
                                                chrono::Local::now().timestamp(),
                                            ),
                                            None => Ok((item.due_at > 0).then_some(item.due_at)),
                                        };
                                        match due_res {
                                            Ok(due_opt) => {
                                                save_note = Some((
                                                    item.msg_id.clone(),
                                                    item.thread_id.clone(),
                                                    note,
                                                    due_opt.unwrap_or(0),
                                                ));
                                            }
                                            Err(err) => {
                                                due_error = Some(err);
                                            }
                                        }
                                    }
                                });
                            });
                    }
                });
            });
        if let Some(err) = due_error {
            self.show_toast(format!("⚠️ {err}"));
        }
        if let Some(mid) = unsave {
            if !self.account_switch_in_flight {
                self.persist_gui_db_write_async(super::worker::GuiDbWrite::UnsaveMessageItem {
                    msg_id: mid.clone(),
                });
                self.saved_items.retain(|it| it.msg_id != mid);
                self.saved_note_drafts.remove(&mid);
                self.saved_due_drafts.remove(&mid);
                let mut delta_threads = Vec::new();
                for t in self.threads.iter_mut() {
                    let updated = t.messages.iter_mut().find(|m| m.id == mid).map(|m| {
                        m.is_starred = false;
                        m.clone()
                    });
                    if let Some(m) = updated {
                        delta_threads.push(t.delta_clone(vec![m]));
                    }
                }
                self.persist_message_delta_async(delta_threads);
                self.show_toast("Đã bỏ lưu tin nhắn");
            }
        }
        if let Some((mid, tid, note, due_at)) = save_note {
            if !self.account_switch_in_flight {
                if let Some(item) = self.saved_items.iter_mut().find(|it| it.msg_id == mid) {
                    item.note = note.clone();
                    item.due_at = due_at;
                }
                self.persist_gui_db_write_async(super::worker::GuiDbWrite::SetSavedNoteDue {
                    msg_id: mid.clone(),
                    thread_id: tid,
                    note,
                    due_at,
                });
                self.saved_note_drafts.remove(&mid);
                self.saved_due_drafts.remove(&mid);
                self.show_toast("Đã lưu ghi chú");
            }
        }
        if let Some((idx, mid)) = jump_to.filter(|(idx, _)| self.switch_thread_with_draft(*idx)) {
            self.filter_starred_only = false;
            self.in_chat_search_open = false;
            self.in_chat_search_query.clear();
            self.quote_jump = Some(crate::gui::QuoteJump {
                thread_id: self.threads.get(idx).map(|t| t.id.clone()).unwrap_or_default(),
                reference: mid,
                highlight_until: std::time::Instant::now() + std::time::Duration::from_secs(3),
                scroll_pending: true,
            });
            self.saved_modal_open = false;
            ctx.request_repaint();
        }
        if !open {
            self.saved_modal_open = false;
        }
    }

    pub(super) fn render_doc_viewer_modal(&mut self, ctx: &egui::Context, pal: &ThemePalette) {
        let Some((msg_id, file_name, text)) = self.doc_viewer.clone() else {
            return;
        };
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.doc_viewer = None;
            self.doc_viewer_textures = None;
            crate::mem_compact::trim_process_memory(false);
            return;
        }
        let ext = crate::chat::attachment_file_extension(&file_name);
        let is_sheet = crate::doc_preview::is_spreadsheet_ext(&ext);
        let is_code = crate::doc_preview::is_code_ext(&ext);
        let is_archive = crate::doc_preview::is_archive_ext(&ext)
            && text.starts_with("=== [Archive:");
        let needs_decode = self.doc_preview_blobs.contains_key(&msg_id)
            && self
                .doc_viewer_textures
                .as_ref()
                .is_none_or(|(id, _)| id != &msg_id);
        if needs_decode {
            if let Some(blobs) = self.doc_preview_blobs.get(&msg_id) {
                let handles: Vec<TextureHandle> = blobs
                    .iter()
                    .enumerate()
                    .filter_map(|(i, png)| {
                        let rgba = image::load_from_memory(png).ok()?.to_rgba8();
                        let size = [rgba.width() as usize, rgba.height() as usize];
                        let img = egui::ColorImage::from_rgba_unmultiplied(
                            size,
                            rgba.as_flat_samples().as_slice(),
                        );
                        Some(ctx.load_texture(
                            format!("docview_{msg_id}_{i}"),
                            img,
                            TextureOptions::LINEAR,
                        ))
                    })
                    .collect();
                self.doc_viewer_textures = Some((msg_id.clone(), handles));
            }
        }
        let visual_pages: Vec<TextureHandle> = self
            .doc_viewer_textures
            .as_ref()
            .filter(|(id, _)| id == &msg_id)
            .map(|(_, v)| v.clone())
            .unwrap_or_default();
        let has_visual = !visual_pages.is_empty();
        let search_id = egui::Id::new("doc_viewer_search").with(&msg_id);
        let sheet_id = egui::Id::new("doc_viewer_sheet").with(&msg_id);
        let mode_id = egui::Id::new("doc_viewer_text_mode").with(&msg_id);
        let zoom_id = egui::Id::new("doc_viewer_zoom").with(&msg_id);
        let mut query = ctx
            .data(|d| d.get_temp::<String>(search_id))
            .unwrap_or_default();
        let mut active_sheet = ctx
            .data(|d| d.get_temp::<usize>(sheet_id))
            .unwrap_or(0);
        let mut text_mode = ctx
            .data(|d| d.get_temp::<bool>(mode_id))
            .unwrap_or(!has_visual);
        if !has_visual {
            text_mode = true;
        }
        let mut zoom = ctx
            .data(|d| d.get_temp::<f32>(zoom_id))
            .unwrap_or(1.0_f32)
            .clamp(0.5, 2.0);

        let sheets = is_sheet.then(|| crate::doc_preview::parse_sheets_from_text(&text, &ext));
        if let Some(ref s) = sheets {
            active_sheet = active_sheet.min(s.len().saturating_sub(1));
        }

        let mut open = true;
        let mut close = false;
        let title = format!("📄 {}", truncate_chars(&file_name, 52));
        egui::Window::new(title)
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .default_width((ctx.content_rect().width() * 0.78).clamp(480.0, 920.0))
            .default_height((ctx.content_rect().height() * 0.82).clamp(380.0, 780.0))
            .frame(
                egui::Frame::window(&ctx.global_style())
                    .fill(pal.bg_elevated)
                    .corner_radius(CornerRadius::same(12))
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .inner_margin(Margin::symmetric(16, 12)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if has_visual {
                        if settings_pill_btn(
                            ui,
                            &format!("Xem trực quan ({} trang)", visual_pages.len()),
                            !text_mode,
                            pal,
                        )
                        .clicked()
                        {
                            text_mode = false;
                        }
                        if !text.trim().is_empty()
                            && settings_pill_btn(ui, "Văn bản", text_mode, pal).clicked()
                        {
                            text_mode = true;
                        }
                        if !text_mode {
                            ui.add_space(6.0);
                            if settings_btn_secondary(ui, "−", pal).clicked() {
                                zoom = (zoom - 0.15).clamp(0.5, 2.0);
                            }
                            ui.label(
                                RichText::new(format!("{}%", (zoom * 100.0).round() as i32))
                                    .size(12.0)
                                    .color(pal.text_secondary),
                            );
                            if settings_btn_secondary(ui, "+", pal).clicked() {
                                zoom = (zoom + 0.15).clamp(0.5, 2.0);
                            }
                            if settings_btn_secondary(ui, "Vừa", pal).clicked() {
                                zoom = 1.0;
                            }
                        }
                    } else {
                        let meta = if let Some(s) = &sheets {
                            let rows = s.get(active_sheet).map(|sh| sh.rows.len()).unwrap_or(0);
                            format!("{} sheet · {} dòng · {} ký tự", s.len(), rows, text.chars().count())
                        } else {
                            format!("{} dòng · {} ký tự", text.lines().count(), text.chars().count())
                        };
                        ui.label(RichText::new(meta).size(11.5).color(pal.text_muted));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Sao chép").size(12.5).color(pal.primary),
                                )
                                .min_size(Vec2::new(88.0, 28.0)),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            ui.ctx().copy_text(text.clone());
                            self.show_toast("Đã sao chép nội dung xem trước.");
                        }
                        if !query.is_empty()
                            && ui
                                .add(egui::Button::new(
                                    RichText::new("✕").size(11.5).color(pal.text_muted),
                                ))
                                .on_hover_text("Xoá tìm kiếm")
                                .clicked()
                        {
                            query.clear();
                        }
                        ui.add(
                            egui::TextEdit::singleline(&mut query)
                                .hint_text("🔍 Tìm trong tài liệu…")
                                .desired_width(185.0),
                        );
                    });
                });

                if let Some(ref s) = sheets {
                    if s.len() > 1 {
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            for (idx, sheet) in s.iter().enumerate() {
                                let selected = idx == active_sheet;
                                if ui
                                    .selectable_label(
                                        selected,
                                        RichText::new(&sheet.name).size(12.0).color(if selected {
                                            pal.primary
                                        } else {
                                            pal.text_secondary
                                        }),
                                    )
                                    .clicked()
                                {
                                    active_sheet = idx;
                                }
                            }
                        });
                    }
                }

                ui.add_space(6.0);
                let body_max_h = (ui.available_height() - 42.0).max(160.0);
                let q_lower = query.trim().to_ascii_lowercase();

                if has_visual && !text_mode {
                    egui::ScrollArea::both()
                        .max_height(body_max_h)
                        .auto_shrink([false; 2])
                        .show(ui, |ui| {
                            let base_w = (ui.available_width() - 24.0).max(240.0);
                            ui.vertical_centered(|ui| {
                                for (p_idx, tex) in visual_pages.iter().enumerate() {
                                    let [tw, th] = tex.size();
                                    let aspect = (th.max(1) as f32) / (tw.max(1) as f32);
                                    let draw_w = (base_w * zoom).max(200.0);
                                    let draw_h = (draw_w * aspect).max(120.0);
                                    egui::Frame::NONE
                                        .fill(Color32::WHITE)
                                        .corner_radius(CornerRadius::same(8))
                                        .stroke(Stroke::new(1.0_f32, pal.border))
                                        .show(ui, |ui| {
                                            ui.add(
                                                egui::Image::new(tex)
                                                    .fit_to_exact_size(Vec2::new(draw_w, draw_h))
                                                    .corner_radius(CornerRadius::same(8)),
                                            );
                                        });
                                    ui.add_space(4.0);
                                    ui.label(
                                        RichText::new(format!(
                                            "Trang {} / {}",
                                            p_idx + 1,
                                            visual_pages.len()
                                        ))
                                        .size(11.5)
                                        .color(pal.text_muted),
                                    );
                                    ui.add_space(12.0);
                                }
                            });
                        });
                } else if let Some(s) = &sheets {
                    if let Some(sheet) = s.get(active_sheet) {
                        let col_count = sheet
                            .rows
                            .iter()
                            .map(|r| r.len())
                            .max()
                            .unwrap_or(0)
                            .min(crate::doc_preview::MAX_SHEET_COLS);
                        let matched: Vec<(usize, &Vec<String>)> = sheet
                            .rows
                            .iter()
                            .enumerate()
                            .filter(|(_, row)| {
                                q_lower.is_empty()
                                    || row
                                        .iter()
                                        .any(|c| c.to_ascii_lowercase().contains(&q_lower))
                            })
                            .collect();

                        egui::ScrollArea::both()
                            .max_height(body_max_h)
                            .auto_shrink([false; 2])
                            .show(ui, |ui| {
                                if matched.is_empty() {
                                    ui.label(
                                        RichText::new("Không có dòng nào khớp từ khoá.")
                                            .size(12.5)
                                            .color(pal.text_muted),
                                    );
                                    return;
                                }
                                egui::Grid::new(("doc_sheet_grid", &msg_id, active_sheet))
                                    .striped(true)
                                    .spacing([12.0, 4.0])
                                    .show(ui, |ui| {
                                        ui.label(
                                            RichText::new("#")
                                                .size(11.5)
                                                .strong()
                                                .color(pal.text_muted),
                                        );
                                        for col in 0..col_count {
                                            ui.label(
                                                RichText::new(Self::excel_col_label(col))
                                                    .size(11.5)
                                                    .strong()
                                                    .color(pal.primary),
                                            );
                                        }
                                        ui.end_row();

                                        for (row_idx, row) in matched {
                                            ui.label(
                                                RichText::new((row_idx + 1).to_string())
                                                    .size(11.5)
                                                    .color(pal.text_muted),
                                            );
                                            for col in 0..col_count {
                                                let cell = row
                                                    .get(col)
                                                    .map(String::as_str)
                                                    .unwrap_or("");
                                                ui.add(
                                                    egui::Label::new(
                                                        RichText::new(cell)
                                                            .size(12.5)
                                                            .color(pal.text_primary),
                                                    )
                                                    .selectable(true),
                                                );
                                            }
                                            ui.end_row();
                                        }
                                    });
                            });
                    } else {
                        ui.label(
                            RichText::new("Bảng tính không có dữ liệu.")
                                .size(12.5)
                                .color(pal.text_muted),
                        );
                    }
                } else if is_archive {
                    egui::ScrollArea::both()
                        .max_height(body_max_h)
                        .auto_shrink([false; 2])
                        .show(ui, |ui| {
                            let mut lines = text.lines();
                            if let Some(hdr) = lines.next() {
                                ui.label(
                                    RichText::new(hdr.trim_matches(['=', ' ', '[', ']']))
                                        .size(12.5)
                                        .color(pal.primary)
                                        .strong(),
                                );
                                ui.add_space(6.0);
                            }
                            egui::Grid::new(egui::Id::new("doc_archive_grid").with(&msg_id))
                                .striped(true)
                                .spacing(Vec2::new(14.0, 4.0))
                                .show(ui, |ui| {
                                    for col in ["Loại", "Gốc", "Nén", "Đường dẫn"] {
                                        ui.label(
                                            RichText::new(col)
                                                .size(11.5)
                                                .color(pal.text_muted)
                                                .strong(),
                                        );
                                    }
                                    ui.end_row();
                                    for line in lines {
                                        if !q_lower.is_empty()
                                            && !line.to_ascii_lowercase().contains(&q_lower)
                                        {
                                            continue;
                                        }
                                        let mut parts = line.splitn(4, '\t');
                                        if let (Some(kind), Some(sz), Some(pk), Some(path)) = (
                                            parts.next(),
                                            parts.next(),
                                            parts.next(),
                                            parts.next(),
                                        ) {
                                            let is_dir = kind == "DIR";
                                            ui.label(
                                                RichText::new(if is_dir { "📁" } else { "📄" })
                                                    .size(12.0)
                                                    .color(if is_dir {
                                                        pal.warning
                                                    } else {
                                                        pal.text_muted
                                                    }),
                                            );
                                            ui.label(
                                                RichText::new(sz)
                                                    .size(11.5)
                                                    .monospace()
                                                    .color(pal.text_secondary),
                                            );
                                            ui.label(
                                                RichText::new(pk)
                                                    .size(11.5)
                                                    .monospace()
                                                    .color(pal.text_muted),
                                            );
                                            ui.label(
                                                RichText::new(path)
                                                    .size(12.0)
                                                    .monospace()
                                                    .color(pal.text_primary),
                                            );
                                            ui.end_row();
                                        } else {
                                            ui.label(
                                                RichText::new(line)
                                                    .size(11.5)
                                                    .color(pal.text_muted),
                                            );
                                            ui.end_row();
                                        }
                                    }
                                });
                        });
                } else if is_code {
                    egui::ScrollArea::both()
                        .max_height(body_max_h)
                        .auto_shrink([false; 2])
                        .show(ui, |ui| {
                            for (idx, line) in text.lines().enumerate() {
                                if !q_lower.is_empty()
                                    && !line.to_ascii_lowercase().contains(&q_lower)
                                {
                                    continue;
                                }
                                let trimmed = line.trim_start();
                                let line_col = if trimmed.starts_with("//")
                                    || trimmed.starts_with('#')
                                    || trimmed.starts_with("--")
                                    || trimmed.starts_with("/*")
                                {
                                    pal.text_muted
                                } else if (ext == "diff" || ext == "patch")
                                    && line.starts_with('+')
                                {
                                    pal.accent_online
                                } else if (ext == "diff" || ext == "patch")
                                    && line.starts_with('-')
                                {
                                    pal.danger_text
                                } else if trimmed.starts_with('"') && trimmed.contains("\":") {
                                    pal.primary_hover
                                } else {
                                    pal.text_primary
                                };
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 10.0;
                                    ui.label(
                                        RichText::new(format!("{:>4}", idx + 1))
                                            .size(11.5)
                                            .monospace()
                                            .color(pal.text_muted),
                                    );
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(line)
                                                .size(12.5)
                                                .monospace()
                                                .color(line_col),
                                        )
                                        .selectable(true),
                                    );
                                });
                            }
                        });
                } else {
                    egui::ScrollArea::vertical()
                        .max_height(body_max_h)
                        .auto_shrink([false; 2])
                        .show(ui, |ui| {
                            if q_lower.is_empty() {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&text).size(13.0).color(pal.text_primary),
                                    )
                                    .wrap()
                                    .selectable(true),
                                );
                            } else {
                                let matches: Vec<(usize, &str)> = text
                                    .lines()
                                    .enumerate()
                                    .filter(|(_, line)| {
                                        line.to_ascii_lowercase().contains(&q_lower)
                                    })
                                    .collect();
                                ui.label(
                                    RichText::new(format!("Tìm thấy {} dòng khớp:", matches.len()))
                                        .size(11.5)
                                        .color(pal.primary),
                                );
                                ui.add_space(4.0);
                                for (idx, line) in matches {
                                    ui.horizontal_top(|ui| {
                                        ui.label(
                                            RichText::new(format!("L{}", idx + 1))
                                                .size(11.5)
                                                .monospace()
                                                .color(pal.text_muted),
                                        );
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(line)
                                                    .size(13.0)
                                                    .color(pal.text_primary),
                                            )
                                            .wrap()
                                            .selectable(true),
                                        );
                                    });
                                }
                            }
                        });
                }

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Đóng").size(12.5).color(pal.text_secondary),
                                )
                                .min_size(Vec2::new(92.0, 30.0)),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            close = true;
                        }
                    });
                });
            });

        ctx.data_mut(|d| {
            d.insert_temp(search_id, query);
            d.insert_temp(sheet_id, active_sheet);
            d.insert_temp(mode_id, text_mode);
            d.insert_temp(zoom_id, zoom);
        });
        if !open || close {
            self.doc_viewer = None;
            self.doc_viewer_textures = None;
            crate::mem_compact::trim_process_memory(false);
        }
    }

    fn excel_col_label(mut idx: usize) -> String {
        let mut out = Vec::new();
        loop {
            out.push((b'A' + (idx % 26) as u8) as char);
            if idx < 26 {
                break;
            }
            idx = idx / 26 - 1;
        }
        out.into_iter().rev().collect()
    }

    pub(super) fn render_wipe_confirm(&mut self, ctx: &egui::Context, pal: &ThemePalette) {
        if !self.wipe_confirm_open {
            return;
        }
        let screen = ctx.content_rect();
        let mut open = true;
        let mut confirm = false;
        let mut cancel = false;
        egui::Window::new("Xoá dữ liệu tin nhắn cục bộ")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size(Vec2::new(
                (screen.width() - 24.0).clamp(260.0, 380.0),
                (screen.height() - 32.0).clamp(150.0, 210.0),
            ))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(
                                    "Xoá zalo_history.db và threads_cache.json trên máy này. \
                                     Không thể hoàn tác, và tin nhắn cũ chỉ tải lại được từ đám mây Zalo.",
                                )
                                .size(12.5)
                                .color(pal.text_secondary),
                            )
                            .wrap(),
                        );
                        ui.add_space(4.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new("Phiên đăng nhập trong session.json giữ nguyên.")
                                    .size(12.0)
                                    .color(pal.text_muted),
                            )
                            .wrap(),
                        );
                        ui.add_space(12.0);
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .add_sized(
                                    [140.0, 30.0],
                                    egui::Button::new(
                                        RichText::new("Xoá dữ liệu")
                                            .size(12.5)
                                            .color(pal.danger_text)
                                            .strong(),
                                    )
                                    .fill(pal.danger.linear_multiply(0.12))
                                    .corner_radius(CornerRadius::same(7)),
                                )
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                confirm = true;
                            }
                            if ui
                                .add_sized(
                                    [100.0, 30.0],
                                    egui::Button::new(
                                        RichText::new("Huỷ").size(12.5).color(pal.text_secondary),
                                    )
                                    .fill(pal.bg_input)
                                    .stroke(Stroke::new(1.0_f32, pal.border))
                                    .corner_radius(CornerRadius::same(7)),
                                )
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                cancel = true;
                            }
                        });
                    });
            });
        if confirm {
            self.wipe_confirm_open = false;
            if let Some(tx) = WORKER_TX.get() {
                let _ = tx.send(WorkerCmd::WipeLocalData);
            }
        } else if cancel || !open {
            self.wipe_confirm_open = false;
        }
    }

    pub(super) fn render_logout_confirm(&mut self, ctx: &egui::Context, pal: &ThemePalette) {
        if !self.logout_confirm_open {
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.logout_confirm_open = false;
            return;
        }
        let screen = ctx.content_rect();
        let mut open = true;
        let mut confirm = false;
        let mut cancel = false;
        egui::Window::new("Xác nhận đăng xuất")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size(Vec2::new(
                (screen.width() - 24.0).clamp(260.0, 390.0),
                (screen.height() - 32.0).clamp(165.0, 220.0),
            ))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let acc_label = if self.user_name.trim().is_empty() {
                            "tài khoản hiện tại".to_string()
                        } else {
                            format!("tài khoản \"{}\"", self.user_name)
                        };
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!("Bạn có chắc chắn muốn đăng xuất khỏi {acc_label}?"))
                                    .size(13.0)
                                    .color(pal.text_primary)
                                    .strong(),
                            )
                            .wrap(),
                        );
                        ui.add_space(6.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new(
                                    "Phiên đăng nhập và lịch sử trò chuyện vẫn được lưu trong danh sách tài khoản trên thiết bị để bạn có thể đăng nhập lại chỉ với 1 cú nhấp mà không cần quét lại mã QR.",
                                )
                                .size(12.0)
                                .color(pal.text_secondary),
                            )
                            .wrap(),
                        );
                        ui.add_space(14.0);
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .add_sized(
                                    [140.0, 32.0],
                                    egui::Button::new(
                                        RichText::new("Đăng xuất")
                                            .size(12.5)
                                            .color(pal.danger_text)
                                            .strong(),
                                    )
                                    .fill(pal.danger.linear_multiply(0.14))
                                    .stroke(Stroke::new(1.0_f32, pal.danger.linear_multiply(0.45)))
                                    .corner_radius(CornerRadius::same(7)),
                                )
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                confirm = true;
                            }
                            if ui
                                .add_sized(
                                    [105.0, 32.0],
                                    egui::Button::new(
                                        RichText::new("Hủy").size(12.5).color(pal.text_secondary),
                                    )
                                    .fill(pal.bg_input)
                                    .stroke(Stroke::new(1.0_f32, pal.border))
                                    .corner_radius(CornerRadius::same(7)),
                                )
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                cancel = true;
                            }
                        });
                    });
            });
        if confirm {
            self.logout_confirm_open = false;
            self.settings_modal_open = false;
            self.profile_menu_open = false;
            self.sync_popover_open = false;
            self.sync_btn_rect = None;
            // Lưu note pending và snapshot tài khoản hiện tại trước khi xóa session gốc (#80, #130)
            // để màn hình đăng nhập có thể đăng nhập lại 1-click mà không cần quét lại QR.
            self.flush_group_note_pending();
            if !self.user_uin.is_empty() {
                let _ = crate::account_manager::save_current_account_snapshot(&self.user_uin);
            }
            self.is_logged_in = false;
            self.clear_map_cache_and_viewer();
            self.user_name.clear();
            self.user_uin.clear();
            self.threads.clear();
            self.selected_thread_index = 0;
            self.qr_texture = None;
            self.login_status_msg.clear();
            self.qr_status = "Đang xin mã QR mới…".into();
            self.status_msg = "Đã đăng xuất".into();
            if let Some(tx) = WORKER_TX.get() {
                let _ = tx.send(WorkerCmd::Logout);
                let _ = tx.send(WorkerCmd::RequestQr);
            }
        } else if cancel || !open {
            self.logout_confirm_open = false;
        }
    }

    pub(super) fn render_saved_accounts_on_login(
        &mut self,
        ui: &mut egui::Ui,
        pal: &ThemePalette,
        saved: &[crate::account_manager::AccountProfile],
        max_width: f32,
        inline_in_pane: bool,
    ) {
        if saved.is_empty() {
            return;
        }

        let content_w = max_width.max(180.0);
        let mut switch_to_uin: Option<String> = None;
        let mut delete_uin: Option<String> = None;

        let mut render_inner = |ui: &mut egui::Ui, row_area_w: f32| {
            ui.set_width(row_area_w);
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                ui.label(
                    RichText::new("Tài khoản đã lưu")
                        .font(FontId::new(12.5, crate::gui::theme::font_family_semibold()))
                        .color(pal.text_primary),
                );
                ui.add_space(2.0);
                ui.add(
                    egui::Label::new(
                        RichText::new("Chọn để đăng nhập nhanh không cần quét QR")
                            .size(11.5)
                            .color(pal.text_muted),
                    )
                    .wrap(),
                );
                ui.add_space(10.0);

                let compact_btn = row_area_w < 305.0;
                let max_chars = if row_area_w < 280.0 {
                    13
                } else if row_area_w < 330.0 {
                    17
                } else {
                    22
                };

                let mut render_rows = |ui: &mut egui::Ui| {
                    for (idx, acc) in saved.iter().enumerate() {
                        egui::Frame::NONE
                            .fill(pal.bg_input)
                            .corner_radius(CornerRadius::same(8))
                            .stroke(Stroke::new(1.0_f32, pal.border))
                            .inner_margin(Margin::symmetric(12, 10))
                            .show(ui, |ui| {
                                ui.set_width((row_area_w - 26.0).max(140.0));
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 0.0;
                                    let (av_r, _) = ui.allocate_exact_size(
                                        Vec2::splat(34.0),
                                        Sense::hover(),
                                    );
                                    let disp_name = &acc.display_name;
                                    let av_opt = acc
                                        .avatar
                                        .as_deref()
                                        .map(str::trim)
                                        .filter(|s| !s.is_empty());
                                    paint_user_avatar(
                                        ui.painter(),
                                        av_r.center(),
                                        17.0,
                                        disp_name,
                                        false,
                                        av_opt,
                                        &self.sticker_textures,
                                        &mut self.loading_stickers,
                                    );
                                    ui.add_space(10.0);
                                    ui.vertical(|ui| {
                                        ui.label(
                                            RichText::new(truncate_chars(disp_name, max_chars))
                                                .size(12.8)
                                                .color(pal.text_primary)
                                                .strong(),
                                        );
                                        ui.label(
                                            RichText::new(truncate_chars(
                                                &acc.subtitle(),
                                                max_chars + 2,
                                            ))
                                            .size(11.0)
                                            .color(pal.text_muted),
                                        );
                                    });
                                    ui.with_layout(
                                        Layout::right_to_left(Align::Center),
                                        |ui| {
                                            ui.spacing_mut().item_spacing.x = 0.0;
                                            let (del_rect, del_resp) = ui.allocate_exact_size(
                                                Vec2::splat(30.0),
                                                Sense::click(),
                                            );
                                            if del_resp.hovered() {
                                                ui.painter().rect_filled(
                                                    del_rect,
                                                    CornerRadius::same(6),
                                                    pal.soft_tint(pal.danger),
                                                );
                                                ui.painter().rect_stroke(
                                                    del_rect,
                                                    CornerRadius::same(6),
                                                    Stroke::new(
                                                        1.0_f32,
                                                        pal.soft_stroke(pal.danger),
                                                    ),
                                                    egui::StrokeKind::Middle,
                                                );
                                            }
                                            ui.painter().text(
                                                del_rect.center(),
                                                egui::Align2::CENTER_CENTER,
                                                lucide::TRASH_2,
                                                FontId::proportional(13.5),
                                                if del_resp.hovered() {
                                                    pal.danger_text
                                                } else {
                                                    pal.text_muted
                                                },
                                            );
                                            if del_resp
                                                .on_hover_cursor(CursorIcon::PointingHand)
                                                .on_hover_text("Xóa tài khoản này khỏi thiết bị")
                                                .clicked()
                                            {
                                                delete_uin = Some(acc.uin.clone());
                                            }

                                            ui.add_space(8.0);

                                            let login_btn = egui::Button::new(
                                                RichText::new(if compact_btn {
                                                    "Mở"
                                                } else {
                                                    "Đăng nhập"
                                                })
                                                .size(12.0)
                                                .color(pal.primary_fg)
                                                .strong(),
                                            )
                                            .fill(pal.primary)
                                            .corner_radius(CornerRadius::same(6))
                                            .min_size(Vec2::new(
                                                if compact_btn { 54.0 } else { 82.0 },
                                                30.0,
                                            ));
                                            if ui
                                                .add(login_btn)
                                                .on_hover_cursor(CursorIcon::PointingHand)
                                                .on_hover_text("Đăng nhập ngay bằng phiên đã lưu")
                                                .clicked()
                                            {
                                                switch_to_uin = Some(acc.uin.clone());
                                            }
                                        },
                                    );
                                });
                            });
                        if idx + 1 < saved.len() {
                            ui.add_space(6.0);
                        }
                    }
                };

                if saved.len() > 3 {
                    egui::ScrollArea::vertical()
                        .id_salt("login_saved_accounts_scroll")
                        .max_height(216.0)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            render_rows(ui);
                        });
                } else {
                    render_rows(ui);
                }
            });
        };

        if inline_in_pane {
            render_inner(ui, content_w);
        } else {
            ui.add_space(16.0);
            egui::Frame::NONE
                .fill(pal.bg_elevated)
                .corner_radius(CornerRadius::same(12))
                .stroke(Stroke::new(1.0_f32, pal.border))
                .inner_margin(Margin::symmetric(16, 14))
                .show(ui, |ui| {
                    render_inner(ui, (content_w - 32.0).max(160.0));
                });
        }

        if let Some(target_uin) = switch_to_uin {
            self.pending_add_account_uin = None;
            self.status_msg = "Đang khôi phục phiên đăng nhập đã lưu…".into();
            if let Some(tx) = WORKER_TX.get() {
                let _ = tx.send(WorkerCmd::SwitchAccount { target_uin });
            }
        }
        if let Some(uin) = delete_uin {
            match crate::account_manager::delete_saved_account(&uin) {
                Ok(()) => self.show_toast("Đã xóa tài khoản đã lưu khỏi thiết bị"),
                Err(e) => self.show_toast(format!("⚠️ {e}")),
            }
            self.refresh_saved_credentials_cache();
        }
    }

    pub(super) fn render_forward_dialog(&mut self, ctx: &egui::Context, pal: &ThemePalette) {
        let Some(ref fwd_msg) = self.forward_msg else {
            return;
        };
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.forward_msg = None;
            self.forward_selected_ids.clear();
            self.forward_note.clear();
            self.forward_filter.clear();
            self.forward_category = None;
            return;
        }

        let is_photo_msg = fwd_msg.kind == crate::message_model::MessageKind::Photo
            || fwd_msg.text.trim().starts_with("[Hình ảnh]");
        let is_file_msg = fwd_msg.kind == crate::message_model::MessageKind::File
            || fwd_msg.text.trim().starts_with("[Tập tin]");
        let is_sticker_msg = fwd_msg.sticker_id.is_some()
            || fwd_msg.kind == crate::message_model::MessageKind::Sticker;
        let photo_tkey = if is_photo_msg {
            photo_primary_url(fwd_msg).map(crate::gui::thumb_cache_key)
        } else {
            None
        };
        let preview_title = if is_photo_msg {
            "Chia sẻ hình ảnh".to_string()
        } else if is_sticker_msg {
            "Chia sẻ nhãn dán".to_string()
        } else if is_file_msg {
            "Chia sẻ tập tin".to_string()
        } else {
            truncate_chars(fwd_msg.text.trim(), 72).into_owned()
        };
        let preview_sub = if is_photo_msg {
            fwd_msg
                .text
                .trim()
                .strip_prefix("[Hình ảnh]")
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| truncate_chars(s, 64).into_owned())
        } else if is_file_msg {
            fwd_msg
                .text
                .trim()
                .strip_prefix("[Tập tin]")
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| truncate_chars(s, 64).into_owned())
        } else {
            None
        };

        let q_trim = self.forward_filter.trim();
        let q_lower = q_trim.to_lowercase();
        let q_folded = fold_vn_search(q_trim);

        struct FwdCandidate {
            id: String,
            name: String,
            avatar: Option<String>,
            is_group: bool,
            is_cloud: bool,
            has_activity: bool,
            is_placeholder: bool,
            last_ts_ms: i64,
            cat_dot: Option<Color32>,
        }

        let mut candidates: Vec<FwdCandidate> = self
            .threads
            .iter()
            .filter_map(|t| {
                let hidden_locked = self.is_thread_hidden(&t.id, t.presentation.hidden)
                    && !self.unlocked_hidden_threads.contains(&t.id);
                if hidden_locked {
                    return None;
                }
                let is_cloud = t.name.contains("Cloud của tôi");
                let has_activity = !t.messages.is_empty()
                    || !t.preview.trim().is_empty()
                    || is_cloud;
                let is_placeholder = crate::chat::is_placeholder_thread_name(&t.name, &t.id);
                if is_placeholder && !has_activity {
                    return None;
                }
                match self.forward_tab {
                    1 if !t.is_group => return None,
                    2 if t.is_group || is_cloud || t.presentation.is_oa == Some(true) => {
                        return None;
                    }
                    _ => {}
                }
                let label_opt = self.settings.thread_labels.get(&t.id).map(String::as_str);
                if let Some(ref cat) = self.forward_category {
                    if label_opt != Some(cat.as_str()) {
                        return None;
                    }
                }
                if !q_lower.is_empty()
                    && !matches_vn_query(&t.name, &q_lower, &q_folded)
                    && !t.id.to_lowercase().contains(&q_lower)
                {
                    return None;
                }
                let cat_dot = label_opt.map(|lbl| match lbl {
                    "Khách hàng" => Color32::from_rgb(239, 68, 68),
                    "Gia đình" => Color32::from_rgb(34, 197, 94),
                    "Công việc" => Color32::from_rgb(249, 115, 22),
                    "Bạn bè" => Color32::from_rgb(168, 85, 247),
                    "Trả lời sau" => Color32::from_rgb(234, 179, 8),
                    _ => Color32::from_rgb(59, 130, 246),
                });
                let last_ts_ms = t
                    .messages
                    .last()
                    .map(|m| normalize_ts_ms(m.ts))
                    .unwrap_or(0);
                Some(FwdCandidate {
                    id: t.id.clone(),
                    name: t.name.clone(),
                    avatar: t.avatar.clone(),
                    is_group: t.is_group,
                    is_cloud,
                    has_activity,
                    is_placeholder,
                    last_ts_ms,
                    cat_dot,
                })
            })
            .collect();

        candidates.sort_by(|a, b| {
            b.is_cloud
                .cmp(&a.is_cloud)
                .then_with(|| b.has_activity.cmp(&a.has_activity))
                .then_with(|| a.is_placeholder.cmp(&b.is_placeholder))
                .then_with(|| b.last_ts_ms.cmp(&a.last_ts_ms))
                .then_with(|| a.name.cmp(&b.name))
        });

        let screen = ctx.content_rect();
        let mut close_modal = false;
        let mut submit_share = false;

        egui::Area::new(Id::new("forward_share_modal_scrim"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (bg_r, bg_resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter().rect_filled(
                    bg_r,
                    CornerRadius::ZERO,
                    Color32::from_black_alpha(if pal.is_dark { 170 } else { 115 }),
                );
                if bg_resp.clicked() {
                    close_modal = true;
                }
            });

        let win_w = (screen.width() - 24.0).clamp(320.0, 470.0);
        let win_h = (screen.height() - 32.0).clamp(400.0, 590.0);
        egui::Window::new("forward_share_modal_win")
            .order(egui::Order::Foreground)
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size(Vec2::new(win_w, win_h))
            .frame(
                egui::Frame::NONE
                    .fill(pal.bg_elevated)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .corner_radius(CornerRadius::same(12))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 14],
                        blur: 36,
                        spread: 4,
                        color: Color32::from_black_alpha(if pal.is_dark { 160 } else { 45 }),
                    })
                    .inner_margin(Margin::symmetric(18, 16)),
            )
            .show(ctx, |ui| {
                let inner_w = (win_w - 36.0).max(240.0);
                ui.set_min_width(inner_w);
                ui.set_max_width(inner_w);

                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Chia sẻ")
                            .size(16.0)
                            .color(pal.text_primary)
                            .strong(),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let (cr, c_resp) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
                        if c_resp.hovered() {
                            ui.painter().rect_filled(cr, CornerRadius::same(6), pal.bg_hover);
                        }
                        draw_lucide_icon(
                            ui.painter(),
                            cr.center(),
                            lucide::X,
                            14.5,
                            if c_resp.hovered() {
                                pal.text_primary
                            } else {
                                pal.text_secondary
                            },
                        );
                        if c_resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                            close_modal = true;
                        }
                    });
                });
                ui.add_space(6.0);
                context_menu_divider(ui, pal);
                ui.add_space(6.0);

                egui::Frame::NONE
                    .fill(pal.bg_input)
                    .stroke(Stroke::new(1.2_f32, pal.border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(10, 4))
                    .show(ui, |ui| {
                        ui.set_min_width((inner_w - 20.0).max(160.0));
                        ui.horizontal(|ui| {
                            let (sr, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                            draw_lucide_icon(
                                ui.painter(),
                                sr.center(),
                                lucide::SEARCH,
                                13.5,
                                pal.text_muted,
                            );
                            ui.add(
                                egui::TextEdit::singleline(&mut self.forward_filter)
                                    .frame(egui::Frame::NONE)
                                    .desired_width((inner_w - 48.0).max(120.0))
                                    .hint_text("Tìm kiếm…"),
                            );
                        });
                    });
                ui.add_space(8.0);

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    for (tab_idx, tab_lbl) in [
                        (0_u8, "Gần đây"),
                        (1_u8, "Nhóm trò chuyện"),
                        (2_u8, "Bạn bè"),
                    ] {
                        let active = self.forward_tab == tab_idx;
                        let txt_col = if active {
                            pal.primary
                        } else {
                            pal.text_secondary
                        };
                        let galley = ui.fonts_mut(|f| {
                            f.layout_no_wrap(
                                tab_lbl.to_string(),
                                FontId::proportional(13.0),
                                txt_col,
                            )
                        });
                        let (tr, tresp) = ui.allocate_exact_size(
                            Vec2::new(galley.size().x + 4.0, 26.0),
                            Sense::click(),
                        );
                        ui.painter().text(
                            Pos2::new(tr.center().x, tr.top() + 10.0),
                            egui::Align2::CENTER_CENTER,
                            tab_lbl,
                            FontId::proportional(13.0),
                            if tresp.hovered() && !active {
                                pal.text_primary
                            } else {
                                txt_col
                            },
                        );
                        if active {
                            let bar = Rect::from_min_max(
                                Pos2::new(tr.left(), tr.bottom() - 2.5),
                                Pos2::new(tr.right(), tr.bottom()),
                            );
                            ui.painter().rect_filled(bar, CornerRadius::same(2), pal.primary);
                        }
                        if tresp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                            self.forward_tab = tab_idx;
                        }
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let sel_cat = self.forward_category.as_deref().unwrap_or("Phân loại");
                        egui::ComboBox::from_id_salt("forward_category_filter_combo")
                            .selected_text(sel_cat)
                            .width(116.0)
                            .show_ui(ui, |ui| {
                                if ui
                                    .selectable_label(self.forward_category.is_none(), "Tất cả")
                                    .clicked()
                                {
                                    self.forward_category = None;
                                }
                                for cat in [
                                    "Khách hàng",
                                    "Gia đình",
                                    "Công việc",
                                    "Bạn bè",
                                    "Trả lời sau",
                                    "Đồng nghiệp",
                                ] {
                                    let is_cur = self.forward_category.as_deref() == Some(cat);
                                    if ui.selectable_label(is_cur, cat).clicked() {
                                        self.forward_category = Some(cat.to_string());
                                    }
                                }
                            });
                    });
                });
                context_menu_divider(ui, pal);

                let list_h = (win_h - 292.0).max(130.0);
                egui::ScrollArea::vertical()
                    .id_salt("forward_share_candidates_scroll")
                    .max_height(list_h)
                    .min_scrolled_height(list_h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_min_width(inner_w - 8.0);
                        if candidates.is_empty() {
                            ui.add_space((list_h * 0.32).max(20.0));
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    RichText::new("Không tìm thấy người dùng hoặc nhóm phù hợp")
                                        .size(12.8)
                                        .color(pal.text_muted),
                                );
                            });
                        } else {
                            let row_w = (ui.available_width() - 4.0).max(200.0);
                            for c in &candidates {
                                let selected =
                                    self.forward_selected_ids.iter().any(|s| s == &c.id);
                                let (row_r, row_resp) =
                                    ui.allocate_exact_size(Vec2::new(row_w, 48.0), Sense::click());
                                if selected || row_resp.hovered() {
                                    ui.painter().rect_filled(
                                        row_r,
                                        CornerRadius::same(8),
                                        if selected {
                                            pal.bg_selected
                                        } else {
                                            pal.bg_hover
                                        },
                                    );
                                }

                                let cb_r = Rect::from_center_size(
                                    Pos2::new(row_r.left() + 14.0, row_r.center().y),
                                    Vec2::splat(17.0),
                                );
                                if selected {
                                    ui.painter().rect_filled(
                                        cb_r,
                                        CornerRadius::same(4),
                                        pal.primary,
                                    );
                                    draw_lucide_icon(
                                        ui.painter(),
                                        cb_r.center(),
                                        lucide::CHECK,
                                        11.0,
                                        pal.primary_fg,
                                    );
                                } else {
                                    ui.painter().rect_stroke(
                                        cb_r,
                                        CornerRadius::same(4),
                                        Stroke::new(1.2_f32, pal.border),
                                        egui::StrokeKind::Middle,
                                    );
                                }

                                let av_c = Pos2::new(row_r.left() + 48.0, row_r.center().y);
                                if c.is_cloud {
                                    ui.painter().circle_filled(av_c, 17.0, pal.primary);
                                    draw_lucide_icon(
                                        ui.painter(),
                                        av_c,
                                        lucide::FOLDER_OPEN,
                                        15.5,
                                        pal.primary_fg,
                                    );
                                } else {
                                    paint_user_avatar(
                                        ui.painter(),
                                        av_c,
                                        17.0,
                                        &c.name,
                                        c.is_group,
                                        c.avatar.as_deref(),
                                        &self.sticker_textures,
                                        &mut self.loading_stickers,
                                    );
                                }

                                let mut right_reserve = 12.0_f32;
                                if let Some(dot_col) = c.cat_dot {
                                    ui.painter().circle_filled(
                                        Pos2::new(row_r.right() - 12.0, row_r.center().y),
                                        4.5,
                                        dot_col,
                                    );
                                    right_reserve += 16.0;
                                }
                                if c.is_group {
                                    right_reserve += 42.0;
                                    ui.painter().text(
                                        Pos2::new(row_r.right() - right_reserve + 32.0, row_r.center().y),
                                        egui::Align2::RIGHT_CENTER,
                                        "Nhóm",
                                        FontId::proportional(11.0),
                                        pal.text_muted,
                                    );
                                }

                                let name_x = row_r.left() + 76.0;
                                let name_avail = (row_r.right() - name_x - right_reserve).max(40.0);
                                let name_font = FontId::proportional(13.5);
                                let disp_name = super::workspace::fit_text_to_width(
                                    ui,
                                    &c.name,
                                    &name_font,
                                    name_avail,
                                );
                                ui.painter().text(
                                    Pos2::new(name_x, row_r.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    disp_name,
                                    name_font,
                                    pal.text_primary,
                                );

                                if row_resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                    if let Some(pos) =
                                        self.forward_selected_ids.iter().position(|s| s == &c.id)
                                    {
                                        self.forward_selected_ids.remove(pos);
                                    } else {
                                        self.forward_selected_ids.push(c.id.clone());
                                    }
                                }
                            }
                        }
                    });

                ui.add_space(8.0);
                egui::Frame::NONE
                    .fill(settings_btn_fill_secondary(pal))
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(12, 9))
                    .show(ui, |ui| {
                        ui.set_min_width((inner_w - 24.0).max(160.0));
                        ui.horizontal(|ui| {
                            let (thumb_r, _) =
                                ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
                            let rendered_thumb = photo_tkey
                                .as_ref()
                                .and_then(|k| self.sticker_textures.get(k))
                                .is_some_and(|tex| {
                                    ui.painter().image(
                                        tex.id(),
                                        thumb_r,
                                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                        Color32::WHITE,
                                    );
                                    true
                                });
                            if !rendered_thumb {
                                ui.painter().rect_filled(
                                    thumb_r,
                                    CornerRadius::same(6),
                                    pal.soft_tint(pal.primary),
                                );
                                let ic = if is_photo_msg {
                                    lucide::IMAGE
                                } else if is_sticker_msg {
                                    lucide::SMILE
                                } else if is_file_msg {
                                    lucide::FILE_TEXT
                                } else {
                                    lucide::FORWARD
                                };
                                draw_lucide_icon(
                                    ui.painter(),
                                    thumb_r.center(),
                                    ic,
                                    16.0,
                                    pal.primary_hover,
                                );
                            }
                            ui.add_space(6.0);
                            ui.vertical(|ui| {
                                ui.set_max_width((inner_w - 86.0).max(120.0));
                                ui.label(
                                    RichText::new(&preview_title)
                                        .size(13.0)
                                        .color(pal.text_primary)
                                        .strong(),
                                );
                                if let Some(ref sub) = preview_sub {
                                    ui.label(
                                        RichText::new(sub)
                                            .size(11.8)
                                            .color(pal.text_secondary),
                                    );
                                }
                            });
                        });
                    });

                ui.add_space(8.0);
                ui.add_sized(
                    [inner_w, 34.0],
                    egui::TextEdit::singleline(&mut self.forward_note)
                        .vertical_align(Align::Center)
                        .hint_text("Nhập tin nhắn…"),
                );

                ui.add_space(8.0);
                context_menu_divider(ui, pal);
                ui.add_space(6.0);

                let sel_cnt = self.forward_selected_ids.len();
                let share_lbl = if sel_cnt > 0 {
                    format!("Chia sẻ ({sel_cnt})")
                } else {
                    "Chia sẻ".to_string()
                };
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_enabled_ui(sel_cnt > 0, |ui| {
                            if settings_btn_primary(ui, share_lbl, pal).clicked() {
                                submit_share = true;
                            }
                        });
                        if settings_btn_secondary(ui, "Huỷ", pal).clicked() {
                            close_modal = true;
                        }
                    });
                });
            });

        if submit_share {
            let selected_targets: Vec<(String, bool, String)> = self
                .forward_selected_ids
                .iter()
                .filter_map(|sid| {
                    self.threads
                        .iter()
                        .find(|t| &t.id == sid)
                        .map(|t| (t.id.clone(), t.is_group, t.name.clone()))
                })
                .collect();
            let note_text = self.forward_note.trim().to_string();
            if let (Some(msg), Some(tx)) = (self.forward_msg.take(), WORKER_TX.get()) {
                let count = selected_targets.len();
                let single_name = selected_targets.first().map(|(_, _, n)| n.clone());
                for (target_id, target_is_group, target_name) in selected_targets {
                    let _ = tx.send(WorkerCmd::Forward {
                        target_id: target_id.clone(),
                        target_is_group,
                        msg: msg.clone(),
                        target_name,
                    });
                    if !note_text.is_empty() {
                        let _ = tx.send(WorkerCmd::SendMessage {
                            to_id: target_id,
                            text: note_text.clone(),
                            is_group: target_is_group,
                            mentions: Vec::new(),
                        });
                    }
                }
                let toast_txt = if count == 1 {
                    format!(
                        "Đang chuyển tiếp tới {}…",
                        single_name.unwrap_or_else(|| "hội thoại".to_string())
                    )
                } else {
                    format!("Đang chuyển tiếp tới {count} hội thoại…")
                };
                self.show_toast(toast_txt.clone());
                self.status_msg = toast_txt;
                self.forward_selected_ids.clear();
                self.forward_note.clear();
                self.forward_filter.clear();
                self.forward_category = None;
                ctx.request_repaint();
            }
        } else if close_modal {
            self.forward_msg = None;
            self.forward_selected_ids.clear();
            self.forward_note.clear();
            self.forward_filter.clear();
            self.forward_category = None;
        }
    }

    pub(super) fn render_mention_profile_sheet(&mut self, ctx: &egui::Context, pal: &ThemePalette) {
        let Some(sheet) = self.mention_profile_sheet.clone() else {
            return;
        };

        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.mention_profile_sheet = None;
            return;
        }

        let screen = ctx.content_rect();
        egui::Area::new(Id::new("mention_profile_sheet_backdrop"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (_, bg_resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter().rect_filled(
                    screen,
                    CornerRadius::ZERO,
                    Color32::from_rgba_unmultiplied(0, 0, 0, 125),
                );
                if bg_resp.clicked() {
                    self.mention_profile_sheet = None;
                }
            });

        let mut close_sheet = false;
        let mut action_view_profile = false;
        let mut action_open_dm = false;
        let mut action_call_free = false;
        let mut action_insert_mention = false;
        let card_w = 312.0_f32.min((screen.width() - 32.0).max(240.0));
        let is_self_account = !sheet.uid.is_empty() && sheet.uid == self.user_uin;
        let can_view_profile = !sheet.uid.is_empty();
        let can_dm_or_call = !sheet.uid.is_empty() && !is_self_account;
        let can_tag = sheet.is_group_context && !sheet.name.is_empty();

        let sheet_shadow = egui::epaint::Shadow {
            offset: [0, 12],
            blur: 32,
            spread: 2,
            color: Color32::from_black_alpha(if pal.is_dark { 150 } else { 42 }),
        };

        egui::Area::new(Id::new("mention_profile_sheet_card"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width(card_w);
                ui.spacing_mut().item_spacing = Vec2::ZERO;

                egui::Frame::NONE
                    .fill(pal.bg_elevated)
                    .corner_radius(CornerRadius::same(16))
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .shadow(sheet_shadow)
                    .inner_margin(Margin::ZERO)
                    .show(ui, |ui| {
                        ui.set_width(card_w);
                        ui.vertical_centered(|ui| {
                            ui.add_space(18.0);
                            let (av_rect, _) =
                                ui.allocate_exact_size(Vec2::splat(60.0), Sense::hover());
                            paint_user_avatar(
                                ui.painter(),
                                av_rect.center(),
                                28.0,
                                &sheet.name,
                                false,
                                sheet.avatar.as_deref(),
                                &self.sticker_textures,
                                &mut self.loading_stickers,
                            );
                            if matches!(sheet.role_kind.as_str(), "creator" | "admin") {
                                let badge_c = av_rect.center() + Vec2::new(19.0, 19.0);
                                let badge_col = if sheet.role_kind == "creator" {
                                    Color32::from_rgb(245, 158, 11)
                                } else {
                                    Color32::from_rgb(148, 163, 184)
                                };
                                ui.painter().circle_filled(badge_c, 10.0, pal.bg_elevated);
                                ui.painter().circle_filled(badge_c, 8.5, Color32::from_rgb(71, 85, 105));
                                draw_lucide_icon(ui.painter(), badge_c, lucide::SHIELD_CHECK, 9.5, badge_col);
                            }
                            ui.add_space(10.0);
                            ui.label(
                                RichText::new(&sheet.name)
                                    .size(16.5)
                                    .color(pal.text_primary)
                                    .strong(),
                            );
                            ui.add_space(3.0);
                            ui.label(
                                RichText::new(&sheet.role_label)
                                    .size(12.5)
                                    .color(pal.text_secondary),
                            );
                            ui.add_space(16.0);
                        });

                        let mut draw_row = |label: &str| -> bool {
                            let (r, resp) =
                                ui.allocate_exact_size(Vec2::new(card_w, 44.0), Sense::click());
                            ui.painter().line_segment(
                                [Pos2::new(r.left(), r.top()), Pos2::new(r.right(), r.top())],
                                Stroke::new(1.0_f32, pal.border),
                            );
                            if resp.hovered() {
                                ui.painter().rect_filled(r, CornerRadius::ZERO, pal.bg_hover);
                            }
                            ui.painter().text(
                                r.center(),
                                egui::Align2::CENTER_CENTER,
                                label,
                                FontId::proportional(14.5),
                                pal.link_text,
                            );
                            resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
                        };

                        if can_view_profile && draw_row("Xem trang cá nhân") {
                            action_view_profile = true;
                        }
                        if can_dm_or_call && draw_row("Nhắn tin riêng") {
                            action_open_dm = true;
                        }
                        if can_dm_or_call && draw_row("Gọi Zalo miễn phí") {
                            action_call_free = true;
                        }
                        if can_tag && draw_row("Nhắc tên trong nhóm") {
                            action_insert_mention = true;
                        }
                    });

                ui.add_space(8.0);
                egui::Frame::NONE
                    .fill(pal.bg_elevated)
                    .corner_radius(CornerRadius::same(14))
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .shadow(sheet_shadow)
                    .inner_margin(Margin::ZERO)
                    .show(ui, |ui| {
                        let (r, resp) =
                            ui.allocate_exact_size(Vec2::new(card_w, 44.0), Sense::click());
                        if resp.hovered() {
                            ui.painter()
                                .rect_filled(r, CornerRadius::same(14), pal.bg_hover);
                        }
                        ui.painter().text(
                            r.center(),
                            egui::Align2::CENTER_CENTER,
                            "Hủy",
                            FontId::proportional(14.5),
                            pal.primary,
                        );
                        if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                            close_sheet = true;
                        }
                    });
            });

        if action_view_profile {
            let uid = sheet.uid.clone();
            self.feed_modal_open = true;
            self.feed_modal_tab = FeedModalTab::Profile;
            self.feed_target_uid = uid.clone();
            self.feed_loading_profile = true;
            self.feed_profile_error = None;
            self.trigger_feed_timeline_load();
            if let Some(tx) = WORKER_TX.get() {
                let _ = tx.send(WorkerCmd::FetchSocialProfile { target_uid: uid });
            }
            close_sheet = true;
        } else if action_open_dm {
            let uid = sheet.uid.clone();
            if let Some(idx) = self.threads.iter().position(|t| t.id == uid && !t.is_group) {
                self.switch_thread_with_draft(idx);
            } else {
                let prev = self.selected_thread_index;
                let had_threads = !self.threads.is_empty();
                self.threads.insert(
                    0,
                    Thread {
                        presentation: Default::default(),
                        unread: Default::default(),
                        id: uid,
                        name: sheet.name.clone(),
                        preview: "Bắt đầu cuộc trò chuyện".to_string(),
                        time: crate::ui::clock(),
                        avatar: sheet.avatar.clone(),
                        is_group: false,
                        messages: Vec::new(),
                        vanish: None,
                    },
                );
                if had_threads {
                    self.selected_thread_index = prev.saturating_add(1);
                }
                self.switch_thread_with_draft(0);
                self.persist_threads_async();
            }
            self.show_toast(format!("Đã mở cuộc trò chuyện với {}", sheet.name));
            close_sheet = true;
        } else if action_call_free {
            self.start_outgoing_call(
                sheet.uid.clone(),
                sheet.name.clone(),
                false,
                false,
                "Đang kết nối cuộc gọi thoại…".into(),
            );
            close_sheet = true;
        } else if action_insert_mention {
            let already_tagged = !sheet.uid.trim().is_empty()
                && self.composer_mentions.iter().any(|m| m.uid == sheet.uid)
                && crate::chat::has_exact_mention_tag(&self.input_message, &sheet.name);
            if !already_tagged {
                let tag = format!("@{} ", sheet.name);
                if !self.input_message.is_empty() && !self.input_message.ends_with(' ') {
                    self.input_message.push(' ');
                }
                let char_start = self.input_message.chars().count();
                self.input_message.push_str(&tag);
                self.composer_prev_text = self.input_message.clone();
                // Keep the caret after the appended tag instead of at its old
                // index (in front of the tag name). Target the thread that
                // owns the modified draft (the selected thread): `sheet` may
                // still reference the previous thread if the user switched
                // threads while it was open (e.g. via a Windows notification).
                let composer_tid = self
                    .threads
                    .get(self.selected_thread_index)
                    .map(|t| t.id.clone())
                    .filter(|tid| !tid.trim().is_empty())
                    .unwrap_or_else(|| sheet.thread_id.clone());
                if !composer_tid.is_empty() {
                    let composer_id = Id::new(("chat_composer_input", composer_tid));
                    if let Some(mut st) = egui::TextEdit::load_state(ctx, composer_id) {
                        let end_char = self.input_message.chars().count();
                        let cc = egui::text::CCursor::new(end_char);
                        st.cursor
                            .set_char_range(Some(egui::text::CCursorRange::one(cc)));
                        st.store(ctx, composer_id);
                    }
                }
                if !sheet.uid.trim().is_empty() {
                    self.composer_mentions.push(crate::chat::ComposerMention {
                        uid: sheet.uid.clone(),
                        display_name: sheet.name.clone(),
                        char_start: Some(char_start),
                    });
                }
            }
            self.composer_focus_pending = true;
            close_sheet = true;
        }

        if close_sheet {
            self.mention_profile_sheet = None;
            ctx.request_repaint();
        }
    }

    pub(super) fn render_image_viewer_modal(&mut self, ctx: &egui::Context, pal: &ThemePalette) {
        let Some(mut viewer) = self.image_viewer.clone() else {
            return;
        };

        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            if let Some(ref hk) = viewer.hd_tex_key {
                self.sticker_textures.remove(hk);
                self.texture_lru.remove(hk);
            }
            let preview_key = crate::gui::viewer_preview_key(&viewer.tex_key);
            self.sticker_textures.remove(&preview_key);
            self.texture_lru.remove(&preview_key);
            self.image_viewer = None;
            return;
        }
        let mut open_print_from_shortcut =
            !viewer.full_url.is_empty() && ctx.input(|i| i.modifiers.command && i.key_pressed(Key::P));
        let copy_image_from_shortcut = !viewer.full_url.is_empty()
            && !ctx.egui_wants_keyboard_input()
            && ctx.input(|i| i.modifiers.command && i.key_pressed(Key::C));

        // First frame: collect the conversation's photos so the user can browse them.
        if viewer.gallery.is_empty() {
            let gallery = self.build_photo_gallery();
            match gallery.iter().position(|g| g.tex_key == viewer.tex_key) {
                Some(i) => {
                    viewer.gallery = gallery;
                    viewer.gallery_index = i;
                    self.prefetch_gallery_neighbours(&viewer);
                }
                // Opened from elsewhere (feed, media drawer…): browse just this photo.
                None => {
                    viewer.gallery = vec![GalleryPhoto {
                        tex_key: viewer.tex_key.clone(),
                        thumb_url: String::new(),
                        full_url: viewer.full_url.clone(),
                        title: viewer.title.clone(),
                        sender: viewer.sender.clone(),
                        time: viewer.time.clone(),
                    }];
                    viewer.gallery_index = 0;
                }
            }
        }
        let gallery_len = viewer.gallery.len();
        let mut go_to: Option<usize> = None;
        if gallery_len > 1 {
            let (left, right) =
                ctx.input(|i| (i.key_pressed(Key::ArrowLeft), i.key_pressed(Key::ArrowRight)));
            if left && viewer.gallery_index > 0 {
                go_to = Some(viewer.gallery_index - 1);
            } else if right && viewer.gallery_index + 1 < gallery_len {
                go_to = Some(viewer.gallery_index + 1);
            }
        }
        // Thumbnail strip: up to 11 photos centred on the current one.
        let strip: Vec<(usize, Option<egui::TextureHandle>)> = if gallery_len > 1 {
            let half = 5usize;
            let start = viewer
                .gallery_index
                .saturating_sub(half)
                .min(gallery_len.saturating_sub(half * 2 + 1));
            let end = (start + half * 2 + 1).min(gallery_len);
            (start..end)
                .map(|i| {
                    let key = &viewer.gallery[i].tex_key;
                    let tex = self.sticker_textures.get(key).cloned();
                    // Strip thumbnails on screen must count as used, or the cache evicts them
                    // the moment another image loads and they reload every frame.
                    if tex.is_some() {
                        crate::gui::mark_texture_used(key);
                    }
                    (i, tex)
                })
                .collect()
        } else {
            Vec::new()
        };
        let strip_missing: Vec<(String, String)> = strip
            .iter()
            .filter(|(_, t)| t.is_none())
            .map(|(i, _)| &viewer.gallery[*i])
            .filter(|g| !g.thumb_url.is_empty())
            .map(|g| (g.tex_key.clone(), g.thumb_url.clone()))
            .collect();
        for (key, url) in strip_missing {
            self.request_sticker_image(key, url);
        }

        let screen_rect = ctx.content_rect();
        // Start below the 32px custom frameless title bar so window controls stay accessible
        let viewer_top = (screen_rect.top() + 32.0).min(screen_rect.bottom());
        let toolbar_h = 46.0_f32;
        let toolbar_rect = Rect::from_min_max(
            Pos2::new(screen_rect.left(), viewer_top),
            Pos2::new(
                screen_rect.right(),
                (viewer_top + toolbar_h).min(screen_rect.bottom()),
            ),
        );
        let stage_area_rect = Rect::from_min_max(
            Pos2::new(screen_rect.left(), toolbar_rect.bottom()),
            screen_rect.max,
        );
        let mut should_close = false;

        if image_viewer_should_request_hd(
            viewer.hd_tex_key.as_deref(),
            &viewer.full_url,
            &self.sticker_textures,
            &self.loading_stickers,
            &self.failed_stickers,
            crate::clock::monotonic_now(),
        ) {
            viewer.hd_tex_key = self.request_hd_texture(&viewer.full_url);
        }
        if !self.sticker_textures.contains_key(&viewer.tex_key) {
            if let Some(thumb_url) = viewer
                .gallery
                .get(viewer.gallery_index)
                .filter(|g| g.tex_key == viewer.tex_key && !g.thumb_url.is_empty())
                .map(|g| g.thumb_url.as_str())
            {
                self.request_sticker_image(viewer.tex_key.clone(), thumb_url.to_string());
            }
        }

        // Without an HD file (expired link, unsupported host) show the saved preview at full
        // size: the chat texture is only as large as the bubble.
        let preview_key = crate::gui::viewer_preview_key(&viewer.tex_key);
        let hd_failed = viewer
            .hd_tex_key
            .as_ref()
            .is_none_or(|hk| self.failed_stickers.contains_key(hk));
        if hd_failed {
            // Image files are not part of the gallery, so their thumbnail URL is unknown here.
            let url = viewer
                .gallery
                .get(viewer.gallery_index)
                .filter(|g| g.tex_key == viewer.tex_key && !g.thumb_url.is_empty())
                .map_or(crate::gui::SAVED_PREVIEW_URL, |g| g.thumb_url.as_str())
                .to_string();
            self.request_sticker_image(preview_key.clone(), url);
        }
        let active_tex = if let Some(tex) = viewer
            .hd_tex_key
            .as_ref()
            .into_iter()
            .chain(std::iter::once(&preview_key))
            .find_map(|key| self.sticker_textures.get(key).map(|t| (key.as_str(), t)))
        {
            crate::gui::mark_texture_used(tex.0);
            Some(tex.1.clone())
        } else if let Some(tex) = self.sticker_textures.get(&viewer.tex_key) {
            crate::gui::mark_texture_used(&viewer.tex_key);
            Some(tex.clone())
        } else {
            None
        };

        let max_stage_w = (stage_area_rect.width() - 48.0).max(160.0);
        let max_stage_h = (stage_area_rect.height() - 36.0).max(120.0);

        let (base_w, base_h, natural_dims) = if let Some(ref tex) = active_tex {
            let [tw, th] = tex.size();
            let (bw, bh) = image_viewer_fit_base_size(tw, th, max_stage_w, max_stage_h);
            (bw, bh, Some((tw, th)))
        } else {
            (340.0_f32.min(max_stage_w), 220.0_f32.min(max_stage_h), None)
        };

        // Mouse-wheel zoom around cursor using raw_scroll_delta only (smooth_scroll_delta replays one notch over multiple frames).
        let scroll_y = ctx.input(|i| i.smooth_scroll_delta.y);
        let notch = 40.0_f32;
        let accum_id = Id::new("image_viewer_wheel_zoom_accum");
        let accum = ctx.data(|d| d.get_temp::<f32>(accum_id).unwrap_or(0.0));
        let (new_zoom, accum) = image_viewer_wheel_zoom(viewer.zoom, accum, scroll_y, notch);
        ctx.data_mut(|d| d.insert_temp(accum_id, accum));
        if new_zoom != viewer.zoom {
            let old_zoom = viewer.zoom;
            if let Some(ptr) = ctx.input(|i| i.pointer.hover_pos()) {
                if stage_area_rect.contains(ptr) {
                    let rel = ptr - (stage_area_rect.center() + viewer.pan);
                    viewer.pan -= rel * (new_zoom / old_zoom - 1.0);
                }
            }
            viewer.zoom = new_zoom;
        }

        let (disp_w, disp_h) = image_viewer_display_size(base_w, base_h, viewer.zoom);

        // Clamp pan so the image stays centered when <= stage size, and pans within bounds when enlarged
        let max_pan_x = ((disp_w - stage_area_rect.width() + 40.0) * 0.5).max(0.0);
        let max_pan_y = ((disp_h - stage_area_rect.height() + 40.0) * 0.5).max(0.0);
        viewer.pan.x = viewer.pan.x.clamp(-max_pan_x, max_pan_x);
        viewer.pan.y = viewer.pan.y.clamp(-max_pan_y, max_pan_y);

        // 1. Unified Clipped Stage Canvas (never uses a floating Area at img_pos so it NEVER shifts left!)
        egui::Area::new(Id::new("image_viewer_backdrop"))
            .order(egui::Order::Foreground)
            .constrain(false)
            .fixed_pos(stage_area_rect.min)
            .show(ctx, |ui| {
                let (bg_rect, bg_resp) =
                    ui.allocate_exact_size(stage_area_rect.size(), Sense::click_and_drag());
                let painter = ui.painter().with_clip_rect(bg_rect);
                let bg_col = if pal.is_dark {
                    Color32::from_rgba_unmultiplied(24, 26, 31, 244)
                } else {
                    Color32::from_rgba_unmultiplied(24, 28, 36, 228)
                };
                painter.rect_filled(bg_rect, CornerRadius::ZERO, bg_col);

                let img_center = bg_rect.center() + viewer.pan;
                let img_rect = Rect::from_center_size(img_center, Vec2::new(disp_w, disp_h));

                if let Some(ref tex) = active_tex {
                    painter.image(
                        tex.id(),
                        img_rect,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                    painter.rect_stroke(img_rect, CornerRadius::ZERO, Stroke::new(1.0_f32, pal.border), egui::StrokeKind::Middle);

                    if bg_resp.dragged_by(egui::PointerButton::Primary) {
                        viewer.pan += bg_resp.drag_delta();
                        viewer.pan.x = viewer.pan.x.clamp(-max_pan_x, max_pan_x);
                        viewer.pan.y = viewer.pan.y.clamp(-max_pan_y, max_pan_y);
                        ctx.set_cursor_icon(CursorIcon::Grabbing);
                    } else if let Some(ptr) = bg_resp.hover_pos() {
                        if img_rect.contains(ptr) && (max_pan_x > 1.0 || max_pan_y > 1.0) {
                            ctx.set_cursor_icon(CursorIcon::Grab);
                        }
                    }

                    if bg_resp.double_clicked() {
                        if (viewer.zoom - 1.0).abs() < 0.05 {
                            viewer.zoom = 2.0;
                        } else {
                            viewer.zoom = 1.0;
                            viewer.pan = Vec2::ZERO;
                        }
                    } else if bg_resp.clicked() {
                        let ptr = bg_resp
                            .interact_pointer_pos()
                            .or_else(|| ctx.input(|i| i.pointer.latest_pos()));
                        if ptr.map(|p| !img_rect.contains(p)).unwrap_or(false) {
                            should_close = true;
                        }
                    }
                } else {
                    painter.rect_filled(img_rect, CornerRadius::same(8), pal.bg_elevated);
                    painter.rect_stroke(
                        img_rect,
                        CornerRadius::same(8),
                        Stroke::new(1.0_f32, pal.border),
                        egui::StrokeKind::Middle,
                    );
                    let exhausted = image_viewer_fetch_exhausted(
                        viewer.hd_tex_key.as_deref(),
                        &viewer.tex_key,
                        &self.failed_stickers,
                    );
                    if exhausted {
                        painter.text(
                            img_rect.center() - Vec2::new(0.0, 14.0),
                            egui::Align2::CENTER_CENTER,
                            "Không thể tải hình ảnh (ảnh lỗi hoặc đã hết hạn)",
                            FontId::proportional(13.0),
                            pal.text_primary,
                        );
                        let retry_r = Rect::from_center_size(
                            img_rect.center() + Vec2::new(0.0, 20.0),
                            Vec2::new(124.0, 30.0),
                        );
                        let retry_resp = ui
                            .interact(retry_r, Id::new("img_viewer_retry"), Sense::click())
                            .on_hover_cursor(CursorIcon::PointingHand);
                        painter.rect_filled(
                            retry_r,
                            CornerRadius::same(6),
                            if retry_resp.hovered() {
                                pal.primary_hover
                            } else {
                                pal.primary
                            },
                        );
                        painter.text(
                            retry_r.center(),
                            egui::Align2::CENTER_CENTER,
                            "↻ Thử tải lại",
                            FontId::proportional(12.5),
                            Color32::WHITE,
                        );
                        if retry_resp.clicked() {
                            self.failed_stickers.remove(&viewer.tex_key);
                            self.failed_sticker_deadlines.remove(&viewer.tex_key);
                            self.loading_stickers.remove(&viewer.tex_key);
                            self.failed_stickers.remove(&preview_key);
                            self.failed_sticker_deadlines.remove(&preview_key);
                            self.loading_stickers.remove(&preview_key);
                            if let Some(hk) = viewer.hd_tex_key.take() {
                                self.failed_stickers.remove(&hk);
                                self.failed_sticker_deadlines.remove(&hk);
                                self.loading_stickers.remove(&hk);
                            }
                            let matching_thumb_url = viewer
                                .gallery
                                .get(viewer.gallery_index)
                                .filter(|g| g.tex_key == viewer.tex_key && !g.thumb_url.is_empty())
                                .map(|g| g.thumb_url.clone());
                            if let Some(ref thumb_url) = matching_thumb_url {
                                self.request_sticker_image_retry(
                                    viewer.tex_key.clone(),
                                    thumb_url.clone(),
                                );
                            }
                            viewer.hd_tex_key =
                                self.request_hd_texture_with_retry(&viewer.full_url, true);
                            if viewer.hd_tex_key.is_none() {
                                let preview_url = matching_thumb_url
                                    .unwrap_or_else(|| crate::gui::SAVED_PREVIEW_URL.to_string());
                                self.request_sticker_image_retry(
                                    preview_key.clone(),
                                    preview_url,
                                );
                            }
                        }
                    } else {
                        painter.text(
                            img_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            "Đang tải hình ảnh…",
                            FontId::proportional(13.0),
                            pal.text_primary,
                        );
                    }
                    if bg_resp.clicked() {
                        let ptr = bg_resp
                            .interact_pointer_pos()
                            .or_else(|| ctx.input(|i| i.pointer.latest_pos()));
                        if ptr.map(|p| !img_rect.contains(p)).unwrap_or(false) {
                            should_close = true;
                        }
                    }
                }

                // Floating close button (top-right of the stage), always visible.
                let close_r = Rect::from_center_size(
                    Pos2::new(bg_rect.right() - 30.0, bg_rect.top() + 30.0),
                    Vec2::splat(36.0),
                );
                let close_resp = ui
                    .interact(close_r, Id::new("img_viewer_float_close"), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text("Đóng (Esc)");
                painter.circle_filled(
                    close_r.center(),
                    18.0,
                    Color32::from_black_alpha(if close_resp.hovered() { 200 } else { 130 }),
                );
                draw_lucide_icon(&painter, close_r.center(), lucide::X, 16.0, Color32::WHITE);
                if close_resp.clicked() {
                    should_close = true;
                }

                if gallery_len > 1 {
                    // Counter pill (top centre).
                    let counter = format!("{} / {}", viewer.gallery_index + 1, gallery_len);
                    let pill = Rect::from_center_size(
                        Pos2::new(bg_rect.center().x, bg_rect.top() + 26.0),
                        Vec2::new(72.0, 26.0),
                    );
                    painter.rect_filled(pill, CornerRadius::same(13), Color32::from_black_alpha(150));
                    painter.text(
                        pill.center(),
                        egui::Align2::CENTER_CENTER,
                        counter,
                        FontId::proportional(12.5),
                        Color32::WHITE,
                    );

                    // Prev / next arrows (vertically centred on the stage).
                    let strip_h = 72.0;
                    let mid_y = (bg_rect.top() + bg_rect.bottom() - strip_h) * 0.5;
                    for (dir, x, icon, tip) in [
                        (-1i32, bg_rect.left() + 40.0, lucide::CHEVRON_LEFT, "Ảnh trước (←)"),
                        (1i32, bg_rect.right() - 40.0, lucide::CHEVRON_RIGHT, "Ảnh sau (→)"),
                    ] {
                        let target = viewer.gallery_index as i64 + dir as i64;
                        if target < 0 || target >= gallery_len as i64 {
                            continue;
                        }
                        let r = Rect::from_center_size(Pos2::new(x, mid_y), Vec2::splat(46.0));
                        let resp = ui
                            .interact(r, Id::new(("img_viewer_nav", dir)), Sense::click())
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .on_hover_text(tip);
                        painter.circle_filled(
                            r.center(),
                            23.0,
                            Color32::from_black_alpha(if resp.hovered() { 200 } else { 120 }),
                        );
                        draw_lucide_icon(&painter, r.center(), icon, 22.0, Color32::WHITE);
                        if resp.clicked() {
                            go_to = Some(target as usize);
                        }
                    }

                    // Thumbnail strip (bottom centre).
                    let cell = 52.0_f32;
                    let gap = 6.0_f32;
                    let total_w = strip.len() as f32 * (cell + gap) - gap;
                    let strip_rect = Rect::from_center_size(
                        Pos2::new(bg_rect.center().x, bg_rect.bottom() - strip_h * 0.5),
                        Vec2::new(total_w + 16.0, cell + 12.0),
                    );
                    painter.rect_filled(strip_rect, CornerRadius::same(10), Color32::from_black_alpha(140));
                    let mut x = strip_rect.left() + 8.0;
                    for (i, tex) in &strip {
                        let r = Rect::from_min_size(
                            Pos2::new(x, strip_rect.top() + 6.0),
                            Vec2::splat(cell),
                        );
                        x += cell + gap;
                        let resp = ui
                            .interact(r, Id::new(("img_viewer_thumb", *i)), Sense::click())
                            .on_hover_cursor(CursorIcon::PointingHand);
                        match tex {
                            Some(t) => {
                                // Centre-crop to a square.
                                let [tw, th] = t.size();
                                let (tw, th) = (tw.max(1) as f32, th.max(1) as f32);
                                let uv = if tw > th {
                                    let d = (1.0 - th / tw) * 0.5;
                                    Rect::from_min_max(Pos2::new(d, 0.0), Pos2::new(1.0 - d, 1.0))
                                } else {
                                    let d = (1.0 - tw / th) * 0.5;
                                    Rect::from_min_max(Pos2::new(0.0, d), Pos2::new(1.0, 1.0 - d))
                                };
                                painter.image(t.id(), r, uv, Color32::WHITE);
                            }
                            None => {
                                painter.rect_filled(r, CornerRadius::same(4), pal.bg_elevated);
                            }
                        }
                        let current = *i == viewer.gallery_index;
                        painter.rect_stroke(
                            r,
                            CornerRadius::same(4),
                            if current {
                                Stroke::new(2.5_f32, pal.primary)
                            } else if resp.hovered() {
                                Stroke::new(1.5_f32, Color32::WHITE)
                            } else {
                                Stroke::new(1.0_f32, Color32::from_white_alpha(40))
                            },
                            egui::StrokeKind::Middle,
                        );
                        if !current {
                            painter.rect_filled(r, CornerRadius::same(4), Color32::from_black_alpha(70));
                        }
                        if resp.clicked() && !current {
                            go_to = Some(*i);
                        }
                    }
                }
            });
        // 3. Clean Unified Top Toolbar Bar (docked under custom title bar, matching Atom One Dark pal.bg_sidebar)
        let clean_title = {
            let mut t = viewer.title.trim().trim_start_matches(lucide::IMAGE).trim();
            if let Some(paren_idx) = t.rfind(" (") {
                if t[paren_idx..].contains('×')
                    || t[paren_idx..].contains("KB")
                    || t[paren_idx..].contains("MB")
                {
                    t = t[..paren_idx].trim();
                }
            }
            if t.is_empty() {
                "Hình ảnh đính kèm"
            } else {
                t
            }
        };

        egui::Area::new(Id::new("image_viewer_top_bar"))
            .order(egui::Order::Tooltip)
            .fixed_pos(toolbar_rect.min)
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(pal.bg_sidebar)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .inner_margin(Margin::symmetric(16, 6))
                    .show(ui, |ui| {
                        ui.set_min_size(Vec2::new(
                            (toolbar_rect.width() - 32.0).max(200.0),
                            toolbar_h - 12.0,
                        ));
                        ui.set_max_size(Vec2::new(
                            (toolbar_rect.width() - 32.0).max(200.0),
                            toolbar_h - 12.0,
                        ));
                        ui.horizontal_centered(|ui| {
                            // Left: Subtle icon badge + filename + sender/time/dimensions
                            let (badge_r, _) =
                                ui.allocate_exact_size(Vec2::splat(28.0), Sense::hover());
                            ui.painter()
                                .rect_filled(badge_r, CornerRadius::same(6), pal.bg_elevated);
                            draw_icon_image(
                                ui.painter(),
                                badge_r.center(),
                                15.0,
                                pal.primary_hover,
                            );
                            ui.add_space(4.0);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                ui.label(
                                    RichText::new(truncate_chars(clean_title, 44))
                                        .size(13.0)
                                        .color(pal.text_primary)
                                        .strong(),
                                );
                                let dim_str = match natural_dims {
                                    Some((tw, th)) => format!(" · {tw}×{th} px"),
                                    None => String::new(),
                                };
                                let sub = if viewer.time.is_empty() {
                                    format!("{}{dim_str}", viewer.sender)
                                } else {
                                    format!(
                                        "Gửi bởi {} lúc {}{dim_str}",
                                        viewer.sender, viewer.time
                                    )
                                };
                                ui.label(RichText::new(sub).size(11.0).color(pal.text_muted));
                            });

                            // Right: Unified Zoom + Actions + Close
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;

                                // Close button (30x28, Atom One Dark style)
                                let (close_r, close_resp) =
                                    ui.allocate_exact_size(Vec2::new(30.0, 28.0), Sense::click());
                                ui.painter().rect_filled(
                                    close_r,
                                    CornerRadius::same(6),
                                    if close_resp.hovered() {
                                        pal.danger
                                    } else {
                                        pal.bg_elevated
                                    },
                                );
                                ui.painter().rect_stroke(
                                    close_r,
                                    CornerRadius::same(6),
                                    Stroke::new(1.0_f32, pal.border),
                                    egui::StrokeKind::Middle,
                                );
                                draw_lucide_icon(
                                    ui.painter(),
                                    close_r.center(),
                                    lucide::X,
                                    14.5,
                                    if close_resp.hovered() {
                                        Color32::WHITE
                                    } else {
                                        pal.text_secondary
                                    },
                                );
                                if close_resp
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .on_hover_text("Đóng xem ảnh (Esc)")
                                    .clicked()
                                {
                                    should_close = true;
                                }

                                if !viewer.full_url.is_empty() {
                                    let print_btn = egui::Button::new(
                                        RichText::new(format!("{} In", lucide::PRINTER))
                                            .size(11.8)
                                            .color(pal.text_primary),
                                    )
                                    .fill(pal.bg_elevated)
                                    .stroke(Stroke::new(1.0_f32, pal.border))
                                    .corner_radius(CornerRadius::same(6))
                                    .min_size(Vec2::new(56.0, 28.0));
                                    if ui
                                        .add(print_btn)
                                        .on_hover_cursor(CursorIcon::PointingHand)
                                        .on_hover_text("In ảnh trực tiếp (Ctrl+P)")
                                        .clicked()
                                    {
                                        open_print_from_shortcut = true;
                                    }

                                    let save_btn = egui::Button::new(
                                        RichText::new(format!("{} Tải về", lucide::DOWNLOAD))
                                            .size(11.8)
                                            .color(pal.text_primary),
                                    )
                                    .fill(pal.bg_elevated)
                                    .stroke(Stroke::new(1.0_f32, pal.border))
                                    .corner_radius(CornerRadius::same(6))
                                    .min_size(Vec2::new(72.0, 28.0));
                                    if ui
                                        .add(save_btn)
                                        .on_hover_cursor(CursorIcon::PointingHand)
                                        .on_hover_text("Tải ảnh về máy")
                                        .clicked()
                                    {
                                        self.save_media(
                                            viewer.full_url.clone(),
                                            viewer.title.clone(),
                                        );
                                    }

                                    let copy_link_btn = egui::Button::new(
                                        RichText::new(format!("{} Sao chép link", lucide::COPY))
                                            .size(11.8)
                                            .color(pal.text_secondary),
                                    )
                                    .fill(pal.bg_elevated)
                                    .stroke(Stroke::new(1.0_f32, pal.border))
                                    .corner_radius(CornerRadius::same(6))
                                    .min_size(Vec2::new(96.0, 28.0));
                                    if ui
                                        .add(copy_link_btn)
                                        .on_hover_cursor(CursorIcon::PointingHand)
                                        .on_hover_text("Sao chép đường dẫn ảnh")
                                        .clicked()
                                    {
                                        ui.ctx().copy_text(viewer.full_url.clone());
                                        self.show_toast("Đã sao chép đường dẫn ảnh vào bộ nhớ tạm");
                                    }

                                    let copy_img_btn = egui::Button::new(
                                        RichText::new(format!("{} Sao chép ảnh", lucide::COPY))
                                            .size(11.8)
                                            .color(pal.text_primary),
                                    )
                                    .fill(pal.bg_elevated)
                                    .stroke(Stroke::new(1.0_f32, pal.border))
                                    .corner_radius(CornerRadius::same(6))
                                    .min_size(Vec2::new(96.0, 28.0));
                                    if ui
                                        .add(copy_img_btn)
                                        .on_hover_cursor(CursorIcon::PointingHand)
                                        .on_hover_text("Sao chép hình ảnh vào bộ nhớ tạm (Ctrl+C)")
                                        .clicked()
                                    {
                                        self.copy_image_to_clipboard(viewer.full_url.clone());
                                    }
                                }

                                let zin_btn = egui::Button::new(
                                    RichText::new(lucide::PLUS)
                                        .size(12.5)
                                        .color(pal.text_secondary),
                                )
                                .fill(pal.bg_elevated)
                                .stroke(Stroke::new(1.0_f32, pal.border))
                                .corner_radius(CornerRadius::same(6))
                                .min_size(Vec2::new(28.0, 28.0));
                                if ui
                                    .add(zin_btn)
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .on_hover_text("Phóng to (+25%)")
                                    .clicked()
                                {
                                    viewer.zoom = (viewer.zoom + 0.25).min(8.0);
                                }

                                let zoom_pct = format!("{:.0}%", viewer.zoom * 100.0);
                                let zreset_btn = egui::Button::new(
                                    RichText::new(zoom_pct)
                                        .size(11.8)
                                        .color(pal.primary_hover)
                                        .strong(),
                                )
                                .fill(pal.bg_input)
                                .stroke(Stroke::new(1.0_f32, pal.border))
                                .corner_radius(CornerRadius::same(6))
                                .min_size(Vec2::new(50.0, 28.0));
                                if ui
                                    .add(zreset_btn)
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .on_hover_text("Đặt lại 100% (hoặc nhấp đúp vào ảnh)")
                                    .clicked()
                                {
                                    viewer.zoom = 1.0;
                                    viewer.pan = Vec2::ZERO;
                                }

                                let zout_btn = egui::Button::new(
                                    RichText::new(lucide::MINUS)
                                        .size(12.5)
                                        .color(pal.text_secondary),
                                )
                                .fill(pal.bg_elevated)
                                .stroke(Stroke::new(1.0_f32, pal.border))
                                .corner_radius(CornerRadius::same(6))
                                .min_size(Vec2::new(28.0, 28.0));
                                if ui
                                    .add(zout_btn)
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .on_hover_text("Thu nhỏ (-25%)")
                                    .clicked()
                                {
                                    viewer.zoom = (viewer.zoom - 0.25).max(0.25);
                                    if viewer.zoom <= 1.0 {
                                        viewer.pan = Vec2::ZERO;
                                    }
                                }
                            });
                        });
                    });
            });

        if let Some(idx) = go_to.filter(|_| !should_close) {
            self.show_gallery_photo(&mut viewer, idx);
        }
        if open_print_from_shortcut && !should_close {
            let fallback = viewer
                .gallery
                .get(viewer.gallery_index)
                .map(|g| g.thumb_url.clone())
                .filter(|s| !s.is_empty());
            self.open_image_print_modal(viewer.full_url.clone(), fallback, viewer.title.clone());
        }
        if copy_image_from_shortcut && !should_close {
            self.copy_image_to_clipboard(viewer.full_url.clone());
        }
        if should_close {
            if let Some(ref hk) = viewer.hd_tex_key {
                self.sticker_textures.remove(hk);
                self.texture_lru.remove(hk);
            }
            let preview_key = crate::gui::viewer_preview_key(&viewer.tex_key);
            self.sticker_textures.remove(&preview_key);
            self.texture_lru.remove(&preview_key);
            self.image_viewer = None;
        } else {
            self.image_viewer = Some(viewer);
        }
    }

    /// Photos of the open conversation in display order, as gallery entries.
    fn build_photo_gallery(&self) -> Vec<GalleryPhoto> {
        let Some(thread) = self.threads.get(self.selected_thread_index) else {
            return Vec::new();
        };
        thread
            .messages
            .iter()
            .filter(|m| m.text.trim() != crate::chat::VANISH_EXPIRED_TEXT)
            .filter(|m| is_zalo_photo_message(m))
            .filter_map(|m| {
                let thumb = photo_primary_url(m)?;
                Some(GalleryPhoto {
                    tex_key: crate::gui::thumb_cache_key(thumb),
                    thumb_url: thumb.to_string(),
                    full_url: photo_open_target(m, thumb),
                    title: m.link_title.clone().unwrap_or_else(|| "Hình ảnh".to_string()),
                    sender: if m.is_outgoing { "Bạn".to_string() } else { m.sender.clone() },
                    time: m.time.clone(),
                })
            })
            .collect()
    }

    /// Switch the viewer to gallery entry `idx` (reset zoom, load HD, prefetch neighbours).
    fn show_gallery_photo(&mut self, viewer: &mut ImageViewerModal, idx: usize) {
        let Some(photo) = viewer.gallery.get(idx).cloned() else {
            return;
        };
        viewer.gallery_index = idx;
        viewer.tex_key = photo.tex_key.clone();
        viewer.full_url = photo.full_url.clone();
        viewer.title = photo.title;
        viewer.sender = photo.sender;
        viewer.time = photo.time;
        viewer.zoom = 1.0;
        viewer.pan = Vec2::ZERO;
        if !photo.thumb_url.is_empty() {
            self.request_sticker_image(photo.tex_key, photo.thumb_url);
        }
        viewer.hd_tex_key = self.request_hd_texture(&photo.full_url);
        self.prefetch_gallery_neighbours(viewer);
    }

    /// Start loading the previous and next photos so stepping feels instant.
    fn prefetch_gallery_neighbours(&mut self, viewer: &ImageViewerModal) {
        let i = viewer.gallery_index;
        for n in [i.checked_sub(1), i.checked_add(1)].into_iter().flatten() {
            if let Some(g) = viewer.gallery.get(n) {
                if !g.thumb_url.is_empty() {
                    self.request_sticker_image(g.tex_key.clone(), g.thumb_url.clone());
                }
            }
        }
    }

    pub(super) fn render_map_viewer_modal(&mut self, ctx: &egui::Context, pal: &ThemePalette) {
        let Some(mut viewer) = self.map_viewer.clone() else {
            return;
        };

        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.map_viewer = None;
            return;
        }

        let screen_rect = ctx.content_rect();
        let viewer_top = (screen_rect.top() + 32.0).min(screen_rect.bottom());
        let toolbar_h = 54.0_f32;
        let dock_reserve = 72.0_f32;
        let toolbar_rect = Rect::from_min_max(
            Pos2::new(screen_rect.left(), viewer_top),
            Pos2::new(
                screen_rect.right(),
                (viewer_top + toolbar_h).min(screen_rect.bottom()),
            ),
        );
        let stage_area_rect = Rect::from_min_max(
            Pos2::new(screen_rect.left(), toolbar_rect.bottom()),
            screen_rect.max,
        );
        let mut should_close = false;
        let mut trigger_retry = false;
        let mut copied_coords = false;

        let scroll_y = ctx.input(|i| i.smooth_scroll_delta.y);
        if scroll_y.abs() > 0.1 {
            if let Some(ptr) = ctx.input(|i| i.pointer.hover_pos()) {
                if stage_area_rect.contains(ptr) {
                    if scroll_y > 0.0 {
                        viewer.zoom = (viewer.zoom + 1).clamp(3, 18);
                    } else {
                        viewer.zoom = viewer.zoom.saturating_sub(1).clamp(3, 18);
                    }
                    viewer.drag_offset = Vec2::ZERO;
                }
            }
        }

        let raw_w = (stage_area_rect.width() - 64.0).clamp(320.0, 896.0).round() as u32;
        let raw_h = (stage_area_rect.height() - dock_reserve - 40.0)
            .clamp(224.0, 544.0)
            .round() as u32;
        let map_w = ((raw_w / 32) * 32).clamp(320, 896);
        let map_h = ((raw_h / 32) * 32).clamp(224, 544);
        let tex_key = crate::location::map_preview_cache_key(
            viewer.center_lat,
            viewer.center_lon,
            viewer.zoom,
            map_w,
            map_h,
        );

        if !self.map_textures.contains_key(&tex_key)
            && !self.failed_maps.contains_key(&tex_key)
            && self.loading_maps.insert(tex_key.clone())
        {
            let sent = WORKER_TX.get().is_some_and(|tx| {
                tx.send(WorkerCmd::FetchMapPreview {
                    key: tex_key.clone(),
                    lat: viewer.center_lat,
                    lon: viewer.center_lon,
                    zoom: viewer.zoom,
                    width: map_w,
                    height: map_h,
                })
                .is_ok()
            });
            if !sent {
                self.loading_maps.remove(&tex_key);
                self.failed_maps
                    .insert(tex_key.clone(), "Kết nối nền không khả dụng".to_string());
            }
        }

        let active_tex = self.map_textures.get(&tex_key).cloned();
        let failed_err = self.failed_maps.get(&tex_key).cloned();
        let coords_text = crate::location::format_coords(viewer.lat, viewer.lon);
        let heading = viewer
            .title
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Bản đồ vị trí")
            .to_string();
        let mut meta_parts = vec![coords_text.clone()];
        if let Some(addr) = viewer
            .address
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            meta_parts.push(addr.to_string());
        }
        if !viewer.sender.is_empty() {
            let by = if viewer.time.is_empty() {
                viewer.sender.clone()
            } else {
                format!("{} · {}", viewer.sender, viewer.time)
            };
            meta_parts.push(by);
        }
        let meta_line = meta_parts.join(" · ");
        let full_tooltip = format!("{heading}\n{meta_line}");

        egui::Area::new(Id::new("map_viewer_backdrop"))
            .order(egui::Order::Foreground)
            .constrain(false)
            .fixed_pos(stage_area_rect.min)
            .show(ctx, |ui| {
                let (bg_rect, bg_resp) =
                    ui.allocate_exact_size(stage_area_rect.size(), Sense::click_and_drag());
                let painter = ui.painter().with_clip_rect(bg_rect);
                let bg_col = if pal.is_dark {
                    Color32::from_rgba_unmultiplied(24, 26, 31, 244)
                } else {
                    Color32::from_rgba_unmultiplied(24, 28, 36, 228)
                };
                painter.rect_filled(bg_rect, CornerRadius::ZERO, bg_col);

                let map_area_h = (bg_rect.height() - dock_reserve).max(map_h as f32 + 16.0);
                let map_center = Pos2::new(bg_rect.center().x, bg_rect.top() + map_area_h * 0.5);
                let map_rect =
                    Rect::from_center_size(map_center, Vec2::new(map_w as f32, map_h as f32));
                let map_painter = ui.painter().with_clip_rect(map_rect);

                if bg_resp.dragged() {
                    viewer.drag_offset += bg_resp.drag_delta();
                    ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                } else if bg_resp.drag_stopped() && viewer.drag_offset.length_sq() > 1.0 {
                    let (cx, cy) = crate::location::lat_lon_to_world_px(
                        viewer.center_lat,
                        viewer.center_lon,
                        viewer.zoom,
                    );
                    let (new_lat, new_lon) = crate::location::world_px_to_lat_lon(
                        cx - viewer.drag_offset.x as f64,
                        cy - viewer.drag_offset.y as f64,
                        viewer.zoom,
                    );
                    viewer.center_lat = new_lat;
                    viewer.center_lon = new_lon;
                    viewer.drag_offset = Vec2::ZERO;
                } else if bg_resp.clicked() {
                    if let Some(ptr) = bg_resp.interact_pointer_pos() {
                        if !map_rect.contains(ptr) {
                            should_close = true;
                        }
                    }
                }

                if let Some(ref tex) = active_tex {
                    let shifted_rect = map_rect.translate(viewer.drag_offset);
                    map_painter.rect_filled(
                        map_rect,
                        CornerRadius::same(10),
                        Color32::from_rgb(226, 232, 240),
                    );
                    map_painter.image(
                        tex.id(),
                        shifted_rect,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                } else {
                    messages::paint_map_fallback_grid(&map_painter, map_rect, pal.is_dark);
                    let status_text = failed_err
                        .as_deref()
                        .map(|err| format!("{err} · bấm để thử lại"))
                        .unwrap_or_else(|| "Đang tải bản đồ chi tiết…".to_string());
                    let galley = ui.fonts_mut(|f| {
                        f.layout_no_wrap(
                            status_text,
                            FontId::proportional(12.5),
                            Color32::WHITE,
                        )
                    });
                    let badge_rect = Rect::from_center_size(
                        Pos2::new(map_rect.center().x, map_rect.bottom() - 32.0),
                        galley.size() + Vec2::new(22.0, 12.0),
                    );
                    if failed_err.is_some() {
                        let badge_resp = ui
                            .interact(badge_rect, Id::new("map_viewer_retry_badge"), Sense::click())
                            .on_hover_cursor(CursorIcon::PointingHand);
                        let badge_bg = if badge_resp.hovered() {
                            pal.primary
                        } else {
                            Color32::from_rgba_unmultiplied(15, 23, 42, 215)
                        };
                        map_painter.rect_filled(badge_rect, CornerRadius::same(14), badge_bg);
                        if badge_resp.clicked() {
                            trigger_retry = true;
                        }
                    } else {
                        map_painter.rect_filled(
                            badge_rect,
                            CornerRadius::same(14),
                            Color32::from_rgba_unmultiplied(15, 23, 42, 200),
                        );
                    }
                    map_painter.galley(
                        badge_rect.min + Vec2::new(11.0, 6.0),
                        galley,
                        Color32::WHITE,
                    );
                }

                let (pin_wx, pin_wy) =
                    crate::location::lat_lon_to_world_px(viewer.lat, viewer.lon, viewer.zoom);
                let (ctr_wx, ctr_wy) = crate::location::lat_lon_to_world_px(
                    viewer.center_lat,
                    viewer.center_lon,
                    viewer.zoom,
                );
                let world_size = (1u64 << viewer.zoom.min(crate::location::MAX_ZOOM)) as f64
                    * crate::location::TILE_SIZE as f64;
                let half_world = world_size * 0.5;
                let mut dx = pin_wx - ctr_wx;
                if dx > half_world {
                    dx -= world_size;
                } else if dx < -half_world {
                    dx += world_size;
                }
                let pin_pos = map_rect.center()
                    + Vec2::new(dx as f32, (pin_wy - ctr_wy) as f32)
                    + viewer.drag_offset;
                messages::paint_map_pin(&map_painter, pin_pos);

                let attr_galley = ui.fonts_mut(|f| {
                    f.layout_no_wrap(
                        "© OpenStreetMap · © CARTO".to_string(),
                        FontId::proportional(10.5),
                        Color32::from_rgb(30, 41, 59),
                    )
                });
                let pill_size = attr_galley.size() + Vec2::new(10.0, 6.0);
                let pill_rect = Rect::from_min_size(
                    Pos2::new(
                        map_rect.right() - pill_size.x - 8.0,
                        map_rect.bottom() - pill_size.y - 8.0,
                    ),
                    pill_size,
                );
                map_painter.rect_filled(
                    pill_rect,
                    CornerRadius::same(4),
                    Color32::from_rgba_unmultiplied(255, 255, 255, 215),
                );
                map_painter.galley(
                    pill_rect.min + Vec2::new(5.0, 3.0),
                    attr_galley,
                    Color32::from_rgb(30, 41, 59),
                );

                painter.rect_stroke(
                    map_rect,
                    CornerRadius::same(10),
                    Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 70)),
                    egui::StrokeKind::Middle,
                );
            });

        egui::Area::new(Id::new("map_viewer_toolbar"))
            .order(egui::Order::Tooltip)
            .constrain(false)
            .fixed_pos(toolbar_rect.min)
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(pal.bg_sidebar)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .inner_margin(Margin::symmetric(16, 7))
                    .show(ui, |ui| {
                        let inner_w = (toolbar_rect.width() - 32.0).max(200.0);
                        let inner_h = (toolbar_h - 14.0).max(32.0);
                        ui.set_min_size(Vec2::new(inner_w, inner_h));
                        ui.set_max_size(Vec2::new(inner_w, inner_h));

                        let copy_compact = inner_w < 640.0;
                        let copy_w = if copy_compact { 84.0_f32 } else { 138.0_f32 };
                        let close_w = 78.0_f32;
                        let right_w = copy_w + close_w + 16.0;
                        let left_w = (inner_w - right_w - 12.0).max(100.0);

                        ui.horizontal_centered(|ui| {
                            ui.allocate_ui_with_layout(
                                Vec2::new(left_w, inner_h),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    ui.set_clip_rect(ui.max_rect());
                                    let (badge_r, _) =
                                        ui.allocate_exact_size(Vec2::splat(28.0), Sense::hover());
                                    ui.painter().rect_filled(
                                        badge_r,
                                        CornerRadius::same(6),
                                        pal.bg_elevated,
                                    );
                                    draw_lucide_icon(
                                        ui.painter(),
                                        badge_r.center(),
                                        lucide::PIN,
                                        15.0,
                                        pal.primary_hover,
                                    );
                                    ui.add_space(6.0);
                                    let text_w = (left_w - 38.0).max(60.0);
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(text_w, inner_h),
                                        Layout::top_down(Align::Min),
                                        |ui| {
                                            ui.set_max_width(text_w);
                                            ui.spacing_mut().item_spacing.y = 1.0;
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&heading)
                                                        .size(13.5)
                                                        .strong()
                                                        .color(pal.text_primary),
                                                )
                                                .truncate(),
                                            )
                                            .on_hover_text(&full_tooltip);
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&meta_line)
                                                        .size(11.5)
                                                        .color(pal.text_muted),
                                                )
                                                .truncate(),
                                            )
                                            .on_hover_text(&full_tooltip);
                                        },
                                    );
                                },
                            );

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                let close_btn = egui::Button::new(
                                    RichText::new(format!("{} Đóng", lucide::X))
                                        .size(12.0)
                                        .color(pal.text_primary),
                                )
                                .fill(pal.bg_elevated)
                                .stroke(Stroke::new(1.0_f32, pal.border))
                                .corner_radius(CornerRadius::same(8))
                                .min_size(Vec2::new(close_w, 30.0));
                                if ui
                                    .add(close_btn)
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .on_hover_text("Đóng bản đồ (Esc)")
                                    .clicked()
                                {
                                    should_close = true;
                                }

                                let copy_label = if copy_compact {
                                    format!("{} Tọa độ", lucide::COPY)
                                } else {
                                    format!("{} Sao chép tọa độ", lucide::COPY)
                                };
                                let copy_btn = egui::Button::new(
                                    RichText::new(copy_label)
                                        .size(12.0)
                                        .color(pal.text_primary),
                                )
                                .fill(pal.bg_elevated)
                                .stroke(Stroke::new(1.0_f32, pal.border))
                                .corner_radius(CornerRadius::same(8))
                                .min_size(Vec2::new(copy_w, 30.0));
                                if ui
                                    .add(copy_btn)
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .on_hover_text(format!("Sao chép {coords_text}"))
                                    .clicked()
                                {
                                    copied_coords = true;
                                }
                            });
                        });
                    });
            });

        egui::Area::new(Id::new("map_viewer_dock"))
            .order(egui::Order::Tooltip)
            .anchor(egui::Align2::CENTER_BOTTOM, Vec2::new(0.0, -16.0))
            .constrain(true)
            .show(ctx, |ui| {
                let dock_fill = if pal.is_dark {
                    Color32::from_rgba_unmultiplied(24, 28, 36, 242)
                } else {
                    pal.bg_sidebar
                };
                egui::Frame::NONE
                    .fill(dock_fill)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .corner_radius(CornerRadius::same(22))
                    .inner_margin(Margin::symmetric(12, 6))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            let zoom_out = egui::Button::new(
                                RichText::new(lucide::MINUS)
                                    .size(13.0)
                                    .color(pal.text_primary),
                            )
                            .fill(pal.bg_elevated)
                            .stroke(Stroke::new(1.0_f32, pal.border))
                            .corner_radius(CornerRadius::same(14))
                            .min_size(Vec2::splat(28.0));
                            if ui
                                .add(zoom_out)
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .on_hover_text("Thu nhỏ")
                                .clicked()
                            {
                                viewer.zoom = viewer.zoom.saturating_sub(1).clamp(3, 18);
                                viewer.drag_offset = Vec2::ZERO;
                            }

                            ui.label(
                                RichText::new(format!("z{}", viewer.zoom))
                                    .size(11.5)
                                    .monospace()
                                    .color(pal.text_secondary),
                            );

                            let zoom_in = egui::Button::new(
                                RichText::new(lucide::PLUS)
                                    .size(13.0)
                                    .color(pal.text_primary),
                            )
                            .fill(pal.bg_elevated)
                            .stroke(Stroke::new(1.0_f32, pal.border))
                            .corner_radius(CornerRadius::same(14))
                            .min_size(Vec2::splat(28.0));
                            if ui
                                .add(zoom_in)
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .on_hover_text("Phóng to")
                                .clicked()
                            {
                                viewer.zoom = (viewer.zoom + 1).clamp(3, 18);
                                viewer.drag_offset = Vec2::ZERO;
                            }

                            let (sep_r, _) =
                                ui.allocate_exact_size(Vec2::new(1.0, 18.0), Sense::hover());
                            ui.painter().rect_filled(sep_r, CornerRadius::ZERO, pal.border);

                            let pin_btn = egui::Button::new(
                                RichText::new(format!("{} Về ghim", lucide::PIN))
                                    .size(12.0)
                                    .color(pal.text_primary),
                            )
                            .fill(pal.bg_elevated)
                            .stroke(Stroke::new(1.0_f32, pal.border))
                            .corner_radius(CornerRadius::same(14))
                            .min_size(Vec2::new(0.0, 28.0));
                            if ui
                                .add(pin_btn)
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                viewer.center_lat = viewer.lat;
                                viewer.center_lon = viewer.lon;
                                viewer.drag_offset = Vec2::ZERO;
                            }

                            if failed_err.is_some() {
                                let retry_btn = egui::Button::new(
                                    RichText::new(format!("{} Thử lại", lucide::REFRESH))
                                        .size(12.0)
                                        .strong()
                                        .color(pal.primary_fg),
                                )
                                .fill(pal.primary)
                                .stroke(Stroke::NONE)
                                .corner_radius(CornerRadius::same(14))
                                .min_size(Vec2::new(0.0, 28.0));
                                if ui
                                    .add(retry_btn)
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    trigger_retry = true;
                                }
                            }

                            let (sep_r2, _) =
                                ui.allocate_exact_size(Vec2::new(1.0, 18.0), Sense::hover());
                            ui.painter().rect_filled(sep_r2, CornerRadius::ZERO, pal.border);

                            let gmaps_btn = egui::Button::new(
                                RichText::new(format!("{} Google Maps", lucide::EXTERNAL_LINK))
                                    .size(12.0)
                                    .color(pal.text_primary),
                            )
                            .fill(pal.bg_elevated)
                            .stroke(Stroke::new(1.0_f32, pal.border))
                            .corner_radius(CornerRadius::same(14))
                            .min_size(Vec2::new(0.0, 28.0));
                            if ui
                                .add(gmaps_btn)
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                let _ = messages::open_external_url(
                                    &crate::location::google_maps_url(viewer.lat, viewer.lon),
                                );
                            }

                            let osm_btn = egui::Button::new(
                                RichText::new(format!("{} OSM", lucide::GLOBE))
                                    .size(12.0)
                                    .color(pal.text_primary),
                            )
                            .fill(pal.bg_elevated)
                            .stroke(Stroke::new(1.0_f32, pal.border))
                            .corner_radius(CornerRadius::same(14))
                            .min_size(Vec2::new(0.0, 28.0));
                            if ui
                                .add(osm_btn)
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .on_hover_text("Mở trên OpenStreetMap")
                                .clicked()
                            {
                                let _ =
                                    messages::open_external_url(&crate::location::osm_web_url(
                                        viewer.lat,
                                        viewer.lon,
                                        viewer.zoom,
                                    ));
                            }
                        });
                    });
            });

        if copied_coords {
            ctx.copy_text(coords_text.clone());
            self.show_toast("Đã sao chép tọa độ".to_string());
        }

        if trigger_retry {
            self.failed_maps.remove(&tex_key);
            if self.loading_maps.insert(tex_key.clone()) {
                let sent = WORKER_TX.get().is_some_and(|tx| {
                    tx.send(WorkerCmd::FetchMapPreview {
                        key: tex_key.clone(),
                        lat: viewer.center_lat,
                        lon: viewer.center_lon,
                        zoom: viewer.zoom,
                        width: map_w,
                        height: map_h,
                    })
                    .is_ok()
                });
                if !sent {
                    self.loading_maps.remove(&tex_key);
                    self.failed_maps
                        .insert(tex_key.clone(), "Kết nối nền không khả dụng".to_string());
                }
            }
        }

        if should_close {
            self.map_viewer = None;
        } else {
            self.map_viewer = Some(viewer);
        }
    }

    /// Detect an `http://` or `https://` URL in `self.input_message` and asynchronously fetch its
    /// OpenGraph / Zalo `parselink` metadata (`title`, `desc`, `thumb`, `src`).
    pub(super) fn resolve_composer_link_preview(
        &mut self,
        ctx: &egui::Context,
    ) -> Option<crate::chat::LinkMetadata> {
        let Some(url) = crate::chat::extract_first_url(&self.input_message) else {
            self.dismissed_link_preview_for.clear();
            return None;
        };
        if self.dismissed_link_preview_for == url {
            return None;
        }
        let elapsed = self.last_composer_edit_at.elapsed();
        let debounce = Duration::from_millis(200);
        if elapsed < debounce {
            ctx.request_repaint_after(debounce - elapsed + Duration::from_millis(15));
            return self.link_metadata_cache.get(&url).cloned();
        }
        if let Some(cached) = self.link_metadata_cache.get(&url).cloned() {
            return Some(cached);
        }
        if self.loading_link_previews.insert(url.clone()) {
            if let Some(tx) = WORKER_TX.get() {
                let _ = tx.send(WorkerCmd::ParseLinkPreview { url: url.clone() });
            }
        }
        let domain = url
            .split("://")
            .nth(1)
            .and_then(|r| r.split('/').next())
            .unwrap_or("Liên kết")
            .to_string();
        Some(crate::chat::LinkMetadata {
            url,
            title: "Đang tải thông tin liên kết…".into(),
            desc: String::new(),
            thumb: String::new(),
            src: domain,
        })
    }

    /// Render a floating Link Preview card (`egui::Area`) anchored directly above `composer_rect`
    /// when the user types or pastes a URL into the composer input.
    pub(super) fn render_composer_link_preview_popover(
        &mut self,
        ctx: &egui::Context,
        composer_rect: Rect,
        meta: &crate::chat::LinkMetadata,
        pal: &ThemePalette,
    ) {
        let strip_h = 72.0_f32;
        let strip_w = composer_rect.width().max(220.0);
        let pos = Pos2::new(
            composer_rect.left(),
            (composer_rect.top() - strip_h).max(48.0),
        );
        let mut dismiss_clicked = false;

        egui::Area::new(Id::new("zalo_composer_link_preview_popover"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(if pal.is_dark {
                        Color32::from_rgba_unmultiplied(33, 37, 43, 248)
                    } else {
                        Color32::from_rgba_unmultiplied(255, 255, 255, 250)
                    })
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .corner_radius(CornerRadius {
                        nw: 12,
                        ne: 12,
                        sw: 0,
                        se: 0,
                    })
                    .shadow(egui::epaint::Shadow {
                        offset: [0, -3],
                        blur: 12,
                        spread: 0,
                        color: Color32::from_black_alpha(if pal.is_dark { 85 } else { 24 }),
                    })
                    .inner_margin(Margin::symmetric(14, 8))
                    .show(ui, |ui| {
                        let inner_w = (strip_w - 28.0).max(160.0);
                        ui.set_min_width(inner_w);
                        ui.set_max_width(inner_w);
                        ui.set_max_height(54.0);
                        ui.horizontal(|ui| {
                            let thumb_key = if !meta.thumb.is_empty() {
                                Some(crate::gui::thumb_cache_key(&meta.thumb))
                            } else {
                                None
                            };
                            if let Some(tkey) = thumb_key.as_deref() {
                                if let Some(tex) = self.sticker_textures.get(tkey) {
                                    ui.add(
                                        egui::Image::new(tex)
                                            .fit_to_exact_size(Vec2::new(48.0, 48.0))
                                            .corner_radius(CornerRadius::same(7)),
                                    );
                                    ui.add_space(6.0);
                                }
                            }
                            let text_w = (inner_w - 94.0).max(100.0);
                            ui.vertical(|ui| {
                                ui.set_max_width(text_w);
                                ui.label(
                                    RichText::new(format!(
                                        "{} {}",
                                        lucide::GLOBE,
                                        truncate_chars(&meta.title, 54)
                                    ))
                                    .size(12.5)
                                    .color(pal.primary_hover)
                                    .strong(),
                                );
                                let sub = if !meta.desc.is_empty() {
                                    truncate_chars(&meta.desc, 68).into_owned()
                                } else {
                                    clean_display_url(&meta.url, 48)
                                };
                                ui.label(RichText::new(sub).size(11.3).color(pal.text_secondary));
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui
                                    .small_button(lucide::X)
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .on_hover_text("Ẩn xem trước liên kết")
                                    .clicked()
                                {
                                    dismiss_clicked = true;
                                }
                            });
                        });
                    });
            });

        if dismiss_clicked {
            self.dismissed_link_preview_for = meta.url.clone();
        }
    }

    pub(super) fn render_dev_logs(&mut self, ui: &mut egui::Ui) {
        let entries = logger::get_entries();
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_width(360.0);
                egui::ScrollArea::vertical()
                    .id_salt("dev_logs_list_scroll")
                    .show(ui, |ui| {
                        for e in entries.iter().rev() {
                            let st_str = e
                                .status
                                .map(|s| s.to_string())
                                .unwrap_or_else(|| "ERR".into());
                            let row = ui.selectable_label(
                                self.selected_log
                                    .as_ref()
                                    .map(|s| s.id == e.id)
                                    .unwrap_or(false),
                                format!(
                                    "[{}] {} {} ({}ms)",
                                    e.timestamp, e.method, st_str, e.latency_ms
                                ),
                            );
                            if row.clicked() {
                                self.selected_log = Some(e.clone());
                            }
                        }
                    });
            });

            ui.separator();

            ui.vertical(|ui| {
                if let Some(e) = &self.selected_log {
                    ui.strong(format!("{} {}", e.method, e.url));
                    ui.label(format!(
                        "Thời gian: {} · Độ trễ: {}ms · HTTP: {:?}",
                        e.timestamp, e.latency_ms, e.status
                    ));
                    if let Some(err) = &e.error_msg {
                        ui.colored_label(Color32::RED, format!("Lỗi: {err}"));
                    }
                    ui.separator();

                    egui::ScrollArea::vertical()
                        .id_salt("dev_logs_detail_scroll")
                        .show(ui, |ui| {
                            if let Some(dec) = &e.decrypted_preview {
                                ui.label("Dữ liệu giải mã (Decrypted Payload):");
                                ui.code(dec);
                            } else {
                                ui.label("Payload:");
                                ui.code(&e.payload_preview);
                            }
                        });
                } else {
                    ui.label("Chọn một request bên trái để kiểm tra chi tiết.");
                }
            });
        });
    }

    pub(super) fn render_dev_scanner(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical()
            .id_salt("dev_scanner_scroll")
            .show(ui, |ui| {
                ui.heading("Báo cáo quét chẩn đoán tự động:");
                ui.add_space(6.0);

                if self.scanner_findings.is_empty() {
                    ui.label("Bấm 'Làm mới quét' để chạy kiểm tra.");
                }

                for f in &self.scanner_findings {
                    let (badge_text, color) = match f.level {
                        FindingLevel::Info => ("INFO", Color32::from_rgb(40, 167, 69)),
                        FindingLevel::Warning => ("CẢNH BÁO", Color32::from_rgb(255, 193, 7)),
                        FindingLevel::Critical => ("NGHIÊM TRỌNG", Color32::RED),
                    };

                    egui::Frame::group(ui.style())
                        .stroke(Stroke::new(1.0_f32, color))
                        .inner_margin(8.0)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.colored_label(color, format!("[{badge_text}]"));
                                ui.strong(&f.title);
                            });
                            ui.label(&f.detail);
                            ui.label(
                                RichText::new(format!("Khắc phục: {}", f.suggestion))
                                    .color(Color32::from_rgb(0, 104, 255)),
                            );
                        });
                    ui.add_space(6.0);
                }
            });
    }

    pub(super) fn render_dev_crypto(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical()
            .id_salt("dev_crypto_scroll")
            .show(ui, |ui| {
                ui.heading("Thông số mật mã & Khung giao thức:");
                ui.add_space(8.0);

                egui::Grid::new("crypto_grid").striped(true).show(ui, |ui| {
                    ui.label("API Version (zpw_ver):");
                    ui.code(crate::session::ZPW_VER);
                    ui.end_row();

                    ui.label("API Type (zpw_type):");
                    ui.code(crate::session::ZPW_TYPE);
                    ui.end_row();

                    ui.label("ParamCipher Master Key:");
                    ui.code(format!("{:02X?}", crate::param_cipher::PARAM_CIPHER_KEY));
                    ui.end_row();

                    ui.label("Zero IV:");
                    ui.code("00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 (16 zero bytes)");
                    ui.end_row();

                    ui.label("Thuật toán mã hoá:");
                    ui.label("AES-128-CBC / AES-256-CBC with PKCS7 padding");
                    ui.end_row();

                    ui.label("Chữ ký SignKey:");
                    ui.code("md5('zsecure' + tag + sorted_values)");
                    ui.end_row();
                });
            });
    }
}

/// Extract up to 6 concise changelog bullet lines from a GitHub Release body,
/// skipping images (`![...]`), tables (`|...|`), code blocks (` ``` `), and OS install instructions.
fn extract_concise_changelog(markdown: &str) -> Vec<String> {
    let mut bullets: Vec<String> = Vec::new();
    let mut in_code = false;
    let mut in_install_section = false;

    for line in markdown.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            in_code = !in_code;
            continue;
        }
        if in_code || trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with('#') {
            let h_low = trimmed.to_lowercase();
            in_install_section = h_low.contains("bản cài đặt")
                || h_low.contains("hướng dẫn cài")
                || h_low.contains("installation");
            continue;
        }
        if in_install_section {
            continue;
        }
        if let Some(b) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
        {
            let b_clean = b.trim();
            let b_low = b_clean.to_lowercase();
            if b_clean.is_empty()
                || b_low.starts_with("bộ cài đặt:")
                || b_low.starts_with("bản chạy ngay")
                || b_low.contains("sudo apt")
                || b_low.contains("sudo dnf")
                || b_low.contains(".deb")
                || b_low.contains(".rpm")
                || b_low.contains(".dmg")
                || b_low.contains(".appimage")
            {
                continue;
            }
            bullets.push(b_clean.to_string());
        }
    }
    bullets
}

/// Render a single bullet item containing `**bold**`, `` `code` ``, and `[label](url)` links
/// into one unified wrapped `LayoutJob` so the bullet `• ` and text never collide or clip.
fn render_markdown_bullet_line(
    ui: &mut egui::Ui,
    text: &str,
    size: f32,
    bullet_color: Color32,
    base_color: Color32,
    pal: &ThemePalette,
) -> Option<String> {
    let mut job = egui::text::LayoutJob::default();
    job.append(
        "•  ",
        0.0,
        egui::TextFormat {
            font_id: FontId::proportional(size + 0.5),
            color: bullet_color,
            ..Default::default()
        },
    );
    let first_link = append_markdown_inline_to_job(&mut job, text, size, base_color, pal);
    if let Some(url) = first_link {
        let resp = ui.add(egui::Label::new(job).wrap().sense(Sense::click()));
        if resp
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(&url)
            .clicked()
        {
            if let Err(e) = open_external_url(&url) {
                return Some(e);
            }
        }
        None
    } else {
        ui.add(egui::Label::new(job).wrap());
        None
    }
}

fn find_next_markdown_link(s: &str) -> Option<(usize, usize, usize)> {
    let mut search_from = 0;
    while let Some(rel_lb) = s[search_from..].find('[') {
        let lb = search_from + rel_lb;
        let after_lb = &s[lb + 1..];
        if let Some(rb) = after_lb.find("](") {
            let label_part = &after_lb[..rb];
            if !label_part.contains('[') && !label_part.contains('\n') {
                let after_rb = &after_lb[rb + 2..];
                if let Some(rp) = after_rb.find(')') {
                    let url_part = &after_rb[..rp];
                    if !url_part.contains(' ') && !url_part.contains('\n') {
                        return Some((lb, lb + 1 + rb, lb + 1 + rb + 2 + rp));
                    }
                }
            }
        }
        search_from = lb + 1;
    }
    None
}

fn append_markdown_inline_to_job(
    job: &mut egui::text::LayoutJob,
    text: &str,
    size: f32,
    base_color: Color32,
    pal: &ThemePalette,
) -> Option<String> {
    let mut first_link: Option<String> = None;
    let mut rest = text;

    while !rest.is_empty() {
        let next_bold = rest.find("**");
        let next_code = rest.find('`');
        let next_link = find_next_markdown_link(rest);

        let min_pos = [next_bold, next_code, next_link.map(|(lb, _, _)| lb)]
            .into_iter()
            .flatten()
            .min();

        let Some(pos) = min_pos else {
            job.append(
                rest,
                0.0,
                egui::TextFormat {
                    font_id: FontId::proportional(size),
                    color: base_color,
                    ..Default::default()
                },
            );
            break;
        };

        if pos > 0 {
            job.append(
                &rest[..pos],
                0.0,
                egui::TextFormat {
                    font_id: FontId::proportional(size),
                    color: base_color,
                    ..Default::default()
                },
            );
            rest = &rest[pos..];
            continue;
        }

        if let Some((0, rb_idx, rp_idx)) = next_link {
            let label = &rest[1..rb_idx];
            let url = &rest[rb_idx + 2..rp_idx];
            if first_link.is_none() && (url.starts_with("http://") || url.starts_with("https://")) {
                first_link = Some(url.to_string());
            }
            let clean_lbl = label.trim_matches('*').trim_matches('`');
            job.append(
                clean_lbl,
                0.0,
                egui::TextFormat {
                    font_id: FontId::proportional(size),
                    color: pal.primary_hover,
                    underline: Stroke::new(1.0_f32, pal.primary_hover),
                    ..Default::default()
                },
            );
            rest = &rest[rp_idx + 1..];
            continue;
        }

        if rest.starts_with("**") {
            let after = &rest[2..];
            if let Some(end_b) = after.find("**") {
                let bold_txt = &after[..end_b];
                let clean_bold = extract_markdown_links_inline(bold_txt);
                job.append(
                    &clean_bold,
                    0.0,
                    egui::TextFormat {
                        font_id: FontId::proportional(size + 0.3),
                        color: pal.text_primary,
                        ..Default::default()
                    },
                );
                rest = &after[end_b + 2..];
                continue;
            }
        }

        if rest.starts_with('`') {
            let after = &rest[1..];
            if let Some(end_c) = after.find('`') {
                let code_txt = &after[..end_c];
                job.append(
                    code_txt,
                    0.0,
                    egui::TextFormat {
                        font_id: FontId::monospace((size - 0.6).max(10.5)),
                        color: pal.primary_hover,
                        background: pal.bg_input,
                        ..Default::default()
                    },
                );
                rest = &after[end_c + 1..];
                continue;
            }
        }

        let mut chars = rest.chars();
        if let Some(ch) = chars.next() {
            let mut buf = [0u8; 4];
            job.append(
                ch.encode_utf8(&mut buf),
                0.0,
                egui::TextFormat {
                    font_id: FontId::proportional(size),
                    color: base_color,
                    ..Default::default()
                },
            );
            rest = chars.as_str();
        } else {
            break;
        }
    }

    first_link
}

/// Collapse `[label](url)` inside a bold segment into `label` so raw URLs never leak.
fn extract_markdown_links_inline(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while !rest.is_empty() {
        if let Some((lb, rb, rp)) = find_next_markdown_link(rest) {
            out.push_str(&rest[..lb]);
            out.push_str(&rest[lb + 1..rb]);
            rest = &rest[rp + 1..];
        } else {
            out.push_str(rest);
            break;
        }
    }
    out
}
