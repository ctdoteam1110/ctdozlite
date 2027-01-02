use super::*;
use crate::video_player::{NativeVideoPlayer, PlaybackSnapshot, PlayerState};

const PLAYBACK_SPEEDS: [f32; 5] = [0.5, 1.0, 1.25, 1.5, 2.0];

fn format_mm_ss(secs: f64) -> String {
    let total = secs.max(0.0).floor() as u64;
    let mins = total / 60;
    let rem = total % 60;
    format!("{mins:02}:{rem:02}")
}

fn draw_icon_pause(painter: &egui::Painter, center: Pos2, size: f32, color: Color32) {
    let bar_w = (size * 0.24).max(2.5);
    let bar_h = size * 0.72;
    let gap = size * 0.18;
    let left = Rect::from_center_size(center - Vec2::new(gap + bar_w * 0.5, 0.0), Vec2::new(bar_w, bar_h));
    let right = Rect::from_center_size(center + Vec2::new(gap + bar_w * 0.5, 0.0), Vec2::new(bar_w, bar_h));
    painter.rect_filled(left, CornerRadius::same(2), color);
    painter.rect_filled(right, CornerRadius::same(2), color);
}

fn draw_icon_volume(painter: &egui::Painter, center: Pos2, muted: bool, vol: f32, color: Color32) {
    let s = 7.5_f32;
    let body = Rect::from_min_max(
        Pos2::new(center.x - s, center.y - s * 0.42),
        Pos2::new(center.x - s * 0.45, center.y + s * 0.42),
    );
    painter.rect_filled(body, CornerRadius::same(1), color);
    painter.add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(center.x - s * 0.5, center.y - s * 0.42),
            Pos2::new(center.x + s * 0.1, center.y - s * 0.85),
            Pos2::new(center.x + s * 0.1, center.y + s * 0.85),
            Pos2::new(center.x - s * 0.5, center.y + s * 0.42),
        ],
        color,
        Stroke::NONE,
    ));
    if muted || vol <= 0.01 {
        let stroke = Stroke::new(1.7, color);
        painter.line_segment(
            [
                Pos2::new(center.x + s * 0.35, center.y - s * 0.42),
                Pos2::new(center.x + s * 1.05, center.y + s * 0.42),
            ],
            stroke,
        );
        painter.line_segment(
            [
                Pos2::new(center.x + s * 1.05, center.y - s * 0.42),
                Pos2::new(center.x + s * 0.35, center.y + s * 0.42),
            ],
            stroke,
        );
    } else {
        let stroke = Stroke::new(1.5, color);
        painter.line_segment(
            [
                Pos2::new(center.x + s * 0.45, center.y - s * 0.38),
                Pos2::new(center.x + s * 0.65, center.y),
            ],
            stroke,
        );
        painter.line_segment(
            [
                Pos2::new(center.x + s * 0.65, center.y),
                Pos2::new(center.x + s * 0.45, center.y + s * 0.38),
            ],
            stroke,
        );
        if vol > 0.45 {
            painter.line_segment(
                [
                    Pos2::new(center.x + s * 0.78, center.y - s * 0.65),
                    Pos2::new(center.x + s * 1.05, center.y),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(center.x + s * 1.05, center.y),
                    Pos2::new(center.x + s * 0.78, center.y + s * 0.65),
                ],
                stroke,
            );
        }
    }
}

impl ZaloGuiApp {
    pub(super) fn render_video_player_modal(&mut self, ctx: &egui::Context, pal: &ThemePalette) {
        let Some(mut viewer) = self.video_player.clone() else {
            if self.video_playback.is_some() {
                self.video_playback = None;
            }
            return;
        };

        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.video_player = None;
            self.video_playback = None;
            return;
        }

        let screen_rect = ctx.content_rect();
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
        let mut open_external = false;

        if !viewer.is_downloaded {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
            let hash = crate::crypto::md5_hex(&viewer.url);
            let temp_file = crate::storage_manager::ensure_media_category_dir(
                &self.user_uin,
                crate::storage_manager::MediaCategory::Videos,
            )
            .join(format!("zlite_video_{hash}.mp4"));
            if temp_file.exists()
                && std::fs::metadata(&temp_file)
                    .map(|m| m.len() > 0)
                    .unwrap_or(false)
            {
                viewer.cached_path = Some(temp_file);
                viewer.is_downloaded = true;
                viewer.is_downloading = false;
            }
        }

