use super::*;

impl ZaloGuiApp {
    pub(super) fn render_contacts_page(&mut self, ui: &mut egui::Ui, pal: &ThemePalette) {
        let ctx = &ui.ctx().clone();
        // 1. Left Contacts Menu Sidebar (300px, matching Zalo PC Danh bạ screenshot)
        egui::Panel::left("contacts_left_sidebar")
            .resizable(false)
            .exact_size(300.0)
            .frame(
                egui::Frame::NONE
                    .fill(pal.bg_sidebar)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .inner_margin(Margin::symmetric(12, 14)),
            )
            .show_inside(ui, |ui| {
                // Search bar + Add friend / Create group buttons (matching Chat Sidebar header)
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let sbox_w = (ui.available_width() - 74.0).max(120.0);
                    let (sbox_rect, _) =
                        ui.allocate_exact_size(Vec2::new(sbox_w, 32.0), Sense::hover());
                    let has_q = !self.contacts_search_query.is_empty();
                    ui.painter()
                        .rect_filled(sbox_rect, CornerRadius::same(8), pal.bg_input);
                    ui.painter().rect_stroke(
                        sbox_rect,
                        CornerRadius::same(8),
                        Stroke::new(
                            1.0_f32,
                            if has_q {
                                pal.primary.linear_multiply(0.65)
                            } else {
                                pal.border
                            },
                        ),
                        egui::StrokeKind::Middle,
                    );
                    draw_icon_search(
                        ui.painter(),
                        Pos2::new(sbox_rect.left() + 15.0, sbox_rect.center().y),
                        13.5,
                        if has_q {
                            pal.primary_hover
                        } else {
                            pal.text_muted
                        },
                    );
                    let edit_min_x = sbox_rect.left() + 28.0;
                    let edit_max_x = (sbox_rect.right() - 8.0).max(edit_min_x + 24.0);
                    let edit_rect = Rect::from_min_max(
                        Pos2::new(edit_min_x, sbox_rect.top() + 4.0),
                        Pos2::new(edit_max_x, sbox_rect.bottom() - 4.0),
                    );
                    let mut edit_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(edit_rect)
                            .layout(Layout::left_to_right(Align::Center)),
                    );
                    edit_ui.set_clip_rect(edit_rect.intersect(ui.clip_rect()));
                    edit_ui.add(
                        egui::TextEdit::singleline(&mut self.contacts_search_query)
                            .id(Id::new("contacts_sidebar_search"))
                            .frame(egui::Frame::NONE)
                            .clip_text(true)
                            .hint_text("Tìm kiếm")
                            .desired_width(edit_rect.width()),
                    );

                    let (add_r, add_resp) =
                        ui.allocate_exact_size(Vec2::new(31.0, 32.0), Sense::click());
                    if add_resp.hovered() {
                        ui.painter()
                            .rect_filled(add_r, CornerRadius::same(7), pal.bg_hover);
                    }
                    draw_icon_user_plus(
                        ui.painter(),
                        add_r.center(),
                        16.5,
                        if add_resp.hovered() {
                            pal.primary_hover
                        } else {
                            pal.text_secondary
                        },
                    );
                    if add_resp
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .on_hover_text("Thêm bạn qua số điện thoại")
                        .clicked()
                    {
                        self.phone_modal_open = true;
                    }

                    let (grp_r, grp_resp) =
                        ui.allocate_exact_size(Vec2::new(31.0, 32.0), Sense::click());
                    if grp_resp.hovered() {
                        ui.painter()
                            .rect_filled(grp_r, CornerRadius::same(7), pal.bg_hover);
                    }
                    draw_icon_contacts(
                        ui.painter(),
                        grp_r.center(),
                        16.5,
                        if grp_resp.hovered() {
                            pal.primary_hover
                        } else {
                            pal.text_secondary
                        },
                    );
                    if grp_resp
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .on_hover_text("Danh sách nhóm và cộng đồng")
                        .clicked()
                    {
                        self.contacts_sub_tab = ContactsSubTab::Groups;
                    }
                });

                ui.add_space(12.0);

                let (active_row_bg, active_row_border, active_icon_fg, active_label_fg) =
                    pal.contacts_active_nav_colors();

