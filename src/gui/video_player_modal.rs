use super::*;

impl ZaloGuiApp {
    pub(super) fn render_video_player_modal(&mut self, ctx: &egui::Context, pal: &ThemePalette) {
        let Some(mut viewer) = self.video_player.clone() else {
            return;
        };

        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.video_player = None;
            return;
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
        let mut trigger_play = ctx.input(|i| i.key_pressed(Key::Space) || i.key_pressed(Key::Enter));

        // Check if video file has finished downloading to media/videos dir
        if !viewer.is_downloaded {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
            let hash = crate::crypto::md5_hex(&viewer.url);
            let temp_file = crate::storage_manager::ensure_media_category_dir(
                &self.user_uin,
                crate::storage_manager::MediaCategory::Videos,
            )
            .join(format!("zlite_video_{hash}.mp4"));
            if temp_file.exists()
                && std::fs::metadata(&temp_file).map(|m| m.len() > 0).unwrap_or(false)
            {
                viewer.cached_path = Some(temp_file.clone());
                viewer.is_downloaded = true;
                viewer.is_downloading = false;
                if viewer.play_on_download {
                    viewer.play_on_download = false;
                    let _ = open_external_url(temp_file.to_str().unwrap_or(&viewer.url));
                    self.show_toast("🎬 Đang phát video bằng Windows Media Player…");
                }
            }
        }

        let active_tex = viewer
            .thumb_key
            .as_ref()
            .and_then(|k| self.sticker_textures.get(k))
            .cloned();

        let max_stage_w = (stage_area_rect.width() - 48.0).max(160.0);
        let max_stage_h = (stage_area_rect.height() - 96.0).max(120.0);

        let (disp_w, disp_h) = if let Some(ref tex) = active_tex {
            let [tw, th] = tex.size();
            let tw_f = (tw.max(1)) as f32;
            let th_f = (th.max(1)) as f32;
            let fit_scale = (max_stage_w / tw_f).min(max_stage_h / th_f).min(2.0);
            (tw_f * fit_scale, th_f * fit_scale)
        } else {
            (480.0_f32.min(max_stage_w), 270.0_f32.min(max_stage_h))
        };

        egui::Area::new(Id::new("video_player_backdrop"))
            .order(egui::Order::Foreground)
            .constrain(false)
            .fixed_pos(stage_area_rect.min)
            .show(ctx, |ui| {
                let (bg_rect, bg_resp) =
                    ui.allocate_exact_size(stage_area_rect.size(), Sense::click());
                let painter = ui.painter().with_clip_rect(bg_rect);
                let bg_col = Color32::from_rgba_unmultiplied(12, 14, 18, 248);
                painter.rect_filled(bg_rect, CornerRadius::ZERO, bg_col);

                let video_center = Pos2::new(bg_rect.center().x, bg_rect.center().y - 28.0);
                let video_rect = Rect::from_center_size(video_center, Vec2::new(disp_w, disp_h));

                if let Some(ref tex) = active_tex {
                    painter.image(
                        tex.id(),
                        video_rect,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                    painter.rect_stroke(
                        video_rect,
                        CornerRadius::same(8),
                        Stroke::new(1.0_f32, pal.border),
                        egui::StrokeKind::Middle,
                    );

                    let center_btn_r =
                        Rect::from_center_size(video_rect.center(), Vec2::splat(68.0));
                    let is_hovered = bg_resp
                        .hover_pos()
                        .map(|p| video_rect.contains(p))
                        .unwrap_or(false);

                    let btn_col = if is_hovered {
                        pal.primary
                    } else {
                        Color32::from_black_alpha(150)
                    };
                    painter.circle_filled(center_btn_r.center(), 34.0, btn_col);
                    painter.circle_stroke(
                        center_btn_r.center(),
                        34.0,
                        Stroke::new(1.5_f32, Color32::WHITE),
                    );
                    draw_icon_play(
                        &painter,
                        center_btn_r.center() + Vec2::new(3.0, 0.0),
                        28.0,
                        Color32::WHITE,
                    );

                    let hint_pos = center_btn_r.center() + Vec2::new(0.0, 48.0);
                    painter.text(
                        hint_pos,
                        egui::Align2::CENTER_CENTER,
                        if viewer.is_downloading { "⏳ Đang tải video…" } else { "▶ Bấm để phát video" },
                        FontId::proportional(13.0),
                        Color32::WHITE,
                    );

                    if bg_resp.clicked() {
                        let ptr = bg_resp
                            .interact_pointer_pos()
                            .or_else(|| ctx.input(|i| i.pointer.latest_pos()));
                        if let Some(p) = ptr {
                            if video_rect.contains(p) {
                                trigger_play = true;
                            } else {
                                should_close = true;
                            }
                        }
                    }
                } else {
                    painter.rect_filled(video_rect, CornerRadius::same(8), pal.bg_elevated);
                    painter.rect_stroke(
                        video_rect,
                        CornerRadius::same(8),
                        Stroke::new(1.0_f32, pal.border),
                        egui::StrokeKind::Middle,
                    );
                    painter.text(
                        video_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        if viewer.is_downloading { "⏳ Đang tải video…" } else { "▶ Bấm để phát video" },
                        FontId::proportional(14.0),
                        pal.text_primary,
                    );
                    if bg_resp.clicked() {
                        trigger_play = true;
                    }
                }
            });

        let controls_w = (stage_area_rect.width() - 48.0).clamp(320.0, 520.0);
        let controls_h = 48.0_f32;
        let controls_pos = Pos2::new(
            stage_area_rect.center().x - controls_w * 0.5,
            (stage_area_rect.bottom() - controls_h - 20.0).max(stage_area_rect.top() + 60.0),
        );

        egui::Area::new(Id::new("video_player_controls"))
            .order(egui::Order::Tooltip)
            .fixed_pos(controls_pos)
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(Color32::from_rgba_unmultiplied(26, 29, 36, 240))
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .corner_radius(CornerRadius::same(24))
                    .inner_margin(Margin::symmetric(14, 6))
                    .show(ui, |ui| {
                        ui.set_min_size(Vec2::new(controls_w - 28.0, controls_h - 12.0));
                        ui.set_max_size(Vec2::new(controls_w - 28.0, controls_h - 12.0));
                        ui.horizontal_centered(|ui| {
                            let play_label = if viewer.is_downloading {
                                "⏳ Đang tải video…"
                            } else {
                                "▶  Phát video"
                            };
                            let play_btn = egui::Button::new(
                                RichText::new(play_label)
                                    .size(13.0)
                                    .color(pal.primary_fg)
                                    .strong(),
                            )
                            .fill(pal.primary)
                            .stroke(Stroke::new(1.0_f32, pal.primary_hover))
                            .corner_radius(CornerRadius::same(16))
                            .min_size(Vec2::new(130.0, 32.0));
                            if ui
                                .add(play_btn)
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .on_hover_text("Phát video đầy đủ âm thanh và hình ảnh (Windows Media Player)")
                                .clicked()
                            {
                                trigger_play = true;
                            }

                            ui.add_space(8.0);

                            let status_text = if viewer.is_downloaded {
                                "✅ Đã tải về bộ nhớ đệm"
                            } else {
                                "⏳ Đang kết nối máy chủ…"
                            };
                            ui.label(
                                RichText::new(status_text)
                                    .size(12.0)
                                    .color(pal.text_muted),
                            );

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;

                                // Close button [Esc]
                                let close_dock_btn = egui::Button::new(
                                    RichText::new("✕ Đóng")
                                        .size(11.8)
                                        .color(pal.text_secondary),
                                )
                                .fill(pal.bg_elevated)
                                .stroke(Stroke::new(1.0_f32, pal.border))
                                .corner_radius(CornerRadius::same(14))
                                .min_size(Vec2::new(64.0, 28.0));
                                if ui
                                    .add(close_dock_btn)
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .on_hover_text("Đóng xem video (Esc)")
                                    .clicked()
                                {
                                    should_close = true;
                                }

                                let os_btn = egui::Button::new(
                                    RichText::new(format!("{} Mở trình phát máy", lucide::EXTERNAL_LINK))
                                        .size(11.8)
                                        .color(pal.text_primary),
                                )
                                .fill(pal.bg_elevated)
                                .stroke(Stroke::new(1.0_f32, pal.border))
                                .corner_radius(CornerRadius::same(14))
                                .min_size(Vec2::new(130.0, 28.0));
                                if ui
                                    .add(os_btn)
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    trigger_play = true;
                                }
                            });
                        });
                    });
            });

        // Handle Play request (from click, space, enter, dock)
        if trigger_play {
            if let Some(ref cp) = viewer.cached_path {
                let _ = open_external_url(cp.to_str().unwrap_or(&viewer.url));
                self.show_toast("🎬 Đang phát video bằng Windows Media Player…");
            } else {
                let hash = crate::crypto::md5_hex(&viewer.url);
                let temp_path = crate::storage_manager::ensure_media_category_dir(
                    &self.user_uin,
                    crate::storage_manager::MediaCategory::Videos,
                )
                .join(format!("zlite_video_{hash}.mp4"));
                if temp_path.exists()
                    && std::fs::metadata(&temp_path).map(|m| m.len() > 0).unwrap_or(false)
                {
                    viewer.cached_path = Some(temp_path.clone());
                    viewer.is_downloaded = true;
                    viewer.is_downloading = false;
                    let _ = open_external_url(temp_path.to_str().unwrap_or(&viewer.url));
                    self.show_toast("🎬 Đang phát video bằng Windows Media Player…");
                } else {
                    viewer.play_on_download = true;
                    self.show_toast("⏳ Đang tải video để phát… Vui lòng đợi trong giây lát");
                }
            }
        }

        let clean_title = if viewer.title.trim().is_empty() || viewer.title == "Video" {
            "Xem Video".to_string()
        } else {
            truncate_chars(&viewer.title, 40).to_string()
        };

        egui::Area::new(Id::new("video_player_top_bar"))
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
                            let (badge_r, _) =
                                ui.allocate_exact_size(Vec2::splat(28.0), Sense::hover());
                            ui.painter()
                                .rect_filled(badge_r, CornerRadius::same(6), pal.bg_elevated);
                            draw_lucide_icon(
                                ui.painter(),
                                badge_r.center(),
                                lucide::FILM,
                                15.0,
                                pal.primary_hover,
                            );
                            ui.add_space(4.0);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                ui.label(
                                    RichText::new(&clean_title)
                                        .size(13.0)
                                        .color(pal.text_primary)
                                        .strong(),
                                );
                                let sub = if viewer.time.is_empty() {
                                    viewer.sender.clone()
                                } else {
                                    format!("Gửi bởi {} lúc {}", viewer.sender, viewer.time)
                                };
                                ui.label(RichText::new(sub).size(11.0).color(pal.text_muted));
                            });

                            // Right controls: Save to disk + Copy link + Close
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;

                                // Close button [X]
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
                                    .on_hover_text("Đóng xem video (Esc)")
                                    .clicked()
                                {
                                    should_close = true;
                                }

                                let save_btn = egui::Button::new(
                                    RichText::new("📥 Lưu về máy")
                                        .size(11.8)
                                        .color(pal.text_primary),
                                )
                                .fill(pal.bg_elevated)
                                .stroke(Stroke::new(1.0_f32, pal.border))
                                .corner_radius(CornerRadius::same(6))
                                .min_size(Vec2::new(88.0, 28.0));
                                if ui
                                    .add(save_btn)
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .on_hover_text("Lưu video về máy")
                                    .clicked()
                                {
                                    self.save_media_with_cache(
                                        viewer.url.clone(),
                                        viewer.title.clone(),
                                        viewer.cached_path.clone(),
                                    );
                                }

                                if !viewer.url.is_empty() {
                                    let copy_btn = egui::Button::new(
                                        RichText::new(format!("{} Sao chép", lucide::COPY))
                                            .size(11.8)
                                            .color(pal.text_secondary),
                                    )
                                    .fill(pal.bg_elevated)
                                    .stroke(Stroke::new(1.0_f32, pal.border))
                                    .corner_radius(CornerRadius::same(6))
                                    .min_size(Vec2::new(78.0, 28.0));
                                    if ui
                                        .add(copy_btn)
                                        .on_hover_cursor(CursorIcon::PointingHand)
                                        .clicked()
                                    {
                                        ui.ctx().copy_text(viewer.url.clone());
                                        self.show_toast(
                                            "Đã sao chép liên kết video vào bộ nhớ tạm",
                                        );
                                    }
                                }
                            });
                        });
                    });
            });

        if should_close {
            self.video_player = None;
        } else {
            self.video_player = Some(viewer);
        }
    }
}
