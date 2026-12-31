use super::*;

impl ZaloGuiApp {
    pub(super) fn render_image_print_modal(&mut self, ctx: &egui::Context, pal: &ThemePalette) {
        static PRINT_WIN_ICON: std::sync::OnceLock<Option<std::sync::Arc<egui::IconData>>> =
            std::sync::OnceLock::new();

        let Some(mut modal) = self.image_print_modal.take() else {
            return;
        };

        let mut close_modal = false;
        let mut retry_load = false;
        let mut submit_print = false;
        let mut export_png = false;
        let can_print_now = !modal.loading
            && !modal.printing
            && !modal.exporting
            && modal.image_bytes.is_some()
            && !modal.printers.is_empty();
        let can_export_now =
            !modal.loading && !modal.printing && !modal.exporting && modal.image_bytes.is_some();

        let viewport_id = egui::ViewportId::from_hash_of("zalo_dedicated_image_print_window");
        let win_title = format!("In ảnh · {} — ctdozlite", modal.title);
        let mut builder = egui::ViewportBuilder::default()
            .with_title(win_title)
            .with_inner_size([960.0, 640.0])
            .with_min_inner_size([740.0, 520.0])
            .with_resizable(true);
        if let Some(icon) = PRINT_WIN_ICON.get_or_init(|| load_app_icon().map(std::sync::Arc::new)) {
            builder = builder.with_icon(std::sync::Arc::clone(icon));
        }

        ctx.show_viewport_immediate(viewport_id, builder, |vp_ctx, _class| {
            sync_image_print_preview_texture(vp_ctx, &mut modal);

            if modal.needs_focus {
                vp_ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                modal.needs_focus = false;
            }
            if vp_ctx.input(|i| i.viewport().close_requested()) {
                close_modal = true;
            }
            let popup_open = egui::Popup::is_any_open(vp_ctx.ctx());
            if !popup_open {
                if !modal.printing && !modal.exporting && vp_ctx.input(|i| i.key_pressed(Key::Escape))
                {
                    close_modal = true;
                }
                if can_print_now && vp_ctx.input(|i| i.key_pressed(Key::Enter)) {
                    submit_print = true;
                }
                if !modal.loading && !modal.printing && !modal.exporting {
                    if vp_ctx.input(|i| i.key_pressed(Key::OpenBracket)) {
                        modal.options.rotate_ccw();
                    }
                    if vp_ctx.input(|i| i.key_pressed(Key::CloseBracket) || i.key_pressed(Key::R)) {
                        modal.options.rotate_cw();
                    }
                }
            }

            let full_rect = vp_ctx.max_rect();
            let vp_w = full_rect.width();
            let sidebar_w = if vp_w < 820.0 { 316.0_f32 } else { 356.0_f32 };
            let split_x = (full_rect.max.x - sidebar_w).max(full_rect.min.x);
            let preview_rect =
                Rect::from_min_max(full_rect.min, Pos2::new(split_x, full_rect.max.y));
            let sidebar_rect =
                Rect::from_min_max(Pos2::new(split_x, full_rect.min.y), full_rect.max);

            vp_ctx.scope_builder(
                egui::UiBuilder::new()
                    .id_salt("image_print_vp_preview_host")
                    .max_rect(preview_rect)
                    .layout(Layout::top_down(Align::Min)),
                |ui| {
                    ui.set_clip_rect(preview_rect);
                    egui::Frame::NONE
                        .fill(pal.bg_chat_canvas)
                        .inner_margin(Margin::same(16))
                        .show(ui, |ui| {
                            ui.set_min_size(ui.available_size());
                            ui.set_max_width(ui.available_width());
                            render_image_print_preview_stage(ui, &mut modal, pal);
                        });
                },
            );

            vp_ctx.scope_builder(
                egui::UiBuilder::new()
                    .id_salt("image_print_vp_sidebar")
                    .max_rect(sidebar_rect)
                    .layout(Layout::top_down(Align::Min)),
                |ui| {
                    ui.set_clip_rect(sidebar_rect);
                    ui.painter().rect_filled(sidebar_rect, CornerRadius::ZERO, pal.bg_sidebar);
                    ui.set_max_width(sidebar_w);
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                    let side_rect = sidebar_rect;
                    ui.painter().line_segment(
                        [side_rect.left_top(), side_rect.left_bottom()],
                        Stroke::new(1.0_f32, pal.border),
                    );

                    {
                        let v = ui.visuals_mut();
                        let r = CornerRadius::same(8);
                        v.widgets.inactive.bg_fill = pal.bg_input;
                        v.widgets.inactive.weak_bg_fill = pal.bg_input;
                        v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, pal.border);
                        v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, pal.text_primary);
                        v.widgets.inactive.corner_radius = r;
                        v.widgets.hovered.bg_fill = pal.bg_hover;
                        v.widgets.hovered.weak_bg_fill = pal.bg_hover;
                        v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, pal.border);
                        v.widgets.hovered.corner_radius = r;
                        v.widgets.active.bg_fill = pal.bg_selected;
                        v.widgets.active.weak_bg_fill = pal.bg_selected;
                        v.widgets.active.bg_stroke = Stroke::new(1.0_f32, pal.primary);
                        v.widgets.active.corner_radius = r;
                        v.selection.bg_fill = pal.bg_selected;
                        v.selection.stroke = Stroke::new(1.0_f32, pal.primary);
                    }

                    egui::Panel::bottom("image_print_vp_footer")
                        .resizable(false)
                        .show_separator_line(false)
                        .frame(
                            egui::Frame::NONE
                                .fill(pal.bg_sidebar)
                                .inner_margin(Margin::symmetric(16, 12)),
                        )
                        .show_inside(ui, |ui| {
                            let foot_rect = ui.max_rect();
                            ui.painter().line_segment(
                                [foot_rect.left_top(), foot_rect.right_top()],
                                Stroke::new(1.0_f32, pal.border),
                            );
                            if modal.printing || modal.exporting {
                                ui.horizontal(|ui| {
                                    ui.spinner();
                                    let status = if modal.printing {
                                        "Đang gửi lệnh tới máy in…"
                                    } else {
                                        "Đang xuất trang in PNG…"
                                    };
                                    ui.label(
                                        RichText::new(status)
                                            .size(11.5)
                                            .color(pal.text_secondary),
                                    );
                                });
                                ui.add_space(8.0);
                            }
                            let foot_inner_w = (sidebar_w - 32.0).max(240.0);
                            ui.allocate_ui(Vec2::new(foot_inner_w, 34.0), |ui| {
                                ui.set_width(foot_inner_w);
                                ui.horizontal(|ui| {
                                    let save_label = if modal.exporting {
                                        "Đang lưu…".to_string()
                                    } else {
                                        format!("{} Lưu PNG", lucide::DOWNLOAD)
                                    };
                                    let save_btn = egui::Button::new(
                                        RichText::new(save_label)
                                            .size(12.5)
                                            .color(if can_export_now {
                                                pal.text_primary
                                            } else {
                                                pal.text_muted
                                            }),
                                    )
                                    .fill(pal.bg_elevated)
                                    .stroke(Stroke::new(1.0_f32, pal.border))
                                    .corner_radius(CornerRadius::same(8))
                                    .min_size(Vec2::new(92.0, 34.0));
                                    if ui
                                        .add_enabled(can_export_now, save_btn)
                                        .on_hover_cursor(if can_export_now {
                                            CursorIcon::PointingHand
                                        } else {
                                            CursorIcon::Default
                                        })
                                        .on_hover_text("Lưu trang in đã bố cục thành ảnh PNG")
                                        .clicked()
                                    {
                                        export_png = true;
                                    }

                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.spacing_mut().item_spacing = Vec2::new(8.0, 0.0);
                                            let print_label = if modal.printing {
                                                "Đang in…".to_string()
                                            } else {
                                                format!("{} In ảnh", lucide::PRINTER)
                                            };
                                            let print_btn = egui::Button::new(
                                                RichText::new(print_label)
                                                    .size(12.5)
                                                    .strong()
                                                    .color(pal.primary_fg),
                                            )
                                            .fill(if can_print_now {
                                                pal.primary
                                            } else {
                                                pal.primary.gamma_multiply(0.45)
                                            })
                                            .stroke(Stroke::NONE)
                                            .corner_radius(CornerRadius::same(8))
                                            .min_size(Vec2::new(104.0, 34.0));
                                            if ui
                                                .add_enabled(can_print_now, print_btn)
                                                .on_hover_cursor(if can_print_now {
                                                    CursorIcon::PointingHand
                                                } else {
                                                    CursorIcon::Default
                                                })
                                                .clicked()
                                            {
                                                submit_print = true;
                                            }

                                            let cancel_btn = egui::Button::new(
                                                RichText::new("Hủy")
                                                    .size(12.5)
                                                    .color(pal.text_primary),
                                            )
                                            .fill(pal.bg_elevated)
                                            .stroke(Stroke::new(1.0_f32, pal.border))
                                            .corner_radius(CornerRadius::same(8))
                                            .min_size(Vec2::new(66.0, 34.0));
                                            if ui
                                                .add_enabled(
                                                    !modal.printing && !modal.exporting,
                                                    cancel_btn,
                                                )
                                                .on_hover_cursor(CursorIcon::PointingHand)
                                                .clicked()
                                            {
                                                close_modal = true;
                                            }
                                        },
                                    );
                                });
                            });
                        });