                for (tab, icon, label) in [
                    (ContactsSubTab::Friends, lucide::USER, "Danh sách bạn bè"),
                    (
                        ContactsSubTab::Groups,
                        lucide::USERS,
                        "Danh sách nhóm và cộng đồng",
                    ),
                    (
                        ContactsSubTab::FriendRequests,
                        lucide::USER_PLUS,
                        "Lời mời kết bạn",
                    ),
                    (
                        ContactsSubTab::GroupInvites,
                        lucide::USERS,
                        "Lời mời vào nhóm và cộng đồng",
                    ),
                ] {
                    let active = self.contacts_sub_tab == tab;
                    let (row_r, row_resp) = ui
                        .allocate_exact_size(Vec2::new(ui.available_width(), 44.0), Sense::click());
                    if active {
                        ui.painter()
                            .rect_filled(row_r, CornerRadius::same(8), active_row_bg);
                        ui.painter().rect_stroke(
                            row_r,
                            CornerRadius::same(8),
                            Stroke::new(1.0_f32, active_row_border),
                            egui::StrokeKind::Middle,
                        );
                        let pill_rect = Rect::from_min_size(
                            Pos2::new(row_r.left() + 3.0, row_r.center().y - 10.0),
                            Vec2::new(3.0, 20.0),
                        );
                        ui.painter()
                            .rect_filled(pill_rect, CornerRadius::same(2), pal.primary);
                    } else if row_resp.hovered() {
                        ui.painter()
                            .rect_filled(row_r, CornerRadius::same(8), pal.bg_hover);
                    }
                    draw_lucide_icon(
                        ui.painter(),
                        Pos2::new(row_r.left() + 20.0, row_r.center().y),
                        icon,
                        17.0,
                        if active {
                            active_icon_fg
                        } else {
                            pal.text_secondary
                        },
                    );
                    ui.painter().text(
                        Pos2::new(row_r.left() + 44.0, row_r.center().y),
                        egui::Align2::LEFT_CENTER,
                        label,
                        if active {
                            FontId::new(13.5, font_family_semibold())
                        } else {
                            FontId::proportional(13.5)
                        },
                        if active {
                            active_label_fg
                        } else {
                            pal.text_primary
                        },
                    );
                    if row_resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        self.contacts_sub_tab = tab;
                    }
                    ui.add_space(4.0);
                }
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(pal.bg_chat_canvas))
            .show_inside(ui, |ui| {
                let (header_icon, header_title) = match self.contacts_sub_tab {
                    ContactsSubTab::Friends => (lucide::USER, "Danh sách bạn bè"),
                    ContactsSubTab::Groups => (lucide::USERS, "Danh sách nhóm và cộng đồng"),
                    ContactsSubTab::FriendRequests => (lucide::USER_PLUS, "Lời mời kết bạn"),
                    ContactsSubTab::GroupInvites => {
                        (lucide::USERS, "Lời mời vào nhóm và cộng đồng")
                    }
                };

                // Full-width Top Header Bar (stretches 100% across CentralPanel)
                let (hdr_rect, _) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 56.0), Sense::hover());
                ui.painter()
                    .rect_filled(hdr_rect, CornerRadius::ZERO, pal.bg_sidebar);
                ui.painter().line_segment(
                    [hdr_rect.left_bottom(), hdr_rect.right_bottom()],
                    Stroke::new(1.0_f32, pal.border),
                );
                draw_lucide_icon(
                    ui.painter(),
                    Pos2::new(hdr_rect.left() + 30.0, hdr_rect.center().y),
                    header_icon,
                    18.5,
                    pal.text_primary,
                );
                ui.painter().text(
                    Pos2::new(hdr_rect.left() + 54.0, hdr_rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    header_title,
                    FontId::proportional(15.5),
                    pal.text_primary,
                );

                let q_low = self.contacts_search_query.trim().to_lowercase();
                let q_fold = fold_vn_search(&q_low);
                let mut open_thread_id: Option<(String, bool)> = None;

                egui::ScrollArea::vertical()
                    .id_salt(("contacts_main_scroll", self.contacts_sub_tab as u8))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        egui::Frame::NONE
                            .inner_margin(Margin::symmetric(24, 18))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                match self.contacts_sub_tab {
                                    ContactsSubTab::Friends | ContactsSubTab::Groups => {
                                        let want_group =
                                            self.contacts_sub_tab == ContactsSubTab::Groups;
                                        let sort_state_id =
                                            Id::new(("contacts_sort_desc", want_group));
                                        let filter_state_id =
                                            Id::new(("contacts_label_filter", want_group));
                                        let mut sort_desc: bool = ui
                                            .ctx()
                                            .data(|d| d.get_temp::<bool>(sort_state_id))
                                            .unwrap_or(false);
                                        let mut label_filter: String = ui
                                            .ctx()
                                            .data(|d| d.get_temp::<String>(filter_state_id))
                                            .unwrap_or_default();

                                        let mut available_labels: Vec<String> = self
                                            .settings
                                            .custom_labels
                                            .iter()
                                            .map(|l| l.name.clone())
                                            .chain(self.settings.thread_labels.values().cloned())
                                            .collect();
                                        available_labels.sort();
                                        available_labels.dedup();

                                        let mut items: Vec<(String, String, Option<String>, bool)> =
                                            self.threads
                                                .iter()
                                                .filter(|t| {
                                                    let matches_tab = if want_group {
                                                        t.is_group
                                                    } else {
                                                        crate::chat::is_contacts_friend_thread(
                                                            t,
                                                            &self.friend_ids,
                                                            &self.send2me_id,
                                                            &self.user_uin,
                                                        )
                                                    };
                                                    let matches_filter = match label_filter.as_str() {
                                                        "" => true,
                                                        "__pinned__" => self
                                                            .settings
                                                            .pinned_threads
                                                            .iter()
                                                            .any(|p| p == &t.id),
                                                        "__unlabeled__" => !self
                                                            .settings
                                                            .thread_labels
                                                            .contains_key(&t.id),
                                                        lbl => self
                                                            .settings
                                                            .thread_labels
                                                            .get(&t.id)
                                                            .is_some_and(|v| v == lbl),
                                                    };
                                                    matches_tab
                                                        && matches_filter
                                                        && matches_vn_query(
                                                            &t.name, &q_low, &q_fold,
                                                        )
                                                })
                                                .map(|t| {
                                                    (
                                                        t.id.clone(),
                                                        t.name.clone(),
                                                        t.avatar.clone(),
                                                        t.is_group,
                                                    )
                                                })
                                                .collect();
                                        items.sort_by(|a, b| {
                                            let ord =
                                                fold_vn_search(&a.1).cmp(&fold_vn_search(&b.1));
                                            if sort_desc { ord.reverse() } else { ord }
                                        });

                                        ui.label(
                                            RichText::new(if want_group {
                                                format!("Nhóm và cộng đồng ({})", items.len())
                                            } else {
                                                format!("Bạn bè ({})", items.len())
                                            })
                                            .size(13.5)
                                            .color(pal.text_primary)
                                            .strong(),
                                        );
                                        ui.add_space(10.0);

                                        egui::Frame::NONE
                                            .fill(pal.bg_sidebar)
                                            .stroke(Stroke::new(1.0_f32, pal.border))
                                            .corner_radius(CornerRadius::same(10))
                                            .inner_margin(Margin::symmetric(20, 16))
                                            .show(ui, |ui| {
                                                ui.set_width(ui.available_width());
                                                // Filter Toolbar Row (`🔍 Tìm bạn...` | `Tên (A-Z) ▾` | `Tất cả ▾`)
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = 10.0;
                                                    let fb_w = 270.0_f32;
                                                    let (fb_rect, _) = ui.allocate_exact_size(
                                                        Vec2::new(fb_w, 34.0),
                                                        Sense::hover(),
                                                    );
                                                    ui.painter().rect_filled(
                                                        fb_rect,
                                                        CornerRadius::same(8),
                                                        pal.bg_input,
                                                    );
                                                    ui.painter().rect_stroke(
                                                        fb_rect,
                                                        CornerRadius::same(8),
                                                        Stroke::new(1.0_f32, pal.border),
                                                        egui::StrokeKind::Middle,
                                                    );
                                                    draw_icon_search(
                                                        ui.painter(),
                                                        Pos2::new(
                                                            fb_rect.left() + 15.0,
                                                            fb_rect.center().y,
                                                        ),
                                                        13.5,
                                                        pal.text_muted,
                                                    );
                                                    let fb_min_x = fb_rect.left() + 29.0;
                                                    let fb_max_x = (fb_rect.right() - 8.0).max(fb_min_x + 24.0);
                                                    let fb_edit = Rect::from_min_max(
                                                        Pos2::new(
                                                            fb_min_x,
                                                            fb_rect.top() + 5.0,
                                                        ),
                                                        Pos2::new(
                                                            fb_max_x,
                                                            fb_rect.bottom() - 5.0,
                                                        ),
                                                    );
                                                    let mut fb_ui = ui.new_child(
                                                        egui::UiBuilder::new()
                                                            .max_rect(fb_edit)
                                                            .layout(Layout::left_to_right(Align::Center)),
                                                    );
                                                    fb_ui.set_clip_rect(fb_edit.intersect(ui.clip_rect()));
                                                    fb_ui.add(
                                                        egui::TextEdit::singleline(
                                                            &mut self.contacts_search_query,
                                                        )
                                                        .id(Id::new("contacts_main_filter_input"))
                                                        .frame(egui::Frame::NONE)
                                                        .clip_text(true)
                                                        .hint_text(if want_group {
                                                            "Tìm nhóm..."
                                                        } else {
                                                            "Tìm bạn..."
                                                        })
                                                        .desired_width(fb_edit.width()),
                                                    );

                                                    let sort_label = if sort_desc {
                                                        format!("Tên (Z-A)  {}", lucide::CHEVRON_DOWN)
                                                    } else {
                                                        format!("Tên (A-Z)  {}", lucide::CHEVRON_DOWN)
                                                    };
                                                    let sort_resp = ui
                                                        .add(
                                                            egui::Button::new(
                                                                RichText::new(sort_label)
                                                                    .size(12.2)
                                                                    .color(pal.text_primary),
                                                            )
                                                            .fill(pal.bg_input)
                                                            .stroke(Stroke::new(1.0_f32, pal.border))
                                                            .corner_radius(CornerRadius::same(8))
                                                            .min_size(Vec2::new(126.0, 34.0)),
                                                        )
                                                        .on_hover_cursor(CursorIcon::PointingHand);
                                                    egui::Popup::from_toggle_button_response(&sort_resp)
                                                        .id(Id::new(("contacts_sort_popup", want_group)))
                                                        .close_behavior(
                                                            egui::PopupCloseBehavior::CloseOnClick,
                                                        )
                                                        .show(|ui| {
                                                            ui.set_min_width(148.0);
                                                            for (desc_opt, text) in [
                                                                (false, "Tên (A-Z)"),
                                                                (true, "Tên (Z-A)"),
                                                            ] {
                                                                let selected = sort_desc == desc_opt;
                                                                let lbl = if selected {
                                                                    format!("{}  {text}", lucide::CHECK)
                                                                } else {
                                                                    text.to_string()
                                                                };
                                                                if ui
                                                                    .selectable_label(
                                                                        selected,
                                                                        RichText::new(lbl).size(12.2),
                                                                    )
                                                                    .on_hover_cursor(
                                                                        CursorIcon::PointingHand,
                                                                    )
                                                                    .clicked()
                                                                {
                                                                    sort_desc = desc_opt;
                                                                    ui.ctx().data_mut(|d| {
                                                                        d.insert_temp(
                                                                            sort_state_id,
                                                                            sort_desc,
                                                                        );
                                                                    });
                                                                }
                                                            }
                                                        });

                                                    let filter_disp = match label_filter.as_str() {
                                                        "" => "Tất cả".to_string(),
                                                        "__pinned__" => "Đã ghim".to_string(),
                                                        "__unlabeled__" => {
                                                            "Chưa phân loại".to_string()
                                                        }
                                                        other => truncate_chars(other, 14).into_owned(),
                                                    };
                                                    let filter_btn_txt = format!(
                                                        "{}  {}  {}",
                                                        lucide::SLIDERS,
                                                        filter_disp,
                                                        lucide::CHEVRON_DOWN
                                                    );
                                                    let filter_resp = ui
                                                        .add(
                                                            egui::Button::new(
                                                                RichText::new(filter_btn_txt)
                                                                    .size(12.2)
                                                                    .color(pal.text_primary),
                                                            )
                                                            .fill(pal.bg_input)
                                                            .stroke(Stroke::new(1.0_f32, pal.border))
                                                            .corner_radius(CornerRadius::same(8))
                                                            .min_size(Vec2::new(126.0, 34.0)),
                                                        )
                                                        .on_hover_cursor(CursorIcon::PointingHand);
                                                    egui::Popup::from_toggle_button_response(
                                                        &filter_resp,
                                                    )
                                                    .id(Id::new((
                                                        "contacts_filter_popup",
                                                        want_group,
                                                    )))
                                                    .close_behavior(
                                                        egui::PopupCloseBehavior::CloseOnClick,
                                                    )
                                                    .show(|ui| {
                                                        ui.set_min_width(168.0);
                                                        let mut opts: Vec<(String, String)> = vec![
                                                            (String::new(), "Tất cả".to_string()),
                                                            (
                                                                "__pinned__".to_string(),
                                                                "Đã ghim".to_string(),
                                                            ),
                                                            (
                                                                "__unlabeled__".to_string(),
                                                                "Chưa phân loại".to_string(),
                                                            ),
                                                        ];
                                                        for lbl in &available_labels {
                                                            opts.push((lbl.clone(), lbl.clone()));
                                                        }
                                                        for (key, disp) in opts {
                                                            let selected = label_filter == key;
                                                            let row_lbl = if selected {
                                                                format!("{}  {disp}", lucide::CHECK)
                                                            } else {
                                                                disp
                                                            };
                                                            if ui
                                                                .selectable_label(
                                                                    selected,
                                                                    RichText::new(row_lbl)
                                                                        .size(12.2),
                                                                )
                                                                .on_hover_cursor(
                                                                    CursorIcon::PointingHand,
                                                                )
                                                                .clicked()
                                                            {
                                                                label_filter = key;
                                                                ui.ctx().data_mut(|d| {
                                                                    d.insert_temp(
                                                                        filter_state_id,
                                                                        label_filter.clone(),
                                                                    );
                                                                });
                                                            }
                                                        }
                                                    });
                                                });

                                                ui.add_space(10.0);

                                                let mut current_letter = String::new();
                                                let mut pin_toggle_tid: Option<String> = None;
                                                let mut copy_name_text: Option<String> = None;
                                                for (tid, tname, tava, is_grp) in items {
                                                    let first_ch = tname
                                                        .trim()
                                                        .chars()
                                                        .next()
                                                        .unwrap_or('#')
                                                        .to_uppercase()
                                                        .to_string();
                                                    if !want_group && first_ch != current_letter {
                                                        current_letter = first_ch.clone();
                                                        ui.add_space(10.0);
                                                        ui.label(
                                                            RichText::new(&current_letter)
                                                                .size(13.2)
                                                                .color(pal.text_secondary)
                                                                .strong(),
                                                        );
                                                        ui.add_space(4.0);
                                                    }

                                                    let row_w = ui.available_width();
                                                    let (r, _) = ui.allocate_exact_size(
                                                        Vec2::new(row_w, 60.0),
                                                        Sense::hover(),
                                                    );
                                                    let more_popup_id = Id::new((
                                                        "contact_row_more_popup",
                                                        want_group,
                                                        &tid,
                                                    ));
                                                    let more_open = egui::Popup::is_id_open(
                                                        ui.ctx(),
                                                        more_popup_id,
                                                    );
                                                    if !more_open && !ui.is_rect_visible(r) {
                                                        continue;
                                                    }
                                                    let more_rect = Rect::from_center_size(
                                                        Pos2::new(r.right() - 22.0, r.center().y),
                                                        Vec2::new(32.0, 32.0),
                                                    );
                                                    let row_click_rect = Rect::from_min_max(
                                                        r.min,
                                                        Pos2::new(
                                                            (more_rect.left() - 6.0)
                                                                .max(r.left() + 1.0),
                                                            r.max.y,
                                                        ),
                                                    );
                                                    let row_resp = ui.interact(
                                                        row_click_rect,
                                                        ui.id().with(("contact_row_open", &tid)),
                                                        Sense::click(),
                                                    );
                                                    let more_resp = ui
                                                        .interact(
                                                            more_rect,
                                                            ui.id()
                                                                .with(("contact_row_more", &tid)),
                                                            Sense::click(),
                                                        )
                                                        .on_hover_cursor(CursorIcon::PointingHand)
                                                        .on_hover_text("Tùy chọn");
                                                    if row_resp.hovered()
                                                        || more_resp.hovered()
                                                        || more_open
                                                    {
                                                        ui.painter().rect_filled(
                                                            r,
                                                            CornerRadius::same(8),
                                                            pal.bg_hover,
                                                        );
                                                    }
                                                    paint_user_avatar(
                                                        ui.painter(),
                                                        Pos2::new(r.left() + 26.0, r.center().y),
                                                        21.0,
                                                        &tname,
                                                        is_grp,
                                                        tava.as_deref(),
                                                        &self.sticker_textures,
                                                        &mut self.loading_stickers,
                                                    );
                                                    ui.painter().text(
                                                        Pos2::new(r.left() + 60.0, r.center().y),
                                                        egui::Align2::LEFT_CENTER,
                                                        &tname,
                                                        FontId::proportional(14.2),
                                                        pal.text_primary,
                                                    );
                                                    if more_resp.hovered() || more_open {
                                                        ui.painter().rect_filled(
                                                            more_rect,
                                                            CornerRadius::same(6),
                                                            pal.bg_input,
                                                        );
                                                    }
                                                    ui.painter().text(
                                                        more_rect.center(),
                                                        egui::Align2::CENTER_CENTER,
                                                        "•••",
                                                        FontId::proportional(13.0),
                                                        if more_resp.hovered() || more_open {
                                                            pal.text_primary
                                                        } else {
                                                            pal.text_muted
                                                        },
                                                    );
                                                    ui.painter().line_segment(
                                                        [
                                                            Pos2::new(r.left() + 60.0, r.bottom()),
                                                            Pos2::new(r.right() - 8.0, r.bottom()),
                                                        ],
                                                        Stroke::new(
                                                            1.0_f32,
                                                            pal.border.linear_multiply(0.45),
                                                        ),
                                                    );
                                                    let is_pinned = self
                                                        .settings
                                                        .pinned_threads
                                                        .iter()
                                                        .any(|p| p == &tid);
                                                    egui::Popup::from_toggle_button_response(
                                                        &more_resp,
                                                    )
                                                    .id(more_popup_id)
                                                    .close_behavior(
                                                        egui::PopupCloseBehavior::CloseOnClick,
                                                    )
                                                    .show(|ui| {
                                                        ui.set_min_width(168.0);
                                                        if ui
                                                            .selectable_label(
                                                                false,
                                                                RichText::new("Nhắn tin")
                                                                    .size(12.2),
                                                            )
                                                            .on_hover_cursor(
                                                                CursorIcon::PointingHand,
                                                            )
                                                            .clicked()
                                                        {
                                                            open_thread_id =
                                                                Some((tid.clone(), is_grp));
                                                        }
                                                        let pin_txt = if is_pinned {
                                                            "Bỏ ghim hội thoại"
                                                        } else {
                                                            "Ghim hội thoại"
                                                        };
                                                        if ui
                                                            .selectable_label(
                                                                false,
                                                                RichText::new(pin_txt).size(12.2),
                                                            )
                                                            .on_hover_cursor(
                                                                CursorIcon::PointingHand,
                                                            )
                                                            .clicked()
                                                        {
                                                            pin_toggle_tid = Some(tid.clone());
                                                        }
                                                        if ui
                                                            .selectable_label(
                                                                false,
                                                                RichText::new("Sao chép tên")
                                                                    .size(12.2),
                                                            )
                                                            .on_hover_cursor(
                                                                CursorIcon::PointingHand,
                                                            )
                                                            .clicked()
                                                        {
                                                            copy_name_text = Some(tname.clone());
                                                        }
                                                    });
                                                    if row_resp
                                                        .on_hover_cursor(CursorIcon::PointingHand)
                                                        .on_hover_text("Bấm để mở cuộc trò chuyện")
                                                        .clicked()
                                                    {
                                                        open_thread_id = Some((tid, is_grp));
                                                    }
                                                }
                                                if let Some(pin_tid) = pin_toggle_tid {
                                                    if let Some(pos) = self
                                                        .settings
                                                        .pinned_threads
                                                        .iter()
                                                        .position(|p| p == &pin_tid)
                                                    {
                                                        self.settings.pinned_threads.remove(pos);
                                                        self.show_toast("Đã bỏ ghim hội thoại");
                                                    } else {
                                                        self.settings.pinned_threads.push(pin_tid);
                                                        self.show_toast("Đã ghim hội thoại");
                                                    }
                                                    self.thread_list_cache = None;
                                                    self.settings.save();
                                                }
                                                if let Some(name_txt) = copy_name_text {
                                                    ui.ctx().copy_text(name_txt);
                                                    self.show_toast("Đã sao chép tên");
                                                }
                                            });
                                    }
                                    ContactsSubTab::FriendRequests
                                    | ContactsSubTab::GroupInvites => {
                                        ui.vertical_centered(|ui| {
                                            ui.add_space(60.0);
                                            ui.label(
                                                RichText::new(
                                                    "Chưa có lời mời mới nào đang chờ xử lý.",
                                                )
                                                .size(14.0)
                                                .color(pal.text_muted),
                                            );
                                            ui.add_space(10.0);
                                            if ui
                                                .button(
                                                    RichText::new(format!(
                                                        "{} Tìm bạn qua số điện thoại",
                                                        lucide::SEARCH
                                                    ))
                                                    .size(12.5),
                                                )
                                                .clicked()
                                            {
                                                self.phone_modal_open = true;
                                            }
                                        });
                                    }
                                }
                            });
                    });

                if let Some((tid, is_grp)) = open_thread_id {
                    if let Some(idx) = self.threads.iter().position(|t| t.id == tid) {
                        let have = self.threads[idx].messages.len();
                        self.switch_thread_with_draft(idx);
                        self.contacts_view_open = false;
                        self.thread_filter = ThreadFilter::All;
                        if is_grp {
                            if let Some(tx) = WORKER_TX.get() {
                                let _ = tx.send(WorkerCmd::LoadGroupHistory {
                                    group_id: tid,
                                    is_group: true,
                                    have,
                                    user_initiated: false,
                                });
                            }
                        }
                    }
                }
            });
    }

    pub(super) fn trigger_feed_timeline_load(&mut self) {
        if self.feed_loading_timeline {
            return;
        }
        self.feed_loading_timeline = true;
        let (friend_uids, shared_media_by_uid) =
            collect_friend_shared_media_from_threads(&self.threads, &self.user_uin);
        if let Some(tx) = WORKER_TX.get() {
            let _ = tx.send(WorkerCmd::FetchTimelineFeed {
                friend_uids,
                shared_media_by_uid,
            });
        }
    }

    pub(super) fn render_feed_page(&mut self, ui: &mut egui::Ui, pal: &ThemePalette) {
        let ctx = &ui.ctx().clone();
        egui::Panel::left("feed_friends_sidebar")
            .resizable(false)
            .exact_size(292.0)
            .frame(
                egui::Frame::NONE
                    .fill(pal.bg_sidebar)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .inner_margin(Margin::symmetric(14, 14)),
            )
            .show_inside(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Tường nhà")
                            .size(17.5)
                            .color(pal.text_primary)
                            .strong(),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let refresh_btn = egui::Button::new(
                            RichText::new(format!("{} Làm mới", lucide::REFRESH))
                                .size(12.0)
                                .color(pal.text_primary),
                        )
                        .fill(pal.bg_elevated)
                        .stroke(Stroke::new(1.0_f32, pal.border))
                        .corner_radius(CornerRadius::same(8))
                        .min_size(Vec2::new(82.0, 28.0));
                        if ui
                            .add_enabled(!self.feed_loading_timeline, refresh_btn)
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            self.trigger_feed_timeline_load();
                        }
                    });
                });
                ui.add_space(10.0);

                // Search bar (matching Chat / Contacts sidebar search box)
                let has_q = !self.feed_search_query.is_empty();
                let (sbox_rect, _) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), Sense::hover());
                ui.painter()
                    .rect_filled(sbox_rect, CornerRadius::same(8), pal.bg_input);
                ui.painter().rect_stroke(
                    sbox_rect,
                    CornerRadius::same(8),
                    Stroke::new(
                        1.0_f32,
                        if has_q {
                            pal.primary.linear_multiply(0.65)
                        } else {
                            pal.border
                        },
                    ),
                    egui::StrokeKind::Middle,
                );
                draw_icon_search(
                    ui.painter(),
                    Pos2::new(sbox_rect.left() + 15.0, sbox_rect.center().y),
                    13.0,
                    if has_q {
                        pal.primary_hover
                    } else {
                        pal.text_muted
                    },
                );
                let edit_min_x = sbox_rect.left() + 31.0;
                let edit_max_x = (sbox_rect.right() - 8.0).max(edit_min_x + 24.0);
                let edit_rect = Rect::from_min_max(
                    Pos2::new(edit_min_x, sbox_rect.top() + 4.0),
                    Pos2::new(edit_max_x, sbox_rect.bottom() - 4.0),
                );
                let mut edit_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(edit_rect)
                        .layout(Layout::left_to_right(Align::Center)),
                );
                edit_ui.set_clip_rect(edit_rect.intersect(ui.clip_rect()));
                edit_ui.add(
                    egui::TextEdit::singleline(&mut self.feed_search_query)
                        .id(Id::new("feed_sidebar_search"))
                        .frame(egui::Frame::NONE)
                        .clip_text(true)
                        .hint_text("Tìm kiếm bạn bè trên Nhật ký…")
                        .desired_width(edit_rect.width()),
                );
                ui.add_space(10.0);

                let all_selected = self.feed_target_uid.is_empty();
                let all_btn = egui::Button::new(
                    RichText::new(format!("{}  Nhật ký tất cả mọi người", lucide::GLOBE))
                        .size(12.8)
                        .color(if all_selected {
                            Color32::WHITE
                        } else {
                            pal.text_primary
                        })
                        .strong(),
                )
                .fill(if all_selected {
                    pal.primary
                } else {
                    pal.bg_elevated
                })
                .stroke(if all_selected {
                    Stroke::NONE
                } else {
                    Stroke::new(1.0_f32, pal.border)
                })
                .corner_radius(CornerRadius::same(8))
                .min_size(Vec2::new(ui.available_width(), 34.0));
                if ui
                    .add(all_btn)
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .clicked()
                {
                    self.feed_target_uid.clear();
                    self.feed_profile = None;
                }

                ui.add_space(10.0);
                ui.separator();
                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!(
                        "BẠN BÈ TRÊN TƯỜNG NHÀ ({})",
                        self.feed_friend_profiles.len()
                    ))
                    .size(11.0)
                    .color(pal.text_muted)
                    .strong(),
                );
                ui.add_space(6.0);

                let q_low = self.feed_search_query.trim().to_lowercase();
                let q_fold = fold_vn_search(&q_low);
                let profiles_snap = self.feed_friend_profiles.clone();
                egui::ScrollArea::vertical()
                    .id_salt("feed_friends_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 3.0;
                        for prof in &profiles_snap {
                            let (resolved_name, resolved_ava) = resolve_feed_author_identity(
                                &prof.uid,
                                &prof.display_name,
                                &prof.zalo_name,
                                &prof.avatar_url,
                                &self.user_uin,
                                &self.user_name,
                                self.user_avatar.as_deref(),
                                &profiles_snap,
                                &self.threads,
                                &self.group_members_map,
                            );
                            if !matches_vn_query(&resolved_name, &q_low, &q_fold)
                                && !matches_vn_query(&prof.status, &q_low, &q_fold)
                            {
                                continue;
                            }
                            let is_sel = self.feed_target_uid == prof.uid;
                            let (row_rect, row_resp) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 52.0),
                                Sense::click(),
                            );
                            let (active_bg, active_border, _, active_label_fg) =
                                pal.contacts_active_nav_colors();
                            if is_sel {
                                ui.painter()
                                    .rect_filled(row_rect, CornerRadius::same(8), active_bg);
                                ui.painter().rect_stroke(
                                    row_rect,
                                    CornerRadius::same(8),
                                    Stroke::new(1.0_f32, active_border),
                                    egui::StrokeKind::Middle,
                                );
                                let pill_rect = Rect::from_min_size(
                                    Pos2::new(row_rect.left() + 3.0, row_rect.center().y - 10.0),
                                    Vec2::new(3.0, 20.0),
                                );
                                ui.painter().rect_filled(
                                    pill_rect,
                                    CornerRadius::same(2),
                                    pal.primary,
                                );
                            } else if row_resp.hovered() {
                                ui.painter().rect_filled(
                                    row_rect,
                                    CornerRadius::same(8),
                                    pal.bg_hover,
                                );
                            }
                            let av_c = Pos2::new(row_rect.left() + 26.0, row_rect.center().y);
                            paint_user_avatar(
                                ui.painter(),
                                av_c,
                                18.0,
                                &resolved_name,
                                false,
                                (!resolved_ava.is_empty()).then_some(resolved_ava.as_str()),
                                &self.sticker_textures,
                                &mut self.loading_stickers,
                            );
                            ui.painter().text(
                                Pos2::new(row_rect.left() + 52.0, row_rect.top() + 17.0),
                                egui::Align2::LEFT_CENTER,
                                truncate_chars(&resolved_name, 22),
                                FontId::proportional(13.2),
                                if is_sel {
                                    active_label_fg
                                } else {
                                    pal.text_primary
                                },
                            );
                            let sub_raw = prof.status.replace('\n', " ");
                            let sub_trim = sub_raw.trim();
                            let sub_line = if !sub_trim.is_empty() {
                                truncate_chars(sub_trim, 24).into_owned()
                            } else if !prof.sdob.is_empty() {
                                format!("Sinh nhật: {}", prof.sdob)
                            } else {
                                "Xem tường cá nhân".to_string()
                            };
                            ui.painter().text(
                                Pos2::new(row_rect.left() + 52.0, row_rect.top() + 36.0),
                                egui::Align2::LEFT_CENTER,
                                sub_line,
                                FontId::proportional(11.3),
                                pal.text_secondary,
                            );
                            if row_resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                self.feed_target_uid = prof.uid.clone();
                                let mut resolved_prof = prof.clone();
                                resolved_prof.display_name = resolved_name;
                                resolved_prof.avatar_url = resolved_ava;
                                self.feed_profile = Some(resolved_prof);
                            }
                        }
                    });
            });

        // Main Central Panel — Social Timeline Stream
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(pal.bg_chat_canvas))
            .show_inside(ui, |ui| {
                let (hdr_rect, _) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 54.0), Sense::hover());
                ui.painter()
                    .rect_filled(hdr_rect, CornerRadius::ZERO, pal.bg_sidebar);
                ui.painter().line_segment(
                    [
                        Pos2::new(hdr_rect.left(), hdr_rect.bottom()),
                        Pos2::new(hdr_rect.right(), hdr_rect.bottom()),
                    ],
                    Stroke::new(1.0_f32, pal.border),
                );
                let tab_inner = Rect::from_min_max(
                    Pos2::new(hdr_rect.left() + 24.0, hdr_rect.top() + 10.0),
                    Pos2::new(hdr_rect.right() - 24.0, hdr_rect.bottom() - 10.0),
                );
                ui.scope_builder(egui::UiBuilder::new().max_rect(tab_inner), |ui| {
                    ui.horizontal_centered(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        for (tab, icon, title) in [
                            (FeedModalTab::Profile, lucide::GLOBE, "Nhật Ký"),
                            (FeedModalTab::Avatars, lucide::IMAGE, "Kho Ảnh Cá Nhân"),
                            (
                                FeedModalTab::Packet50001,
                                lucide::FILE_TEXT,
                                "Giao thức Feed (Cmd 50001)",
                            ),
                        ] {
                            let active = self.feed_modal_tab == tab;
                            let btn = egui::Button::new(
                                RichText::new(format!("{icon}  {title}"))
                                    .size(13.2)
                                    .color(if active {
                                        Color32::WHITE
                                    } else {
                                        pal.text_secondary
                                    })
                                    .strong(),
                            )
                            .fill(if active { pal.primary } else { pal.bg_elevated })
                            .stroke(if active {
                                Stroke::NONE
                            } else {
                                Stroke::new(1.0_f32, pal.border)
                            })
                            .corner_radius(CornerRadius::same(8))
                            .min_size(Vec2::new(145.0, 34.0));
                            if ui
                                .add(btn)
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                self.feed_modal_tab = tab;
                                if tab == FeedModalTab::Avatars
                                    && self.feed_avatars.is_empty()
                                    && !self.feed_loading_avatars
                                {
                                    self.feed_loading_avatars = true;
                                    if let Some(tx) = WORKER_TX.get() {
                                        let _ = tx.send(WorkerCmd::FetchMySocialAvatars {
                                            page: 1,
                                            count: 20,
                                        });
                                    }
                                }
                            }
                        }
                    });
                });

                egui::ScrollArea::vertical()
                    .id_salt("main_social_feed_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let avail = ui.available_width();
                        let feed_col_w = if avail.is_finite() {
                            (avail - 48.0).clamp(420.0, 680.0)
                        } else {
                            520.0
                        };
                        let side_pad = ((avail - feed_col_w) * 0.5).max(16.0);
                        ui.add_space(18.0);
                        ui.horizontal(|ui| {
                            ui.add_space(side_pad);
                            ui.vertical(|ui| {
                                ui.set_width(feed_col_w);
                                match self.feed_modal_tab {
                                    FeedModalTab::Profile => {
                                        self.render_feed_timeline_column(ui, pal, feed_col_w);
                                    }
                                    FeedModalTab::Avatars => {
                                        self.render_feed_avatars_column(ui, pal, feed_col_w);
                                    }
                                    FeedModalTab::Packet50001 => {
                                        self.render_feed_packet_column(ui, pal, feed_col_w);
                                    }
                                }
                                ui.add_space(32.0);
                            });
                        });
                    });
            });
    }

    fn render_feed_timeline_column(&mut self, ui: &mut egui::Ui, pal: &ThemePalette, col_w: f32) {
        // 1. Selected Friend Header Banner (if filtering by a specific friend)
        if let Some(prof) = self.feed_profile.clone() {
            let (prof_name, prof_ava) = resolve_feed_author_identity(
                &prof.uid,
                &prof.display_name,
                &prof.zalo_name,
                &prof.avatar_url,
                &self.user_uin,
                &self.user_name,
                self.user_avatar.as_deref(),
                &self.feed_friend_profiles,
                &self.threads,
                &self.group_members_map,
            );
            egui::Frame::NONE
                .fill(pal.bg_elevated)
                .stroke(Stroke::new(1.0_f32, pal.border))
                .corner_radius(CornerRadius::same(14))
                .inner_margin(Margin::same(18))
                .show(ui, |ui| {
                    ui.set_width(col_w - 36.0);
                    if !prof.cover_url.is_empty() && !prof.cover_url.ends_with("/default") {
                        let ckey = format!("cov_{}", crate::crypto::md5_hex(&prof.cover_url));
                        if !self.sticker_textures.contains_key(&ckey)
                            && self.loading_stickers.insert(ckey.clone())
                        {
                            if let Some(tx) = WORKER_TX.get() {
                                let _ = tx.send(WorkerCmd::FetchStickerImage {
                                    key: ckey.clone(),
                                    url: prof.cover_url.clone(),
                                    force_retry: false,
                                    account_epoch: crate::account_manager::account_epoch(),
                                });
                            }
                        }
                        if let Some(tex) = self.sticker_textures.get(&ckey) {
                            crate::gui::mark_texture_used(&ckey);
                            let w = ui.available_width().max(120.0);
                            let ts = tex.size_vec2();
                            let uv = feed_cover_uv(ts.x, ts.y, w, 180.0);
                            let resp = ui.add(
                                egui::Image::new(tex)
                                    .uv(uv)
                                    .fit_to_exact_size(Vec2::new(w, 180.0))
                                    .maintain_aspect_ratio(false)
                                    .corner_radius(CornerRadius::same(10))
                                    .sense(Sense::click()),
                            );
                            if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                let hd = self.request_hd_texture(&prof.cover_url);
                                self.image_viewer = Some(ImageViewerModal {
                                    tex_key: ckey,
                                    hd_tex_key: hd,
                                    full_url: prof.cover_url.clone(),
                                    title: format!("Ảnh bìa của {prof_name}"),
                                    sender: prof_name.clone(),
                                    time: String::new(),
                                    zoom: 1.0,
                                    pan: Vec2::ZERO,
                                    gallery: Vec::new(),
                                    gallery_index: 0,
                                });
                            }
                            ui.add_space(12.0);
                        }
                    }
                    ui.horizontal(|ui| {
                        let (av_r, _) = ui.allocate_exact_size(Vec2::splat(56.0), Sense::hover());
                        paint_user_avatar(
                            ui.painter(),
                            av_r.center(),
                            28.0,
                            &prof_name,
                            false,
                            (!prof_ava.is_empty()).then_some(prof_ava.as_str()),
                            &self.sticker_textures,
                            &mut self.loading_stickers,
                        );
                        ui.add_space(6.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(&prof_name)
                                    .size(16.5)
                                    .color(pal.text_primary)
                                    .strong(),
                            );
                            if !prof.status.is_empty() {
                                ui.label(
                                    RichText::new(&prof.status)
                                        .size(13.0)
                                        .color(pal.text_secondary),
                                );
                            }
                            ui.label(
                                RichText::new(format!(
                                    "UID: {}  ·  Ngày sinh: {}",
                                    prof.uid,
                                    if prof.sdob.is_empty() {
                                        "Ẩn"
                                    } else {
                                        &prof.sdob
                                    }
                                ))
                                .size(11.8)
                                .color(pal.text_muted),
                            );
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let back_btn = egui::Button::new(
                                RichText::new("Xem tất cả mọi người")
                                    .size(12.2)
                                    .color(pal.text_primary),
                            )
                            .fill(pal.bg_input)
                            .stroke(Stroke::new(1.0_f32, pal.border))
                            .corner_radius(CornerRadius::same(8))
                            .min_size(Vec2::new(140.0, 32.0));
                            if ui
                                .add(back_btn)
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                self.feed_target_uid.clear();
                                self.feed_profile = None;
                            }
                        });
                    });
                });
            ui.add_space(14.0);
        }

        egui::Frame::NONE
            .fill(pal.bg_elevated)
            .stroke(Stroke::new(1.0_f32, pal.border))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::symmetric(16, 12))
            .show(ui, |ui| {
                ui.set_width(col_w - 32.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "{}  Dòng thời gian Nhật ký ({} bài đăng)",
                            lucide::GLOBE,
                            self.feed_items.len()
                        ))
                        .size(13.2)
                        .color(pal.text_primary)
                        .strong(),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let btn = egui::Button::new(
                            RichText::new(format!("{}  Kho ảnh cá nhân", lucide::IMAGE))
                                .size(12.0)
                                .color(pal.text_primary),
                        )
                        .fill(pal.bg_input)
                        .stroke(Stroke::new(1.0_f32, pal.border))
                        .corner_radius(CornerRadius::same(8))
                        .min_size(Vec2::new(130.0, 28.0));
                        if ui
                            .add(btn)
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            self.feed_modal_tab = FeedModalTab::Avatars;
                            if self.feed_avatars.is_empty() && !self.feed_loading_avatars {
                                self.feed_loading_avatars = true;
                                if let Some(tx) = WORKER_TX.get() {
                                    let _ = tx.send(WorkerCmd::FetchMySocialAvatars {
                                        page: 1,
                                        count: 20,
                                    });
                                }
                            }
                        }
                    });
                });
            });

        ui.add_space(14.0);

        if self.feed_loading_timeline && self.feed_items.is_empty() {
            ui.label(
                RichText::new("Đang đồng bộ Nhật ký & bài đăng của bạn bè…")
                    .size(13.5)
                    .color(pal.text_secondary),
            );
            return;
        }

        let q_low = self.feed_search_query.trim().to_lowercase();
        let q_fold = fold_vn_search(&q_low);
        let target_filter = crate::feed::clean_feed_uid(&self.feed_target_uid);
        let mut clicked_image: Option<(String, String, String, String)> = None;
        let mut select_author: Option<(String, String, String)> = None;

        let items_len = self.feed_items.len();
        let mut rendered_count = 0;
        for idx in 0..items_len {
            let item = self.feed_items[idx].clone();
            let item_uid = crate::feed::clean_feed_uid(&item.author.uid);
            let (resolved_author_name, resolved_author_ava) = resolve_feed_author_identity(
                &item_uid,
                &item.author.display_name,
                "",
                &item.author.avatar_url,
                &self.user_uin,
                &self.user_name,
                self.user_avatar.as_deref(),
                &self.feed_friend_profiles,
                &self.threads,
                &self.group_members_map,
            );
            if !target_filter.is_empty() && item_uid != target_filter {
                let matches_name = self
                    .feed_profile
                    .as_ref()
                    .map(|p| {
                        let p_uid = crate::feed::clean_feed_uid(&p.uid);
                        p_uid == target_filter
                            && (p.display_name
                                .trim()
                                .eq_ignore_ascii_case(resolved_author_name.trim())
                                || p.zalo_name
                                    .trim()
                                    .eq_ignore_ascii_case(resolved_author_name.trim()))
                    })
                    .unwrap_or(false);
                if !matches_name {
                    continue;
                }
            }
            if !matches_vn_query(&resolved_author_name, &q_low, &q_fold)
                && !matches_vn_query(&item.content, &q_low, &q_fold)
            {
                continue;
            }
            rendered_count += 1;
            let resolved_date = resolve_shared_media_date_str(
                &item.feed_id,
                &item_uid,
                &item.media_list,
                &item.date_str,
                &self.threads,
            );

            egui::Frame::NONE
                .fill(pal.bg_elevated)
                .stroke(Stroke::new(1.0_f32, pal.border))
                .corner_radius(CornerRadius::same(14))
                .inner_margin(Margin::same(18))
                .show(ui, |ui| {
                    ui.set_width(col_w - 36.0);

                    ui.horizontal(|ui| {
                        let (av_r, av_resp) =
                            ui.allocate_exact_size(Vec2::splat(42.0), Sense::click());
                        paint_user_avatar(
                            ui.painter(),
                            av_r.center(),
                            21.0,
                            &resolved_author_name,
                            false,
                            (!resolved_author_ava.is_empty())
                                .then_some(resolved_author_ava.as_str()),
                            &self.sticker_textures,
                            &mut self.loading_stickers,
                        );
                        if av_resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                            select_author = Some((
                                item_uid.clone(),
                                resolved_author_name.clone(),
                                resolved_author_ava.clone(),
                            ));
                        }
                        ui.add_space(4.0);
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                let name_resp = ui.add(
                                    egui::Label::new(
                                        RichText::new(&resolved_author_name)
                                            .size(14.5)
                                            .color(pal.primary_hover)
                                            .strong(),
                                    )
                                    .sense(Sense::click()),
                                );
                                if name_resp
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    select_author = Some((
                                        item_uid.clone(),
                                        resolved_author_name.clone(),
                                        resolved_author_ava.clone(),
                                    ));
                                }
                                if let Some(badge) = &item.status_badge {
                                    ui.label(
                                        RichText::new(format!("· {badge}"))
                                            .size(11.8)
                                            .color(pal.text_muted),
                                    );
                                }
                            });
                            ui.label(
                                RichText::new(&resolved_date)
                                    .size(11.8)
                                    .color(pal.text_muted),
                            );
                        });
                    });

                    if !item.content.trim().is_empty() {
                        ui.add_space(12.0);
                        ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
                            ui.label(
                                RichText::new(&item.content)
                                    .size(14.2)
                                    .color(pal.text_primary),
                            );
                        });
                    }

                    if !item.media_list.is_empty() {
                        ui.add_space(12.0);
                        let media_cnt = item.media_list.len();
                        let avail_w = ui.available_width();
                        if media_cnt == 1 {
                            let m = &item.media_list[0];
                            let mkey = format!("fmed_{}", crate::crypto::md5_hex(&m.thumbnail));
                            if !self.sticker_textures.contains_key(&mkey)
                                && self.loading_stickers.insert(mkey.clone())
                            {
                                if let Some(tx) = WORKER_TX.get() {
                                    let _ = tx.send(WorkerCmd::FetchStickerImage {
                                        key: mkey.clone(),
                                        url: m.thumbnail.clone(),
                                        force_retry: false,
                                        account_epoch: crate::account_manager::account_epoch(),
                                    });
                                }
                            }
                            let tex_size = self
                                .sticker_textures
                                .get(&mkey)
                                .map(|t| t.size_vec2())
                                .filter(|s| s.x > 2.0 && s.y > 2.0);
                            let disp = feed_single_image_size(
                                tex_size,
                                (m.width, m.height),
                                avail_w,
                                420.0,
                            );
                            let mut clicked_single = false;
                            ui.horizontal(|ui| {
                                let safe_w = if avail_w.is_finite() { avail_w } else { disp.x };
                                let left_pad = ((safe_w - disp.x) * 0.5).max(0.0);
                                if left_pad > 0.0 {
                                    ui.add_space(left_pad);
                                }
                                if let Some(tex) = self
                                    .sticker_textures
                                    .get(&mkey)
                                    .filter(|t| t.size()[0] > 2 && t.size()[1] > 2)
                                {
                                    crate::gui::mark_texture_used(&mkey);
                                    let resp = ui.add(
                                        egui::Image::new(tex)
                                            .fit_to_exact_size(disp)
                                            .maintain_aspect_ratio(false)
                                            .corner_radius(CornerRadius::same(10))
                                            .sense(Sense::click()),
                                    );
                                    ui.painter().rect_stroke(
                                        resp.rect,
                                        CornerRadius::same(10),
                                        Stroke::new(
                                            if resp.hovered() { 1.5_f32 } else { 1.0_f32 },
                                            if resp.hovered() {
                                                pal.primary
                                            } else {
                                                pal.border
                                            },
                                        ),
                                        egui::StrokeKind::Middle,
                                    );
                                    if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                        clicked_single = true;
                                    }
                                } else {
                                    let (r, resp) = ui.allocate_exact_size(disp, Sense::click());
                                    ui.painter().rect_filled(
                                        r,
                                        CornerRadius::same(10),
                                        pal.bg_input,
                                    );
                                    draw_icon_image(
                                        ui.painter(),
                                        r.center(),
                                        24.0,
                                        pal.text_muted,
                                    );
                                    if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                        clicked_single = true;
                                    }
                                }
                            });
                            if clicked_single {
                                clicked_image = Some((
                                    mkey,
                                    m.url.clone(),
                                    item.content.clone(),
                                    resolved_author_name.clone(),
                                ));
                            }
                        } else {
                            let visible_count = media_cnt.min(6);
                            let cols = feed_grid_columns(visible_count);
                            let gap = 6.0_f32;
                            let safe_w = if avail_w.is_finite() {
                                avail_w.max(96.0)
                            } else {
                                420.0
                            };
                            let cell_w =
                                ((safe_w - gap * (cols as f32 - 1.0)) / cols as f32).max(96.0);
                            let cell_h = if cols == 2 {
                                (cell_w * 0.78).min(260.0)
                            } else {
                                cell_w
                            };
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = gap;
                                for row in item.media_list.iter().take(6).collect::<Vec<_>>().chunks(cols) {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing = Vec2::new(gap, gap);
                                        for m in row {
                                            let mkey = format!(
                                                "fmed_{}",
                                                crate::crypto::md5_hex(&m.thumbnail)
                                            );
                                            if !self.sticker_textures.contains_key(&mkey)
                                                && self.loading_stickers.insert(mkey.clone())
                                            {
                                                if let Some(tx) = WORKER_TX.get() {
                                                    let _ = tx.send(WorkerCmd::FetchStickerImage {
                                                        key: mkey.clone(),
                                                        url: m.thumbnail.clone(),
                                                        force_retry: false,
                                                        account_epoch: crate::account_manager::account_epoch(),
                                                    });
                                                }
                                            }
                                            let tile_size = Vec2::new(cell_w, cell_h);
                                            let resp = if let Some(tex) = self
                                                .sticker_textures
                                                .get(&mkey)
                                                .filter(|t| t.size()[0] > 2 && t.size()[1] > 2)
                                            {
                                                crate::gui::mark_texture_used(&mkey);
                                                let ts = tex.size_vec2();
                                                let uv = feed_cover_uv(ts.x, ts.y, cell_w, cell_h);
                                                let resp = ui.add(
                                                    egui::Image::new(tex)
                                                        .uv(uv)
                                                        .fit_to_exact_size(tile_size)
                                                        .maintain_aspect_ratio(false)
                                                        .corner_radius(CornerRadius::same(8))
                                                        .sense(Sense::click()),
                                                );
                                                if resp.hovered() {
                                                    ui.painter().rect_stroke(
                                                        resp.rect,
                                                        CornerRadius::same(8),
                                                        Stroke::new(1.5_f32, pal.primary),
                                                        egui::StrokeKind::Middle,
                                                    );
                                                }
                                                resp
                                            } else {
                                                let (r, resp) =
                                                    ui.allocate_exact_size(tile_size, Sense::click());
                                                ui.painter().rect_filled(
                                                    r,
                                                    CornerRadius::same(8),
                                                    pal.bg_input,
                                                );
                                                draw_icon_image(
                                                    ui.painter(),
                                                    r.center(),
                                                    20.0,
                                                    pal.text_muted,
                                                );
                                                resp
                                            };
                                            if resp
                                                .on_hover_cursor(CursorIcon::PointingHand)
                                                .clicked()
                                            {
                                                clicked_image = Some((
                                                    mkey,
                                                    m.url.clone(),
                                                    item.content.clone(),
                                                    resolved_author_name.clone(),
                                                ));
                                            }
                                        }
                                    });
                                }
                            });
                        }
                    }

                    ui.add_space(12.0);
                    ui.separator();
                    ui.add_space(8.0);

                    // Reaction & Comment Footer Pills (clean vector glyphs, no tofu boxes)
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        egui::Frame::NONE
                            .fill(pal.bg_input)
                            .stroke(Stroke::new(1.0_f32, pal.border))
                            .corner_radius(CornerRadius::same(16))
                            .inner_margin(Margin::symmetric(12, 5))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 5.0;
                                    ui.label(
                                        RichText::new("♥")
                                            .size(13.5)
                                            .color(Color32::from_rgb(239, 68, 68)),
                                    );
                                    ui.label(
                                        RichText::new(format!(
                                            "{} lượt thích",
                                            item.reaction.like_count
                                        ))
                                        .size(12.2)
                                        .color(pal.text_secondary)
                                        .strong(),
                                    );
                                });
                            });

                        egui::Frame::NONE
                            .fill(pal.bg_input)
                            .stroke(Stroke::new(1.0_f32, pal.border))
                            .corner_radius(CornerRadius::same(16))
                            .inner_margin(Margin::symmetric(12, 5))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    ui.label(
                                        RichText::new(lucide::MESSAGE_SQUARE)
                                            .size(12.5)
                                            .color(pal.primary_hover),
                                    );
                                    ui.label(
                                        RichText::new(format!(
                                            "{} bình luận",
                                            item.reaction.comment_count
                                        ))
                                        .size(12.2)
                                        .color(pal.text_secondary)
                                        .strong(),
                                    );
                                });
                            });
                    });
                });

            ui.add_space(14.0);
        }

        if rendered_count == 0 && !self.feed_items.is_empty() {
            ui.add_space(28.0);
            egui::Frame::NONE
                .fill(pal.bg_elevated)
                .stroke(Stroke::new(1.0_f32, pal.border))
                .corner_radius(CornerRadius::same(14))
                .inner_margin(Margin::symmetric(24, 28))
                .show(ui, |ui| {
                    ui.set_width(col_w - 48.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new("Người dùng này chưa có bài viết nào trên Nhật ký")
                                .size(14.5)
                                .color(pal.text_secondary)
                                .strong(),
                        );
                        ui.add_space(10.0);
                        if !target_filter.is_empty() {
                            let all_b = egui::Button::new(
                                RichText::new("Xem Nhật ký tất cả mọi người")
                                    .size(12.5)
                                    .color(Color32::WHITE)
                                    .strong(),
                            )
                            .fill(pal.primary)
                            .corner_radius(CornerRadius::same(8))
                            .min_size(Vec2::new(200.0, 34.0));
                            if ui
                                .add(all_b)
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                self.feed_target_uid.clear();
                                self.feed_profile = None;
                            }
                        }
                    });
                });
        }

        if let Some((uid, fallback_name, fallback_ava)) = select_author {
            self.feed_target_uid = uid.clone();
            if let Some(mut p) = self
                .feed_friend_profiles
                .iter()
                .find(|p| crate::feed::clean_feed_uid(&p.uid) == uid)
                .cloned()
            {
                if crate::feed::is_placeholder_author_name(&p.display_name, &p.uid) {
                    p.display_name = fallback_name;
                }
                if p.avatar_url.trim().is_empty() && !fallback_ava.is_empty() {
                    p.avatar_url = fallback_ava;
                }
                self.feed_profile = Some(p);
            } else {
                self.feed_profile = Some(crate::feed::SocialUserProfile {
                    uid: uid.clone(),
                    username: String::new(),
                    display_name: fallback_name,
                    zalo_name: String::new(),
                    avatar_url: fallback_ava,
                    cover_url: String::new(),
                    gender: 0,
                    sdob: String::new(),
                    status: String::new(),
                    is_friend: true,
                    last_action_time: None,
                });
                if let Some(tx) = WORKER_TX.get() {
                    let _ = tx.send(WorkerCmd::FetchSocialProfile { target_uid: uid });
                }
            }
        }
        if let Some((tkey, full_u, title, sender)) = clicked_image {
            let hd = self.request_hd_texture(&full_u);
            self.image_viewer = Some(ImageViewerModal {
                tex_key: tkey,
                hd_tex_key: hd,
                full_url: full_u,
                title,
                sender,
                time: String::new(),
                zoom: 1.0,
                pan: Vec2::ZERO,
                gallery: Vec::new(),
                gallery_index: 0,
            });
        }
    }

    fn render_feed_avatars_column(&mut self, ui: &mut egui::Ui, pal: &ThemePalette, col_w: f32) {
        egui::Frame::NONE
            .fill(pal.bg_elevated)
            .stroke(Stroke::new(1.0_f32, pal.border))
            .corner_radius(CornerRadius::same(14))
            .inner_margin(Margin::same(16))
            .show(ui, |ui| {
                ui.set_width(col_w - 32.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "Kho ảnh Nhật ký cá nhân ({} ảnh)",
                            self.feed_avatars.len()
                        ))
                        .size(14.5)
                        .color(pal.text_primary)
                        .strong(),
                    );
                    if ui
                        .add_enabled(
                            !self.feed_loading_avatars,
                            egui::Button::new(RichText::new("Làm mới").size(12.0)),
                        )
                        .clicked()
                    {
                        self.feed_loading_avatars = true;
                        if let Some(tx) = WORKER_TX.get() {
                            let _ = tx.send(WorkerCmd::FetchMySocialAvatars { page: 1, count: 20 });
                        }
                    }
                });
                ui.add_space(10.0);
                let avatars_snap = self.feed_avatars.clone();
                ui.horizontal_wrapped(|ui| {
                    for item in &avatars_snap {
                        let tkey = format!("fava_{}", crate::crypto::md5_hex(&item.thumbnail));
                        if !self.sticker_textures.contains_key(&tkey)
                            && self.loading_stickers.insert(tkey.clone())
                        {
                            if let Some(tx) = WORKER_TX.get() {
                                let _ = tx.send(WorkerCmd::FetchStickerImage {
                                    key: tkey.clone(),
                                    url: item.thumbnail.clone(),
                                    force_retry: false,
                                    account_epoch: crate::account_manager::account_epoch(),
                                });
                            }
                        }
                        let resp = if let Some(tex) = self
                            .sticker_textures
                            .get(&tkey)
                            .filter(|t| t.size()[0] > 2 && t.size()[1] > 2)
                        {
                            crate::gui::mark_texture_used(&tkey);
                            let ts = tex.size_vec2();
                            let uv = feed_cover_uv(ts.x, ts.y, 130.0, 130.0);
                            ui.add(
                                egui::Image::new(tex)
                                    .uv(uv)
                                    .fit_to_exact_size(Vec2::splat(130.0))
                                    .maintain_aspect_ratio(false)
                                    .corner_radius(CornerRadius::same(8))
                                    .sense(Sense::click()),
                            )
                        } else {
                            let (r, resp) = ui.allocate_exact_size(Vec2::splat(130.0), Sense::click());
                            ui.painter()
                                .rect_filled(r, CornerRadius::same(8), pal.bg_input);
                            draw_icon_image(ui.painter(), r.center(), 20.0, pal.text_muted);
                            resp
                        };
                        if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                            let hd = self.request_hd_texture(&item.url);
                            self.image_viewer = Some(ImageViewerModal {
                                tex_key: tkey,
                                hd_tex_key: hd,
                                full_url: item.url.clone(),
                                title: format!("Ảnh Nhật ký ({})", item.photo_id),
                                sender: self.user_name.clone(),
                                time: String::new(),
                                zoom: 1.0,
                                pan: Vec2::ZERO,
                                gallery: Vec::new(),
                                gallery_index: 0,
                            });
                        }
                    }
                });
            });
    }

    fn render_feed_packet_column(&mut self, ui: &mut egui::Ui, pal: &ThemePalette, col_w: f32) {
        egui::Frame::NONE
            .fill(pal.bg_elevated)
            .stroke(Stroke::new(1.0_f32, pal.border))
            .corner_radius(CornerRadius::same(14))
            .inner_margin(Margin::same(16))
            .show(ui, |ui| {
                ui.set_width(col_w - 32.0);
                ui.horizontal(|ui| {
                    ui.label("Owner UID:");
                    ui.add_sized(
                        [140.0, 26.0],
                        egui::TextEdit::singleline(&mut self.feed_pkt_owner_id),
                    );
                    ui.label("Viewer UID:");
                    ui.add_sized(
                        [140.0, 26.0],
                        egui::TextEdit::singleline(&mut self.feed_pkt_viewer_id),
                    );
                });
                ui.add_space(6.0);
                let owner_u64 = self.feed_pkt_owner_id.trim().parse::<u64>().unwrap_or(0);
                let viewer_u64 = self.feed_pkt_viewer_id.trim().parse::<u64>().unwrap_or(0);
                let payload = crate::feed::packet::build_get_feed_payload(
                    owner_u64,
                    viewer_u64,
                    self.feed_pkt_tab,
                    self.feed_pkt_page,
                    self.feed_pkt_count,
                );
                let req_pkt = crate::feed::packet::build_request_packet(
                    crate::feed::packet::CMD_FEED_TIMELINE,
                    crate::feed::packet::SUBCMD_GET_FEED,
                    &payload,
                );
                let hex_str: String = req_pkt
                    .iter()
                    .map(|b| format!("{b:02X}"))
                    .collect::<Vec<_>>()
                    .join(" ");
                ui.code(&hex_str);
                if ui
                    .button(format!("{} Sao chép Hex Packet", lucide::COPY))
                    .clicked()
                {
                    ui.ctx().copy_text(hex_str);
                    self.show_toast("Đã sao chép gói tin Command 50001 vào clipboard");
                }
            });
    }
}