        if let Some(ref cp) = viewer.cached_path {
            let needs_init = self
                .video_playback
                .as_ref()
                .map(|rt| rt.path != *cp)
                .unwrap_or(true);
            if needs_init {
                let player = NativeVideoPlayer::open(cp.clone(), self.video_volume, self.video_muted);
                self.video_playback = Some(VideoPlaybackRuntime {
                    path: cp.clone(),
                    player,
                    texture: None,
                    last_seq: 0,
                });
            }
        }

        let snap: PlaybackSnapshot = if let Some(ref mut rt) = self.video_playback {
            if let Some(frame) = rt.player.latest_frame_if_newer(rt.last_seq) {
                rt.last_seq = frame.seq;
                let img = egui::ColorImage::from_rgba_unmultiplied(
                    [frame.width, frame.height],
                    &frame.rgba,
                );
                if let Some(ref mut tex) = rt.texture {
                    tex.set(img, egui::TextureOptions::LINEAR);
                } else {
                    rt.texture = Some(ctx.load_texture(
                        "in_app_video_frame",
                        img,
                        egui::TextureOptions::LINEAR,
                    ));
                }
            }
            let s = rt.player.snapshot();
            if matches!(s.state, PlayerState::Playing | PlayerState::Loading) {
                ctx.request_repaint_after(std::time::Duration::from_millis(16));
            }
            s
        } else {
            PlaybackSnapshot::default()
        };

        if let Some(ref rt) = self.video_playback {
            let (space, left, right, up, down, mute_key) = ctx.input(|i| {
                (
                    i.key_pressed(Key::Space),
                    i.key_pressed(Key::ArrowLeft),
                    i.key_pressed(Key::ArrowRight),
                    i.key_pressed(Key::ArrowUp),
                    i.key_pressed(Key::ArrowDown),
                    i.key_pressed(Key::M),
                )
            });
            if space {
                rt.player.toggle_play();
            }
            if left {
                rt.player.seek((snap.position_secs - 5.0).max(0.0));
            }
            if right {
                rt.player.seek((snap.position_secs + 5.0).min(snap.duration_secs.max(0.0)));
            }
            if up {
                self.video_volume = (self.video_volume + 0.1).clamp(0.0, 1.0);
                self.video_muted = false;
                rt.player.set_muted(false);
                rt.player.set_volume(self.video_volume);
            }
            if down {
                self.video_volume = (self.video_volume - 0.1).clamp(0.0, 1.0);
                rt.player.set_volume(self.video_volume);
            }
            if mute_key {
                self.video_muted = !self.video_muted;
                rt.player.set_muted(self.video_muted);
            }
        }

        let live_tex = self
            .video_playback
            .as_ref()
            .and_then(|rt| rt.texture.clone());
        let thumb_tex = viewer
            .thumb_key
            .as_ref()
            .and_then(|k| self.sticker_textures.get(k))
            .cloned();
        let active_tex = live_tex.or(thumb_tex);

        let controls_h = 74.0_f32;
        let max_stage_w = (stage_area_rect.width() - 48.0).max(160.0);
        let max_stage_h = (stage_area_rect.height() - controls_h - 40.0).max(120.0);

        let (disp_w, disp_h) = if let Some(ref tex) = active_tex {
            let [tw, th] = tex.size();
            let tw_f = (tw.max(1)) as f32;
            let th_f = (th.max(1)) as f32;
            let fit_scale = (max_stage_w / tw_f).min(max_stage_h / th_f).min(2.0);
            (tw_f * fit_scale, th_f * fit_scale)
        } else {
            (480.0_f32.min(max_stage_w), 270.0_f32.min(max_stage_h))
        };

        let mut stage_toggle_play = false;

