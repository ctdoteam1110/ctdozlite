use super::*;

impl ZaloGuiApp {
    pub(super) fn render_call_overlay(&mut self, ctx: &egui::Context, pal: &ThemePalette) {
        let Some(mut call) = self.active_call.clone() else {
            return;
        };
        // Keep timer and video textures updating smoothly while call window is open
        ctx.request_repaint_after(Duration::from_millis(66));

        let elapsed_f = call.started_at.elapsed().as_secs_f32();
        let elapsed = elapsed_f as u64;
        let mins = elapsed / 60;
        let secs = elapsed % 60;
        let timer_str = format!("{mins:02}:{secs:02}");

        let mut hangup_clicked = false;
        let mut retry_clicked = false;

        let has_err = call.error_reason.is_some();
        let is_video_stage = (call.is_video || call.is_group) && !has_err;
        let default_w = if call.is_video || call.is_group {
            860.0
        } else {
            560.0
        };
        let default_h = if call.is_video || call.is_group {
            660.0
        } else {
            520.0
        };
        let win_title = if call.is_group {
            format!("Họp nhóm Zavi — {}", call.partner_name)
        } else if call.is_video {
            format!("Zalo Video Call — {}", call.partner_name)
        } else {
            format!("Zalo Voice Call — {}", call.partner_name)
        };

        let call_ava = self
            .threads
            .iter()
            .find(|t| !call.partner_id.is_empty() && t.id == call.partner_id)
            .or_else(|| self.threads.iter().find(|t| t.name == call.partner_name))
            .and_then(|t| t.avatar.clone());

        if call.is_group
            && !self.group_members_map.contains_key(&call.partner_id)
            && self.fetching_group_members.insert(call.partner_id.clone())
        {
            if let Some(tx) = WORKER_TX.get() {
                let _ = tx.send(WorkerCmd::FetchGroupMembers {
                    group_id: call.partner_id.clone(),
                });
            }
        }
        // Extract participants for Zavi SFU group call multi-tile view (tile 0 = local user `(Bạn)`, followed by remote members)
        let mut group_remotes: Vec<(String, Option<String>)> = Vec::new();
        if call.is_group || self.sticker_textures.contains_key("call_remote_video_1") {
            let self_disp = if self.user_name.trim().is_empty() {
                "Tôi".to_string()
            } else {
                self.user_name.trim().to_string()
            };
            group_remotes.push((format!("{self_disp} (Bạn)"), self.user_avatar.clone()));
            let my_low = self.user_name.trim().to_lowercase();
            let my_tokens: Vec<&str> = my_low.split_whitespace().collect();
            let is_me = |cand: &str| -> bool {
                let c_low = cand.trim().to_lowercase();
                if c_low.is_empty() || my_low.is_empty() {
                    return false;
                }
                c_low == my_low
                    || (c_low.split_whitespace().count() >= 2
                        && c_low.split_whitespace().all(|t| my_tokens.contains(&t)))
            };
            for part in call
                .partner_name
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                if !is_me(part) {
                    let p_low = part.to_lowercase();
                    let matched_ava = self
                        .threads
                        .iter()
                        .find(|t| !t.is_group && t.name.to_lowercase().contains(&p_low))
                        .and_then(|t| t.avatar.clone());
                    group_remotes.push((part.to_string(), matched_ava));
                }
            }
            if group_remotes.len() < 3 {
                if let Some(members) = self.group_members_map.get(&call.partner_id) {
                    for m in members {
                        if m.id != self.user_uin
                            && !is_me(&m.name)
                            && !group_remotes.iter().any(|(n, _)| n == &m.name)
                        {
                            group_remotes.push((m.name.clone(), m.avatar.clone()));
                        }
                    }
                }
            }
            if group_remotes.len() < 3 {
                if let Some(rest) = call_ava.as_deref().and_then(|s| s.strip_prefix("multi:")) {
                    for (idx, seg) in rest.split(';').enumerate() {
                        if idx == 0 && !seg.contains('|') {
                            continue;
                        }
                        if let Some((m_name, m_url)) = seg.split_once('|') {
                            let mn = m_name.trim();
                            if !mn.is_empty()
                                && !is_me(mn)
                                && !group_remotes.iter().any(|(n, _)| n == mn)
                            {
                                let url_opt = if m_url.trim().is_empty() {
                                    None
                                } else {
                                    Some(m_url.trim().to_string())
                                };
                                group_remotes.push((mn.to_string(), url_opt));
                            }
                        }
                    }
                }
            }
            while group_remotes.len() < 2 {
                let n = group_remotes.len();
                group_remotes.push((format!("Thành viên {n}"), None));
            }
        }
        let viewport_id = egui::ViewportId::from_hash_of("zalo_dedicated_call_window");
        let builder = egui::ViewportBuilder::default()
            .with_title(win_title)
            .with_inner_size([default_w, default_h])
            .with_min_inner_size([520.0, 480.0]);