/// Fit a single feed photo inside `(max_w, max_h)` while preserving its aspect ratio.
fn feed_single_image_size(
    tex_size: Option<Vec2>,
    meta_dims: (u32, u32),
    max_w: f32,
    max_h: f32,
) -> Vec2 {
    let safe_max_w = if max_w.is_finite() && max_w > 1.0 {
        max_w
    } else {
        420.0
    };
    let safe_max_h = if max_h.is_finite() && max_h > 1.0 {
        max_h
    } else {
        420.0
    };
    let intrinsic = tex_size
        .filter(|s| s.x.is_finite() && s.y.is_finite() && s.x > 2.0 && s.y > 2.0)
        .or_else(|| {
            (meta_dims.0 > 0 && meta_dims.1 > 0)
                .then(|| Vec2::new(meta_dims.0 as f32, meta_dims.1 as f32))
        });
    let Some(dims) = intrinsic else {
        return Vec2::new(safe_max_w.min(360.0), safe_max_h.min(240.0));
    };
    let scale = (safe_max_w / dims.x).min(safe_max_h / dims.y).min(2.0);
    Vec2::new((dims.x * scale).max(1.0), (dims.y * scale).max(1.0))
}

/// Compute center-crop UV coordinates so an image fills `target_w x target_h` without stretching.
fn feed_cover_uv(tex_w: f32, tex_h: f32, target_w: f32, target_h: f32) -> Rect {
    if !tex_w.is_finite()
        || !tex_h.is_finite()
        || !target_w.is_finite()
        || !target_h.is_finite()
        || tex_w <= 0.0
        || tex_h <= 0.0
        || target_w <= 0.0
        || target_h <= 0.0
    {
        return Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    }
    let src_aspect = tex_w / tex_h;
    let dst_aspect = target_w / target_h;
    if src_aspect > dst_aspect {
        let span = (dst_aspect / src_aspect).clamp(0.0, 1.0);
        let start = (1.0 - span) * 0.5;
        Rect::from_min_max(Pos2::new(start, 0.0), Pos2::new(start + span, 1.0))
    } else {
        let span = (src_aspect / dst_aspect).clamp(0.0, 1.0);
        let start = (1.0 - span) * 0.5;
        Rect::from_min_max(Pos2::new(0.0, start), Pos2::new(1.0, start + span))
    }
}