                    egui::CentralPanel::default()
                        .frame(
                            egui::Frame::NONE
                                .fill(pal.bg_sidebar)
                                .inner_margin(Margin::same(16)),
                        )
                        .show_inside(ui, |ui| {
                            let inner_w = (sidebar_w - 44.0).max(240.0);
                            render_image_print_settings_pane(
                                ui,
                                &mut modal,
                                pal,
                                inner_w,
                                &mut retry_load,
                            );
                        });
                },
            );
        });

        if close_modal {
            return;
        }

        if retry_load {
            self.settings.print_options = modal.options.clone();
            self.open_image_print_modal(modal.url, modal.fallback_url, modal.title);
            return;
        }

        if export_png {
            modal.options.copies = modal.options.clamped_copies();
            modal.options.scale_percent = modal.options.clamped_scale_percent();
            self.settings.print_options = modal.options.clone();
            self.settings.save();
            if let Some(bytes) = modal.image_bytes.clone() {
                let dispatched = WORKER_TX.get().is_some_and(|tx| {
                    tx.send(WorkerCmd::ExportPrintPagePng {
                        request_id: modal.request_id,
                        image_bytes: bytes,
                        doc_name: modal.title.clone(),
                        options: modal.options.clone(),
                        download_dir: self.settings.download_dir.clone(),
                    })
                    .is_ok()
                });
                if dispatched {
                    modal.exporting = true;
                    modal.error = None;
                } else {
                    modal.error = Some("Không thể gửi lệnh xuất trang in PNG".to_string());
                }
            }
        }

        if submit_print {
            modal.options.copies = modal.options.clamped_copies();
            modal.options.scale_percent = modal.options.clamped_scale_percent();
            self.settings.print_options = modal.options.clone();
            self.settings.save();
            if let Some(bytes) = modal.image_bytes.clone() {
                let dispatched = WORKER_TX.get().is_some_and(|tx| {
                    tx.send(WorkerCmd::ExecuteImagePrint {
                        request_id: modal.request_id,
                        image_bytes: bytes,
                        doc_name: modal.title.clone(),
                        options: modal.options.clone(),
                    })
                    .is_ok()
                });
                if dispatched {
                    modal.printing = true;
                    modal.error = None;
                } else {
                    modal.error = Some("Không thể gửi lệnh tới luồng in ảnh".to_string());
                }
            }
        }

        self.image_print_modal = Some(modal);
    }
}