        ctx.show_viewport_immediate(viewport_id, builder, |vp_ctx, _class| {
            if vp_ctx.input(|i| i.viewport().close_requested()) {
                hangup_clicked = true;
            }
            if vp_ctx.input(|i| i.key_pressed(Key::Escape)) && call.error_reason.is_some() {
                hangup_clicked = true;
            }

            let vp_w = vp_ctx.ctx().content_rect().width();

            // 1. TOP TOOLBAR PANEL: Badge · Mic · Camera · Refresh (vertically centered, responsive width)
            egui::Panel::top("call_vp_top_panel")
                .resizable(false)
                .exact_size(60.0)
                .show_separator_line(false)
                .frame(
                    egui::Frame::NONE
                        .fill(pal.bg_sidebar)
                        .inner_margin(Margin {
                            left: 16,
                            right: 16,
                            top: 12,
                            bottom: 4,
                        }),
                )
                .show_inside(vp_ctx, |ui| {
                    let pill_accent = if has_err {
                        pal.danger
                    } else if pal.is_dark {
                        Color32::from_rgb(74, 222, 128)
                    } else {
                        Color32::from_rgb(4, 120, 87)
                    };
                    let pill_col = pal.soft_tint(pill_accent);
                    let pill_stroke = pal.soft_stroke(pill_accent);
                    let pill_fg = if has_err {
                        pal.danger_text
                    } else if pal.is_dark {
                        Color32::from_rgb(110, 231, 183)
                    } else {
                        Color32::from_rgb(4, 120, 87)
                    };
                    let badge_txt = if call.is_group {
                        format!("{} Họp Zavi", lucide::VIDEO)
                    } else if call.is_video {
                        format!("{} Zalo Video · ZRTP", lucide::VIDEO)
                    } else {
                        format!("{} Zalo Voice · ZRTP", lucide::SHIELD_CHECK)
                    };
                    let badge_w = ui.fonts_mut(|f| {
                        let measured = f
                            .layout_no_wrap(
                                badge_txt.clone(),
                                FontId::proportional(11.5),
                                pill_fg,
                            )
                            .size()
                            .x;
                        (measured + 22.0).clamp(104.0, 168.0)
                    });
                    let (bar_w, combo_w) = compute_call_top_bar_layout(vp_w, badge_w);
                    let combo_chars = ((combo_w - 42.0) / 6.8).floor().clamp(8.0, 26.0) as usize;
                    let ref_w = 28.0_f32;
                    let gap = 8.0_f32;
                    let pad_x = 10.0_f32;

                    ui.vertical_centered(|ui| {
                        let (bar_rect, _) =
                            ui.allocate_exact_size(Vec2::new(bar_w, 40.0), Sense::hover());
                        ui.painter().rect_filled(
                            bar_rect,
                            CornerRadius::same(12),
                            pal.bg_elevated,
                        );
                        ui.painter().rect_stroke(
                            bar_rect,
                            CornerRadius::same(12),
                            Stroke::new(1.0_f32, pal.border),
                            egui::StrokeKind::Middle,
                        );

                        let item_cy = bar_rect.center().y;
                        let item_h = 28.0_f32;
                        let x0 = bar_rect.left() + pad_x;
                        let x1 = x0 + badge_w + gap;
                        let x2 = x1 + combo_w + gap;
                        let x3 = x2 + combo_w + gap;

                        let badge_rect = Rect::from_center_size(
                            Pos2::new(x0 + badge_w * 0.5, item_cy),
                            Vec2::new(badge_w, item_h),
                        );
                        let mic_rect = Rect::from_center_size(
                            Pos2::new(x1 + combo_w * 0.5, item_cy),
                            Vec2::new(combo_w, item_h),
                        );
                        let cam_rect = Rect::from_center_size(
                            Pos2::new(x2 + combo_w * 0.5, item_cy),
                            Vec2::new(combo_w, item_h),
                        );
                        let ref_rect = Rect::from_center_size(
                            Pos2::new(x3 + ref_w * 0.5, item_cy),
                            Vec2::new(ref_w, item_h),
                        );

                        ui.painter()
                            .rect_filled(badge_rect, CornerRadius::same(8), pill_col);
                        ui.painter().rect_stroke(
                            badge_rect,
                            CornerRadius::same(8),
                            Stroke::new(1.0_f32, pill_stroke),
                            egui::StrokeKind::Middle,
                        );
                        ui.painter().text(
                            badge_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            badge_txt,
                            FontId::proportional(11.5),
                            pill_fg,
                        );

                        let (mics, cams, call_dev_scanning) =
                            crate::media::list_media_devices_nonblocking(false);
                        if call_dev_scanning {
                            ctx.request_repaint_after(Duration::from_millis(120));
                        }

                        let cur_mic_lbl = if self.settings.selected_mic_device.is_empty() {
                            mics.first().map(String::as_str).unwrap_or("Mic mặc định")
                        } else {
                            &self.settings.selected_mic_device
                        };
                        let mic_btn_id = Id::new("call_vp_mic_btn");
                        let mic_id = Id::new("call_vp_mic_popup");
                        let mic_open = egui::Popup::is_id_open(ui.ctx(), mic_id);
                        let mic_resp = ui
                            .interact(mic_rect, mic_btn_id, Sense::click())
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .on_hover_text(format!("Micro: {cur_mic_lbl}"));
                        ui.painter().rect_filled(
                            mic_rect,
                            CornerRadius::same(8),
                            if mic_open || mic_resp.hovered() {
                                pal.bg_hover
                            } else {
                                pal.bg_input
                            },
                        );
                        ui.painter().rect_stroke(
                            mic_rect,
                            CornerRadius::same(8),
                            Stroke::new(
                                1.0_f32,
                                if mic_open || mic_resp.hovered() {
                                    pal.primary
                                } else {
                                    pal.border
                                },
                            ),
                            egui::StrokeKind::Middle,
                        );
                        let mic_clip = Rect::from_min_max(
                            Pos2::new(mic_rect.left() + 8.0, mic_rect.top()),
                            Pos2::new((mic_rect.right() - 24.0).max(mic_rect.left() + 12.0), mic_rect.bottom()),
                        );
                        ui.painter().with_clip_rect(mic_clip).text(
                            Pos2::new(mic_rect.left() + 10.0, item_cy),
                            egui::Align2::LEFT_CENTER,
                            format!(
                                "{} {}",
                                lucide::MIC,
                                truncate_chars(cur_mic_lbl, combo_chars)
                            ),
                            FontId::proportional(11.5),
                            pal.text_primary,
                        );
                        draw_lucide_icon(
                            ui.painter(),
                            Pos2::new(mic_rect.right() - 12.0, item_cy),
                            lucide::CHEVRON_DOWN,
                            11.5,
                            pal.text_secondary,
                        );
                        egui::Popup::from_toggle_button_response(&mic_resp)
                            .id(mic_id)
                            .close_behavior(egui::PopupCloseBehavior::CloseOnClick)
                            .show(|ui| {
                                ui.set_min_width(combo_w.max(260.0));
                                let def_sel = self.settings.selected_mic_device.is_empty();
                                let def_lbl = if def_sel {
                                    format!("{}  Mặc định hệ thống", lucide::CHECK)
                                } else {
                                    "Mặc định hệ thống".to_string()
                                };
                                if ui
                                    .selectable_label(def_sel, RichText::new(def_lbl).size(12.0))
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    self.settings.selected_mic_device.clear();
                                    crate::media::set_selected_mic_device("");
                                    self.settings.save();
                                }
                                for m in &mics {
                                    let is_sel = self.settings.selected_mic_device == *m;
                                    let row_txt = truncate_chars(m, 34);
                                    let disp = if is_sel {
                                        format!("{}  {row_txt}", lucide::CHECK)
                                    } else {
                                        row_txt.into_owned()
                                    };
                                    if ui
                                        .selectable_label(is_sel, RichText::new(disp).size(12.0))
                                        .on_hover_text(m.as_str())
                                        .on_hover_cursor(CursorIcon::PointingHand)
                                        .clicked()
                                    {
                                        self.settings.selected_mic_device = m.clone();
                                        crate::media::set_selected_mic_device(m);
                                        self.settings.save();
                                    }
                                }
                            },
                        );

                        let cur_cam_lbl = crate::gui::format_call_camera_label(
                            &self.settings.selected_camera_device,
                            &cams,
                            call_dev_scanning,
                        );
                        let cam_btn_id = Id::new("call_vp_cam_btn");
                        let cam_id = Id::new("call_vp_cam_popup");
                        let cam_open = egui::Popup::is_id_open(ui.ctx(), cam_id);
                        let cam_resp = ui
                            .interact(cam_rect, cam_btn_id, Sense::click())
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .on_hover_text(format!("Camera: {cur_cam_lbl}"));
                        ui.painter().rect_filled(
                            cam_rect,
                            CornerRadius::same(8),
                            if cam_open || cam_resp.hovered() {
                                pal.bg_hover
                            } else {
                                pal.bg_input
                            },
                        );
                        ui.painter().rect_stroke(
                            cam_rect,
                            CornerRadius::same(8),
                            Stroke::new(
                                1.0_f32,
                                if cam_open || cam_resp.hovered() {
                                    pal.primary
                                } else {
                                    pal.border
                                },
                            ),
                            egui::StrokeKind::Middle,
                        );
                        let cam_clip = Rect::from_min_max(
                            Pos2::new(cam_rect.left() + 8.0, cam_rect.top()),
                            Pos2::new((cam_rect.right() - 24.0).max(cam_rect.left() + 12.0), cam_rect.bottom()),
                        );
                        ui.painter().with_clip_rect(cam_clip).text(
                            Pos2::new(cam_rect.left() + 10.0, item_cy),
                            egui::Align2::LEFT_CENTER,
                            format!(
                                "{} {}",
                                lucide::VIDEO,
                                truncate_chars(cur_cam_lbl, combo_chars)
                            ),
                            FontId::proportional(11.5),
                            pal.text_primary,
                        );
                        draw_lucide_icon(
                            ui.painter(),
                            Pos2::new(cam_rect.right() - 12.0, item_cy),
                            lucide::CHEVRON_DOWN,
                            11.5,
                            pal.text_secondary,
                        );
                        egui::Popup::from_toggle_button_response(&cam_resp)
                            .id(cam_id)
                            .close_behavior(egui::PopupCloseBehavior::CloseOnClick)
                            .show(|ui| {
                                ui.set_min_width(combo_w.max(260.0));
                                let def_sel = self.settings.selected_camera_device.is_empty();
                                let def_lbl = if def_sel {
                                    format!("{}  Tự động (Camera đầu tiên)", lucide::CHECK)
                                } else {
                                    "Tự động (Camera đầu tiên)".to_string()
                                };
                                if ui
                                    .selectable_label(def_sel, RichText::new(def_lbl).size(12.0))
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    self.settings.selected_camera_device.clear();
                                    crate::media::set_selected_camera_device("");
                                    self.settings.save();
                                }
                                for c in &cams {
                                    let is_sel = self.settings.selected_camera_device == *c;
                                    let row_txt = truncate_chars(c, 34);
                                    let disp = if is_sel {
                                        format!("{}  {row_txt}", lucide::CHECK)
                                    } else {
                                        row_txt.into_owned()
                                    };
                                    if ui
                                        .selectable_label(is_sel, RichText::new(disp).size(12.0))
                                        .on_hover_text(c.as_str())
                                        .on_hover_cursor(CursorIcon::PointingHand)
                                        .clicked()
                                    {
                                        self.settings.selected_camera_device = c.clone();
                                        crate::media::set_selected_camera_device(c);
                                        self.settings.save();
                                    }
                                }
                                if cams.is_empty() {
                                    ui.label(
                                        RichText::new(if call_dev_scanning {
                                            "⏳ Đang quét thiết bị…"
                                        } else {
                                            "⚠️ Không phát hiện camera (bấm Quét lại)"
                                        })
                                        .size(11.5)
                                        .color(pal.text_muted),
                                    );
                                }
                            },
                        );

                        let ref_resp =
                            ui.interact(ref_rect, Id::new("call_vp_ref_btn"), Sense::click());
                        ui.painter().rect_filled(
                            ref_rect,
                            CornerRadius::same(8),
                            if ref_resp.hovered() {
                                pal.bg_hover
                            } else {
                                pal.bg_input
                            },
                        );
                        ui.painter().rect_stroke(
                            ref_rect,
                            CornerRadius::same(8),
                            Stroke::new(
                                1.0_f32,
                                if ref_resp.hovered() {
                                    pal.primary
                                } else {
                                    pal.border
                                },
                            ),
                            egui::StrokeKind::Middle,
                        );
                        draw_icon_refresh(
                            ui.painter(),
                            ref_rect.center(),
                            13.5,
                            if ref_resp.hovered() {
                                pal.text_primary
                            } else {
                                pal.text_secondary
                            },
                        );
                        if ref_resp
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .on_hover_text("Quét lại danh sách Mic & Camera")
                            .clicked()
                        {
                            let _ = crate::media::list_media_devices_nonblocking(true);
                            ctx.request_repaint_after(Duration::from_millis(120));
                        }
                    });
                });

            // 2. BOTTOM STATUS PILL + ACTION DOCK PANEL (never clipped at bottom edge)
            let bottom_panel_h = call_bottom_panel_height(has_err, call.is_incoming_ringing);
            let can_quick_reply = call.is_incoming_ringing
                && !has_err
                && !call.is_group
                && self.settings.quick_reply_enabled
                && !self.settings.quick_reply_items.is_empty();
            let mut quick_reply_toggled = false;