/// Choose feed collage columns so 2 or 4 photos sit two-wide and 3/5/6 sit three-wide.
fn feed_grid_columns(count: usize) -> usize {
    match count {
        0..=2 | 4 => 2,
        _ => 3,
    }
}

fn is_usable_feed_avatar(url: &str) -> bool {
    let trimmed = url.trim();
    !trimmed.is_empty()
        && !trimmed.ends_with("/default")
        && !trimmed.contains("default_avatar")
        && !trimmed.contains("avatar_default")
        && (trimmed.starts_with("http://") || trimmed.starts_with("https://"))
}

/// Resolve a feed author's display name and avatar URL against local profiles, threads, and member caches.
#[allow(clippy::too_many_arguments)]
fn resolve_feed_author_identity(
    uid: &str,
    raw_display_name: &str,
    raw_zalo_name: &str,
    raw_avatar_url: &str,
    my_uin: &str,
    my_name: &str,
    my_avatar: Option<&str>,
    profiles: &[crate::feed::SocialUserProfile],
    threads: &[Thread],
    group_members_map: &HashMap<String, Vec<crate::chat::SidebarMember>>,
) -> (String, String) {
    let clean_uid = crate::feed::clean_feed_uid(uid);
    let clean_my_uin = crate::feed::clean_feed_uid(my_uin);

    let mut best_name = if !crate::feed::is_placeholder_author_name(raw_display_name, &clean_uid) {
        raw_display_name.trim().to_string()
    } else if !crate::feed::is_placeholder_author_name(raw_zalo_name, &clean_uid) {
        raw_zalo_name.trim().to_string()
    } else {
        String::new()
    };

    let mut best_ava = if is_usable_feed_avatar(raw_avatar_url) {
        crate::feed::normalize_social_media_url(raw_avatar_url)
    } else {
        String::new()
    };

    if clean_uid == "0" || (!clean_my_uin.is_empty() && clean_uid == clean_my_uin) {
        if best_name.is_empty() && !crate::feed::is_placeholder_author_name(my_name, &clean_my_uin)
        {
            best_name = my_name.trim().to_string();
        }
        if best_ava.is_empty() {
            if let Some(ava) = my_avatar.filter(|u| is_usable_feed_avatar(u)) {
                best_ava = crate::feed::normalize_social_media_url(ava);
            }
        }
    }

    if (best_name.is_empty() || best_ava.is_empty()) && !clean_uid.is_empty() {
        if let Some(prof) = profiles
            .iter()
            .find(|p| crate::feed::clean_feed_uid(&p.uid) == clean_uid)
        {
            if best_name.is_empty() {
                if !crate::feed::is_placeholder_author_name(&prof.display_name, &clean_uid) {
                    best_name = prof.display_name.trim().to_string();
                } else if !crate::feed::is_placeholder_author_name(&prof.zalo_name, &clean_uid) {
                    best_name = prof.zalo_name.trim().to_string();
                } else if !crate::feed::is_placeholder_author_name(&prof.username, &clean_uid) {
                    best_name = prof.username.trim().to_string();
                }
            }
            if best_ava.is_empty() && is_usable_feed_avatar(&prof.avatar_url) {
                best_ava = crate::feed::normalize_social_media_url(&prof.avatar_url);
            }
        }
    }

    if (best_name.is_empty() || best_ava.is_empty()) && !clean_uid.is_empty() {
        if let Some(t) = threads
            .iter()
            .find(|t| !t.is_group && crate::feed::clean_feed_uid(&t.id) == clean_uid)
        {
            if best_name.is_empty()
                && !t.name.contains("Cloud của tôi")
                && !crate::feed::is_placeholder_author_name(&t.name, &clean_uid)
            {
                best_name = t.name.trim().to_string();
            }
            if best_ava.is_empty() {
                if let Some(ava) = t.avatar.as_deref().filter(|u| is_usable_feed_avatar(u)) {
                    best_ava = crate::feed::normalize_social_media_url(ava);
                }
            }
        }
    }

    if (best_name.is_empty() || best_ava.is_empty()) && !clean_uid.is_empty() {
        let all_members = group_members_map
            .values()
            .flatten()
            .chain(threads.iter().flat_map(|t| t.presentation.members.iter()));
        for m in all_members {
            if crate::feed::clean_feed_uid(&m.id) != clean_uid {
                continue;
            }
            if best_name.is_empty() && !crate::feed::is_placeholder_author_name(&m.name, &clean_uid)
            {
                best_name = m.name.trim().to_string();
            }
            if best_ava.is_empty() {
                if let Some(ava) = m.avatar.as_deref().filter(|u| is_usable_feed_avatar(u)) {
                    best_ava = crate::feed::normalize_social_media_url(ava);
                }
            }
            if !best_name.is_empty() && !best_ava.is_empty() {
                break;
            }
        }
    }

    if best_name.is_empty() {
        best_name = "Người dùng Zalo".to_string();
    }

    (best_name, best_ava)
}