fn sync_image_print_preview_texture(ctx: &egui::Context, modal: &mut ImagePrintModal) {
    let key = (
        modal.options.normalized_rotation(),
        modal.options.flip_horizontal,
        modal.options.flip_vertical,
        modal.options.color_mode,
    );
    if modal.preview_key == Some(key) && modal.preview_tex.is_some() {
        return;
    }
    let Some(ref src) = modal.preview_source else {
        return;
    };
    let raw_rgba: Vec<u8> = src.pixels().iter().flat_map(|c| c.to_array()).collect();
    if let Some((w, h, transformed_bytes)) = crate::image_print::apply_preview_rgba_transforms(
        src.size()[0],
        src.size()[1],
        &raw_rgba,
        &modal.options,
    ) {
        let color_img = egui::ColorImage::from_rgba_unmultiplied([w, h], &transformed_bytes);
        modal.preview_tex = Some(ctx.load_texture(
            format!("image_print_preview_{}", modal.request_id),
            color_img,
            TextureOptions::LINEAR,
        ));
        modal.preview_key = Some(key);
    }
}

fn render_print_section_header(
    ui: &mut egui::Ui,
    width: f32,
    title: &str,
    hint: Option<&str>,
    pal: &ThemePalette,
) {
    ui.allocate_ui(Vec2::new(width, 18.0), |ui| {
        ui.set_width(width);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(title)
                    .size(12.5)
                    .strong()
                    .color(pal.text_primary),
            );
            if let Some(h) = hint {
                if !h.is_empty() {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add(
                            egui::Label::new(RichText::new(h).size(11.5).color(pal.text_muted))
                                .truncate(),
                        );
                    });
                }
            }
        });
    });
}

fn render_print_segmented<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    width: f32,
    pal: &ThemePalette,
    items: &[(T, &str, &str)],
    current: &mut T,
    font_size: f32,
) {
    let selected_fg = if pal.is_dark {
        pal.primary_hover
    } else {
        pal.primary
    };
    let seg_count = items.len().max(1) as f32;
    let item_gap = 4.0_f32;
    let track_inner = (width - 8.0).max(120.0);
    let seg_w = ((track_inner - item_gap * (seg_count - 1.0)) / seg_count).max(36.0);

    ui.allocate_ui(Vec2::new(width, 34.0), |ui| {
        ui.set_width(width);
        egui::Frame::NONE
            .fill(pal.bg_input_track)
            .stroke(Stroke::new(1.0_f32, pal.border))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::same(3))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(item_gap, 0.0);
                    for &(val, label, tip) in items {
                        let active = *current == val;
                        let text_col = if active {
                            selected_fg
                        } else {
                            pal.text_secondary
                        };
                        let rich = if active {
                            RichText::new(label).size(font_size).strong().color(text_col)
                        } else {
                            RichText::new(label).size(font_size).color(text_col)
                        };
                        let btn = egui::Button::new(rich)
                            .fill(if active {
                                pal.bg_selected
                            } else {
                                Color32::TRANSPARENT
                            })
                            .stroke(if active {
                                Stroke::new(1.0_f32, pal.primary)
                            } else {
                                Stroke::NONE
                            })
                            .corner_radius(CornerRadius::same(6))
                            .wrap_mode(egui::TextWrapMode::Truncate)
                            .min_size(Vec2::new(seg_w, 28.0));
                        let resp = ui.add(btn).on_hover_cursor(CursorIcon::PointingHand);
                        let resp = if tip.is_empty() {
                            resp
                        } else {
                            resp.on_hover_text(tip)
                        };
                        if resp.clicked() {
                            *current = val;
                        }
                    }
                });
            });
    });
}

fn render_print_toolbar_btn(
    ui: &mut egui::Ui,
    icon: &str,
    tip: &str,
    active: bool,
    enabled: bool,
    pal: &ThemePalette,
) -> bool {
    let fg = if !enabled {
        pal.text_muted
    } else if active {
        if pal.is_dark {
            pal.primary_hover
        } else {
            pal.primary
        }
    } else {
        pal.text_secondary
    };
    let btn = egui::Button::new(RichText::new(icon).size(12.5).color(fg))
        .fill(if active {
            pal.bg_selected
        } else {
            pal.bg_elevated
        })
        .stroke(Stroke::new(
            1.0_f32,
            if active { pal.primary } else { pal.border },
        ))
        .corner_radius(CornerRadius::same(6))
        .min_size(Vec2::splat(28.0));
    ui.add_enabled(enabled, btn)
        .on_hover_cursor(if enabled {
            CursorIcon::PointingHand
        } else {
            CursorIcon::Default
        })
        .on_hover_text(tip)
        .clicked()
}