            egui::Panel::bottom("call_vp_bottom_panel")
                .resizable(false)
                .exact_size(bottom_panel_h)
                .show_separator_line(false)
                .frame(
                    egui::Frame::NONE
                        .fill(pal.bg_sidebar)
                        .inner_margin(Margin {
                            left: 20,
                            right: 20,
                            top: 4,
                            bottom: 14,
                        }),
                )
                .show_inside(vp_ctx, |ui| {
                    let vp_ctx = ui.ctx().clone();
                    let max_bot_w = (vp_w - 40.0).max(280.0);
                    ui.set_max_width(max_bot_w);
                    ui.vertical_centered(|ui| {
                        if let Some(err_msg) = &call.error_reason {
                            ui.label(
                                RichText::new("Cuộc gọi chưa kết nối được")
                                    .size(12.5)
                                    .color(pal.danger_text)
                                    .strong(),
                            );
                            ui.add_space(6.0);
                            let clean_err = err_msg
                                .strip_prefix("Lỗi khởi tạo cuộc gọi (401): ")
                                .unwrap_or(err_msg);
                            let banner_w = max_bot_w.min(460.0);
                            egui::Frame::NONE
                                .fill(pal.soft_tint(pal.danger))
                                .stroke(Stroke::new(1.0_f32, pal.soft_stroke(pal.danger)))
                                .corner_radius(CornerRadius::same(10))
                                .inner_margin(Margin::symmetric(12, 8))
                                .show(ui, |ui| {
                                    ui.set_max_width(banner_w);
                                    ui.label(
                                        RichText::new(truncate_chars(clean_err, 120))
                                            .size(12.0)
                                            .color(pal.danger_text),
                                    );
                                });
                        } else {
                            let status_full = format!("{}  ·  {}", call.state_label, timer_str);
                            let text_w = ui.fonts_mut(|f| {
                                f.layout_no_wrap(
                                    status_full,
                                    FontId::proportional(13.0),
                                    pal.text_primary,
                                )
                                .size()
                                .x
                            });
                            let pill_max_w = max_bot_w.max(180.0);
                            let pill_w = if text_w.is_finite() {
                                (text_w + 32.0).clamp(180.0, pill_max_w.max(180.0))
                            } else {
                                180.0
                            };
                            let (pill_rect, _) = ui.allocate_exact_size(
                                Vec2::new(pill_w, 28.0),
                                Sense::hover(),
                            );
                            ui.painter().rect_filled(
                                pill_rect,
                                CornerRadius::same(14),
                                pal.bg_elevated,
                            );
                            ui.painter().rect_stroke(
                                pill_rect,
                                CornerRadius::same(14),
                                Stroke::new(1.0_f32, pal.border),
                                egui::StrokeKind::Middle,
                            );
                            let mut job = egui::text::LayoutJob::default();
                            job.append(
                                &call.state_label,
                                0.0,
                                egui::TextFormat {
                                    font_id: FontId::proportional(12.5),
                                    color: pal.text_primary,
                                    ..Default::default()
                                },
                            );
                            job.append(
                                "  ·  ",
                                0.0,
                                egui::TextFormat {
                                    font_id: FontId::proportional(12.5),
                                    color: pal.text_muted,
                                    ..Default::default()
                                },
                            );
                            let timer_col = if pal.is_dark {
                                pal.accent_online
                            } else {
                                Color32::from_rgb(4, 120, 87)
                            };
                            job.append(
                                &timer_str,
                                0.0,
                                egui::TextFormat {
                                    font_id: FontId::monospace(13.0),
                                    color: timer_col,
                                    ..Default::default()
                                },
                            );
                            let galley = ui.fonts_mut(|f| f.layout_job(job));
                            ui.painter().galley(
                                Pos2::new(
                                    pill_rect.center().x - galley.size().x * 0.5,
                                    pill_rect.center().y - galley.size().y * 0.5,
                                ),
                                galley,
                                Color32::WHITE,
                            );
                        }

                        ui.add_space(10.0);

                        if has_err {
                            let dock_w = 224.0_f32;
                            let (dock_rect, _) =
                                ui.allocate_exact_size(Vec2::new(dock_w, 40.0), Sense::hover());
                            ui.scope_builder(egui::UiBuilder::new().max_rect(dock_rect), |ui| {
                                ui.horizontal_centered(|ui| {
                                    ui.spacing_mut().item_spacing.x = 12.0;
                                    let retry_btn = egui::Button::new(
                                        RichText::new(format!("{} Gọi lại", lucide::PHONE_CALL))
                                            .size(12.8)
                                            .color(pal.primary_fg)
                                            .strong(),
                                    )
                                    .fill(pal.primary)
                                    .corner_radius(CornerRadius::same(18))
                                    .min_size(Vec2::new(106.0, 36.0));
                                    if ui
                                        .add(retry_btn)
                                        .on_hover_cursor(CursorIcon::PointingHand)
                                        .clicked()
                                    {
                                        retry_clicked = true;
                                    }

                                    let close_btn = egui::Button::new(
                                        RichText::new(format!("{} Đóng", lucide::X))
                                            .size(12.8)
                                            .color(pal.text_primary)
                                            .strong(),
                                    )
                                    .fill(pal.bg_elevated)
                                    .stroke(Stroke::new(1.0_f32, pal.border))
                                    .corner_radius(CornerRadius::same(18))
                                    .min_size(Vec2::new(102.0, 36.0));
                                    if ui
                                        .add(close_btn)
                                        .on_hover_cursor(CursorIcon::PointingHand)
                                        .clicked()
                                    {
                                        hangup_clicked = true;
                                    }
                                });
                            });
                        } else if call.is_incoming_ringing {
                            let n_btns = 2
                                + usize::from(call.is_video)
                                + usize::from(can_quick_reply);
                            let (dock_rect, _) =
                                ui.allocate_exact_size(Vec2::new(max_bot_w, 78.0), Sense::hover());
                            let cols = compute_call_incoming_columns(
                                n_btns,
                                dock_rect.center().x,
                                max_bot_w,
                            );
                            let mut col_idx = 0usize;

                            let draw_incoming_slot = |ui: &mut egui::Ui,
                                                      col_idx: &mut usize,
                                                      id_tag: &str,
                                                      fill: Color32,
                                                      stroke: Stroke,
                                                      icon: &str,
                                                      icon_col: Color32,
                                                      label: &str,
                                                      label_col: Color32,
                                                      tip: &str|
                             -> bool {
                                let (col_x, col_w) =
                                    cols.get(*col_idx).copied().unwrap_or((dock_rect.left(), 78.0));
                                *col_idx += 1;
                                let cx = col_x + col_w * 0.5;
                                let circle_c = Pos2::new(cx, dock_rect.top() + 27.0);
                                let hit_r = Rect::from_center_size(circle_c, Vec2::splat(52.0));
                                let resp = ui
                                    .interact(hit_r, Id::new(id_tag), Sense::click())
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .on_hover_text(tip);
                                ui.painter().circle_filled(circle_c, 25.0, fill);
                                if stroke.width > 0.0 {
                                    ui.painter().circle_stroke(circle_c, 25.0, stroke);
                                }
                                draw_lucide_icon(ui.painter(), circle_c, icon, 19.5, icon_col);
                                ui.painter().text(
                                    Pos2::new(cx, dock_rect.top() + 66.0),
                                    egui::Align2::CENTER_CENTER,
                                    label,
                                    FontId::proportional(11.5),
                                    label_col,
                                );
                                resp.clicked()
                            };

                            if draw_incoming_slot(
                                ui,
                                &mut col_idx,
                                "call_in_decline",
                                pal.danger,
                                Stroke::NONE,
                                lucide::PHONE_OFF,
                                Color32::WHITE,
                                "Từ chối",
                                pal.text_secondary,
                                "Từ chối cuộc gọi (Esc)",
                            ) || vp_ctx.input(|i| i.key_pressed(Key::Escape))
                            {
                                if let Some(tx) = WORKER_TX.get() {
                                    let _ = tx.send(WorkerCmd::AnswerCall {
                                        accept: false,
                                        cam_start_off: false,
                                    });
                                }
                                self.active_call = None;
                            }

                            if can_quick_reply
                                && draw_incoming_slot(
                                    ui,
                                    &mut col_idx,
                                    "call_in_quick_reply",
                                    if call.quick_reply_popover_open {
                                        pal.soft_tint(pal.primary)
                                    } else {
                                        pal.bg_elevated
                                    },
                                    Stroke::new(
                                        1.0_f32,
                                        if call.quick_reply_popover_open {
                                            pal.primary
                                        } else {
                                            pal.border
                                        },
                                    ),
                                    lucide::MESSAGE_SQUARE,
                                    if call.quick_reply_popover_open {
                                        pal.primary_hover
                                    } else {
                                        pal.text_primary
                                    },
                                    "Phản hồi",
                                    pal.text_primary,
                                    "Từ chối & gửi tin nhắn phản hồi nhanh",
                                )
                            {
                                call.quick_reply_popover_open = !call.quick_reply_popover_open;
                                quick_reply_toggled = true;
                            }

                            if call.is_video
                                && draw_incoming_slot(
                                    ui,
                                    &mut col_idx,
                                    "call_in_voice_only",
                                    pal.bg_elevated,
                                    Stroke::new(1.2_f32, pal.soft_stroke(pal.primary)),
                                    lucide::VIDEO_OFF,
                                    pal.text_primary,
                                    "Chỉ thoại",
                                    pal.text_primary,
                                    "Trả lời không mở camera",
                                )
                            {
                                call.is_incoming_ringing = false;
                                call.cam_enabled = false;
                                call.quick_reply_popover_open = false;
                                call.state_label = "Đang kết nối cuộc gọi…".into();
                                if let Some(tx) = WORKER_TX.get() {
                                    let _ = tx.send(WorkerCmd::AnswerCall {
                                        accept: true,
                                        cam_start_off: true,
                                    });
                                }
                            }

                            let accept_fg = if pal.is_dark {
                                Color32::from_rgb(10, 20, 14)
                            } else {
                                Color32::WHITE
                            };
                            let accept_label_col = if pal.is_dark {
                                pal.accent_online
                            } else {
                                Color32::from_rgb(4, 120, 87)
                            };
                            if draw_incoming_slot(
                                ui,
                                &mut col_idx,
                                "call_in_accept",
                                pal.accent_online,
                                Stroke::NONE,
                                if call.is_video {
                                    lucide::VIDEO
                                } else {
                                    lucide::PHONE_CALL
                                },
                                accept_fg,
                                if call.is_video { "Bật cam" } else { "Nghe máy" },
                                accept_label_col,
                                "Nghe máy (Enter)",
                            ) || vp_ctx.input(|i| i.key_pressed(Key::Enter))
                            {
                                call.is_incoming_ringing = false;
                                call.quick_reply_popover_open = false;
                                call.state_label = "Đang kết nối cuộc gọi…".into();
                                let cam_start_off = if call.is_video {
                                    let can_cam = self.probe_local_camera_readiness(true)
                                        == crate::gui::CameraReadiness::Ready;
                                    call.cam_enabled = can_cam;
                                    !can_cam
                                } else {
                                    call.cam_enabled = false;
                                    false
                                };
                                if let Some(tx) = WORKER_TX.get() {
                                    let _ = tx.send(WorkerCmd::AnswerCall {
                                        accept: true,
                                        cam_start_off,
                                    });
                                }
                            }
                        } else {
                            let is_multi_dock = call.is_group
                                || self.sticker_textures.contains_key("call_remote_video_1");
                            let n_active_btns =
                                3 + usize::from(is_multi_dock) + usize::from(call.is_group);
                            let (dock_rect, _) =
                                ui.allocate_exact_size(Vec2::new(max_bot_w, 74.0), Sense::hover());
                            let cols = compute_call_incoming_columns(
                                n_active_btns,
                                dock_rect.center().x,
                                max_bot_w,
                            );
                            let mut col_idx = 0usize;

                            let draw_active_slot = |ui: &mut egui::Ui,
                                                    col_idx: &mut usize,
                                                    id_tag: &str,
                                                    radius: f32,
                                                    fill: Color32,
                                                    stroke: Stroke,
                                                    icon: &str,
                                                    icon_size: f32,
                                                    icon_col: Color32,
                                                    label: &str,
                                                    label_col: Color32,
                                                    tip: &str|
                             -> bool {
                                let (col_x, col_w) =
                                    cols.get(*col_idx).copied().unwrap_or((dock_rect.left(), 78.0));
                                *col_idx += 1;
                                let cx = col_x + col_w * 0.5;
                                let circle_c = Pos2::new(cx, dock_rect.top() + 26.0);
                                let hit_r =
                                    Rect::from_center_size(circle_c, Vec2::splat(radius * 2.0 + 4.0));
                                let resp = ui
                                    .interact(hit_r, Id::new(id_tag), Sense::click())
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .on_hover_text(tip);
                                ui.painter().circle_filled(circle_c, radius, fill);
                                if stroke.width > 0.0 {
                                    ui.painter().circle_stroke(circle_c, radius, stroke);
                                }
                                draw_lucide_icon(ui.painter(), circle_c, icon, icon_size, icon_col);
                                ui.painter().text(
                                    Pos2::new(cx, dock_rect.top() + 63.0),
                                    egui::Align2::CENTER_CENTER,
                                    label,
                                    FontId::proportional(11.0),
                                    label_col,
                                );
                                resp.clicked()
                            };

                            let toggle_mic_shortcut = !vp_ctx.egui_wants_keyboard_input()
                                && vp_ctx.input(|i| i.key_pressed(Key::M));
                            let toggle_cam_shortcut = !vp_ctx.egui_wants_keyboard_input()
                                && vp_ctx.input(|i| i.key_pressed(Key::V));

                            if draw_active_slot(
                                ui,
                                &mut col_idx,
                                "call_act_mic",
                                23.0,
                                if call.mic_muted {
                                    pal.soft_tint(pal.warning)
                                } else {
                                    pal.bg_elevated
                                },
                                Stroke::new(
                                    1.0_f32,
                                    if call.mic_muted {
                                        pal.warning
                                    } else {
                                        pal.border
                                    },
                                ),
                                if call.mic_muted {
                                    lucide::MIC_OFF
                                } else {
                                    lucide::MIC
                                },
                                18.5,
                                if call.mic_muted {
                                    pal.warning
                                } else {
                                    pal.text_primary
                                },
                                if call.mic_muted { "Bật mic" } else { "Tắt mic" },
                                if call.mic_muted {
                                    pal.warning
                                } else {
                                    pal.text_secondary
                                },
                                if call.mic_muted {
                                    "Bật Micro (M)"
                                } else {
                                    "Tắt Micro (M)"
                                },
                            ) || toggle_mic_shortcut
                            {
                                call.mic_muted = !call.mic_muted;
                                if let Some(tx) = WORKER_TX.get() {
                                    let _ = tx.send(WorkerCmd::SetCallMediaState {
                                        is_on_mic: !call.mic_muted,
                                        is_on_cam: call.cam_enabled,
                                    });
                                }
                            }

                            if draw_active_slot(
                                ui,
                                &mut col_idx,
                                "call_act_hangup",
                                26.0,
                                pal.danger,
                                Stroke::NONE,
                                lucide::PHONE_OFF,
                                20.5,
                                Color32::WHITE,
                                "Kết thúc",
                                pal.danger_text,
                                "Kết thúc cuộc gọi",
                            ) {
                                hangup_clicked = true;
                            }

                            if draw_active_slot(
                                ui,
                                &mut col_idx,
                                "call_act_cam",
                                23.0,
                                if call.cam_enabled {
                                    pal.soft_tint(pal.primary)
                                } else {
                                    pal.bg_elevated
                                },
                                Stroke::new(
                                    1.0_f32,
                                    if call.cam_enabled {
                                        pal.primary
                                    } else {
                                        pal.border
                                    },
                                ),
                                if call.cam_enabled {
                                    lucide::VIDEO
                                } else {
                                    lucide::VIDEO_OFF
                                },
                                18.5,
                                if call.cam_enabled {
                                    pal.primary_hover
                                } else {
                                    pal.text_primary
                                },
                                if call.cam_enabled { "Tắt cam" } else { "Bật cam" },
                                if call.cam_enabled {
                                    pal.primary_hover
                                } else {
                                    pal.text_secondary
                                },
                                if call.cam_enabled {
                                    "Tắt Camera (V)"
                                } else {
                                    "Bật Camera (V)"
                                },
                            ) || toggle_cam_shortcut
                            {
                                let prev_cam = call.cam_enabled;
                                if !call.cam_enabled {
                                    let readiness = self.probe_local_camera_readiness(false);
                                    let (next_cam, _) = crate::gui::next_camera_toggle_state(
                                        call.cam_enabled,
                                        readiness,
                                    );
                                    if next_cam {
                                        call.cam_enabled = true;
                                        call.is_video = true;
                                    }
                                } else {
                                    call.cam_enabled = false;
                                    crate::gui::remove_cached_texture(
                                        &mut self.sticker_textures,
                                        &mut self.texture_lru,
                                        &mut self.last_frame_textures,
                                        "call_local_video",
                                    );
                                }
                                if call.cam_enabled != prev_cam {
                                    if let Some(tx) = WORKER_TX.get() {
                                        let _ = tx.send(WorkerCmd::SetCallMediaState {
                                            is_on_mic: !call.mic_muted,
                                            is_on_cam: call.cam_enabled,
                                        });
                                    }
                                }
                            }

                            if is_multi_dock
                                && draw_active_slot(
                                    ui,
                                    &mut col_idx,
                                    "call_act_layout",
                                    21.0,
                                    if call.speaker_view {
                                        pal.soft_tint(pal.primary)
                                    } else {
                                        pal.bg_elevated
                                    },
                                    Stroke::new(
                                        1.0_f32,
                                        if call.speaker_view {
                                            pal.primary
                                        } else {
                                            pal.border
                                        },
                                    ),
                                    lucide::PANEL_RIGHT,
                                    16.5,
                                    if call.speaker_view {
                                        pal.primary_hover
                                    } else {
                                        pal.text_primary
                                    },
                                    "Bố cục",
                                    pal.text_secondary,
                                    if call.speaker_view {
                                        "Chế độ Người nói (Bấm để chuyển sang Lưới Gallery)"
                                    } else {
                                        "Chế độ Lưới Gallery (Bấm để chuyển sang Người nói)"
                                    },
                                )
                            {
                                call.speaker_view = !call.speaker_view;
                            }

                            if call.is_group {
                                let (col_x, col_w) =
                                    cols.get(col_idx).copied().unwrap_or((dock_rect.left(), 78.0));
                                let cx = col_x + col_w * 0.5;
                                let circle_c = Pos2::new(cx, dock_rect.top() + 26.0);
                                let hit_r = Rect::from_center_size(circle_c, Vec2::splat(46.0));
                                let mem_resp = ui
                                    .interact(hit_r, Id::new("call_act_members"), Sense::click())
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .on_hover_text(format!(
                                        "Thành viên cuộc gọi Zavi ({}) & Mời thêm",
                                        group_remotes.len()
                                    ));
                                ui.painter().circle_filled(
                                    circle_c,
                                    21.0,
                                    if call.members_popover_open {
                                        pal.soft_tint(pal.primary)
                                    } else if mem_resp.hovered() {
                                        pal.bg_hover
                                    } else {
                                        pal.bg_elevated
                                    },
                                );
                                ui.painter().circle_stroke(
                                    circle_c,
                                    21.0,
                                    Stroke::new(
                                        1.0_f32,
                                        if call.members_popover_open {
                                            pal.primary
                                        } else {
                                            pal.border
                                        },
                                    ),
                                );
                                draw_lucide_icon(
                                    ui.painter(),
                                    circle_c,
                                    lucide::USERS,
                                    17.0,
                                    if call.members_popover_open {
                                        pal.primary_hover
                                    } else {
                                        pal.text_primary
                                    },
                                );
                                let cnt_pos = Pos2::new(circle_c.x + 15.0, circle_c.y - 14.0);
                                ui.painter().circle_filled(cnt_pos, 8.5, pal.primary);
                                ui.painter().text(
                                    cnt_pos,
                                    egui::Align2::CENTER_CENTER,
                                    group_remotes.len().to_string(),
                                    FontId::proportional(9.5),
                                    pal.primary_fg,
                                );
                                ui.painter().text(
                                    Pos2::new(cx, dock_rect.top() + 63.0),
                                    egui::Align2::CENTER_CENTER,
                                    "Thành viên",
                                    FontId::proportional(11.0),
                                    pal.text_secondary,
                                );
                                if mem_resp.clicked() {
                                    call.members_popover_open = !call.members_popover_open;
                                }
                            }

                            ui.add_space(6.0);
                            let per_page = compute_call_per_page((vp_w - 64.0).max(280.0));
                            let total_pages = group_remotes.len().div_ceil(per_page).max(1);
                            let strip_w: f32 = if total_pages > 1 { 344.0 } else { 256.0 };
                            let (strip_rect, _) = ui.allocate_exact_size(
                                Vec2::new(strip_w.min(max_bot_w), 26.0),
                                Sense::hover(),
                            );
                            ui.painter().rect_filled(
                                strip_rect,
                                CornerRadius::same(11),
                                pal.bg_elevated,
                            );
                            ui.painter().rect_stroke(
                                strip_rect,
                                CornerRadius::same(11),
                                Stroke::new(1.0_f32, pal.border),
                                egui::StrokeKind::Middle,
                            );
                            let inner_strip = strip_rect.shrink2(Vec2::new(10.0, 2.0));
                            ui.scope_builder(egui::UiBuilder::new().max_rect(inner_strip), |ui| {
                                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                    ui.spacing_mut().item_spacing.x = 7.0;
                                    let (mic_ic_r, _) =
                                        ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                                    draw_lucide_icon(
                                        ui.painter(),
                                        mic_ic_r.center(),
                                        if call.mic_muted {
                                            lucide::MIC_OFF
                                        } else {
                                            lucide::MIC
                                        },
                                        12.0,
                                        if call.mic_muted {
                                            pal.warning
                                        } else {
                                            pal.text_secondary
                                        },
                                    );
                                    let lvl = (crate::media::mic_level_permille() as f32 / 1000.0)
                                        .clamp(0.0, 1.0);
                                    let (bar_r, _) = ui.allocate_exact_size(
                                        Vec2::new(62.0, 5.0),
                                        Sense::hover(),
                                    );
                                    ui.painter().rect_filled(
                                        bar_r,
                                        CornerRadius::same(2),
                                        pal.bg_input_track,
                                    );
                                    if !call.mic_muted && lvl > 0.005 {
                                        let fw = (bar_r.width() * lvl).max(3.0);
                                        let fcol = if lvl > 0.85 {
                                            pal.danger
                                        } else if lvl > 0.6 {
                                            pal.warning
                                        } else {
                                            pal.accent_online
                                        };
                                        ui.painter().rect_filled(
                                            Rect::from_min_size(
                                                bar_r.min,
                                                Vec2::new(fw, bar_r.height()),
                                            ),
                                            CornerRadius::same(2),
                                            fcol,
                                        );
                                    }
                                    let mut g = self.settings.mic_gain_percent;
                                    if ui
                                        .add_sized(
                                            [86.0, 16.0],
                                            egui::Slider::new(&mut g, 0..=200).show_value(false),
                                        )
                                        .on_hover_text("Độ nhạy Micro (0% – 200%)")
                                        .changed()
                                    {
                                        self.settings.mic_gain_percent = g;
                                        crate::media::set_mic_gain_percent(g);
                                        self.settings.save();
                                    }
                                    ui.label(
                                        RichText::new(format!("{g:>3}%"))
                                            .font(FontId::monospace(11.0))
                                            .color(pal.text_secondary),
                                    );

                                    if total_pages > 1 {
                                        ui.add_space(4.0);
                                        if ui
                                            .add_enabled(
                                                call.call_page > 0,
                                                egui::Button::new(
                                                    RichText::new("‹")
                                                        .size(13.0)
                                                        .color(pal.text_primary),
                                                )
                                                .fill(Color32::TRANSPARENT)
                                                .min_size(Vec2::new(20.0, 18.0)),
                                            )
                                            .on_hover_text("Trang trước")
                                            .clicked()
                                        {
                                            call.call_page = call.call_page.saturating_sub(1);
                                        }
                                        ui.label(
                                            RichText::new(format!(
                                                "{}/{}",
                                                (call.call_page + 1).min(total_pages),
                                                total_pages
                                            ))
                                            .font(FontId::monospace(11.0))
                                            .color(pal.text_secondary),
                                        );
                                        if ui
                                            .add_enabled(
                                                call.call_page + 1 < total_pages,
                                                egui::Button::new(
                                                    RichText::new("›")
                                                        .size(13.0)
                                                        .color(pal.text_primary),
                                                )
                                                .fill(Color32::TRANSPARENT)
                                                .min_size(Vec2::new(20.0, 18.0)),
                                            )
                                            .on_hover_text("Trang sau")
                                            .clicked()
                                        {
                                            call.call_page =
                                                (call.call_page + 1).min(total_pages - 1);
                                        }
                                    }
                                });
                            });
                        }
                    });
                });

            if can_quick_reply && call.quick_reply_popover_open {
                let mut picked_tpl: Option<String> = None;
                let mut dismiss_quick_reply = false;
                let qr_area_resp = egui::Area::new(Id::new("call_quick_reply_popover"))
                    .order(egui::Order::Foreground)
                    .anchor(
                        egui::Align2::CENTER_BOTTOM,
                        Vec2::new(0.0, -(bottom_panel_h + 10.0)),
                    )
                    .show(vp_ctx, |ui| {
                        egui::Frame::NONE
                            .fill(pal.bg_elevated)
                            .corner_radius(CornerRadius::same(12))
                            .stroke(Stroke::new(1.0_f32, pal.border))
                            .inner_margin(Margin::symmetric(12, 10))
                            .show(ui, |ui| {
                                let card_w = (vp_w - 64.0).clamp(240.0, 340.0);
                                ui.set_width(card_w);
                                ui.label(
                                    RichText::new("Chọn tin nhắn để từ chối & gửi ngay:")
                                        .size(11.8)
                                        .color(pal.text_secondary)
                                        .strong(),
                                );
                                ui.add_space(6.0);
                                for tpl in &self.settings.quick_reply_items {
                                    let btn = egui::Button::new(
                                        RichText::new(tpl.as_str())
                                            .size(12.5)
                                            .color(pal.text_primary),
                                    )
                                    .fill(pal.bg_input)
                                    .stroke(Stroke::new(1.0_f32, pal.border))
                                    .corner_radius(CornerRadius::same(8))
                                    .min_size(Vec2::new(card_w, 30.0));
                                    if ui
                                        .add(btn)
                                        .on_hover_cursor(CursorIcon::PointingHand)
                                        .clicked()
                                    {
                                        picked_tpl = Some(tpl.clone());
                                    }
                                    ui.add_space(4.0);
                                }
                            });
                    });
                if !quick_reply_toggled
                    && vp_ctx.input(|i| i.pointer.any_click())
                    && !qr_area_resp.response.hovered()
                {
                    dismiss_quick_reply = true;
                }
                if let Some(tpl) = picked_tpl {
                    if let Some(tx) = WORKER_TX.get() {
                        let _ = tx.send(WorkerCmd::AnswerCall {
                            accept: false,
                            cam_start_off: false,
                        });
                        let _ = tx.send(WorkerCmd::SendMessage {
                            to_id: call.partner_id.clone(),
                            text: tpl,
                            is_group: false,
                            mentions: Vec::new(),
                        });
                    }
                    self.show_toast("Đã từ chối và gửi phản hồi nhanh");
                    self.active_call = None;
                } else if dismiss_quick_reply {
                    call.quick_reply_popover_open = false;
                }
            }

            if call.is_group && call.members_popover_open {
                let mut popover_open = call.members_popover_open;
                let mut invited_member: Option<(String, String)> = None;
                egui::Window::new(format!(
                    "Thành viên cuộc gọi ({})",
                    group_remotes.len()
                ))
                .id(Id::new("group_call_members_popover"))
                .open(&mut popover_open)
                .collapsible(false)
                .resizable(false)
                .default_width(300.0)
                .anchor(egui::Align2::RIGHT_BOTTOM, Vec2::new(-20.0, -110.0))
                .show(vp_ctx, |ui| {
                    ui.label(
                        RichText::new("Đang trong cuộc gọi")
                            .size(11.5)
                            .color(pal.text_muted)
                            .strong(),
                    );
                    ui.add_space(4.0);
                    egui::ScrollArea::vertical()
                        .id_salt("group_call_in_call_scroll")
                        .max_height(130.0)
                        .show(ui, |ui| {
                            for (p_name, p_ava) in &group_remotes {
                                ui.horizontal(|ui| {
                                    let (av_r, _) = ui.allocate_exact_size(
                                        Vec2::splat(26.0),
                                        Sense::hover(),
                                    );
                                    paint_user_avatar(
                                        ui.painter(),
                                        av_r.center(),
                                        12.0,
                                        p_name,
                                        false,
                                        p_ava.as_deref(),
                                        &self.sticker_textures,
                                        &mut self.loading_stickers,
                                    );
                                    ui.label(
                                        RichText::new(p_name.as_str())
                                            .size(12.5)
                                            .color(pal.text_primary),
                                    );
                                });
                                ui.add_space(2.0);
                            }
                        });

                    ui.separator();
                    ui.label(
                        RichText::new("Mời thêm thành viên nhóm")
                            .size(11.5)
                            .color(pal.text_muted)
                            .strong(),
                    );
                    ui.add_space(4.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut call.invite_search_query)
                            .hint_text("Tìm tên thành viên…")
                            .desired_width(f32::INFINITY),
                    );
                    ui.add_space(4.0);

                    let q_fold = call.invite_search_query.trim().to_lowercase();
                    let active_names: Vec<String> =
                        group_remotes.iter().map(|(n, _)| n.clone()).collect();
                    let members_list = self
                        .group_members_map
                        .get(&call.partner_id)
                        .cloned()
                        .unwrap_or_default();

                    egui::ScrollArea::vertical()
                        .id_salt("group_call_invite_scroll")
                        .max_height(160.0)
                        .show(ui, |ui| {
                            let mut any_shown = false;
                            for m in &members_list {
                                if m.id == self.user_uin
                                    || active_names.iter().any(|n| n == &m.name)
                                {
                                    continue;
                                }
                                if !q_fold.is_empty() && !m.name.to_lowercase().contains(&q_fold) {
                                    continue;
                                }
                                any_shown = true;
                                ui.horizontal(|ui| {
                                    let (av_r, _) = ui.allocate_exact_size(
                                        Vec2::splat(26.0),
                                        Sense::hover(),
                                    );
                                    paint_user_avatar(
                                        ui.painter(),
                                        av_r.center(),
                                        12.0,
                                        &m.name,
                                        false,
                                        m.avatar.as_deref(),
                                        &self.sticker_textures,
                                        &mut self.loading_stickers,
                                    );
                                    ui.label(
                                        RichText::new(truncate_chars(&m.name, 20))
                                            .size(12.5)
                                            .color(pal.text_primary),
                                    );
                                    ui.with_layout(
                                        Layout::right_to_left(Align::Center),
                                        |ui| {
                                            let btn = egui::Button::new(
                                                RichText::new("Mời gọi")
                                                    .size(11.5)
                                                    .color(Color32::WHITE),
                                            )
                                            .fill(pal.primary)
                                            .corner_radius(CornerRadius::same(5));
                                            if ui
                                                .add(btn)
                                                .on_hover_cursor(CursorIcon::PointingHand)
                                                .clicked()
                                            {
                                                invited_member =
                                                    Some((m.id.clone(), m.name.clone()));
                                            }
                                        },
                                    );
                                });
                                ui.add_space(2.0);
                            }
                            if !any_shown {
                                ui.label(
                                    RichText::new("Không còn thành viên nào phù hợp")
                                        .size(11.5)
                                        .color(pal.text_muted),
                                );
                            }
                        });
                });
                call.members_popover_open = popover_open;
                if let Some((uid, uname)) = invited_member {
                    if let Some(tx) = WORKER_TX.get() {
                        let _ = tx.send(WorkerCmd::InviteGroupCallMembers {
                            user_ids: vec![uid],
                        });
                    }
                    if !call.partner_name.contains(&uname) {
                        call.partner_name = format!("{}, {}", call.partner_name, uname);
                    }
                    self.show_toast(format!("Đã gửi lời mời gọi nhóm tới {uname}"));
                }
            }

            // 3. CENTRAL VIDEO / AVATAR STAGE PANEL (uses exact remaining height between top & bottom panels)
            egui::CentralPanel::default()
                .frame(
                    egui::Frame::NONE
                        .fill(pal.bg_sidebar)
                        .inner_margin(Margin::symmetric(20, 8)),
                )
                .show(vp_ctx, |ui| {
                    let stage_avail_w = (vp_w - 40.0).max(280.0);
                    let stage_avail_h = ui.available_height().max(180.0);
                    ui.set_max_width(stage_avail_w);

                    ui.vertical_centered(|ui| {
                        if is_video_stage {
                            let stage_bg = if pal.is_dark {
                                Color32::from_rgb(15, 20, 30)
                            } else {
                                pal.bg_app
                            };
                            let (stage_rect, _) = ui.allocate_exact_size(
                                Vec2::new(stage_avail_w, stage_avail_h),
                                Sense::hover(),
                            );
                            let painter = ui.painter();
                            painter.rect_filled(
                                stage_rect,
                                CornerRadius::same(16),
                                stage_bg,
                            );
                            painter.rect_stroke(
                                stage_rect,
                                CornerRadius::same(16),
                                Stroke::new(1.0_f32, pal.border),
                                egui::StrokeKind::Middle,
                            );

                            let is_multi_stage =
                                call.is_group || self.sticker_textures.contains_key("call_remote_video_1");
                            if is_multi_stage {
                                let inner = stage_rect.shrink(12.0);
                                let per_page = compute_call_per_page(inner.width());
                                let total_pages = group_remotes.len().div_ceil(per_page).max(1);
                                if call.call_page >= total_pages {
                                    call.call_page = total_pages - 1;
                                }
                                let page_start = call.call_page * per_page;
                                let page_end = (page_start + per_page).min(group_remotes.len());
                                let page_remotes = &group_remotes[page_start..page_end];
                                let n_tiles = page_remotes.len().clamp(1, 6);
                                let gap = 10.0_f32;
                                let mut aspects = Vec::with_capacity(n_tiles);
                                for idx in 0..n_tiles {
                                    let global_idx = page_start + idx;
                                    let tk = if global_idx == 0 {
                                        "call_local_video".to_string()
                                    } else if global_idx == 1 {
                                        "call_remote_video".to_string()
                                    } else {
                                        format!("call_remote_video_{}", global_idx - 1)
                                    };
                                    let a = self
                                        .sticker_textures
                                        .get(&tk)
                                        .map(|t| {
                                            let s = t.size_vec2();
                                            if s.y > 0.0 { s.x / s.y } else { 16.0 / 9.0 }
                                        })
                                        .unwrap_or(16.0 / 9.0);
                                    aspects.push(a);
                                }
                                let tile_rects: Vec<Rect> = if call.speaker_view && n_tiles >= 2 {
                                    let (main_r, strip_rs) = compute_call_speaker_layout(
                                        n_tiles - 1,
                                        inner,
                                        gap,
                                        16.0 / 9.0,
                                    );
                                    let pinned = call.pinned_tile_idx.min(n_tiles - 1);
                                    let mut out = vec![Rect::NOTHING; n_tiles];
                                    out[pinned] = main_r;
                                    let mut s_i = 0;
                                    for i in 0..n_tiles {
                                        if i == pinned {
                                            continue;
                                        }
                                        if let Some(sr) = strip_rs.get(s_i).copied() {
                                            out[i] = sr;
                                        }
                                        s_i += 1;
                                    }
                                    out
                                } else if n_tiles <= 2 {
                                    compute_call_fit_aspects(&aspects, inner, gap)
                                } else {
                                    compute_call_gallery_tiles(n_tiles, inner, gap, 16.0 / 9.0)
                                };
                                let remote_speaking = crate::media::is_remote_speaking();
                                let local_speaking =
                                    !call.mic_muted && crate::media::mic_level_permille() > 45;

                                for idx in 0..n_tiles {
                                    let Some(tile_rect) = tile_rects
                                        .get(idx)
                                        .copied()
                                        .filter(|r| *r != Rect::NOTHING && r.is_positive())
                                    else {
                                        continue;
                                    };
                                    let global_idx = page_start + idx;
                                    let is_self_tile = global_idx == 0;
                                    let tile_resp = ui.interact(
                                        tile_rect,
                                        Id::new(("call_group_tile", global_idx)),
                                        Sense::click(),
                                    );
                                    if tile_resp
                                        .on_hover_cursor(CursorIcon::PointingHand)
                                        .on_hover_text("Bấm để ghim người này lên khung chính (Speaker View)")
                                        .clicked()
                                    {
                                        call.pinned_tile_idx = idx;
                                        call.speaker_view = true;
                                    }
                                    painter.rect_filled(
                                        tile_rect,
                                        CornerRadius::same(14),
                                        Color32::from_rgb(10, 14, 22),
                                    );
                                    let is_active_speaker = if is_self_tile {
                                        local_speaking
                                    } else {
                                        global_idx == 1 && remote_speaking
                                    };
                                    painter.rect_stroke(
                                        tile_rect,
                                        CornerRadius::same(14),
                                        Stroke::new(
                                            if is_active_speaker { 2.4_f32 } else { 1.0_f32 },
                                            if is_active_speaker {
                                                pal.accent_online
                                            } else {
                                                pal.border
                                            },
                                        ),
                                        egui::StrokeKind::Middle,
                                    );

                                    let tex_key = if is_self_tile {
                                        "call_local_video".to_string()
                                    } else if global_idx == 1 {
                                        "call_remote_video".to_string()
                                    } else {
                                        format!("call_remote_video_{}", global_idx - 1)
                                    };
                                    let (ref p_name, ref p_ava) = page_remotes[idx];
                                    let show_tex = (!is_self_tile || call.cam_enabled)
                                        && self.sticker_textures.contains_key(&tex_key);
                                    let has_vid = if show_tex {
                                        if let Some(vtex) = self.sticker_textures.get(&tex_key) {
                                            crate::gui::mark_texture_used(&tex_key);
                                            let t_inner = tile_rect.shrink(6.0);
                                            let tex_size = vtex.size_vec2();
                                            let tex_aspect = if tex_size.y > 0.0 {
                                                tex_size.x / tex_size.y
                                            } else {
                                                4.0 / 3.0
                                            };
                                            let box_aspect =
                                                t_inner.width() / t_inner.height().max(1.0);
                                            let draw_size = if box_aspect > tex_aspect {
                                                Vec2::new(
                                                    t_inner.height() * tex_aspect,
                                                    t_inner.height(),
                                                )
                                            } else {
                                                Vec2::new(
                                                    t_inner.width(),
                                                    t_inner.width() / tex_aspect,
                                                )
                                            };
                                            let draw_rect =
                                                Rect::from_center_size(t_inner.center(), draw_size);
                                            painter.image(
                                                vtex.id(),
                                                draw_rect,
                                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                                Color32::WHITE,
                                            );
                                            true
                                        } else {
                                            false
                                        }
                                    } else {
                                        let center = Pos2::new(
                                            tile_rect.center().x,
                                            tile_rect.center().y - 16.0,
                                        );
                                        let pulse = ((elapsed_f * 2.6 + idx as f32).sin() * 0.5
                                            + 0.5)
                                            .clamp(0.0, 1.0);
                                        painter.circle_filled(
                                            center,
                                            40.0 + pulse * 5.0,
                                            pal.primary.linear_multiply(0.12),
                                        );
                                        painter.circle_stroke(
                                            center,
                                            37.0,
                                            Stroke::new(
                                                1.6_f32,
                                                pal.primary_hover.linear_multiply(0.8),
                                            ),
                                        );
                                        paint_user_avatar(
                                            painter,
                                            center,
                                            34.0,
                                            p_name,
                                            false,
                                            p_ava.as_deref(),
                                            &self.sticker_textures,
                                            &mut self.loading_stickers,
                                        );
                                        painter.text(
                                            Pos2::new(tile_rect.center().x, center.y + 52.0),
                                            egui::Align2::CENTER_CENTER,
                                            p_name,
                                            FontId::proportional(15.5),
                                            pal.text_primary,
                                        );
                                        let sub_status = if is_self_tile {
                                            "Trong cuộc gọi"
                                        } else {
                                            &call.state_label
                                        };
                                        painter.text(
                                            Pos2::new(tile_rect.center().x, center.y + 72.0),
                                            egui::Align2::CENTER_CENTER,
                                            sub_status,
                                            FontId::proportional(11.5),
                                            if is_self_tile {
                                                pal.accent_online
                                            } else {
                                                pal.text_muted
                                            },
                                        );
                                        false
                                    };

                                    // Participant Name Badge in bottom-left of tile
                                    let lbl_w = (p_name.chars().count() as f32 * 7.2 + 34.0)
                                        .clamp(76.0, (tile_rect.width() - 20.0).max(76.0));
                                    let tag_rect = Rect::from_min_size(
                                        Pos2::new(
                                            tile_rect.left() + 10.0,
                                            tile_rect.bottom() - 30.0,
                                        ),
                                        Vec2::new(lbl_w, 22.0),
                                    );
                                    painter.rect_filled(
                                        tag_rect,
                                        CornerRadius::same(11),
                                        Color32::from_rgba_unmultiplied(8, 11, 18, 195),
                                    );
                                    painter.circle_filled(
                                        Pos2::new(tag_rect.left() + 11.0, tag_rect.center().y),
                                        3.8,
                                        if has_vid {
                                            pal.accent_online
                                        } else {
                                            pal.warning
                                        },
                                    );
                                    painter.text(
                                        Pos2::new(tag_rect.left() + 20.0, tag_rect.center().y),
                                        egui::Align2::LEFT_CENTER,
                                        truncate_chars(p_name, 18),
                                        FontId::proportional(11.5),
                                        Color32::WHITE,
                                    );
                                }
                            } else if let Some(vtex) =
                                self.sticker_textures.get("call_remote_video")
                            {
                                crate::gui::mark_texture_used("call_remote_video");
                                let inner = stage_rect.shrink(10.0);
                                let tex_size = vtex.size_vec2();
                                let tex_aspect = if tex_size.y > 0.0 {
                                    tex_size.x / tex_size.y
                                } else {
                                    4.0 / 3.0
                                };
                                let box_aspect = inner.width() / inner.height().max(1.0);
                                let draw_size = if box_aspect > tex_aspect {
                                    Vec2::new(inner.height() * tex_aspect, inner.height())
                                } else {
                                    Vec2::new(inner.width(), inner.width() / tex_aspect)
                                };
                                let draw_rect =
                                    Rect::from_center_size(inner.center(), draw_size);
                                painter.rect_filled(
                                    draw_rect.expand(2.0),
                                    CornerRadius::same(12),
                                    Color32::from_rgb(8, 11, 18),
                                );
                                painter.image(
                                    vtex.id(),
                                    draw_rect,
                                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                    Color32::WHITE,
                                );
                                painter.rect_stroke(
                                    draw_rect.expand(1.0),
                                    CornerRadius::same(12),
                                    Stroke::new(
                                        1.2_f32,
                                        Color32::from_rgba_unmultiplied(148, 163, 184, 70),
                                    ),
                                    egui::StrokeKind::Middle,
                                );
                            } else {
                                let center = Pos2::new(
                                    stage_rect.center().x,
                                    stage_rect.center().y - 16.0,
                                );
                                let pulse =
                                    ((elapsed_f * 2.6).sin() * 0.5 + 0.5).clamp(0.0, 1.0);
                                painter.circle_filled(
                                    center,
                                    46.0 + pulse * 6.0,
                                    pal.primary.linear_multiply(0.12),
                                );
                                painter.circle_stroke(
                                    center,
                                    43.0,
                                    Stroke::new(1.8_f32, pal.primary_hover.linear_multiply(0.8)),
                                );
                                paint_user_avatar(
                                    painter,
                                    center,
                                    40.0,
                                    &call.partner_name,
                                    call.is_group,
                                    call_ava.as_deref(),
                                    &self.sticker_textures,
                                    &mut self.loading_stickers,
                                );
                                let stage_sub = if call.is_incoming_ringing {
                                    "Cuộc gọi video đến"
                                } else {
                                    "Đang gọi video…"
                                };
                                painter.text(
                                    Pos2::new(stage_rect.center().x, center.y + 56.0),
                                    egui::Align2::CENTER_CENTER,
                                    &call.partner_name,
                                    FontId::proportional(19.0),
                                    pal.text_primary,
                                );
                                painter.text(
                                    Pos2::new(stage_rect.center().x, center.y + 79.0),
                                    egui::Align2::CENTER_CENTER,
                                    stage_sub,
                                    FontId::proportional(12.5),
                                    if call.is_incoming_ringing {
                                        pal.accent_online
                                    } else {
                                        pal.text_secondary
                                    },
                                );
                            }

                            // Local Camera Picture-in-Picture (PIP) preview in bottom-right corner (1:1 calls only; multi-stage renders self tile inside grid)
                            if !is_multi_stage {
                                let pip_w = 188.0_f32;
                                let pip_h = 136.0_f32;
                                let pip_rect = Rect::from_min_size(
                                    Pos2::new(
                                        stage_rect.right() - pip_w - 16.0,
                                        stage_rect.bottom() - pip_h - 16.0,
                                    ),
                                    Vec2::new(pip_w, pip_h),
                                );
                                painter.rect_filled(
                                    pip_rect,
                                    CornerRadius::same(12),
                                    pal.bg_elevated,
                                );
                                let has_local_vid = call.cam_enabled
                                    && self.sticker_textures.contains_key("call_local_video");
                                if has_local_vid {
                                    if let Some(ltex) = self.sticker_textures.get("call_local_video") {
                                        crate::gui::mark_texture_used("call_local_video");
                                        let inner_pip = pip_rect.shrink(2.0);
                                        let lsize = ltex.size_vec2();
                                        let laspect = if lsize.y > 0.0 {
                                            lsize.x / lsize.y
                                        } else {
                                            4.0 / 3.0
                                        };
                                        let paspect = inner_pip.width() / inner_pip.height().max(1.0);
                                        let uv = if laspect > paspect {
                                            let frac = paspect / laspect;
                                            let m = (1.0 - frac) * 0.5;
                                            Rect::from_min_max(Pos2::new(m, 0.0), Pos2::new(1.0 - m, 1.0))
                                        } else {
                                            let frac = laspect / paspect;
                                            let m = (1.0 - frac) * 0.5;
                                            Rect::from_min_max(Pos2::new(0.0, m), Pos2::new(1.0, 1.0 - m))
                                        };
                                        painter.image(
                                            ltex.id(),
                                            inner_pip,
                                            uv,
                                            Color32::WHITE,
                                        );
                                    }
                                } else {
                                    let self_disp = if self.user_name.is_empty() {
                                        "Tôi"
                                    } else {
                                        &self.user_name
                                    };
                                    paint_user_avatar(
                                        painter,
                                        Pos2::new(pip_rect.center().x, pip_rect.center().y - 12.0),
                                        24.0,
                                        self_disp,
                                        false,
                                        self.user_avatar.as_deref(),
                                        &self.sticker_textures,
                                        &mut self.loading_stickers,
                                    );
                                }
                                let (pip_status, pip_col) = if has_local_vid {
                                    (
                                        format!("{} Camera đang bật", lucide::VIDEO),
                                        pal.accent_online,
                                    )
                                } else if call.cam_enabled {
                                    (
                                        format!("{} Đang mở camera…", lucide::VIDEO),
                                        pal.warning,
                                    )
                                } else {
                                    (
                                        format!("{} Camera đã tắt", lucide::VIDEO_OFF),
                                        pal.text_muted,
                                    )
                                };
                                let pip_badge_rect = Rect::from_center_size(
                                    Pos2::new(pip_rect.center().x, pip_rect.bottom() - 15.0),
                                    Vec2::new(136.0, 20.0),
                                );
                                painter.rect_filled(
                                    pip_badge_rect,
                                    CornerRadius::same(11),
                                    if pal.is_dark {
                                        Color32::from_rgba_unmultiplied(8, 11, 18, 196)
                                    } else {
                                        Color32::from_rgba_unmultiplied(15, 23, 42, 210)
                                    },
                                );
                                painter.text(
                                    pip_badge_rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    pip_status,
                                    FontId::proportional(10.5),
                                    pip_col,
                                );
                                painter.rect_stroke(
                                    pip_rect,
                                    CornerRadius::same(12),
                                    Stroke::new(
                                        1.4_f32,
                                        if call.cam_enabled {
                                            pal.primary_hover
                                        } else {
                                            pal.border
                                        },
                                    ),
                                    egui::StrokeKind::Middle,
                                );
                            }
                        } else {
                            let top_pad = ((stage_avail_h - 170.0) * 0.45).max(16.0);
                            ui.add_space(top_pad);
                            let (av_rect, _) =
                                ui.allocate_exact_size(Vec2::splat(96.0), Sense::hover());
                            let center = av_rect.center();
                            let ring_col = if has_err {
                                pal.danger
                            } else if call.is_incoming_ringing {
                                pal.accent_online
                            } else {
                                pal.primary_hover
                            };
                            let pulse = ((elapsed_f * 2.6).sin() * 0.5 + 0.5).clamp(0.0, 1.0);
                            ui.painter().circle_filled(
                                center,
                                44.0 + pulse * 5.0,
                                ring_col.linear_multiply(0.10),
                            );
                            ui.painter().circle_stroke(
                                center,
                                42.0,
                                Stroke::new(1.8_f32, ring_col.linear_multiply(0.75)),
                            );
                            paint_user_avatar(
                                ui.painter(),
                                center,
                                38.0,
                                &call.partner_name,
                                call.is_group,
                                call_ava.as_deref(),
                                &self.sticker_textures,
                                &mut self.loading_stickers,
                            );

                            ui.add_space(12.0);
                            ui.label(
                                RichText::new(&call.partner_name)
                                    .size(19.5)
                                    .color(pal.text_primary)
                                    .strong(),
                            );
                            if !has_err {
                                ui.add_space(4.0);
                                let voice_sub = if call.is_incoming_ringing {
                                    "Cuộc gọi thoại đến"
                                } else {
                                    "Đang gọi thoại…"
                                };
                                ui.label(
                                    RichText::new(voice_sub)
                                        .size(12.5)
                                        .color(if call.is_incoming_ringing {
                                            pal.accent_online
                                        } else {
                                            pal.text_secondary
                                        }),
                                );
                            }
                        }
                    });
                });
        });

        if retry_clicked {
            crate::gui::clear_call_video_textures(
                &mut self.sticker_textures,
                &mut self.texture_lru,
                &mut self.last_frame_textures,
                false,
            );
            call.error_code = None;
            call.error_reason = None;
            call.started_at = std::time::Instant::now();
            call.cam_enabled = if call.is_video {
                self.probe_local_camera_readiness(true) == crate::gui::CameraReadiness::Ready
            } else {
                false
            };
            call.state_label = if call.is_video {
                "Đang kết nối cuộc gọi video…".into()
            } else {
                "Đang kết nối cuộc gọi thoại…".into()
            };
            if let Some(tx) = WORKER_TX.get() {
                let _ = tx.send(WorkerCmd::StartCall {
                    partner_id: call.partner_id.clone(),
                    partner_name: call.partner_name.clone(),
                    partner_avatar: None,
                    is_video: call.is_video,
                    cam_enabled: call.cam_enabled,
                    is_group: call.is_group,
                });
            }
            self.active_call = Some(call);
        } else if hangup_clicked {
            self.active_call = None;
            crate::gui::clear_call_video_textures(
                &mut self.sticker_textures,
                &mut self.texture_lru,
                &mut self.last_frame_textures,
                true,
            );
            if let Some(tx) = WORKER_TX.get() {
                let _ = tx.send(WorkerCmd::EndCall);
            }
        } else if self.active_call.is_some() {
            self.active_call = Some(call);
        }
    }
}