        egui::Area::new(Id::new("video_player_backdrop"))
            .order(egui::Order::Foreground)
            .constrain(false)
            .fixed_pos(stage_area_rect.min)
            .show(ctx, |ui| {
                let (bg_rect, bg_resp) =
                    ui.allocate_exact_size(stage_area_rect.size(), Sense::click());
                let painter = ui.painter().with_clip_rect(bg_rect);
                let bg_col = Color32::from_rgba_unmultiplied(10, 12, 16, 250);
                painter.rect_filled(bg_rect, CornerRadius::ZERO, bg_col);

                let video_center = Pos2::new(
                    bg_rect.center().x,
                    bg_rect.top() + (bg_rect.height() - controls_h - 16.0) * 0.5,
                );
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
                        CornerRadius::same(10),
                        Stroke::new(1.0_f32, pal.border),
                        egui::StrokeKind::Middle,
                    );
                } else {
                    painter.rect_filled(video_rect, CornerRadius::same(10), pal.bg_elevated);
                    painter.rect_stroke(
                        video_rect,
                        CornerRadius::same(10),
                        Stroke::new(1.0_f32, pal.border),
                        egui::StrokeKind::Middle,
                    );
                }

                let is_hovered = bg_resp
                    .hover_pos()
                    .map(|p| video_rect.contains(p))
                    .unwrap_or(false);

                match &snap.state {
                    PlayerState::Loading if viewer.is_downloading || self.video_playback.is_none() => {
                        painter.rect_filled(
                            video_rect,
                            CornerRadius::same(10),
                            Color32::from_black_alpha(120),
                        );
                        painter.text(
                            video_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            "⏳ Đang tải video…",
                            FontId::proportional(14.0),
                            Color32::WHITE,
                        );
                    }
                    PlayerState::Paused | PlayerState::Ended => {
                        let btn_col = if is_hovered {
                            pal.primary
                        } else {
                            Color32::from_black_alpha(155)
                        };
                        painter.circle_filled(video_rect.center(), 32.0, btn_col);
                        painter.circle_stroke(
                            video_rect.center(),
                            32.0,
                            Stroke::new(1.5_f32, Color32::WHITE),
                        );
                        draw_icon_play(
                            &painter,
                            video_rect.center() + Vec2::new(3.0, 0.0),
                            26.0,
                            Color32::WHITE,
                        );
                    }
                    PlayerState::Unsupported(reason) => {
                        painter.rect_filled(
                            video_rect,
                            CornerRadius::same(10),
                            Color32::from_black_alpha(175),
                        );
                        painter.text(
                            video_rect.center() - Vec2::new(0.0, 14.0),
                            egui::Align2::CENTER_CENTER,
                            reason,
                            FontId::proportional(13.0),
                            Color32::WHITE,
                        );
                        painter.text(
                            video_rect.center() + Vec2::new(0.0, 14.0),
                            egui::Align2::CENTER_CENTER,
                            "Bấm vào video để mở bằng trình phát hệ thống",
                            FontId::proportional(12.0),
                            pal.primary_hover,
                        );
                    }
                    PlayerState::Playing | PlayerState::Loading => {}
                }