fn render_image_print_preview_stage(
    ui: &mut egui::Ui,
    modal: &mut ImagePrintModal,
    pal: &ThemePalette,
) {
    let (raw_w, raw_h) = modal.image_dims.unwrap_or((4, 3));
    let (img_w, img_h) = crate::image_print::transformed_dimensions(
        raw_w,
        raw_h,
        modal.options.normalized_rotation(),
    );
    let (paper_w_mm, paper_h_mm) = crate::image_print::page_size_mm(
        modal.options.paper_size,
        modal.options.orientation,
        img_w,
        img_h,
    );
    let resolved = modal.options.orientation.resolve(img_w, img_h);
    let can_edit_image = !modal.loading && !modal.printing && !modal.exporting;

    ui.horizontal(|ui| {
        ui.set_min_height(30.0);
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);
        if render_print_toolbar_btn(
            ui,
            lucide::ROTATE_CCW,
            "Xoay trái 90° ([)",
            false,
            can_edit_image,
            pal,
        ) {
            modal.options.rotate_ccw();
        }
        if render_print_toolbar_btn(
            ui,
            lucide::ROTATE_CW,
            "Xoay phải 90° (])",
            false,
            can_edit_image,
            pal,
        ) {
            modal.options.rotate_cw();
        }
        if render_print_toolbar_btn(
            ui,
            lucide::FLIP_HORIZONTAL,
            "Lật ngang",
            modal.options.flip_horizontal,
            can_edit_image,
            pal,
        ) {
            modal.options.flip_horizontal = !modal.options.flip_horizontal;
        }
        if render_print_toolbar_btn(
            ui,
            lucide::FLIP_VERTICAL,
            "Lật dọc",
            modal.options.flip_vertical,
            can_edit_image,
            pal,
        ) {
            modal.options.flip_vertical = !modal.options.flip_vertical;
        }
        if render_print_toolbar_btn(
            ui,
            lucide::FRAME,
            "Hiện hoặc ẩn khung căn lề in",
            modal.show_margin_guide,
            true,
            pal,
        ) {
            modal.show_margin_guide = !modal.show_margin_guide;
        }
        if render_print_toolbar_btn(
            ui,
            lucide::UNDO_2,
            "Đặt lại chỉnh sửa và bố cục mặc định",
            false,
            can_edit_image && modal.options.has_custom_adjustments(),
            pal,
        ) {
            modal.options.reset_layout_defaults();
        }

        if let Some((dw, dh)) = modal.image_dims {
            let (tw, th) = crate::image_print::transformed_dimensions(
                dw,
                dh,
                modal.options.normalized_rotation(),
            );
            let dpi_est = crate::image_print::effective_print_dpi(dw, dh, &modal.options);
            let meta_text = if let Some(dpi) = dpi_est {
                format!("{tw} × {th} px · ~{dpi} DPI")
            } else {
                format!("{tw} × {th} px")
            };
            let low_dpi = dpi_est.is_some_and(|d| d < 120);
            let meta_color = if low_dpi { pal.warning } else { pal.text_muted };
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let lbl = ui.add(
                    egui::Label::new(RichText::new(meta_text).size(11.5).color(meta_color))
                        .truncate(),
                );
                if low_dpi {
                    lbl.on_hover_text(
                        "Độ phân giải thực tế khi in hơi thấp (< 120 DPI), cân nhắc thu nhỏ hoặc chọn giấy nhỏ hơn.",
                    );
                }
            });
        }
    });

    ui.add_space(10.0);

    let avail = ui.available_size();
    let stage_w = avail.x.max(120.0);
    let stage_h = (avail.y - 28.0).max(160.0);
    let (stage_rect, _) = ui.allocate_exact_size(Vec2::new(stage_w, stage_h), Sense::hover());
    let inner_rect = stage_rect.shrink(12.0);
    let scale = (inner_rect.width().max(24.0) / paper_w_mm)
        .min(inner_rect.height().max(24.0) / paper_h_mm);
    let paper_disp_w = (paper_w_mm * scale).max(24.0);
    let paper_disp_h = (paper_h_mm * scale).max(24.0);
    let paper_rect =
        Rect::from_center_size(stage_rect.center(), Vec2::new(paper_disp_w, paper_disp_h));

    if modal.loading {
        let skeleton_paper = if pal.is_dark {
            pal.bg_elevated
        } else {
            Color32::WHITE
        };
        ui.painter()
            .rect_filled(paper_rect, CornerRadius::ZERO, skeleton_paper);
        ui.painter().rect_stroke(
            paper_rect,
            CornerRadius::ZERO,
            Stroke::new(1.0_f32, pal.border),
            egui::StrokeKind::Middle,
        );
        let skel_pad = (paper_rect.width().min(paper_rect.height()) * 0.14).max(10.0);
        let skel_img_rect = paper_rect.shrink(skel_pad);
        if skel_img_rect.is_positive() {
            ui.painter()
                .rect_filled(skel_img_rect, CornerRadius::same(6), pal.bg_hover);
        }
    } else {
        ui.painter()
            .rect_filled(paper_rect, CornerRadius::ZERO, Color32::WHITE);

        let v_cw = (paper_w_mm * 10.0).round().max(1.0) as u32;
        let v_ch = (paper_h_mm * 10.0).round().max(1.0) as u32;
        let margin_mm = modal.options.margin_preset.mm();
        let margin_v = (margin_mm * 10.0).round().max(0.0) as u32;
        let gutter_v = (crate::image_print::MULTI_UP_GUTTER_MM * 10.0)
            .round()
            .max(0.0) as u32;

        let tiles = crate::image_print::compute_page_tiles(
            img_w,
            img_h,
            v_cw,
            v_ch,
            margin_v,
            margin_v,
            gutter_v,
            gutter_v,
            &modal.options,
        );

        let rx = paper_rect.width() / v_cw as f32;
        let ry = paper_rect.height() / v_ch as f32;
        let uv_rect = tiles
            .first()
            .map(|first| {
                Rect::from_min_max(
                    Pos2::new(
                        first.src_x as f32 / img_w.max(1) as f32,
                        first.src_y as f32 / img_h.max(1) as f32,
                    ),
                    Pos2::new(
                        (first.src_x + first.src_w) as f32 / img_w.max(1) as f32,
                        (first.src_y + first.src_h) as f32 / img_h.max(1) as f32,
                    ),
                )
            })
            .unwrap_or_else(|| Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)));

        let clip_painter = ui.painter().with_clip_rect(paper_rect);
        let tile_border_col = pal.border.gamma_multiply(if pal.is_dark { 0.45 } else { 0.9 });

        for tile in &tiles {
            let dst_rect = Rect::from_min_size(
                Pos2::new(
                    paper_rect.min.x + tile.dst_x as f32 * rx,
                    paper_rect.min.y + tile.dst_y as f32 * ry,
                ),
                Vec2::new(tile.dst_w as f32 * rx, tile.dst_h as f32 * ry),
            );
            if let Some(ref tex) = modal.preview_tex {
                clip_painter.image(tex.id(), dst_rect, uv_rect, Color32::WHITE);
            }
            if modal.options.draw_tile_border {
                clip_painter.rect_stroke(
                    dst_rect,
                    CornerRadius::ZERO,
                    Stroke::new(1.0_f32, tile_border_col),
                    egui::StrokeKind::Middle,
                );
            }
            if modal.show_margin_guide
                && modal.options.grid_layout != crate::image_print::PrintGridLayout::One
            {
                clip_painter.rect_stroke(
                    dst_rect,
                    CornerRadius::ZERO,
                    Stroke::new(1.0_f32, pal.primary.gamma_multiply(0.35)),
                    egui::StrokeKind::Middle,
                );
            }
        }

        if modal.show_margin_guide && margin_mm > 0.0 {
            let max_mx = (paper_rect.width() * 0.32).max(1.0);
            let max_my = (paper_rect.height() * 0.32).max(1.0);
            let guide_rect = paper_rect.shrink2(Vec2::new(
                (margin_mm * scale).min(max_mx),
                (margin_mm * scale).min(max_my),
            ));
            ui.painter().rect_stroke(
                guide_rect,
                CornerRadius::ZERO,
                Stroke::new(1.0_f32, pal.primary.gamma_multiply(0.55)),
                egui::StrokeKind::Middle,
            );
        }

        ui.painter().rect_stroke(
            paper_rect,
            CornerRadius::ZERO,
            Stroke::new(1.0_f32, pal.border),
            egui::StrokeKind::Middle,
        );
    }

    ui.add_space(8.0);
    let bottom_text = if modal.loading {
        "Đang tải ảnh gốc…".to_string()
    } else {
        let copies = modal.options.clamped_copies();
        let printer_name = modal.options.printer_name.trim();
        let printer_suffix = if printer_name.is_empty() {
            String::new()
        } else {
            format!(" · {printer_name}")
        };
        format!(
            "{} ({paper_w_mm:.0} × {paper_h_mm:.0} mm) · {} · {} · {copies} bản{printer_suffix}",
            modal.options.paper_size.short_label(),
            resolved.label(),
            modal.options.grid_layout.short_label()
        )
    };
    ui.vertical_centered(|ui| {
        ui.add(
            egui::Label::new(RichText::new(bottom_text).size(11.5).color(pal.text_muted))
                .truncate(),
        );
    });
}