/// Compute optimal Zoom-style gallery tile rectangles so each tile (`aspect` width/height)
/// has maximum area and the bottom row is horizontally centered.
pub(crate) fn compute_call_gallery_tiles(
    count: usize,
    rect: Rect,
    gap: f32,
    aspect: f32,
) -> Vec<Rect> {
    let total_w = rect.width();
    let total_h = rect.height();
    if count == 0 || total_w <= 0.0 || total_h <= 0.0 {
        return Vec::new();
    }
    let aspect = if aspect > 0.05 { aspect } else { 16.0 / 9.0 };
    let mut best: Option<(usize, usize, f32, f32, f32, usize)> = None;
    for cols in 1..=count {
        let rows = count.div_ceil(cols);
        let cell_w = (total_w - ((cols - 1) as f32) * gap) / (cols as f32);
        let cell_h = (total_h - ((rows - 1) as f32) * gap) / (rows as f32);
        if cell_w <= 0.0 || cell_h <= 0.0 {
            continue;
        }
        let w = cell_w.min(cell_h * aspect);
        let h = w / aspect;
        let area = w * h;
        let waste = rows * cols - count;
        let take = match best {
            None => true,
            Some((_, _, _, _, best_area, best_waste)) => {
                area > best_area + 0.5 || ((area - best_area).abs() <= 0.5 && waste < best_waste)
            }
        };
        if take {
            best = Some((cols, rows, w.floor(), h.floor(), area, waste));
        }
    }
    let Some((cols, rows, tw, th, _, _)) = best else {
        return Vec::new();
    };
    let grid_h = (rows as f32) * th + ((rows - 1) as f32) * gap;
    let y0 = rect.top() + ((total_h - grid_h) * 0.5).max(0.0).floor();
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let row = i / cols;
        let col = i % cols;
        let in_row = if row + 1 == rows {
            count - cols * (rows - 1)
        } else {
            cols
        };
        let row_w = (in_row as f32) * tw + ((in_row - 1) as f32) * gap;
        let x0 = rect.left() + ((total_w - row_w) * 0.5).max(0.0).floor();
        out.push(Rect::from_min_size(
            Pos2::new(
                x0 + (col as f32) * (tw + gap),
                y0 + (row as f32) * (th + gap),
            ),
            Vec2::new(tw, th),
        ));
    }
    out
}

