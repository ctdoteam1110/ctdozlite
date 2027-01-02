use super::*;

impl ZaloGuiApp {
    pub(in crate::gui) fn render_settings_modal(&mut self, ctx: &egui::Context, pal: &ThemePalette) {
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

        let inner_win_w = (win_w - 2.0).max(260.0);
        let inner_win_h = (win_h - 2.0).max(240.0);
        egui::Window::new("settings_window_modal")
            .order(egui::Order::Foreground)
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size(Vec2::new(win_w, win_h))
            .min_size(Vec2::new(win_w, win_h))
            .max_size(Vec2::new(win_w, win_h))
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
                    .inner_margin(Margin::same(1)),
            )
            .show(ctx, |ui| {
                ui.set_min_size(Vec2::new(inner_win_w, inner_win_h));
                ui.set_max_size(Vec2::new(inner_win_w, inner_win_h));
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
                        .corner_radius(CornerRadius {
                            nw: 11,
                            sw: 11,
                            ne: 0,
                            se: 0,
                        })
                        .inner_margin(Margin::ZERO)
                        .show(ui, |ui| {
                            ui.set_width(sidebar_w);
                            ui.set_height(inner_win_h);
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

                                let nav_scroll_h = (inner_win_h - header_h - footer_h).max(120.0);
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
                        ui.allocate_exact_size(Vec2::new(1.0, inner_win_h), Sense::hover());
                    ui.painter().line_segment(
                        [div_r.center_top(), div_r.center_bottom()],
                        Stroke::new(1.0_f32, pal.border),
                    );

                    let content_w = (inner_win_w - sidebar_w - 1.0).max(200.0);
                    egui::Frame::NONE
                        .fill(Color32::TRANSPARENT)
                        .corner_radius(CornerRadius {
                            nw: 0,
                            sw: 0,
                            ne: 11,
                            se: 11,
                        })
                        .inner_margin(Margin::ZERO)
                        .show(ui, |ui| {
                            {
                                let s = ui.spacing_mut();
                                s.item_spacing = Vec2::new(8.0, 6.0);
                                s.interact_size.y = 30.0;
                                s.button_padding = Vec2::new(10.0, 6.0);
                                s.slider_width = 160.0;
                            }
                            ui.set_min_width(content_w);
                            ui.set_max_width(content_w);
                            ui.set_min_height(inner_win_h);
                            ui.set_max_height(inner_win_h);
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

                                let body_h = (inner_win_h - header_h).max(160.0);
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
}
