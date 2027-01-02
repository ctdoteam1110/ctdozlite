use super::super::*;

const LABEL_COLOR_PALETTE: [[u8; 3]; 9] = [
    [239, 68, 68],
    [249, 115, 22],
    [234, 179, 8],
    [34, 197, 94],
    [20, 184, 166],
    [59, 130, 246],
    [99, 102, 241],
    [168, 85, 247],
    [236, 72, 153],
];

impl ZaloGuiApp {
    /// Render the "Quản lý phân loại" modal allowing users to add, rename/recolor,
    /// delete, or reset conversation labels (#447).
    pub(in crate::gui) fn render_label_manager_modal(
        &mut self,
        ctx: &egui::Context,
        pal: &ThemePalette,
    ) {
        if !self.label_modal_open {
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.label_modal_open = false;
            self.label_modal_editing_idx = None;
            self.label_modal_error = None;
            return;
        }

        let screen = ctx.content_rect();
        let mut close_modal = false;

        egui::Area::new(Id::new("label_manager_modal_scrim"))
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

        let win_w = (screen.width() - 28.0).clamp(340.0, 460.0);
        let win_h = (screen.height() - 40.0).clamp(380.0, 540.0);

        egui::Window::new("label_manager_modal_win")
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
                    .corner_radius(CornerRadius::same(14))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 14],
                        blur: 36,
                        spread: 4,
                        color: Color32::from_black_alpha(if pal.is_dark { 165 } else { 48 }),
                    })
                    .inner_margin(Margin::symmetric(18, 16)),
            )
            .show(ctx, |ui| {
                let inner_w = (win_w - 36.0).max(260.0);
                ui.set_min_width(inner_w);
                ui.set_max_width(inner_w);

                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("{}  Quản lý phân loại", lucide::SLIDERS))
                            .size(15.5)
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
                ui.add_space(8.0);

                let is_editing = self.label_modal_editing_idx.is_some();
                egui::Frame::NONE
                    .fill(pal.bg_sidebar)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_min_width((inner_w - 24.0).max(200.0));
                        ui.label(
                            RichText::new(if is_editing {
                                "Chỉnh sửa phân loại"
                            } else {
                                "Thêm phân loại mới"
                            })
                            .size(12.2)
                            .color(pal.text_secondary)
                            .strong(),
                        );
                        ui.add_space(6.0);

                        let mut submit_form = false;
                        ui.horizontal(|ui| {
                            let edit_w = (inner_w - if is_editing { 172.0 } else { 114.0 }).max(120.0);
                            let resp = ui.add(
                                egui::TextEdit::singleline(&mut self.label_modal_name)
                                    .desired_width(edit_w)
                                    .char_limit(32)
                                    .hint_text("Nhập tên phân loại…"),
                            );
                            if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                                submit_form = true;
                            }

                            let save_lbl = if is_editing { "Lưu" } else { "Thêm" };
                            let save_btn = egui::Button::new(
                                RichText::new(save_lbl)
                                    .size(12.2)
                                    .color(pal.primary_fg)
                                    .strong(),
                            )
                            .fill(pal.primary)
                            .corner_radius(CornerRadius::same(8))
                            .min_size(Vec2::new(64.0, 28.0));
                            if ui
                                .add(save_btn)
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                submit_form = true;
                            }

                            if is_editing {
                                let cancel_btn = egui::Button::new(
                                    RichText::new("Huỷ").size(12.0).color(pal.text_secondary),
                                )
                                .fill(pal.bg_elevated)
                                .stroke(Stroke::new(1.0_f32, pal.border))
                                .corner_radius(CornerRadius::same(8))
                                .min_size(Vec2::new(48.0, 28.0));
                                if ui
                                    .add(cancel_btn)
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    self.label_modal_editing_idx = None;
                                    self.label_modal_name.clear();
                                    self.label_modal_error = None;
                                }
                            }
                        });

                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Màu thẻ:")
                                    .size(11.8)
                                    .color(pal.text_muted),
                            );
                            ui.spacing_mut().item_spacing.x = 7.0;
                            for rgb in LABEL_COLOR_PALETTE {
                                let selected = self.label_modal_color == rgb;
                                let (sr, sresp) =
                                    ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
                                let col = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
                                ui.painter().circle_filled(sr.center(), 8.0, col);
                                if selected {
                                    ui.painter().circle_stroke(
                                        sr.center(),
                                        10.0,
                                        Stroke::new(2.0_f32, pal.text_primary),
                                    );
                                }
                                if sresp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                    self.label_modal_color = rgb;
                                }
                            }
                        });

                        if let Some(ref err) = self.label_modal_error {
                            ui.add_space(4.0);
                            ui.label(RichText::new(err).size(11.5).color(pal.danger_text));
                        }

                        if submit_form {
                            let res = if let Some(idx) = self.label_modal_editing_idx {
                                self.settings.update_custom_label(
                                    idx,
                                    &self.label_modal_name,
                                    self.label_modal_color,
                                )
                            } else {
                                self.settings
                                    .add_custom_label(&self.label_modal_name, self.label_modal_color)
                            };
                            match res {
                                Ok(()) => {
                                    self.label_modal_name.clear();
                                    self.label_modal_editing_idx = None;
                                    self.label_modal_error = None;
                                    self.thread_list_cache = None;
                                    self.settings.save();
                                    self.show_toast(if is_editing {
                                        "Đã cập nhật phân loại"
                                    } else {
                                        "Đã thêm phân loại mới"
                                    });
                                }
                                Err(msg) => {
                                    self.label_modal_error = Some(msg.to_string());
                                }
                            }
                        }
                    });

                ui.add_space(10.0);

                let labels_snapshot = self.settings.custom_labels.clone();
                let mut edit_req: Option<(usize, String, [u8; 3])> = None;
                let mut delete_req: Option<usize> = None;

                let list_h = (win_h - 246.0).max(120.0);
                egui::ScrollArea::vertical()
                    .id_salt("label_manager_list_scroll")
                    .max_height(list_h)
                    .min_scrolled_height(list_h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_min_width((inner_w - 8.0).max(200.0));
                        if labels_snapshot.is_empty() {
                            ui.add_space(28.0);
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    RichText::new("Chưa có phân loại nào. Hãy thêm mới ở trên.")
                                        .size(12.5)
                                        .color(pal.text_muted),
                                );
                            });
                        } else {
                            for (idx, lbl) in labels_snapshot.iter().enumerate() {
                                let usage_cnt = self
                                    .settings
                                    .thread_labels
                                    .values()
                                    .filter(|v| *v == &lbl.name)
                                    .count();
                                let row_active = self.label_modal_editing_idx == Some(idx);
                                egui::Frame::NONE
                                    .fill(if row_active {
                                        pal.bg_hover
                                    } else {
                                        pal.bg_sidebar
                                    })
                                    .stroke(Stroke::new(
                                        1.0_f32,
                                        if row_active { pal.primary } else { pal.border },
                                    ))
                                    .corner_radius(CornerRadius::same(8))
                                    .inner_margin(Margin::symmetric(10, 7))
                                    .show(ui, |ui| {
                                        ui.set_min_width((inner_w - 30.0).max(180.0));
                                        ui.horizontal(|ui| {
                                            let (dr, _) = ui.allocate_exact_size(
                                                Vec2::splat(14.0),
                                                Sense::hover(),
                                            );
                                            ui.painter().circle_filled(
                                                dr.center(),
                                                5.5,
                                                Color32::from_rgb(
                                                    lbl.color[0],
                                                    lbl.color[1],
                                                    lbl.color[2],
                                                ),
                                            );
                                            ui.label(
                                                RichText::new(&lbl.name)
                                                    .size(13.0)
                                                    .color(pal.text_primary),
                                            );
                                            if usage_cnt > 0 {
                                                ui.label(
                                                    RichText::new(format!("({usage_cnt})"))
                                                        .size(11.5)
                                                        .color(pal.text_muted),
                                                );
                                            }
                                            ui.with_layout(
                                                Layout::right_to_left(Align::Center),
                                                |ui| {
                                                    ui.spacing_mut().item_spacing.x = 6.0;
                                                    let del_btn = egui::Button::new(
                                                        RichText::new("Xoá")
                                                            .size(11.5)
                                                            .color(pal.danger_text),
                                                    )
                                                    .fill(pal.bg_elevated)
                                                    .stroke(Stroke::new(1.0_f32, pal.border))
                                                    .corner_radius(CornerRadius::same(6))
                                                    .min_size(Vec2::new(42.0, 24.0));
                                                    if ui
                                                        .add(del_btn)
                                                        .on_hover_cursor(CursorIcon::PointingHand)
                                                        .clicked()
                                                    {
                                                        delete_req = Some(idx);
                                                    }

                                                    let edit_btn = egui::Button::new(
                                                        RichText::new("Sửa")
                                                            .size(11.5)
                                                            .color(pal.text_primary),
                                                    )
                                                    .fill(pal.bg_elevated)
                                                    .stroke(Stroke::new(1.0_f32, pal.border))
                                                    .corner_radius(CornerRadius::same(6))
                                                    .min_size(Vec2::new(42.0, 24.0));
                                                    if ui
                                                        .add(edit_btn)
                                                        .on_hover_cursor(CursorIcon::PointingHand)
                                                        .clicked()
                                                    {
                                                        edit_req = Some((
                                                            idx,
                                                            lbl.name.clone(),
                                                            lbl.color,
                                                        ));
                                                    }
                                                },
                                            );
                                        });
                                    });
                                ui.add_space(5.0);
                            }
                        }
                    });

                if let Some((idx, name, col)) = edit_req {
                    self.label_modal_editing_idx = Some(idx);
                    self.label_modal_name = name;
                    self.label_modal_color = col;
                    self.label_modal_error = None;
                }
                if let Some(idx) = delete_req {
                    if let Some(removed_name) = self.settings.delete_custom_label(idx) {
                        if self.label_modal_editing_idx == Some(idx) {
                            self.label_modal_editing_idx = None;
                            self.label_modal_name.clear();
                        }
                        if self.forward_category.as_deref() == Some(removed_name.as_str()) {
                            self.forward_category = None;
                        }
                        self.thread_list_cache = None;
                        self.settings.save();
                        self.show_toast(format!("Đã xoá phân loại “{removed_name}”"));
                    }
                }

                ui.add_space(8.0);
                context_menu_divider(ui, pal);
                ui.add_space(8.0);

                ui.horizontal(|ui| {
                    let reset_btn = egui::Button::new(
                        RichText::new("Khôi phục mặc định")
                            .size(11.8)
                            .color(pal.text_secondary),
                    )
                    .fill(pal.bg_sidebar)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .corner_radius(CornerRadius::same(8))
                    .min_size(Vec2::new(132.0, 28.0));
                    if ui
                        .add(reset_btn)
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                    {
                        self.settings.reset_custom_labels();
                        self.label_modal_editing_idx = None;
                        self.label_modal_name.clear();
                        self.label_modal_error = None;
                        self.thread_list_cache = None;
                        self.settings.save();
                        self.show_toast("Đã khôi phục 6 phân loại mặc định");
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let done_btn = egui::Button::new(
                            RichText::new("Đóng")
                                .size(12.2)
                                .color(pal.primary_fg)
                                .strong(),
                        )
                        .fill(pal.primary)
                        .corner_radius(CornerRadius::same(8))
                        .min_size(Vec2::new(72.0, 28.0));
                        if ui
                            .add(done_btn)
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            close_modal = true;
                        }
                    });
                });
            });

        if close_modal {
            self.label_modal_open = false;
            self.label_modal_editing_idx = None;
            self.label_modal_error = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_labels_default_and_backward_compat_deserialize() {
        let s: AppSettings = serde_json::from_str("{}").expect("empty settings json");
        assert_eq!(s.custom_labels.len(), 6);
        assert_eq!(s.custom_labels[0].name, "Khách hàng");
        assert_eq!(s.label_color("Khách hàng"), Color32::from_rgb(239, 68, 68));
    }

    #[test]
    fn custom_labels_add_rename_delete_and_cascade_thread_labels() {
        let mut s = AppSettings::default();
        assert!(s.add_custom_label("   ", [1, 2, 3]).is_err());
        assert!(s.add_custom_label("khách hàng", [1, 2, 3]).is_err());
        assert!(s.add_custom_label("VIP", [10, 20, 30]).is_ok());
        assert_eq!(s.custom_labels.len(), 7);
        assert_eq!(s.label_color("VIP"), Color32::from_rgb(10, 20, 30));

        s.thread_labels.insert("t1".into(), "VIP".into());
        assert!(s.update_custom_label(6, "Khách VIP", [99, 88, 77]).is_ok());
        assert_eq!(s.thread_labels.get("t1").map(String::as_str), Some("Khách VIP"));
        assert_eq!(s.label_color("Khách VIP"), Color32::from_rgb(99, 88, 77));

        let removed = s.delete_custom_label(6);
        assert_eq!(removed.as_deref(), Some("Khách VIP"));
        assert!(!s.thread_labels.contains_key("t1"));

        s.reset_custom_labels();
        assert_eq!(s.custom_labels.len(), 6);
    }
}