/// Compute per-stream aspect-preserving tile rectangles (e.g. mobile portrait `9:16` next to PC landscape `16:9`).
pub(crate) fn compute_call_fit_aspects(aspects: &[f32], rect: Rect, gap: f32) -> Vec<Rect> {
    let box_w = rect.width();
    let box_h = rect.height();
    if aspects.is_empty() || box_w <= 0.0 || box_h <= 0.0 {
        return Vec::new();
    }
    let clean: Vec<f32> = aspects
        .iter()
        .map(|&a| if a > 0.05 { a } else { 16.0 / 9.0 })
        .collect();
    if clean.len() == 1 {
        let a = clean[0];
        let mut w = box_w.min(box_h * a);
        let mut h = w / a;
        if h > box_h {
            h = box_h;
            w = h * a;
        }
        return vec![Rect::from_center_size(
            rect.center(),
            Vec2::new(w.floor(), h.floor()),
        )];
    }
    if clean.len() == 2 {
        let (a0, a1) = (clean[0], clean[1]);
        if box_h * (a0 + a1) + gap <= box_w {
            let w0 = (box_h * a0).floor();
            let w1 = (box_h * a1).floor();
            let total_w = w0 + w1 + gap;
            let x0 = rect.left() + ((box_w - total_w) * 0.5).floor();
            return vec![
                Rect::from_min_size(Pos2::new(x0, rect.top()), Vec2::new(w0, box_h)),
                Rect::from_min_size(Pos2::new(x0 + w0 + gap, rect.top()), Vec2::new(w1, box_h)),
            ];
        }
        if box_w / a0 + box_w / a1 + gap <= box_h {
            let h0 = (box_w / a0).floor();
            let h1 = (box_w / a1).floor();
            let total_h = h0 + h1 + gap;
            let y0 = rect.top() + ((box_h - total_h) * 0.5).floor();
            return vec![
                Rect::from_min_size(Pos2::new(rect.left(), y0), Vec2::new(box_w, h0)),
                Rect::from_min_size(Pos2::new(rect.left(), y0 + h0 + gap), Vec2::new(box_w, h1)),
            ];
        }
        let sum_a = a0 + a1;
        let hh = ((box_w - gap) / sum_a).floor();
        let ww0 = (hh * a0).floor();
        let ww1 = (hh * a1).floor();
        let tw = ww0 + ww1 + gap;
        let xx = rect.left() + ((box_w - tw) * 0.5).max(0.0).floor();
        let yy = rect.top() + ((box_h - hh) * 0.5).max(0.0).floor();
        return vec![
            Rect::from_min_size(Pos2::new(xx, yy), Vec2::new(ww0, hh)),
            Rect::from_min_size(Pos2::new(xx + ww0 + gap, yy), Vec2::new(ww1, hh)),
        ];
    }
    let avg = clean.iter().sum::<f32>() / (clean.len() as f32);
    compute_call_gallery_tiles(clean.len(), rect, gap, avg)
}