fn render_image_print_settings_pane(
    ui: &mut egui::Ui,
    modal: &mut ImagePrintModal,
    pal: &ThemePalette,
    inner_w: f32,
    retry_load: &mut bool,
) {
    let selected_fg = if pal.is_dark {
        pal.primary_hover
    } else {
        pal.primary
    };

    egui::ScrollArea::vertical()
        .id_salt("image_print_vp_settings_scroll")
        .max_width(inner_w + 12.0)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
            ui.allocate_ui(Vec2::new(inner_w, 0.0), |ui| {
                ui.set_width(inner_w);
                ui.set_max_width(inner_w);

                ui.allocate_ui(Vec2::new(inner_w, 22.0), |ui| {
                    ui.set_width(inner_w);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Thiết lập in")
                                .size(13.5)
                                .strong()
                                .color(pal.text_primary),
                        );
                        if modal.options.has_custom_adjustments() {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let reset_btn = egui::Button::new(
                                        RichText::new("Đặt lại")
                                            .size(11.5)
                                            .color(selected_fg),
                                    )
                                    .fill(Color32::TRANSPARENT)
                                    .stroke(Stroke::NONE)
                                    .corner_radius(CornerRadius::same(6));
                                    if ui
                                        .add_enabled(
                                            !modal.loading && !modal.printing && !modal.exporting,
                                            reset_btn,
                                        )
                                        .on_hover_cursor(CursorIcon::PointingHand)
                                        .clicked()
                                    {
                                        modal.options.reset_layout_defaults();
                                    }
                                },
                            );
                        }
                    });
                });

                ui.add_space(12.0);
                render_print_section_header(ui, inner_w, "Máy in", None, pal);
                ui.add_space(6.0);
                let combo_w = (inner_w - 38.0).max(150.0);
                let selected_printer = modal
                    .printers
                    .iter()
                    .find(|p| p.name.eq_ignore_ascii_case(&modal.options.printer_name))
                    .cloned();
                let selected_printer_label = if modal.printers.is_empty() {
                    if modal.loading {
                        "Đang dò máy in…".to_string()
                    } else {
                        "Không tìm thấy máy in".to_string()
                    }
                } else if let Some(ref p) = selected_printer {
                    match (p.is_default, p.is_offline) {
                        (true, true) => format!("{} (Mặc định · Ngoại tuyến)", p.name),
                        (true, false) => format!("{} (Mặc định)", p.name),
                        (false, true) => format!("{} (Ngoại tuyến)", p.name),
                        (false, false) => p.name.clone(),
                    }
                } else {
                    modal.options.printer_name.clone()
                };

                ui.allocate_ui(Vec2::new(inner_w, 30.0), |ui| {
                    ui.set_width(inner_w);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(8.0, 0.0);
                        ui.allocate_ui(Vec2::new(combo_w, 30.0), |ui| {
                            ui.set_max_width(combo_w);
                            egui::ComboBox::from_id_salt("image_print_vp_printer_combo")
                                .width(combo_w)
                                .truncate()
                                .selected_text(selected_printer_label)
                                .show_ui(ui, |ui| {
                                    for p in &modal.printers {
                                        let label = match (p.is_default, p.is_offline) {
                                            (true, true) => {
                                                format!("{} (Mặc định · Ngoại tuyến)", p.name)
                                            }
                                            (true, false) => format!("{} (Mặc định)", p.name),
                                            (false, true) => format!("{} (Ngoại tuyến)", p.name),
                                            (false, false) => p.name.clone(),
                                        };
                                        let selected = p
                                            .name
                                            .eq_ignore_ascii_case(&modal.options.printer_name);
                                        if ui.selectable_label(selected, label).clicked() {
                                            modal.options.printer_name = p.name.clone();
                                        }
                                    }
                                });
                        });
                        let refresh_btn = egui::Button::new(
                            RichText::new(lucide::REFRESH)
                                .size(12.5)
                                .color(pal.text_secondary),
                        )
                        .fill(pal.bg_input)
                        .stroke(Stroke::new(1.0_f32, pal.border))
                        .corner_radius(CornerRadius::same(8))
                        .min_size(Vec2::splat(30.0));
                        if ui
                            .add_enabled(
                                !modal.loading && !modal.printing && !modal.exporting,
                                refresh_btn,
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .on_hover_text("Tải lại danh sách máy in & ảnh")
                            .clicked()
                        {
                            *retry_load = true;
                        }
                    });
                });

                if selected_printer.as_ref().is_some_and(|p| p.is_offline) {
                    ui.add_space(4.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(
                                "Máy in đang ở chế độ ngoại tuyến — lệnh in sẽ chờ khi có kết nối.",
                            )
                            .size(11.5)
                            .color(pal.warning),
                        )
                        .wrap(),
                    );
                } else if !modal.loading && modal.printers.is_empty() {
                    ui.add_space(6.0);
                    egui::Frame::NONE
                        .fill(pal.bg_elevated)
                        .stroke(Stroke::new(1.0_f32, pal.border))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(10, 8))
                        .show(ui, |ui| {
                            ui.set_width((inner_w - 22.0).max(140.0));
                            ui.label(
                                RichText::new("Chưa phát hiện máy in nào. Hãy bật máy in hoặc Microsoft Print to PDF rồi bấm làm mới.")
                                    .size(11.5)
                                    .color(pal.text_secondary),
                            );
                        });
                }

                ui.add_space(12.0);
                ui.allocate_ui(Vec2::new(inner_w, 30.0), |ui| {
                    ui.set_width(inner_w);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Số bản in")
                                .size(12.5)
                                .strong()
                                .color(pal.text_primary),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);
                            let copies = modal.options.clamped_copies();
                            let plus_btn = egui::Button::new(
                                RichText::new(lucide::PLUS)
                                    .size(12.5)
                                    .color(if copies < 99 {
                                        pal.text_primary
                                    } else {
                                        pal.text_muted
                                    }),
                            )
                            .fill(pal.bg_input)
                            .stroke(Stroke::new(1.0_f32, pal.border))
                            .corner_radius(CornerRadius::same(6))
                            .min_size(Vec2::splat(28.0));
                            if ui
                                .add_enabled(copies < 99, plus_btn)
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .on_hover_text("Tăng số bản")
                                .clicked()
                            {
                                modal.options.copies = (copies + 1).min(99);
                            }
                            ui.add_sized(
                                Vec2::new(34.0, 28.0),
                                egui::Label::new(
                                    RichText::new(copies.to_string())
                                        .size(13.5)
                                        .strong()
                                        .color(pal.text_primary),
                                ),
                            );
                            let minus_btn = egui::Button::new(
                                RichText::new(lucide::MINUS)
                                    .size(12.5)
                                    .color(if copies > 1 {
                                        pal.text_primary
                                    } else {
                                        pal.text_muted
                                    }),
                            )
                            .fill(pal.bg_input)
                            .stroke(Stroke::new(1.0_f32, pal.border))
                            .corner_radius(CornerRadius::same(6))
                            .min_size(Vec2::splat(28.0));
                            if ui
                                .add_enabled(copies > 1, minus_btn)
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .on_hover_text("Giảm số bản")
                                .clicked()
                            {
                                modal.options.copies = copies.saturating_sub(1).max(1);
                            }
                        });
                    });
                });

                ui.add_space(12.0);
                let (raw_w, raw_h) = modal.image_dims.unwrap_or((4, 3));
                let (tw, th) = crate::image_print::transformed_dimensions(
                    raw_w,
                    raw_h,
                    modal.options.normalized_rotation(),
                );
                let (pw_mm, ph_mm) = crate::image_print::page_size_mm(
                    modal.options.paper_size,
                    modal.options.orientation,
                    tw,
                    th,
                );
                let paper_dim_hint = format!("{pw_mm:.0} × {ph_mm:.0} mm");
                render_print_section_header(ui, inner_w, "Cỡ giấy", Some(&paper_dim_hint), pal);
                ui.add_space(6.0);
                ui.allocate_ui(Vec2::new(inner_w, 30.0), |ui| {
                    ui.set_width(inner_w);
                    egui::ComboBox::from_id_salt("image_print_vp_paper_combo")
                        .width(inner_w)
                        .truncate()
                        .selected_text(modal.options.paper_size.label())
                        .show_ui(ui, |ui| {
                            for paper in crate::image_print::PaperSize::ALL {
                                let selected = modal.options.paper_size == paper;
                                if ui.selectable_label(selected, paper.label()).clicked() {
                                    modal.options.paper_size = paper;
                                }
                            }
                        });
                });

                ui.add_space(12.0);
                let orient_hint = if modal.options.orientation
                    == crate::image_print::PrintOrientation::Auto
                {
                    modal
                        .image_dims
                        .map(|_| format!("→ {}", modal.options.orientation.resolve(tw, th).label()))
                } else {
                    None
                };
                render_print_section_header(
                    ui,
                    inner_w,
                    "Hướng giấy",
                    orient_hint.as_deref(),
                    pal,
                );
                ui.add_space(6.0);
                let orient_items = [
                    (
                        crate::image_print::PrintOrientation::Auto,
                        "Tự động",
                        "Tự xoay dọc hoặc ngang theo ảnh",
                    ),
                    (
                        crate::image_print::PrintOrientation::Portrait,
                        "Dọc",
                        "Cố định khổ giấy đứng",
                    ),
                    (
                        crate::image_print::PrintOrientation::Landscape,
                        "Ngang",
                        "Cố định khổ giấy ngang",
                    ),
                ];
                render_print_segmented(
                    ui,
                    inner_w,
                    pal,
                    &orient_items,
                    &mut modal.options.orientation,
                    11.5,
                );

                ui.add_space(12.0);
                render_print_section_header(ui, inner_w, "Chế độ màu", None, pal);
                ui.add_space(6.0);
                let color_items = [
                    (
                        crate::image_print::PrintColorMode::Color,
                        "In màu",
                        "Giữ nguyên màu sắc gốc của ảnh",
                    ),
                    (
                        crate::image_print::PrintColorMode::Grayscale,
                        "Đen trắng",
                        "Chuyển thang xám tiết kiệm mực",
                    ),
                    (
                        crate::image_print::PrintColorMode::DocumentEnhance,
                        "Tài liệu",
                        "Làm trắng nền giấy, rõ nét chữ chụp",
                    ),
                ];
                render_print_segmented(
                    ui,
                    inner_w,
                    pal,
                    &color_items,
                    &mut modal.options.color_mode,
                    11.5,
                );

                ui.add_space(12.0);
                let grid_hint = if modal.options.grid_layout
                    != crate::image_print::PrintGridLayout::One
                {
                    let (cols, rows) = modal.options.grid_layout.grid_dims(pw_mm > ph_mm);
                    Some(format!("{cols} × {rows}"))
                } else {
                    None
                };
                render_print_section_header(
                    ui,
                    inner_w,
                    "Số ảnh trên trang",
                    grid_hint.as_deref(),
                    pal,
                );
                ui.add_space(6.0);
                let grid_items = [
                    (
                        crate::image_print::PrintGridLayout::One,
                        "1 ảnh",
                        "In 1 ảnh lớn trên mỗi trang",
                    ),
                    (
                        crate::image_print::PrintGridLayout::Two,
                        "2 ảnh",
                        "Xếp 2 bản ảnh cạnh nhau trên 1 trang",
                    ),
                    (
                        crate::image_print::PrintGridLayout::Four,
                        "4 ảnh",
                        "Lưới 2 × 2 ảnh trên 1 trang",
                    ),
                    (
                        crate::image_print::PrintGridLayout::Nine,
                        "9 ảnh",
                        "Lưới 3 × 3 ảnh nhỏ trên 1 trang",
                    ),
                ];
                render_print_segmented(
                    ui,
                    inner_w,
                    pal,
                    &grid_items,
                    &mut modal.options.grid_layout,
                    11.5,
                );

                ui.add_space(12.0);
                render_print_section_header(ui, inner_w, "Khớp khung", None, pal);
                ui.add_space(6.0);
                let fit_items = [
                    (
                        crate::image_print::PrintFitMode::FitInPage,
                        "Vừa khung",
                        crate::image_print::PrintFitMode::FitInPage.description(),
                    ),
                    (
                        crate::image_print::PrintFitMode::FillFullPage,
                        "Phủ kín",
                        crate::image_print::PrintFitMode::FillFullPage.description(),
                    ),
                ];
                render_print_segmented(
                    ui,
                    inner_w,
                    pal,
                    &fit_items,
                    &mut modal.options.fit_mode,
                    12.5,
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new(modal.options.fit_mode.description())
                        .size(11.5)
                        .color(pal.text_muted),
                );

                ui.add_space(12.0);
                render_print_section_header(
                    ui,
                    inner_w,
                    "Lề giấy",
                    Some(modal.options.margin_preset.name_label()),
                    pal,
                );
                ui.add_space(6.0);
                let margin_items = [
                    (
                        crate::image_print::PrintMarginPreset::None,
                        "0 mm",
                        "Không chừa lề giấy",
                    ),
                    (
                        crate::image_print::PrintMarginPreset::Narrow,
                        "5 mm",
                        "Lề hẹp 5 mm mỗi cạnh",
                    ),
                    (
                        crate::image_print::PrintMarginPreset::Normal,
                        "10 mm",
                        "Lề chuẩn 10 mm mỗi cạnh",
                    ),
                    (
                        crate::image_print::PrintMarginPreset::Wide,
                        "15 mm",
                        "Lề rộng 15 mm mỗi cạnh",
                    ),
                ];
                render_print_segmented(
                    ui,
                    inner_w,
                    pal,
                    &margin_items,
                    &mut modal.options.margin_preset,
                    11.5,
                );

                ui.add_space(12.0);
                let scale_pct = modal.options.clamped_scale_percent();
                ui.allocate_ui(Vec2::new(inner_w, 18.0), |ui| {
                    ui.set_width(inner_w);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Thu phóng")
                                .size(12.5)
                                .strong()
                                .color(pal.text_primary),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(8.0, 0.0);
                            ui.label(
                                RichText::new(format!("{scale_pct}%"))
                                    .size(11.5)
                                    .color(pal.text_muted),
                            );
                            if scale_pct != 100 {
                                let reset_scale_btn = egui::Button::new(
                                    RichText::new("100%")
                                        .size(11.5)
                                        .color(selected_fg),
                                )
                                .fill(Color32::TRANSPARENT)
                                .stroke(Stroke::NONE)
                                .corner_radius(CornerRadius::same(6));
                                if ui
                                    .add(reset_scale_btn)
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .on_hover_text("Đặt lại thu phóng 100%")
                                    .clicked()
                                {
                                    modal.options.scale_percent = 100;
                                }
                            }
                        });
                    });
                });
                ui.add_space(4.0);
                ui.allocate_ui(Vec2::new(inner_w, 22.0), |ui| {
                    ui.set_width(inner_w);
                    ui.spacing_mut().slider_width = (inner_w - 8.0).max(120.0);
                    let mut slider_val = scale_pct;
                    let slider = egui::Slider::new(&mut slider_val, 25..=200)
                        .step_by(5.0)
                        .show_value(false);
                    if ui.add(slider).changed() {
                        modal.options.scale_percent = slider_val.clamp(25, 200);
                    }
                });

                ui.add_space(12.0);
                let adv_chevron = if modal.show_advanced {
                    lucide::CHEVRON_DOWN
                } else {
                    lucide::CHEVRON_RIGHT
                };
                let adv_summary = format!(
                    "{} · {}",
                    modal.options.alignment.label(),
                    modal.options.quality.label()
                );
                let adv_header_resp = egui::Frame::NONE
                    .fill(pal.bg_input)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(10, 7))
                    .show(ui, |ui| {
                        let box_w = (inner_w - 22.0).max(160.0);
                        ui.allocate_ui(Vec2::new(box_w, 18.0), |ui| {
                            ui.set_width(box_w);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);
                                ui.label(
                                    RichText::new(adv_chevron)
                                        .size(12.5)
                                        .color(pal.text_secondary),
                                );
                                ui.label(
                                    RichText::new("Tùy chọn nâng cao")
                                        .size(12.5)
                                        .strong()
                                        .color(pal.text_primary),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(adv_summary)
                                                    .size(11.5)
                                                    .color(pal.text_muted),
                                            )
                                            .truncate(),
                                        );
                                    },
                                );
                            });
                        });
                    })
                    .response
                    .interact(Sense::click());
                if adv_header_resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    modal.show_advanced = !modal.show_advanced;
                }

                if modal.show_advanced {
                    ui.add_space(6.0);
                    egui::Frame::NONE
                        .fill(pal.bg_elevated)
                        .stroke(Stroke::new(1.0_f32, pal.border))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            let adv_w = (inner_w - 22.0).max(160.0);
                            ui.set_width(adv_w);

                            render_print_section_header(
                                ui,
                                adv_w,
                                "Vị trí trên trang",
                                None,
                                pal,
                            );
                            ui.add_space(6.0);
                            let align_items = [
                                (
                                    crate::image_print::PrintAlignment::Start,
                                    "Đầu",
                                    "Căn về mép trên hoặc mép trái",
                                ),
                                (
                                    crate::image_print::PrintAlignment::Center,
                                    "Giữa",
                                    "Căn giữa cân đối trong khung",
                                ),
                                (
                                    crate::image_print::PrintAlignment::End,
                                    "Cuối",
                                    "Căn về mép dưới hoặc mép phải",
                                ),
                            ];
                            render_print_segmented(
                                ui,
                                adv_w,
                                pal,
                                &align_items,
                                &mut modal.options.alignment,
                                11.5,
                            );

                            ui.add_space(10.0);
                            render_print_section_header(ui, adv_w, "Chất lượng in", None, pal);
                            ui.add_space(6.0);
                            let quality_items = [
                                (
                                    crate::image_print::PrintQuality::Draft,
                                    "Nháp",
                                    "In nhanh tiết kiệm mực (180 DPI)",
                                ),
                                (
                                    crate::image_print::PrintQuality::Standard,
                                    "Tiêu chuẩn",
                                    "Cân bằng tốc độ và độ nét (240 DPI)",
                                ),
                                (
                                    crate::image_print::PrintQuality::High,
                                    "Cao",
                                    "Sắc nét tối đa cho ảnh (300 DPI)",
                                ),
                            ];
                            render_print_segmented(
                                ui,
                                adv_w,
                                pal,
                                &quality_items,
                                &mut modal.options.quality,
                                11.5,
                            );

                            ui.add_space(10.0);
                            ui.allocate_ui(Vec2::new(adv_w, 22.0), |ui| {
                                ui.set_width(adv_w);
                                ui.checkbox(
                                    &mut modal.options.draw_tile_border,
                                    RichText::new("Kẻ viền cắt quanh ảnh")
                                        .size(12.5)
                                        .color(pal.text_primary),
                                );
                            });
                        });
                }

                if let Some(ref err) = modal.error {
                    ui.add_space(12.0);
                    egui::Frame::NONE
                        .fill(pal.soft_tint(pal.danger))
                        .stroke(Stroke::new(1.0_f32, pal.soft_stroke(pal.danger)))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(10, 8))
                        .show(ui, |ui| {
                            ui.set_width((inner_w - 22.0).max(140.0));
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new(err).size(11.5).color(pal.danger_text));
                                if modal.image_bytes.is_none() {
                                    let retry_btn = egui::Button::new(
                                        RichText::new("Thử lại")
                                            .size(11.5)
                                            .color(pal.text_primary),
                                    )
                                    .fill(pal.bg_elevated)
                                    .stroke(Stroke::new(1.0_f32, pal.border))
                                    .corner_radius(CornerRadius::same(6));
                                    if ui
                                        .add(retry_btn)
                                        .on_hover_cursor(CursorIcon::PointingHand)
                                        .clicked()
                                    {
                                        *retry_load = true;
                                    }
                                }
                            });
                        });
                }
            });
        });
}