                if bg_resp.clicked() {
                    let ptr = bg_resp
                        .interact_pointer_pos()
                        .or_else(|| ctx.input(|i| i.pointer.latest_pos()));
                    if let Some(p) = ptr {
                        if video_rect.contains(p) {
                            if matches!(snap.state, PlayerState::Unsupported(_)) {
                                open_external = true;
                            } else {
                                stage_toggle_play = true;
                            }
                        } else {
                            should_close = true;
                        }
                    }
                }
            });

        if stage_toggle_play {
            if let Some(ref rt) = self.video_playback {
                rt.player.toggle_play();
            }
        }

        let controls_w = (stage_area_rect.width() - 48.0).clamp(360.0, 620.0);
        let controls_pos = Pos2::new(
            stage_area_rect.center().x - controls_w * 0.5,
            (stage_area_rect.bottom() - controls_h - 14.0).max(stage_area_rect.top() + 60.0),
        );

        egui::Area::new(Id::new("video_player_controls"))
            .order(egui::Order::Tooltip)
            .fixed_pos(controls_pos)
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(Color32::from_rgba_unmultiplied(22, 25, 33, 242))
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .corner_radius(CornerRadius::same(16))
                    .inner_margin(Margin::symmetric(14, 8))
                    .show(ui, |ui| {
                        let inner_w = (controls_w - 28.0).max(200.0);
                        ui.set_min_size(Vec2::new(inner_w, controls_h - 16.0));
                        ui.set_max_size(Vec2::new(inner_w, controls_h - 16.0));

                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 6.0;

                            let (bar_rect, bar_resp) = ui.allocate_exact_size(
                                Vec2::new(inner_w, 16.0),
                                Sense::click_and_drag(),
                            );
                            let track_h = 5.0_f32;
                            let track_rect = Rect::from_center_size(
                                bar_rect.center(),
                                Vec2::new(bar_rect.width(), track_h),
                            );
                            let frac = if snap.duration_secs > 0.01 {
                                (snap.position_secs / snap.duration_secs).clamp(0.0, 1.0) as f32
                            } else {
                                0.0
                            };
                            let painter = ui.painter();
                            painter.rect_filled(
                                track_rect,
                                CornerRadius::same(3),
                                Color32::from_rgba_unmultiplied(255, 255, 255, 42),
                            );
                            let fill_w = track_rect.width() * frac;
                            let fill_rect = Rect::from_min_size(
                                track_rect.min,
                                Vec2::new(fill_w, track_h),
                            );
                            painter.rect_filled(fill_rect, CornerRadius::same(3), pal.primary);
                            let thumb_x = track_rect.left() + fill_w;
                            let thumb_r = if bar_resp.hovered() || bar_resp.dragged() {
                                6.5_f32
                            } else {
                                5.0_f32
                            };
                            painter.circle_filled(
                                Pos2::new(thumb_x, track_rect.center().y),
                                thumb_r,
                                Color32::WHITE,
                            );

                            if (bar_resp.clicked() || bar_resp.dragged()) && snap.duration_secs > 0.01
                            {
                                if let Some(ptr) = bar_resp.interact_pointer_pos() {
                                    let ratio = ((ptr.x - track_rect.left())
                                        / track_rect.width().max(1.0))
                                    .clamp(0.0, 1.0);
                                    if let Some(ref rt) = self.video_playback {
                                        rt.player.seek(f64::from(ratio) * snap.duration_secs);
                                    }
                                }
                            }
                            if bar_resp.hovered() && snap.duration_secs > 0.01 {
                                if let Some(hp) = bar_resp.hover_pos() {
                                    let ratio = ((hp.x - track_rect.left())
                                        / track_rect.width().max(1.0))
                                    .clamp(0.0, 1.0);
                                    let preview_t = f64::from(ratio) * snap.duration_secs;
                                    bar_resp.on_hover_text(format_mm_ss(preview_t));
                                }
                            }

                            ui.horizontal_centered(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;

                                let (pp_rect, pp_resp) =
                                    ui.allocate_exact_size(Vec2::new(32.0, 28.0), Sense::click());
                                ui.painter().rect_filled(
                                    pp_rect,
                                    CornerRadius::same(8),
                                    if pp_resp.hovered() {
                                        pal.primary_hover
                                    } else {
                                        pal.primary
                                    },
                                );
                                if snap.state == PlayerState::Playing {
                                    draw_icon_pause(
                                        ui.painter(),
                                        pp_rect.center(),
                                        15.0,
                                        pal.primary_fg,
                                    );
                                } else {
                                    draw_icon_play(
                                        ui.painter(),
                                        pp_rect.center() + Vec2::new(1.5, 0.0),
                                        15.0,
                                        pal.primary_fg,
                                    );
                                }
                                if pp_resp
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .on_hover_text("Phát / Tạm dừng (Space)")
                                    .clicked()
                                {
                                    if let Some(ref rt) = self.video_playback {
                                        rt.player.toggle_play();
                                    }
                                }

                                let time_str = format!(
                                    "{} / {}",
                                    format_mm_ss(snap.position_secs),
                                    format_mm_ss(snap.duration_secs)
                                );
                                ui.label(
                                    RichText::new(time_str)
                                        .size(12.0)
                                        .monospace()
                                        .color(pal.text_primary),
                                );

                                ui.add_space(4.0);

                                let (vol_rect, vol_resp) =
                                    ui.allocate_exact_size(Vec2::new(26.0, 26.0), Sense::click());
                                ui.painter().rect_filled(
                                    vol_rect,
                                    CornerRadius::same(6),
                                    if vol_resp.hovered() {
                                        pal.bg_elevated
                                    } else {
                                        Color32::TRANSPARENT
                                    },
                                );
                                draw_icon_volume(
                                    ui.painter(),
                                    vol_rect.center(),
                                    self.video_muted,
                                    self.video_volume,
                                    pal.text_primary,
                                );
                                if vol_resp
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .on_hover_text("Tắt / Bật tiếng (M)")
                                    .clicked()
                                {
                                    self.video_muted = !self.video_muted;
                                    if let Some(ref rt) = self.video_playback {
                                        rt.player.set_muted(self.video_muted);
                                    }
                                }

                                let mut vol_ui = if self.video_muted {
                                    0.0
                                } else {
                                    self.video_volume
                                };
                                let slider = ui.add_sized(
                                    Vec2::new(72.0, 18.0),
                                    egui::Slider::new(&mut vol_ui, 0.0..=1.0).show_value(false),
                                );
                                if slider.changed() {
                                    self.video_volume = vol_ui;
                                    self.video_muted = vol_ui <= 0.005;
                                    if let Some(ref rt) = self.video_playback {
                                        rt.player.set_muted(self.video_muted);
                                        rt.player.set_volume(self.video_volume);
                                    }
                                }

                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;

                                    let loop_btn = egui::Button::new(
                                        RichText::new("Lặp")
                                            .size(11.5)
                                            .color(if snap.looping {
                                                pal.primary_fg
                                            } else {
                                                pal.text_secondary
                                            }),
                                    )
                                    .fill(if snap.looping {
                                        pal.primary
                                    } else {
                                        pal.bg_elevated
                                    })
                                    .stroke(Stroke::new(1.0_f32, pal.border))
                                    .corner_radius(CornerRadius::same(12))
                                    .min_size(Vec2::new(44.0, 26.0));
                                    if ui
                                        .add(loop_btn)
                                        .on_hover_cursor(CursorIcon::PointingHand)
                                        .on_hover_text("Lặp lại video")
                                        .clicked()
                                    {
                                        if let Some(ref rt) = self.video_playback {
                                            rt.player.set_looping(!snap.looping);
                                        }
                                    }

                                    let speed_label = format!("{}x", snap.speed);
                                    let speed_btn = egui::Button::new(
                                        RichText::new(speed_label)
                                            .size(11.5)
                                            .color(pal.text_primary),
                                    )
                                    .fill(pal.bg_elevated)
                                    .stroke(Stroke::new(1.0_f32, pal.border))
                                    .corner_radius(CornerRadius::same(12))
                                    .min_size(Vec2::new(46.0, 26.0));
                                    if ui
                                        .add(speed_btn)
                                        .on_hover_cursor(CursorIcon::PointingHand)
                                        .on_hover_text("Đổi tốc độ phát")
                                        .clicked()
                                    {
                                        let cur_idx = PLAYBACK_SPEEDS
                                            .iter()
                                            .position(|&s| (s - snap.speed).abs() < 0.05)
                                            .unwrap_or(1);
                                        let next_speed =
                                            PLAYBACK_SPEEDS[(cur_idx + 1) % PLAYBACK_SPEEDS.len()];
                                        if let Some(ref rt) = self.video_playback {
                                            rt.player.set_speed(next_speed);
                                        }
                                    }
                                });
                            });
                        });
                    });
            });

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

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;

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

                                let os_btn = egui::Button::new(
                                    RichText::new(lucide::EXTERNAL_LINK)
                                        .size(13.0)
                                        .color(pal.text_secondary),
                                )
                                .fill(pal.bg_elevated)
                                .stroke(Stroke::new(1.0_f32, pal.border))
                                .corner_radius(CornerRadius::same(6))
                                .min_size(Vec2::new(30.0, 28.0));
                                if ui
                                    .add(os_btn)
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .on_hover_text("Mở bằng trình phát hệ thống")
                                    .clicked()
                                {
                                    open_external = true;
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

        if open_external {
            if let Some(ref rt) = self.video_playback {
                rt.player.pause();
            }
            if let Some(ref cp) = viewer.cached_path {
                let _ = open_external_url(cp.to_str().unwrap_or(&viewer.url));
            } else if !viewer.url.is_empty() {
                let _ = open_external_url(&viewer.url);
            }
        }

        if should_close {
            self.video_player = None;
            self.video_playback = None;
        } else {
            self.video_player = Some(viewer);
        }
    }
}