/// Compute Speaker View layout: `(main_stage_rect, thumbnail_strip_rects)`.
pub(crate) fn compute_call_speaker_layout(
    strip_count: usize,
    rect: Rect,
    gap: f32,
    aspect: f32,
) -> (Rect, Vec<Rect>) {
    let box_w = rect.width();
    let box_h = rect.height();
    if strip_count == 0 || box_w <= 0.0 || box_h <= 0.0 {
        return (rect, Vec::new());
    }
    let aspect = if aspect > 0.05 { aspect } else { 16.0 / 9.0 };
    let wide = box_w >= box_h * 1.15;
    if wide {
        let strip_w = (box_w * 0.22).floor().clamp(140.0, 210.0);
        let tile_w = strip_w;
        let tile_h = (tile_w / aspect).floor();
        let fit = (((box_h + gap) / (tile_h + gap)).floor() as usize).max(1);
        let vis = strip_count.min(fit);
        let total_h = (vis as f32) * tile_h + ((vis.saturating_sub(1)) as f32) * gap;
        let y0 = rect.top() + ((box_h - total_h) * 0.5).max(0.0).floor();
        let mut strip = Vec::with_capacity(vis);
        for i in 0..vis {
            strip.push(Rect::from_min_size(
                Pos2::new(rect.right() - strip_w, y0 + (i as f32) * (tile_h + gap)),
                Vec2::new(tile_w, tile_h),
            ));
        }
        let main = Rect::from_min_size(
            rect.min,
            Vec2::new((box_w - strip_w - gap).max(120.0), box_h),
        );
        (main, strip)
    } else {
        let strip_h = (box_h * 0.20).floor().clamp(84.0, 128.0);
        let tile_h = strip_h;
        let tile_w = (tile_h * aspect).floor();
        let fit = (((box_w + gap) / (tile_w + gap)).floor() as usize).max(1);
        let vis = strip_count.min(fit);
        let total_w = (vis as f32) * tile_w + ((vis.saturating_sub(1)) as f32) * gap;
        let x0 = rect.left() + ((box_w - total_w) * 0.5).max(0.0).floor();
        let mut strip = Vec::with_capacity(vis);
        for i in 0..vis {
            strip.push(Rect::from_min_size(
                Pos2::new(x0 + (i as f32) * (tile_w + gap), rect.bottom() - strip_h),
                Vec2::new(tile_w, tile_h),
            ));
        }
        let main = Rect::from_min_size(
            rect.min,
            Vec2::new(box_w, (box_h - strip_h - gap).max(120.0)),
        );
        (main, strip)
    }
}