/// Resolve the true timestamp string for a chat-derived `shared_media_` card when `m.ts` exists.
fn resolve_shared_media_date_str(
    feed_id: &str,
    author_uid: &str,
    media_list: &[crate::feed::FeedMedia],
    default_date: &str,
    threads: &[Thread],
) -> String {
    if !feed_id.starts_with("shared_media_") {
        return default_date.to_string();
    }
    let clean_uid = crate::feed::clean_feed_uid(author_uid);
    if let Some(thread) = threads
        .iter()
        .find(|t| !t.is_group && crate::feed::clean_feed_uid(&t.id) == clean_uid)
    {
        let mut best_ts: i64 = 0;
        for med in media_list {
            if let Some(msg) = thread.messages.iter().find(|m| m.id == med.photo_id) {
                let norm = crate::clock::normalize_ts_ms(msg.ts);
                if norm > best_ts {
                    best_ts = norm;
                }
            }
        }
        if best_ts > 0 {
            let formatted = crate::feed::format_vn_timestamp_ms(best_ts);
            if !formatted.is_empty() {
                return formatted;
            }
        }
    }
    default_date.to_string()
}

/// Collect incoming 1-1 friend photos for feed preview without attributing outgoing user photos to friends.
fn collect_friend_shared_media_from_threads(
    threads: &[Thread],
    my_uin: &str,
) -> (Vec<String>, HashMap<String, Vec<crate::feed::FeedMedia>>) {
    let mut friend_uids = Vec::new();
    let mut shared_media_by_uid: HashMap<String, Vec<crate::feed::FeedMedia>> = HashMap::new();
    let clean_my_uin = crate::feed::clean_feed_uid(my_uin);
    for t in threads {
        let tid = crate::feed::clean_feed_uid(&t.id);
        let looks_like_group = tid.starts_with("group_")
            || (tid.starts_with('g')
                && tid.len() > 1
                && tid[1..].chars().all(|c| c.is_ascii_digit()));
        if t.is_group
            || tid.is_empty()
            || tid == "0"
            || (!clean_my_uin.is_empty() && tid == clean_my_uin)
            || looks_like_group
            || t.name.contains("Cloud của tôi")
        {
            continue;
        }
        friend_uids.push(tid.clone());
        let mut photos = Vec::new();
        for m in t.messages.iter().rev() {
            if m.is_outgoing
                || m.kind == crate::message_model::MessageKind::Delete
                || m.sender.trim() == "Tôi"
                || m.sender.trim() == "Zalo"
            {
                continue;
            }
            let trimmed_text = m.text.trim();
            if trimmed_text == "[Tin nhắn đã thu hồi]"
                || trimmed_text.starts_with("[Đã thu hồi]")
            {
                continue;
            }
            let wire_sender = m
                .wire_ref
                .sender
                .as_ref()
                .and_then(|v| {
                    v.as_str()
                        .map(|s| crate::feed::clean_feed_uid(s))
                        .or_else(|| v.as_u64().map(|n| n.to_string()))
                        .or_else(|| v.as_i64().map(|n| n.to_string()))
                })
                .unwrap_or_default();
            if wire_sender == "0" || (!clean_my_uin.is_empty() && wire_sender == clean_my_uin) {
                continue;
            }
            let is_photo = m.link_src.as_deref() == Some("Hình ảnh Zalo")
                || trimmed_text == "[Hình ảnh]"
                || trimmed_text.starts_with("[Hình ảnh] ");
            if !is_photo {
                continue;
            }
            if let Some(thumb) = m
                .link_thumb
                .as_deref()
                .or(m.link_url.as_deref())
                .filter(|u| !u.is_empty())
            {
                let full = m.link_url.as_deref().unwrap_or(thumb).to_string();
                photos.push(crate::feed::FeedMedia {
                    photo_id: m.id.clone(),
                    media_type: "image".to_string(),
                    url: full,
                    thumbnail: thumb.to_string(),
                    width: 0,
                    height: 0,
                });
                if photos.len() >= 6 {
                    break;
                }
            }
        }
        if !photos.is_empty() {
            shared_media_by_uid.insert(tid, photos);
        }
    }
    (friend_uids, shared_media_by_uid)
}