/// Compute maximum remote tiles per page in Gallery View based on minimum readable tile width (`170px`).
pub(crate) fn compute_call_per_page(stage_w: f32) -> usize {
    let min_tile_w = 170.0_f32;
    let cols = (stage_w / min_tile_w).floor().clamp(1.0, 4.0) as usize;
    (cols * 2).max(2)
}

/// Compute top toolbar width and equal device dropdown widths without right-edge clipping.
pub fn compute_call_top_bar_layout(vp_w: f32, badge_w: f32) -> (f32, f32) {
    let max_bar_w = (vp_w - 32.0).max(320.0);
    let safe_badge_w = if badge_w.is_finite() {
        badge_w.clamp(96.0, 172.0)
    } else {
        132.0
    };
    let ref_w = 28.0_f32;
    let gap = 8.0_f32;
    let pad_x = 10.0_f32;
    let avail_for_combos =
        (max_bar_w - safe_badge_w - ref_w - gap * 3.0 - pad_x * 2.0).max(160.0);
    let combo_w = (avail_for_combos * 0.5).clamp(80.0, 196.0);
    let bar_w = safe_badge_w + combo_w * 2.0 + ref_w + gap * 3.0 + pad_x * 2.0;
    (bar_w.min(max_bar_w), combo_w)
}

/// Compute `(col_left, col_width)` slots centered on `center_x` so call dock circles never overlap.
pub fn compute_call_incoming_columns(n_btns: usize, center_x: f32, max_w: f32) -> Vec<(f32, f32)> {
    let n = n_btns.clamp(1, 8);
    let avail = max_w.max(64.0 * n as f32);
    let preferred_col_w = 82.0_f32;
    let preferred_gap = 18.0_f32;
    let preferred_total = preferred_col_w * n as f32 + preferred_gap * (n.saturating_sub(1) as f32);
    let (col_w, gap) = if preferred_total <= avail {
        (preferred_col_w, preferred_gap)
    } else {
        let scale = (avail / preferred_total).clamp(0.6, 1.0);
        let w = (preferred_col_w * scale).clamp(64.0, 82.0);
        let rem = (avail - w * n as f32).max(0.0);
        let g = if n > 1 {
            (rem / (n - 1) as f32).clamp(10.0, 18.0)
        } else {
            0.0
        };
        (w, g)
    };
    let total = col_w * n as f32 + gap * (n.saturating_sub(1) as f32);
    let start_x = center_x - total * 0.5;
    (0..n)
        .map(|i| (start_x + i as f32 * (col_w + gap), col_w))
        .collect()
}

/// Return bottom panel height tailored for error, incoming ringing, and active call controls.
pub fn call_bottom_panel_height(has_err: bool, is_incoming_ringing: bool) -> f32 {
    if has_err {
        156.0
    } else if is_incoming_ringing {
        152.0
    } else {
        170.0
    }
}
