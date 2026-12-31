use super::*;

/// Structured Zalo contact card ("Danh thiếp") extracted from wire/synced metadata or fallback text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContactCardView {
    pub display_name: String,
    pub uid: Option<String>,
    pub avatar_url: Option<String>,
    pub qr_image_url: Option<String>,
    pub qr_payload: Option<String>,
    pub phone: Option<String>,
}

/// Computes a responsive width for Zalo PC contact cards across narrow and desktop panes.
pub fn compute_contact_card_width(max_text_width: f32) -> f32 {
    if !max_text_width.is_finite() || max_text_width <= 0.0 {
        return 0.0;
    }
    max_text_width.min(286.0).max(220.0_f32.min(max_text_width))
}

/// Computes a responsive width for Zalo PC location cards across narrow and desktop panes.
pub fn compute_location_card_width(max_text_width: f32) -> f32 {
    if !max_text_width.is_finite() || max_text_width <= 0.0 {
        return 0.0;
    }
    max_text_width.min(286.0).max(220.0_f32.min(max_text_width))
}

fn safe_card_http_url(raw: &str) -> Option<String> {
    let s = raw.trim();
    if (s.starts_with("http://") || s.starts_with("https://"))
        && !s.chars().any(|c| c.is_control())
    {
        Some(s.to_string())
    } else {
        None
    }
}

fn parse_card_json_value(v: &serde_json::Value) -> Option<serde_json::Value> {
    match v {
        serde_json::Value::Object(_) => Some(v.clone()),
        serde_json::Value::String(s) => {
            let trimmed = s.trim();
            if trimmed.starts_with('{') && trimmed.ends_with('}') {
                serde_json::from_str::<serde_json::Value>(trimmed).ok()
            } else {
                None
            }
        }
        _ => None,
    }
}

fn pick_card_str(obj: &serde_json::Map<String, serde_json::Value>, keys: &[&str]) -> Option<String> {
    for k in keys {
        if let Some(v) = obj.get(*k) {
            match v {
                serde_json::Value::String(s) => {
                    let t = s.trim();
                    if !t.is_empty() && t != "0" {
                        return Some(t.to_string());
                    }
                }
                serde_json::Value::Number(n) => {
                    let t = n.to_string();
                    if t != "0" {
                        return Some(t);
                    }
                }
                _ => {}
            }
        }
    }
    None
}

fn looks_like_phone_str(raw: &str) -> Option<String> {
    let t = raw.trim();
    if t.is_empty() {
        return None;
    }
    let mut digits = 0usize;
    for ch in t.chars() {
        if ch.is_ascii_digit() {
            digits += 1;
        } else if !matches!(ch, '+' | ' ' | '-' | '(' | ')' | '.') {
            return None;
        }
    }
    if digits >= 8 && digits <= 15 {
        Some(t.to_string())
    } else {
        None
    }
}

fn clean_phone_for_qr(phone: &str) -> String {
    phone
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '+')
        .collect()
}

fn looks_like_qr_image_url(url: &str) -> bool {
    let low = url.to_ascii_lowercase();
    low.contains("qr-talk")
        || low.contains("/qr/")
        || low.ends_with(".png")
        || low.ends_with(".jpg")
        || low.ends_with(".jpeg")
        || low.ends_with(".webp")
}

/// Extracts structured contact-card fields from Zalo wire payloads, synced metadata, or legacy text.
pub fn extract_contact_card_view(msg: &ChatMessage) -> Option<ContactCardView> {
    let trimmed = msg.text.trim();
    if trimmed == crate::chat::VANISH_EXPIRED_TEXT
        || trimmed == "[Tin nhắn đã thu hồi]"
        || (msg.is_outgoing && trimmed.starts_with("[Đã thu hồi]"))
    {
        return None;
    }
    let card_text = strip_recall_prefix(trimmed);
    let raw_content = msg
        .wire_ref
        .fields
        .get("content")
        .and_then(parse_card_json_value)
        .or_else(|| {
            msg.history_source
                .as_ref()
                .and_then(|v| v.get("content"))
                .and_then(parse_card_json_value)
        });
    let raw_obj = raw_content.as_ref().and_then(serde_json::Value::as_object);
    let wire_is_contact = msg
        .wire_ref
        .original_type
        .as_ref()
        .and_then(serde_json::Value::as_str)
        .is_some_and(|t| matches!(t, "chat.contact" | "contact" | "38"));
    let action_is_contact = raw_obj
        .and_then(|o| o.get("action"))
        .and_then(serde_json::Value::as_str)
        .is_some_and(|act| {
            matches!(
                act.to_ascii_lowercase().as_str(),
                "recommened.user"
                    | "recommened.vip"
                    | "recommened.contact"
                    | "recommended.user"
                    | "recommended.vip"
                    | "recommended.contact"
            )
        });
    let is_contact = msg.kind == crate::message_model::MessageKind::Contact
        || wire_is_contact
        || action_is_contact
        || card_text.starts_with("[Danh thiếp]");
    if !is_contact {
        return None;
    }

    let params_parsed = raw_obj
        .and_then(|o| o.get("params"))
        .and_then(parse_card_json_value);
    let params_obj = params_parsed.as_ref().and_then(serde_json::Value::as_object);

    let uid = msg
        .wire_ref
        .fields
        .get("contact_uid")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "0")
        .map(str::to_string)
        .or_else(|| {
            msg.history_source
                .as_ref()
                .and_then(|v| v.pointer("/meta/contact_uid"))
                .and_then(serde_json::Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty() && *s != "0")
                .map(str::to_string)
        })
        .or_else(|| params_obj.and_then(|p| pick_card_str(p, &["userId", "uid", "id", "contactUid"])))
        .or_else(|| {
            if params_obj.is_some() {
                None
            } else {
                raw_obj.and_then(|o| match o.get("params") {
                    Some(serde_json::Value::String(s)) => {
                        let t = s.trim();
                        if !t.is_empty() && t != "0" && !t.starts_with('{') {
                            Some(t.to_string())
                        } else {
                            None
                        }
                    }
                    Some(serde_json::Value::Number(n)) => {
                        let t = n.to_string();
                        if t != "0" { Some(t) } else { None }
                    }
                    _ => None,
                })
            }
        })
        .or_else(|| raw_obj.and_then(|o| pick_card_str(o, &["uid", "userId"])));

    let phone = params_obj
        .and_then(|p| pick_card_str(p, &["phone", "phoneNumber", "mobile"]))
        .or_else(|| {
            raw_obj
                .and_then(|o| pick_card_str(o, &["description", "phone"]))
                .and_then(|s| looks_like_phone_str(&s))
        });

    let display_name = raw_obj
        .and_then(|o| pick_card_str(o, &["title"]))
        .or_else(|| params_obj.and_then(|p| pick_card_str(p, &["displayName", "zaloName", "name"])))
        .or_else(|| {
            msg.link_title
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty() && !s.starts_with('{'))
                .map(str::to_string)
        })
        .or_else(|| {
            card_text
                .strip_prefix("[Danh thiếp]")
                .map(str::trim)
                .filter(|s| !s.is_empty() && !s.starts_with('{'))
                .map(str::to_string)
        })
        .unwrap_or_else(|| "Người dùng Zalo".to_string());

    let avatar_url = raw_obj
        .and_then(|o| pick_card_str(o, &["thumb", "avatar"]))
        .and_then(|s| safe_card_http_url(&s))
        .or_else(|| {
            params_obj
                .and_then(|p| pick_card_str(p, &["avatar"]))
                .and_then(|s| safe_card_http_url(&s))
        })
        .or_else(|| msg.link_thumb.as_deref().and_then(safe_card_http_url));

    let raw_href = raw_obj
        .and_then(|o| pick_card_str(o, &["href"]))
        .and_then(|s| safe_card_http_url(&s));
    let qr_image_url = params_obj
        .and_then(|p| pick_card_str(p, &["qrCodeUrl", "qr_url", "qrUrl"]))
        .and_then(|s| safe_card_http_url(&s))
        .or_else(|| {
            raw_obj
                .and_then(|o| pick_card_str(o, &["qrCodeUrl", "qr_url"]))
                .and_then(|s| safe_card_http_url(&s))
        })
        .or_else(|| raw_href.clone().filter(|u| looks_like_qr_image_url(u)));

    let qr_payload = params_obj
        .and_then(|p| pick_card_str(p, &["qrCodeLink", "qrLink", "zaloLink"]))
        .or_else(|| raw_href.filter(|u| !looks_like_qr_image_url(u)))
        .or_else(|| {
            phone.as_deref().and_then(|p| {
                let clean = clean_phone_for_qr(p);
                if clean.len() >= 8 {
                    Some(format!("{}/{clean}", crate::endpoints::ZALO_ME_BASE))
                } else {
                    None
                }
            })
        })
        .or_else(|| {
            uid.as_deref()
                .map(|u| format!("{}/{u}", crate::endpoints::ZALO_ME_BASE))
        });

    Some(ContactCardView {
        display_name,
        uid,
        avatar_url,
        qr_image_url,
        qr_payload,
        phone,
    })
}

pub(super) fn render_contact_card(
    ui: &mut egui::Ui,
    card: &ContactCardView,
    card_w: f32,
    pal: &ThemePalette,
    sticker_textures: &HashMap<String, TextureHandle>,
    loading_stickers: &mut HashSet<String>,
    failed_stickers: &HashMap<String, (u8, std::time::Instant)>,
) -> Option<BubbleAction> {
    let banner_h = 132.0_f32;
    let footer_h = 42.0_f32;
    let total_h = banner_h + footer_h;
    let (card_rect, _) = ui.allocate_exact_size(Vec2::new(card_w, total_h), Sense::hover());
    let banner_rect = Rect::from_min_size(card_rect.min, Vec2::new(card_w, banner_h));
    let footer_rect = Rect::from_min_size(
        Pos2::new(card_rect.left(), banner_rect.bottom()),
        Vec2::new(card_w, footer_h),
    );
    let top_round = CornerRadius {
        nw: 12,
        ne: 12,
        sw: 0,
        se: 0,
    };
    let bot_round = CornerRadius {
        nw: 0,
        ne: 0,
        sw: 12,
        se: 12,
    };
    let banner_painter = ui.painter().with_clip_rect(banner_rect);
    let zalo_blue = Color32::from_rgb(13, 76, 168);
    banner_painter.rect_filled(banner_rect, top_round, zalo_blue);
    banner_painter.circle_filled(
        Pos2::new(banner_rect.right() - 40.0, banner_rect.top() + 18.0),
        78.0,
        Color32::from_rgba_unmultiplied(255, 255, 255, 13),
    );
    banner_painter.circle_filled(
        Pos2::new(banner_rect.left() + 34.0, banner_rect.bottom() + 26.0),
        90.0,
        Color32::from_rgba_unmultiplied(255, 255, 255, 9),
    );

    let av_center = Pos2::new(banner_rect.left() + 36.0, banner_rect.top() + 36.0);
    paint_user_avatar(
        &banner_painter,
        av_center,
        22.0,
        &card.display_name,
        false,
        card.avatar_url.as_deref(),
        sticker_textures,
        loading_stickers,
    );
    banner_painter.circle_stroke(
        av_center,
        22.0,
        Stroke::new(1.3_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 110)),
    );

    let text_x = banner_rect.left() + 68.0;
    let text_max_w = (card_w - 82.0).max(60.0);
    let mut name_job = egui::text::LayoutJob::single_section(
        truncate_chars(&card.display_name, 30).into_owned(),
        egui::TextFormat {
            font_id: FontId::new(15.5, font_family_semibold()),
            color: Color32::WHITE,
            ..Default::default()
        },
    );
    name_job.wrap = egui::text::TextWrapping {
        max_width: text_max_w,
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    let name_galley = ui.fonts_mut(|f| f.layout_job(name_job));
    let name_y = if card.phone.is_some() {
        av_center.y - 8.0 - name_galley.size().y * 0.5
    } else {
        av_center.y - name_galley.size().y * 0.5
    };
    banner_painter.galley(Pos2::new(text_x, name_y), name_galley, Color32::WHITE);
    if let Some(ref phone) = card.phone {
        banner_painter.text(
            Pos2::new(text_x, av_center.y + 10.0),
            egui::Align2::LEFT_CENTER,
            truncate_chars(phone, 20),
            FontId::proportional(12.0),
            Color32::from_rgba_unmultiplied(226, 238, 255, 225),
        );
    }

    let qr_size = 62.0_f32;
    let qr_rect = Rect::from_min_size(
        Pos2::new(
            banner_rect.right() - 14.0 - qr_size,
            banner_rect.bottom() - 12.0 - qr_size,
        ),
        Vec2::splat(qr_size),
    );
    let qr_drawn = if let Some(ref qr_url) = card.qr_image_url {
        let qr_key = format!("contact_qr_{}", crate::crypto::md5_hex(qr_url));
        crate::gui::queue_sticker_fetch(
            sticker_textures,
            loading_stickers,
            failed_stickers,
            qr_key.clone(),
            qr_url.clone(),
        );
        if let Some(tex) = sticker_textures.get(&qr_key) {
            banner_painter.rect_filled(qr_rect, CornerRadius::same(7), Color32::WHITE);
            let inner = qr_rect.shrink(3.0);
            banner_painter.image(
                tex.id(),
                inner,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
            true
        } else {
            false
        }
    } else {
        false
    };
    if !qr_drawn {
        if let Some(ref payload) = card.qr_payload {
            if let Ok(code) = qrcode::QrCode::with_error_correction_level(
                payload.as_bytes(),
                qrcode::EcLevel::M,
            ) {
                banner_painter.rect_filled(qr_rect, CornerRadius::same(7), Color32::WHITE);
                let inner = qr_rect.shrink(4.0);
                let n = code.width();
                if n > 0 {
                    let mod_sz = inner.width() / n as f32;
                    let dark_col = Color32::from_rgb(17, 24, 39);
                    for y in 0..n {
                        for x in 0..n {
                            if code[(x, y)] == qrcode::Color::Dark {
                                let mr = Rect::from_min_size(
                                    Pos2::new(
                                        inner.left() + x as f32 * mod_sz,
                                        inner.top() + y as f32 * mod_sz,
                                    ),
                                    Vec2::splat(mod_sz + 0.15),
                                );
                                banner_painter.rect_filled(mr, CornerRadius::ZERO, dark_col);
                            }
                        }
                    }
                    let mark_c = qr_rect.center();
                    banner_painter.circle_filled(mark_c, 7.2, Color32::WHITE);
                    banner_painter.circle_filled(mark_c, 5.8, zalo_blue);
                    banner_painter.text(
                        mark_c,
                        egui::Align2::CENTER_CENTER,
                        "Z",
                        FontId::new(7.5, font_family_semibold()),
                        Color32::WHITE,
                    );
                }
            }
        } else {
            let badge_c = Pos2::new(banner_rect.right() - 28.0, banner_rect.bottom() - 28.0);
            banner_painter.circle_filled(
                badge_c,
                16.0,
                Color32::from_rgba_unmultiplied(255, 255, 255, 34),
            );
            draw_lucide_icon(
                &banner_painter,
                badge_c,
                lucide::USER,
                15.0,
                Color32::from_rgba_unmultiplied(255, 255, 255, 220),
            );
        }
    }

    let mut action = None;
    let footer_painter = ui.painter();
    footer_painter.rect_filled(footer_rect, bot_round, pal.bg_elevated);
    footer_painter.hline(
        footer_rect.x_range(),
        footer_rect.top(),
        Stroke::new(1.0_f32, pal.border.gamma_multiply(0.8)),
    );
    if let Some(ref phone) = card.phone {
        let mid_x = footer_rect.center().x;
        let left_r = Rect::from_min_max(footer_rect.min, Pos2::new(mid_x, footer_rect.bottom()));
        let right_r = Rect::from_min_max(Pos2::new(mid_x, footer_rect.top()), footer_rect.max);
        let left_resp = ui
            .interact(
                left_r,
                ui.scope_id().with("contact_card_copy_phone"),
                Sense::click(),
            )
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(format!("Sao chép {phone}"));
        let right_resp = ui
            .interact(
                right_r,
                ui.scope_id().with("contact_card_open_dm"),
                Sense::click(),
            )
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(format!("Nhắn tin với {}", card.display_name));
        if left_resp.hovered() {
            ui.painter().rect_filled(
                left_r,
                CornerRadius {
                    nw: 0,
                    ne: 0,
                    sw: 12,
                    se: 0,
                },
                pal.bg_hover,
            );
        }
        if right_resp.hovered() {
            ui.painter().rect_filled(
                right_r,
                CornerRadius {
                    nw: 0,
                    ne: 0,
                    sw: 0,
                    se: 12,
                },
                pal.bg_hover,
            );
        }
        ui.painter().vline(
            mid_x,
            footer_rect.y_range(),
            Stroke::new(1.0_f32, pal.border.gamma_multiply(0.8)),
        );
        ui.painter().text(
            left_r.center(),
            egui::Align2::CENTER_CENTER,
            "Sao chép SĐT",
            FontId::new(13.0, font_family_semibold()),
            pal.text_primary,
        );
        ui.painter().text(
            right_r.center(),
            egui::Align2::CENTER_CENTER,
            "Nhắn Tin",
            FontId::new(13.0, font_family_semibold()),
            pal.text_primary,
        );
        if left_resp.clicked() {
            action = Some(BubbleAction::CopyContactPhone(phone.clone()));
        } else if right_resp.clicked() {
            action = Some(BubbleAction::OpenContactDm {
                uid: card.uid.clone(),
                name: card.display_name.clone(),
                avatar: card.avatar_url.clone(),
            });
        }
    } else {
        let dm_resp = ui
            .interact(
                footer_rect,
                ui.scope_id().with("contact_card_open_dm"),
                Sense::click(),
            )
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(format!("Nhắn tin với {}", card.display_name));
        if dm_resp.hovered() {
            ui.painter().rect_filled(footer_rect, bot_round, pal.bg_hover);
        }
        ui.painter().text(
            footer_rect.center(),
            egui::Align2::CENTER_CENTER,
            "Nhắn Tin",
            FontId::new(13.8, font_family_semibold()),
            pal.text_primary,
        );
        if dm_resp.clicked() {
            action = Some(BubbleAction::OpenContactDm {
                uid: card.uid.clone(),
                name: card.display_name.clone(),
                avatar: card.avatar_url.clone(),
            });
        }
    }
    ui.painter().rect_stroke(
        card_rect,
        CornerRadius::same(12),
        Stroke::new(1.0_f32, pal.border),
        egui::StrokeKind::Inside,
    );
    action
}

pub(super) fn render_location_card(
    ui: &mut egui::Ui,
    loc: &crate::location::LocationData,
    style: &LocationCardStyle<'_>,
    map_cache: &mut MapCacheState<'_>,
) -> Option<BubbleAction> {
    let LocationCardStyle {
        sender_label,
        time_label,
        pal,
        text_col,
        meta_col,
        max_text_width,
    } = *style;
    let mut action = None;
    let map_w = compute_location_card_width(max_text_width);
    let map_h = (map_w * 0.54).max(134.0).min(162.0);
    let req_w = 300u32;
    let req_h = 170u32;
    let key =
        crate::location::map_preview_cache_key(loc.lat, loc.lon, INLINE_MAP_ZOOM, req_w, req_h);

    if !map_cache.textures.contains_key(&key)
        && !map_cache.failed.contains_key(&key)
        && map_cache.loading.insert(key.clone())
    {
        let sent = WORKER_TX.get().is_some_and(|tx| {
            tx.send(WorkerCmd::FetchMapPreview {
                key: key.clone(),
                lat: loc.lat,
                lon: loc.lon,
                zoom: INLINE_MAP_ZOOM,
                width: req_w,
                height: req_h,
            })
            .is_ok()
        });
        if !sent {
            map_cache.loading.remove(&key);
            map_cache
                .failed
                .insert(key.clone(), "Kết nối nền không khả dụng".to_string());
        }
    }

    let (map_rect, map_resp) = ui.allocate_exact_size(Vec2::new(map_w, map_h), Sense::click());
    let rounding = CornerRadius::same(8);
    let failed_err = map_cache.failed.get(&key).cloned();
    {
        let painter = ui.painter().with_clip_rect(map_rect);
        if let Some(tex) = map_cache.textures.get(&key) {
            painter.image(
                tex.id(),
                map_rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
            if map_resp.hovered() {
                painter.rect_filled(
                    map_rect,
                    rounding,
                    Color32::from_rgba_unmultiplied(15, 23, 42, 20),
                );
            }
            paint_map_pin(&painter, map_rect.center());

            let attr_bar = Rect::from_min_max(
                Pos2::new(map_rect.left(), map_rect.bottom() - 17.0),
                map_rect.max,
            );
            painter.rect_filled(
                attr_bar,
                CornerRadius {
                    nw: 0,
                    ne: 0,
                    sw: 8,
                    se: 8,
                },
                Color32::from_rgba_unmultiplied(255, 255, 255, 215),
            );
            painter.text(
                Pos2::new(attr_bar.right() - 8.0, attr_bar.center().y),
                egui::Align2::RIGHT_CENTER,
                "© OpenStreetMap",
                FontId::proportional(9.5),
                Color32::from_rgb(30, 41, 59),
            );
        } else {
            paint_map_fallback_grid(&painter, map_rect, pal.is_dark);
            paint_map_pin(&painter, map_rect.center() - Vec2::new(0.0, 8.0));
            if failed_err.is_none() {
                let badge_rect = Rect::from_center_size(
                    Pos2::new(map_rect.center().x, map_rect.bottom() - 18.0),
                    Vec2::new(124.0, 22.0),
                );
                painter.rect_filled(
                    badge_rect,
                    CornerRadius::same(10),
                    Color32::from_rgba_unmultiplied(15, 23, 42, 185),
                );
                painter.text(
                    badge_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "Đang tải bản đồ…",
                    FontId::proportional(11.0),
                    Color32::WHITE,
                );
            }
        }
        painter.rect_stroke(
            map_rect,
            rounding,
            Stroke::new(1.0_f32, pal.border.gamma_multiply(0.8)),
            egui::StrokeKind::Inside,
        );
    }

    let maps_btn_rect = Rect::from_min_size(
        Pos2::new(map_rect.left() + 8.0, map_rect.top() + 8.0),
        Vec2::new(72.0, 26.0),
    );
    let maps_resp = ui
        .interact(
            maps_btn_rect,
            ui.scope_id().with("loc_maps_pill"),
            Sense::click(),
        )
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text("Mở trên Google Maps");
    let maps_bg = if maps_resp.hovered() {
        Color32::from_rgb(241, 245, 249)
    } else {
        Color32::WHITE
    };
    let maps_blue = Color32::from_rgb(0, 104, 255);
    ui.painter()
        .rect_filled(maps_btn_rect, CornerRadius::same(6), maps_bg);
    ui.painter().rect_stroke(
        maps_btn_rect,
        CornerRadius::same(6),
        Stroke::new(1.0_f32, Color32::from_rgb(209, 217, 228)),
        egui::StrokeKind::Inside,
    );
    ui.painter().text(
        Pos2::new(maps_btn_rect.left() + 10.0, maps_btn_rect.center().y),
        egui::Align2::LEFT_CENTER,
        "Maps",
        FontId::new(12.2, font_family_semibold()),
        maps_blue,
    );
    draw_lucide_icon(
        ui.painter(),
        Pos2::new(maps_btn_rect.right() - 13.0, maps_btn_rect.center().y),
        lucide::EXTERNAL_LINK,
        11.5,
        maps_blue,
    );

    let mut retry_clicked = false;
    let mut retry_hovered = false;
    if failed_err.is_some() {
        let retry_rect = Rect::from_center_size(
            Pos2::new(map_rect.center().x, map_rect.bottom() - 18.0),
            Vec2::new(108.0, 24.0),
        );
        let retry_resp = ui
            .interact(
                retry_rect,
                ui.scope_id().with("loc_retry_pill"),
                Sense::click(),
            )
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text("Không tải được bản đồ — bấm để thử lại");
        retry_hovered = retry_resp.hovered();
        retry_clicked = retry_resp.clicked();
        ui.painter().rect_filled(
            retry_rect,
            CornerRadius::same(12),
            if retry_hovered {
                Color32::from_rgba_unmultiplied(15, 23, 42, 225)
            } else {
                Color32::from_rgba_unmultiplied(15, 23, 42, 185)
            },
        );
        ui.painter().text(
            retry_rect.center(),
            egui::Align2::CENTER_CENTER,
            format!("{} Thử tải lại", lucide::REFRESH),
            FontId::proportional(11.0),
            Color32::WHITE,
        );
    }

    if maps_resp.clicked() {
        let _ = open_external_url(&crate::location::google_maps_url(loc.lat, loc.lon));
    } else if retry_clicked {
        map_cache.failed.remove(&key);
        if map_cache.loading.insert(key.clone()) {
            let sent = WORKER_TX.get().is_some_and(|tx| {
                tx.send(WorkerCmd::FetchMapPreview {
                    key: key.clone(),
                    lat: loc.lat,
                    lon: loc.lon,
                    zoom: INLINE_MAP_ZOOM,
                    width: req_w,
                    height: req_h,
                })
                .is_ok()
            });
            if !sent {
                map_cache.loading.remove(&key);
                map_cache
                    .failed
                    .insert(key.clone(), "Kết nối nền không khả dụng".to_string());
            }
        }
    } else {
        if map_resp.hovered() && !maps_resp.hovered() && !retry_hovered {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let map_tip = if !maps_resp.hovered() && !retry_hovered {
            map_resp.on_hover_text("Bấm để phóng to bản đồ")
        } else {
            map_resp
        };
        if map_tip.clicked() {
            action = Some(BubbleAction::OpenMapPopup {
                lat: loc.lat,
                lon: loc.lon,
                title: loc.label.clone(),
                address: loc.address.clone(),
                sender: sender_label.to_string(),
                time: time_label.to_string(),
            });
        }
    }

    ui.add_space(8.0);

    let title_str = loc
        .label
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Vị trí được chia sẻ");
    let coords_text = crate::location::format_coords(loc.lat, loc.lon);
    let _ = (text_col, meta_col);
    ui.add(
        egui::Label::new(
            RichText::new(title_str)
                .size(13.8)
                .strong()
                .color(pal.text_primary),
        )
        .wrap(),
    );
    if let Some(addr) = loc
        .address
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != title_str)
    {
        ui.add_space(3.0);
        ui.add(
            egui::Label::new(RichText::new(addr).size(12.5).color(pal.text_secondary)).wrap(),
        )
        .on_hover_text(format!("Tọa độ: {coords_text}"));
    } else {
        ui.add_space(2.0);
        ui.add(
            egui::Label::new(
                RichText::new(format!("Tọa độ ({coords_text})"))
                    .size(12.2)
                    .color(pal.text_secondary),
            )
            .wrap(),
        );
    }

    action
}

/// Display state for an OA rich card banner or item thumbnail slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OaBannerState {
    Loaded,
    Loading,
    Retrying,
    Failed,
}

/// Classify an OA card image slot from texture cache availability and failure tracking.
pub fn classify_oa_banner_state(
    has_texture: bool,
    has_failure: bool,
    exhausted: bool,
) -> OaBannerState {
    if has_texture {
        OaBannerState::Loaded
    } else if !has_failure {
        OaBannerState::Loading
    } else if exhausted {
        OaBannerState::Failed
    } else {
        OaBannerState::Retrying
    }
}

/// Normalize OA card copy line endings (`\r\n` / `\r` to `\n`), collapse extra blank lines, and trim edges.
pub fn normalize_oa_card_copy(raw: &str) -> String {
    let lf = raw.replace("\r\n", "\n").replace('\r', "\n");
    let mut out = String::with_capacity(lf.len());
    let mut blank_run = 0usize;
    for line in lf.trim().lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            blank_run += 1;
            if blank_run == 1 && !out.is_empty() {
                out.push('\n');
            }
        } else {
            blank_run = 0;
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(trimmed);
        }
    }
    out
}

/// Returns true if `url` is a safe, externally openable HTTP(S) URL.
pub fn is_openable_oa_url(url: &str) -> bool {
    let trimmed = url.trim();
    trimmed.len() >= 10
        && (trimmed.starts_with("https://") || trimmed.starts_with("http://"))
}

/// Extract a renderable OA / MiniApp rich card from `msg`, skipping vanished or recalled messages.
pub fn extract_oa_card_view(msg: &ChatMessage) -> Option<crate::chat::OaRichCard> {
    let trimmed = msg.text.trim();
    if trimmed == crate::chat::VANISH_EXPIRED_TEXT || trimmed == "[Tin nhắn đã thu hồi]" {
        return None;
    }
    msg.effective_oa_card().filter(|c| !c.is_empty())
}

/// Returns true when the card carries a banner image either at top-level or on its leading header item.
pub fn oa_card_has_banner(card: &crate::chat::OaRichCard) -> bool {
    card.banner_thumb
        .as_deref()
        .is_some_and(is_openable_oa_url)
        || card
            .items
            .first()
            .filter(|it| it.is_header)
            .and_then(|it| it.thumb.as_deref())
            .is_some_and(is_openable_oa_url)
}

/// Compute a safe, responsive OA rich card content width for any viewport width (including `< 320px`).
pub fn compute_oa_card_width(
    max_text_width: f32,
    has_banner: bool,
    has_items: bool,
) -> f32 {
    if !max_text_width.is_finite() || max_text_width <= 0.0 {
        return 0.0;
    }
    let preferred = if has_banner || has_items {
        340.0_f32
    } else {
        300.0_f32
    };
    preferred.min(max_text_width)
}

/// Compute clamped banner dimensions preserving safe aspect ratios across wide and tall cover images.
pub fn compute_oa_banner_size(tw: usize, th: usize, card_width: f32) -> (f32, f32) {
    if !card_width.is_finite() || card_width <= 0.0 {
        return (0.0, 0.0);
    }
    let aspect = if tw > 0 && th > 0 {
        (th as f32 / tw as f32).clamp(0.38_f32, 0.72_f32)
    } else {
        0.52_f32
    };
    let h = (card_width * aspect).min(210.0_f32).max(0.0_f32);
    (card_width, h)
}

/// Resolve the primary openable URL for an OA card (card URL, header item URL, or first openable CTA).
pub fn resolve_oa_card_primary_url(card: &crate::chat::OaRichCard) -> Option<&str> {
    card.url
        .as_deref()
        .map(str::trim)
        .filter(|u| is_openable_oa_url(u))
        .or_else(|| {
            card.items
                .first()
                .filter(|it| it.is_header)
                .and_then(|it| it.url.as_deref())
                .map(str::trim)
                .filter(|u| is_openable_oa_url(u))
        })
        .or_else(|| {
            card.buttons
                .iter()
                .filter_map(|b| b.url.as_deref())
                .map(str::trim)
                .find(|u| is_openable_oa_url(u))
        })
}

/// Resolve the promoted header (`banner_thumb`, `title`, `description`, `skip_first_item`) so
/// `chat.list.action` header items render as a full-width cover without duplicating row 0.
pub fn resolve_oa_card_header<'a>(
    card: &'a crate::chat::OaRichCard,
) -> (Option<&'a str>, Option<&'a str>, Option<&'a str>, bool) {
    let top_banner = card
        .banner_thumb
        .as_deref()
        .map(str::trim)
        .filter(|u| is_openable_oa_url(u));
    let top_title = card.title.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let top_desc = card
        .description
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    if let Some(first) = card.items.first().filter(|it| it.is_header) {
        let h_thumb = first
            .thumb
            .as_deref()
            .map(str::trim)
            .filter(|u| is_openable_oa_url(u));
        let h_title = Some(first.title.trim()).filter(|s| !s.is_empty());
        let h_desc = Some(first.description.trim()).filter(|s| !s.is_empty());
        let promote_or_dedup = top_title.is_none()
            || (top_title == h_title && (top_banner.is_none() || top_banner == h_thumb));
        if promote_or_dedup {
            return (
                top_banner.or(h_thumb),
                top_title.or(h_title),
                top_desc.or(h_desc),
                true,
            );
        }
    }

    (top_banner, top_title, top_desc, false)
}

fn oa_card_badge_label(card: &crate::chat::OaRichCard) -> Option<String> {
    if let Some(src) = card
        .source_label
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return Some(truncate_chars(src, 36).into_owned());
    }
    match card.card_type.trim() {
        "miniapp" => Some("Zalo Mini App".to_string()),
        "ecard" => Some("Thiệp Zalo".to_string()),
        _ => None,
    }
}

fn attach_url_copy_menu(resp: &egui::Response, url: &str) {
    let owned = url.to_string();
    resp.context_menu(|ui| {
        let menu_pal = if ui.visuals().dark_mode {
            ThemePalette::dark()
        } else {
            ThemePalette::light()
        };
        style_context_menu(ui, &menu_pal, 164.0);
        if context_menu_item(ui, Some(lucide::COPY), "Sao chép liên kết", &menu_pal, false).clicked()
        {
            ui.ctx().copy_text(owned.clone());
            ui.close();
        }
    });
}

fn resolve_oa_button_url<'a>(
    btn: &'a crate::chat::OaCardButton,
    fallback_url: Option<&'a str>,
) -> Option<&'a str> {
    btn.url
        .as_deref()
        .map(str::trim)
        .filter(|u| is_openable_oa_url(u))
        .or_else(|| {
            if btn
                .action
                .as_deref()
                .is_some_and(|a| a.eq_ignore_ascii_case("oa.open.url"))
            {
                fallback_url
            } else {
                None
            }
        })
}

fn render_oa_divider(ui: &mut egui::Ui, width: f32, pal: &ThemePalette) {
    if width <= 0.0 {
        return;
    }
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 1.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::ZERO, pal.border);
}

/// Render an incoming OA rich-card chat bubble inside an active `egui::Ui` row
/// using the exact production width clamping and bubble frame geometry. Used by `tests/oa_ui_regressions.rs`.
pub fn render_oa_card_for_test(
    ui: &mut eframe::egui::Ui,
    msg: &ChatMessage,
    card: &crate::chat::OaRichCard,
    is_dark: bool,
) -> Rect {
    let pal = if is_dark {
        ThemePalette::dark()
    } else {
        ThemePalette::light()
    };
    let raw_avail_w = (ui.available_width() - 8.0).max(0.0);
    let avail_w = raw_avail_w.max(140.0_f32.min(raw_avail_w));
    let max_bubble_width = (avail_w * 0.72).clamp(140.0_f32.min(avail_w), 520.0).min(avail_w);
    let max_text_width = (max_bubble_width - 24.0).max(0.0);
    let card_width = compute_oa_card_width(
        max_text_width,
        oa_card_has_banner(card),
        !card.items.is_empty(),
    );
    let max_inner_w = (ui.available_width() - 24.0 - 16.0).max(0.0);
    let content_width = card_width.min(max_inner_w);
    let stickers = HashMap::new();
    let mut loading = HashSet::new();
    let failed = HashMap::new();
    let row = ui.horizontal_top(|ui| {
        let (_av_rect, _) = ui.allocate_exact_size(Vec2::new(30.0, 30.0), Sense::hover());
        let fr = egui::Frame::NONE
            .fill(pal.bubble_in_bg)
            .inner_margin(Margin::symmetric(12, 10))
            .show(ui, |ui| {
                ui.set_min_width(content_width);
                ui.set_max_width(content_width);
                render_oa_rich_card(
                    ui,
                    msg,
                    card,
                    &msg.sender,
                    &pal,
                    pal.bubble_in_text,
                    pal.bubble_in_meta,
                    content_width,
                    &stickers,
                    &mut loading,
                    &failed,
                );
            });
        fr.response.rect
    });
    row.inner
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_oa_rich_card(
    ui: &mut egui::Ui,
    msg: &ChatMessage,
    card: &crate::chat::OaRichCard,
    sender_label: &str,
    pal: &ThemePalette,
    text_col: Color32,
    meta_col: Color32,
    max_text_width: f32,
    sticker_textures: &HashMap<String, TextureHandle>,
    loading_stickers: &mut HashSet<String>,
    failed_stickers: &HashMap<String, (u8, std::time::Instant)>,
) -> Option<BubbleAction> {
    let mut action: Option<BubbleAction> = None;
    let card_width = compute_oa_card_width(
        max_text_width,
        oa_card_has_banner(card),
        !card.items.is_empty(),
    );
    if card_width <= 1.0 {
        return None;
    }
    let primary_url = resolve_oa_card_primary_url(card);
    if card.needs_zinstant_hydrate() {
        if let Some(z_url) = card.zinstant_html_url.as_deref() {
            crate::gui::queue_zinstant_fetch(
                loading_stickers,
                failed_stickers,
                msg.id.clone(),
                z_url.to_string(),
                card.clone(),
            );
        }
    }
    let (banner_url, title_opt, desc_opt, skip_first_item) = resolve_oa_card_header(card);
    let mut rendered_any_top = false;

    ui.set_max_width(card_width);

    if let Some(badge) = oa_card_badge_label(card) {
        ui.add(
            egui::Label::new(
                RichText::new(badge)
                    .size(11.5)
                    .color(pal.text_secondary)
                    .strong(),
            )
            .wrap(),
        );
        ui.add_space(4.0);
        rendered_any_top = true;
    }

    let zinst_key = format!("zinst_{}", msg.id);
    if card.needs_zinstant_hydrate()
        && banner_url.is_none()
        && loading_stickers.contains(&zinst_key)
    {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(card_width, 36.0), Sense::hover());
        ui.painter()
            .rect_filled(rect, CornerRadius::same(8), pal.bg_input_track);
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(8),
            Stroke::new(1.0_f32, pal.border),
            egui::StrokeKind::Middle,
        );
        let clip = ui.painter().with_clip_rect(rect.shrink2(Vec2::new(8.0, 2.0)));
        clip.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            format!("{} Đang tải nội dung OA…", lucide::REFRESH),
            FontId::proportional(11.5),
            pal.text_muted,
        );
        ui.add_space(6.0);
        rendered_any_top = true;
    }

    let clean_title_raw = title_opt.map(normalize_oa_card_copy).filter(|s| !s.is_empty());
    let clean_desc_raw = desc_opt.map(normalize_oa_card_copy).filter(|s| !s.is_empty());

    if let Some(b_url) = banner_url {
        let key = crate::gui::thumb_cache_key(b_url);
        crate::gui::queue_sticker_fetch(
            sticker_textures,
            loading_stickers,
            failed_stickers,
            key.clone(),
            b_url.to_string(),
        );
        let tex_valid = sticker_textures
            .get(&key)
            .filter(|tex| tex.size()[0] > 2 && tex.size()[1] > 2);
        let has_failure = failed_stickers.contains_key(&key);
        let exhausted =
            has_failure && crate::gui::is_sticker_fetch_exhausted(failed_stickers, &key);
        match classify_oa_banner_state(tex_valid.is_some(), has_failure, exhausted) {
            OaBannerState::Loaded => {
                if let Some(tex) = tex_valid {
                    crate::gui::mark_texture_used(&key);
                    let [tw, th] = tex.size();
                    let (bw, bh) = compute_oa_banner_size(tw, th, card_width);
                    let img = egui::Image::new(tex)
                        .fit_to_exact_size(Vec2::new(bw, bh))
                        .maintain_aspect_ratio(false)
                        .uv(cover_uv_for(tw as f32, th as f32, bw / bh.max(1.0)))
                        .corner_radius(CornerRadius::same(8))
                        .sense(Sense::click());
                    let resp = ui.add(img);
                    ui.painter().rect_stroke(
                        resp.rect,
                        CornerRadius::same(8),
                        Stroke::new(
                            1.0_f32,
                            if resp.hovered() {
                                pal.primary
                            } else {
                                pal.border
                            },
                        ),
                        egui::StrokeKind::Middle,
                    );
                    let popup_title = clean_title_raw
                        .as_deref()
                        .unwrap_or("Ảnh Zalo OA")
                        .to_string();
                    let tip = primary_url.unwrap_or("Nhấn để xem ảnh phóng to");
                    let resp = resp
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .on_hover_text(tip);
                    if resp.clicked() {
                        if let Some(u) = primary_url {
                            let _ = open_external_url(u);
                        } else {
                            action = Some(BubbleAction::OpenImagePopup {
                                tex_key: key.clone(),
                                full_url: b_url.to_string(),
                                title: popup_title.clone(),
                                sender: sender_label.to_string(),
                                time: msg.time.clone(),
                            });
                        }
                    }
                    let mut open_popup = false;
                    let mut print_banner = false;
                    let mut copy_banner = false;
                    resp.context_menu(|ui| {
                        let menu_pal = if ui.visuals().dark_mode {
                            ThemePalette::dark()
                        } else {
                            ThemePalette::light()
                        };
                        style_context_menu(ui, &menu_pal, 176.0);
                        if context_menu_item(
                            ui,
                            Some(lucide::IMAGE),
                            "Xem ảnh phóng to",
                            &menu_pal,
                            false,
                        )
                        .clicked()
                        {
                            open_popup = true;
                            ui.close();
                        }
                        if context_menu_item(
                            ui,
                            Some(lucide::COPY),
                            "Sao chép hình ảnh",
                            &menu_pal,
                            false,
                        )
                        .clicked()
                        {
                            copy_banner = true;
                            ui.close();
                        }
                        if context_menu_item(
                            ui,
                            Some(lucide::PRINTER),
                            "In ảnh…",
                            &menu_pal,
                            false,
                        )
                        .clicked()
                        {
                            print_banner = true;
                            ui.close();
                        }
                        if let Some(u) = primary_url {
                            if context_menu_item(
                                ui,
                                Some(lucide::COPY),
                                "Sao chép liên kết",
                                &menu_pal,
                                false,
                            )
                            .clicked()
                            {
                                ui.ctx().copy_text(u.to_string());
                                ui.close();
                            }
                        }
                    });
                    if copy_banner && action.is_none() {
                        action = Some(BubbleAction::CopyImage {
                            url: b_url.to_string(),
                        });
                    } else if print_banner && action.is_none() {
                        action = Some(BubbleAction::PrintImage {
                            url: b_url.to_string(),
                            fallback_url: None,
                            title: popup_title.clone(),
                        });
                    } else if open_popup && action.is_none() {
                        action = Some(BubbleAction::OpenImagePopup {
                            tex_key: key,
                            full_url: b_url.to_string(),
                            title: popup_title,
                            sender: sender_label.to_string(),
                            time: msg.time.clone(),
                        });
                    }
                    ui.add_space(8.0);
                    rendered_any_top = true;
                }
            }
            OaBannerState::Loading => {
                let ph_h = remembered_texture_size(&key)
                    .map(|[tw, th]| compute_oa_banner_size(tw, th, card_width).1)
                    .unwrap_or_else(|| (card_width * 0.44_f32).min(128.0_f32).max(64.0_f32));
                let (rect, resp) = ui.allocate_exact_size(
                    Vec2::new(card_width, ph_h),
                    if primary_url.is_some() {
                        Sense::click()
                    } else {
                        Sense::hover()
                    },
                );
                ui.painter()
                    .rect_filled(rect, CornerRadius::same(8), pal.bg_input_track);
                ui.painter().rect_stroke(
                    rect,
                    CornerRadius::same(8),
                    Stroke::new(
                        1.0_f32,
                        if resp.hovered() && primary_url.is_some() {
                            pal.primary
                        } else {
                            pal.border
                        },
                    ),
                    egui::StrokeKind::Middle,
                );
                draw_icon_image(
                    ui.painter(),
                    rect.center() - Vec2::new(0.0, 9.0),
                    20.0,
                    pal.text_muted,
                );
                let clip = ui.painter().with_clip_rect(rect.shrink(6.0));
                clip.text(
                    rect.center() + Vec2::new(0.0, 12.0),
                    egui::Align2::CENTER_CENTER,
                    "Đang tải ảnh bìa…",
                    FontId::proportional(11.5),
                    pal.text_muted,
                );
                if let Some(u) = primary_url {
                    let resp = resp
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .on_hover_text(u);
                    if resp.clicked() {
                        let _ = open_external_url(u);
                    }
                    attach_url_copy_menu(&resp, u);
                }
                ui.add_space(8.0);
                rendered_any_top = true;
            }
            OaBannerState::Retrying => {
                let ph_h = remembered_texture_size(&key)
                    .map(|[tw, th]| compute_oa_banner_size(tw, th, card_width).1)
                    .unwrap_or_else(|| (card_width * 0.44_f32).min(128.0_f32).max(64.0_f32));
                let (rect, resp) =
                    ui.allocate_exact_size(Vec2::new(card_width, ph_h), Sense::click());
                ui.painter()
                    .rect_filled(rect, CornerRadius::same(8), pal.bg_input_track);
                ui.painter().rect_stroke(
                    rect,
                    CornerRadius::same(8),
                    Stroke::new(
                        1.0_f32,
                        if resp.hovered() {
                            pal.primary
                        } else {
                            pal.border
                        },
                    ),
                    egui::StrokeKind::Middle,
                );
                draw_icon_refresh(
                    ui.painter(),
                    rect.center() - Vec2::new(0.0, 9.0),
                    18.0,
                    pal.text_muted,
                );
                let clip = ui.painter().with_clip_rect(rect.shrink(6.0));
                clip.text(
                    rect.center() + Vec2::new(0.0, 12.0),
                    egui::Align2::CENTER_CENTER,
                    "Đang thử tải lại ảnh…",
                    FontId::proportional(11.5),
                    pal.text_muted,
                );
                if resp
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text("Nhấn để thử tải lại ảnh bìa ngay")
                    .clicked()
                {
                    action = Some(BubbleAction::RetryMediaFetch {
                        key,
                        url: b_url.to_string(),
                    });
                }
                ui.add_space(8.0);
                rendered_any_top = true;
            }
            OaBannerState::Failed => {
                let (rect, resp) =
                    ui.allocate_exact_size(Vec2::new(card_width, 42.0_f32), Sense::click());
                ui.painter().rect_filled(
                    rect,
                    CornerRadius::same(8),
                    if resp.hovered() {
                        pal.bg_hover
                    } else {
                        pal.bg_input_track
                    },
                );
                ui.painter().rect_stroke(
                    rect,
                    CornerRadius::same(8),
                    Stroke::new(
                        1.0_f32,
                        if resp.hovered() {
                            pal.primary
                        } else {
                            pal.border
                        },
                    ),
                    egui::StrokeKind::Middle,
                );
                let inner = rect.shrink2(Vec2::new(10.0, 4.0));
                let clip = ui.painter().with_clip_rect(inner);
                if card_width >= 210.0 {
                    draw_icon_image(
                        &clip,
                        Pos2::new(inner.left() + 8.0, inner.center().y),
                        14.0,
                        pal.text_muted,
                    );
                    let retry_text = format!("{} Thử tải lại", lucide::REFRESH);
                    let retry_w = ui.fonts_mut(|f| {
                        f.layout_no_wrap(
                            retry_text.clone(),
                            FontId::proportional(11.5),
                            pal.link_text,
                        )
                        .size()
                        .x
                    });
                    clip.text(
                        Pos2::new(inner.right(), inner.center().y),
                        egui::Align2::RIGHT_CENTER,
                        retry_text,
                        FontId::proportional(11.5),
                        pal.link_text,
                    );
                    let status_clip = ui.painter().with_clip_rect(Rect::from_min_max(
                        Pos2::new(inner.left() + 22.0, inner.top()),
                        Pos2::new((inner.right() - retry_w - 8.0).max(inner.left() + 22.0), inner.bottom()),
                    ));
                    status_clip.text(
                        Pos2::new(inner.left() + 22.0, inner.center().y),
                        egui::Align2::LEFT_CENTER,
                        "Không tải được ảnh bìa",
                        FontId::proportional(11.5),
                        pal.text_muted,
                    );
                } else {
                    clip.text(
                        inner.center(),
                        egui::Align2::CENTER_CENTER,
                        format!("{} Tải lại ảnh bìa", lucide::REFRESH),
                        FontId::proportional(11.5),
                        pal.link_text,
                    );
                }
                if resp
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text("Tải lại ảnh bìa")
                    .clicked()
                {
                    action = Some(BubbleAction::RetryMediaFetch {
                        key,
                        url: b_url.to_string(),
                    });
                }
                ui.add_space(8.0);
                rendered_any_top = true;
            }
        }
    }

    let fallback_msg_title = if clean_title_raw.is_none() {
        let msg_norm = normalize_oa_card_copy(msg.text.trim());
        (!msg_norm.is_empty()
            && !msg_norm.starts_with('[')
            && Some(msg_norm.as_str()) != clean_desc_raw.as_deref())
        .then_some(msg_norm)
    } else {
        None
    };

    let (headline_opt, body_desc_opt, primary_body_only) =
        match (clean_title_raw.or(fallback_msg_title), clean_desc_raw) {
            (Some(t), d) => (Some(t), d, false),
            (None, Some(d)) => {
                if !d.contains('\n') && d.chars().count() <= 140 {
                    (Some(d), None, false)
                } else {
                    (None, Some(d), true)
                }
            }
            (None, None) => (None, None, false),
        };

    if let Some(title) = headline_opt.as_deref() {
        let title_widget = egui::Label::new(
            RichText::new(truncate_chars(title, 140))
                .size(13.8)
                .color(text_col)
                .strong(),
        )
        .wrap()
        .sense(if primary_url.is_some() {
            Sense::click()
        } else {
            Sense::hover()
        });
        let resp = ui.add(title_widget);
        if let Some(u) = primary_url {
            let resp = resp
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(u);
            if resp.clicked() {
                let _ = open_external_url(u);
            }
            attach_url_copy_menu(&resp, u);
        }
        rendered_any_top = true;
    }

    if let Some(desc) = body_desc_opt
        .as_deref()
        .filter(|d| Some(*d) != headline_opt.as_deref())
    {
        if headline_opt.is_some() {
            ui.add_space(4.0);
        }
        let (desc_size, desc_col) = if primary_body_only {
            (13.2, text_col)
        } else {
            (12.6, meta_col)
        };
        let desc_widget = egui::Label::new(
            RichText::new(truncate_chars(desc, 900))
                .size(desc_size)
                .color(desc_col),
        )
        .wrap()
        .sense(if primary_url.is_some() {
            Sense::click()
        } else {
            Sense::hover()
        });
        let resp = ui.add(desc_widget);
        if let Some(u) = primary_url {
            let resp = resp
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(u);
            if resp.clicked() {
                let _ = open_external_url(u);
            }
            attach_url_copy_menu(&resp, u);
        }
        rendered_any_top = true;
    }

    let list_items: &[crate::chat::OaCardItem] = if skip_first_item && !card.items.is_empty() {
        &card.items[1..]
    } else {
        &card.items[..]
    };

    for (item_idx, item) in list_items.iter().enumerate() {
        let item_title = normalize_oa_card_copy(&item.title);
        let item_desc = normalize_oa_card_copy(&item.description);
        let item_thumb = item
            .thumb
            .as_deref()
            .map(str::trim)
            .filter(|u| is_openable_oa_url(u));
        if item_title.is_empty() && item_desc.is_empty() && item_thumb.is_none() {
            continue;
        }
        if rendered_any_top || item_idx > 0 {
            ui.add_space(6.0);
            render_oa_divider(ui, card_width, pal);
            ui.add_space(6.0);
        }
        let item_url = item
            .url
            .as_deref()
            .map(str::trim)
            .filter(|u| is_openable_oa_url(u))
            .or(primary_url);

        let thumb_dim = 50.0_f32;
        let show_thumb_slot = item_thumb.is_some() && card_width >= 160.0;
        let text_col_w = if show_thumb_slot {
            (card_width - thumb_dim - 10.0).max(70.0)
        } else {
            card_width
        };

        let row_resp = ui.horizontal_top(|ui| {
            ui.set_width(card_width);
            ui.vertical(|ui| {
                ui.set_width(text_col_w);
                if !item_title.is_empty() {
                    let lbl = ui.add(
                        egui::Label::new(
                            RichText::new(truncate_chars(&item_title, 110))
                                .size(13.0)
                                .color(text_col)
                                .strong(),
                        )
                        .wrap()
                        .sense(if item_url.is_some() {
                            Sense::click()
                        } else {
                            Sense::hover()
                        }),
                    );
                    if let Some(u) = item_url {
                        let lbl = lbl
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .on_hover_text(u);
                        if lbl.clicked() {
                            let _ = open_external_url(u);
                        }
                        attach_url_copy_menu(&lbl, u);
                    }
                }
                if !item_desc.is_empty() && item_desc != item_title {
                    ui.add_space(2.0);
                    let dlbl = ui.add(
                        egui::Label::new(
                            RichText::new(truncate_chars(&item_desc, 120))
                                .size(11.8)
                                .color(meta_col),
                        )
                        .wrap()
                        .sense(if item_url.is_some() {
                            Sense::click()
                        } else {
                            Sense::hover()
                        }),
                    );
                    if let Some(u) = item_url {
                        let dlbl = dlbl
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .on_hover_text(u);
                        if dlbl.clicked() {
                            let _ = open_external_url(u);
                        }
                        attach_url_copy_menu(&dlbl, u);
                    }
                }
            });

            if show_thumb_slot {
                if let Some(t_url) = item_thumb {
                    let tkey = crate::gui::thumb_cache_key(t_url);
                    crate::gui::queue_sticker_fetch(
                        sticker_textures,
                        loading_stickers,
                        failed_stickers,
                        tkey.clone(),
                        t_url.to_string(),
                    );
                    let tex_valid = sticker_textures
                        .get(&tkey)
                        .filter(|tex| tex.size()[0] > 2 && tex.size()[1] > 2);
                    let has_fail = failed_stickers.contains_key(&tkey);
                    let item_exhausted =
                        has_fail && crate::gui::is_sticker_fetch_exhausted(failed_stickers, &tkey);
                    match classify_oa_banner_state(tex_valid.is_some(), has_fail, item_exhausted) {
                        OaBannerState::Loaded => {
                            if let Some(tex) = tex_valid {
                                crate::gui::mark_texture_used(&tkey);
                                let [tw, th] = tex.size();
                                let img = egui::Image::new(tex)
                                    .fit_to_exact_size(Vec2::splat(thumb_dim))
                                    .maintain_aspect_ratio(false)
                                    .uv(cover_uv(tw as f32, th as f32))
                                    .corner_radius(CornerRadius::same(6))
                                    .sense(if item_url.is_some() {
                                        Sense::click()
                                    } else {
                                        Sense::hover()
                                    });
                                let r = ui.add(img);
                                if let Some(u) = item_url {
                                    let r = r
                                        .on_hover_cursor(CursorIcon::PointingHand)
                                        .on_hover_text(u);
                                    if r.clicked() {
                                        let _ = open_external_url(u);
                                    }
                                    attach_url_copy_menu(&r, u);
                                }
                            }
                        }
                        OaBannerState::Loading => {
                            let (r, resp) = ui.allocate_exact_size(
                                Vec2::splat(thumb_dim),
                                if item_url.is_some() {
                                    Sense::click()
                                } else {
                                    Sense::hover()
                                },
                            );
                            ui.painter().rect_filled(
                                r,
                                CornerRadius::same(6),
                                pal.bg_input_track,
                            );
                            ui.painter().rect_stroke(
                                r,
                                CornerRadius::same(6),
                                Stroke::new(1.0_f32, pal.border),
                                egui::StrokeKind::Middle,
                            );
                            draw_icon_image(ui.painter(), r.center(), 16.0, pal.text_muted);
                            if let Some(u) = item_url {
                                let resp = resp
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .on_hover_text(u);
                                if resp.clicked() {
                                    let _ = open_external_url(u);
                                }
                            }
                        }
                        OaBannerState::Retrying | OaBannerState::Failed => {
                            let (r, resp) =
                                ui.allocate_exact_size(Vec2::splat(thumb_dim), Sense::click());
                            ui.painter().rect_filled(
                                r,
                                CornerRadius::same(6),
                                pal.bg_input_track,
                            );
                            ui.painter().rect_stroke(
                                r,
                                CornerRadius::same(6),
                                Stroke::new(
                                    1.0_f32,
                                    if resp.hovered() {
                                        pal.primary
                                    } else {
                                        pal.border
                                    },
                                ),
                                egui::StrokeKind::Middle,
                            );
                            draw_icon_refresh(ui.painter(), r.center(), 15.0, pal.text_muted);
                            if resp
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .on_hover_text("Thử tải lại ảnh")
                                .clicked()
                            {
                                action = Some(BubbleAction::RetryMediaFetch {
                                    key: tkey,
                                    url: t_url.to_string(),
                                });
                            }
                        }
                    }
                }
            }
        });
        if item_url.is_some() {
            let row_click = ui.interact(
                row_resp.response.rect,
                Id::new(("oa_item", &msg.id, msg.ts, item_idx)),
                Sense::hover(),
            );
            if row_click.hovered() {
                ui.painter().rect_filled(
                    row_resp.response.rect.expand(2.0),
                    CornerRadius::same(6),
                    pal.bg_hover,
                );
            }
        }
        rendered_any_top = true;
    }

    let visible_buttons: Vec<&crate::chat::OaCardButton> = card
        .buttons
        .iter()
        .filter(|b| !b.label.trim().is_empty())
        .collect();
    if !visible_buttons.is_empty() {
        let first_openable_idx = visible_buttons
            .iter()
            .position(|b| resolve_oa_button_url(b, primary_url).is_some());
        if rendered_any_top {
            ui.add_space(7.0);
            render_oa_divider(ui, card_width, pal);
            ui.add_space(7.0);
        }
        let compact_row = visible_buttons.len() <= 2
            && card_width >= 240.0
            && visible_buttons
                .iter()
                .all(|b| b.label.trim().chars().count() <= 18);
        if compact_row {
            let btn_w = if visible_buttons.len() == 1 {
                Some(card_width)
            } else {
                Some(((card_width - 6.0) * 0.5).max(80.0))
            };
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                for (btn_idx, btn) in visible_buttons.iter().enumerate() {
                    let is_primary = first_openable_idx == Some(btn_idx);
                    render_oa_action_button(ui, btn, primary_url, pal, btn_w, is_primary);
                }
            });
        } else {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 5.0;
                for (btn_idx, btn) in visible_buttons.iter().enumerate() {
                    let is_primary = first_openable_idx == Some(btn_idx);
                    render_oa_action_button(ui, btn, primary_url, pal, Some(card_width), is_primary);
                }
            });
        }
    } else if let Some(u) = primary_url {
        if rendered_any_top {
            ui.add_space(7.0);
            render_oa_divider(ui, card_width, pal);
            ui.add_space(6.0);
        } else {
            ui.add_space(4.0);
        }
        let (frect, fresp) =
            ui.allocate_exact_size(Vec2::new(card_width, 26.0_f32), Sense::click());
        if fresp.hovered() {
            ui.painter()
                .rect_filled(frect, CornerRadius::same(6), pal.bg_hover);
        }
        let inner = frect.shrink2(Vec2::new(4.0, 0.0));
        let fclip = ui.painter().with_clip_rect(inner);
        let cta_label = if card_width >= 200.0 {
            "Xem chi tiết"
        } else {
            "Chi tiết"
        };
        let cta_w = ui.fonts_mut(|f| {
            f.layout_no_wrap(cta_label.to_string(), FontId::proportional(12.2), pal.link_text)
                .size()
                .x
        });
        fclip.text(
            Pos2::new(inner.left(), inner.center().y),
            egui::Align2::LEFT_CENTER,
            cta_label,
            FontId::proportional(12.2),
            pal.link_text,
        );
        fclip.text(
            Pos2::new(inner.right(), inner.center().y),
            egui::Align2::RIGHT_CENTER,
            lucide::EXTERNAL_LINK,
            FontId::proportional(12.0),
            pal.link_text,
        );
        let domain = extract_clean_domain(u);
        let dom_space = inner.width() - cta_w - 28.0;
        if dom_space >= 48.0 && !domain.is_empty() {
            let dom_clip = ui.painter().with_clip_rect(Rect::from_min_max(
                Pos2::new(inner.left() + cta_w + 10.0, inner.top()),
                Pos2::new((inner.right() - 18.0).max(inner.left() + cta_w + 10.0), inner.bottom()),
            ));
            dom_clip.text(
                Pos2::new(inner.right() - 18.0, inner.center().y),
                egui::Align2::RIGHT_CENTER,
                truncate_chars(&domain, 28).as_ref(),
                FontId::proportional(11.5),
                meta_col,
            );
        }
        let fresp = fresp
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(u);
        if fresp.clicked() {
            let _ = open_external_url(u);
        }
        attach_url_copy_menu(&fresp, u);
    }
    action
}

fn render_oa_action_button(
    ui: &mut egui::Ui,
    btn: &crate::chat::OaCardButton,
    fallback_url: Option<&str>,
    pal: &ThemePalette,
    full_width: Option<f32>,
    is_primary: bool,
) {
    let label = truncate_chars(btn.label.trim(), 42);
    let target_url = resolve_oa_button_url(btn, fallback_url);

    let (fill, stroke, txt_col) = if target_url.is_some() && is_primary {
        (pal.primary, Stroke::NONE, pal.primary_fg)
    } else if target_url.is_some() {
        (
            pal.bg_elevated,
            Stroke::new(1.0_f32, pal.border),
            pal.text_primary,
        )
    } else {
        (
            pal.bg_input_track,
            Stroke::new(1.0_f32, pal.border),
            pal.text_muted,
        )
    };
    let mut widget = egui::Button::new(RichText::new(label.as_ref()).size(12.4).color(txt_col).strong())
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(8));
    if let Some(w) = full_width {
        widget = widget.min_size(Vec2::new(w.max(0.0), 30.0));
    } else {
        widget = widget.min_size(Vec2::new(72.0, 30.0));
    }
    let resp = ui.add(widget);
    if let Some(u) = target_url {
        let resp = resp
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(u);
        if resp.clicked() {
            let _ = open_external_url(u);
        }
        attach_url_copy_menu(&resp, u);
    } else {
        let tip = btn
            .action
            .as_deref()
            .filter(|a| !a.trim().is_empty())
            .map(|a| format!("Thao tác Zalo OA ({a}) — không có liên kết web trực tiếp"))
            .unwrap_or_else(|| "Thao tác Zalo OA — không có liên kết web trực tiếp".to_string());
        resp.on_hover_text(tip);
    }
}

/// Extensions supported by the in-app universal previewer (`doc_preview::is_previewable_ext`).
pub(super) fn previewable_ext(file_name: &str) -> bool {
    let ext = crate::chat::attachment_file_extension(file_name);
    crate::doc_preview::is_previewable_ext(&ext)
}

pub(super) fn render_doc_card(
    ui: &mut egui::Ui,
    msg: &ChatMessage,
    kind: AttachmentKind,
    file_name: &str,
    text_col: Color32,
    pal: &ThemePalette,
    preview: Option<&str>,
    preview_page: Option<(&TextureHandle, usize)>,
    preview_loading: bool,
    preview_error: Option<&str>,
) -> Option<BubbleAction> {
    let (icon, kind_label) = attachment_kind_label(kind);
    let mut action = None;
    let secondary_btn_fill = pal.bg_elevated;
    let secondary_btn_stroke = Stroke::new(1.0_f32, pal.border);

    let (badge_fill, flap_fill, badge_tag) = match kind {
        AttachmentKind::Pdf => (
            Color32::from_rgb(224, 67, 67),
            Color32::from_rgb(245, 130, 130),
            "PDF",
        ),
        AttachmentKind::Word => (
            Color32::from_rgb(43, 121, 247),
            Color32::from_rgb(122, 174, 255),
            "W",
        ),
        AttachmentKind::Excel => (
            Color32::from_rgb(33, 163, 102),
            Color32::from_rgb(104, 206, 155),
            "X",
        ),
        AttachmentKind::PowerPoint => (
            Color32::from_rgb(229, 91, 52),
            Color32::from_rgb(248, 152, 120),
            "P",
        ),
        AttachmentKind::Archive => (
            Color32::from_rgb(217, 155, 38),
            Color32::from_rgb(242, 202, 118),
            "Z",
        ),
        AttachmentKind::Text => (
            Color32::from_rgb(100, 116, 139),
            Color32::from_rgb(156, 172, 194),
            "T",
        ),
        _ => (
            Color32::from_rgb(79, 107, 240),
            Color32::from_rgb(144, 164, 250),
            "",
        ),
    };

    let can_fetch_preview = preview.is_none()
        && preview_page.is_none()
        && !preview_loading
        && preview_error.is_none()
        && previewable_ext(file_name);

    let trigger_open = |action: &mut Option<BubbleAction>| {
        if preview.is_some() || preview_page.is_some() {
            *action = Some(BubbleAction::OpenDocViewer {
                msg_id: msg.id.clone(),
                file_name: file_name.to_string(),
            });
            return;
        }
        if previewable_ext(file_name) {
            if let Some(url) = msg.link_url.as_deref().filter(|u| !u.is_empty()) {
                *action = Some(BubbleAction::FetchDocPreview {
                    url: url.to_string(),
                    file_name: file_name.to_string(),
                    msg_id: msg.id.clone(),
                });
                return;
            }
        }
        if let Some(url) = attachment_download_target(msg) {
            *action = Some(BubbleAction::DownloadFile {
                url: url.to_string(),
                file_name: file_name.to_string(),
            });
        }
    };

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(12.0, 0.0);

        let (badge_rect, badge_resp) =
            ui.allocate_exact_size(Vec2::new(40.0, 44.0), Sense::click());
        let p = ui.painter();
        let fold = 11.0_f32;
        let r = 5.0_f32;
        let bl = badge_rect.left();
        let bt = badge_rect.top();
        let br = badge_rect.right();
        let bb = badge_rect.bottom();
        let body_pts = vec![
            Pos2::new(bl + r, bt),
            Pos2::new(br - fold, bt),
            Pos2::new(br, bt + fold),
            Pos2::new(br, bb - r),
            Pos2::new(br - r, bb),
            Pos2::new(bl + r, bb),
            Pos2::new(bl, bb - r),
            Pos2::new(bl, bt + r),
        ];
        p.add(egui::Shape::convex_polygon(body_pts, badge_fill, Stroke::NONE));
        let flap_pts = vec![
            Pos2::new(br - fold, bt),
            Pos2::new(br, bt + fold),
            Pos2::new(br - fold, bt + fold),
        ];
        p.add(egui::Shape::convex_polygon(flap_pts, flap_fill, Stroke::NONE));
        let tag_center = Pos2::new(badge_rect.center().x, badge_rect.center().y + 3.0);
        if badge_tag.is_empty() {
            draw_lucide_icon(p, tag_center, icon, 18.0, Color32::WHITE);
        } else {
            let tag_sz = if badge_tag.len() > 2 { 10.5 } else { 18.0 };
            p.text(
                tag_center,
                egui::Align2::CENTER_CENTER,
                badge_tag,
                FontId::new(tag_sz, font_family_semibold()),
                Color32::WHITE,
            );
        }
        if badge_resp
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text("Mở tập tin")
            .clicked()
        {
            trigger_open(&mut action);
        }

        let dl_reserve = 38.0_f32;
        let text_max_w = (ui.available_width() - dl_reserve).max(120.0);
        ui.allocate_ui_with_layout(
            Vec2::new(text_max_w, 44.0),
            Layout::top_down(Align::Min),
            |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(0.0, 4.0);
                let display_name = truncate_chars(file_name, 52);
                let name_resp = ui
                    .add(
                        egui::Label::new(
                            RichText::new(display_name)
                                .font(FontId::new(13.5, font_family_semibold()))
                                .color(text_col),
                        )
                        .wrap()
                        .sense(Sense::click()),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text(format!("{file_name}\nNhấn để mở tập tin"));
                if name_resp.clicked() {
                    trigger_open(&mut action);
                }

                let ext = crate::chat::attachment_file_extension(file_name).to_ascii_uppercase();
                let size_str = msg
                    .link_desc
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| {
                        !s.is_empty()
                            && (s.ends_with(" B")
                                || s.ends_with(" KB")
                                || s.ends_with(" MB")
                                || s.ends_with(" GB"))
                    });
                let meta = if let Some(sz) = size_str {
                    if ext.is_empty() {
                        sz.to_string()
                    } else {
                        format!("{sz} · {ext}")
                    }
                } else if ext.is_empty() || kind_label.to_ascii_uppercase().contains(&ext) {
                    kind_label.to_string()
                } else if kind_label.eq_ignore_ascii_case("Bài thuyết trình") {
                    format!("{kind_label} {ext}")
                } else {
                    format!("{kind_label} · {ext}")
                };

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 0.0);
                    ui.label(
                        RichText::new(meta)
                            .size(12.0)
                            .color(text_col.linear_multiply(0.68)),
                    );
                    if can_fetch_preview {
                        let prev_resp = ui
                            .add(
                                egui::Label::new(
                                    RichText::new("Xem trước")
                                        .size(12.0)
                                        .color(pal.primary_hover),
                                )
                                .sense(Sense::click()),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .on_hover_text("Xem trước trang tài liệu ngay trong app");
                        if prev_resp.clicked() {
                            if let Some(url) = msg.link_url.as_deref().filter(|u| !u.is_empty()) {
                                action = Some(BubbleAction::FetchDocPreview {
                                    url: url.to_string(),
                                    file_name: file_name.to_string(),
                                    msg_id: msg.id.clone(),
                                });
                            }
                        }
                    }
                });
            },
        );

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let (dl_rect, dl_resp) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
            ui.painter().rect_filled(
                dl_rect,
                CornerRadius::same(6),
                if dl_resp.hovered() {
                    pal.bg_hover
                } else {
                    Color32::TRANSPARENT
                },
            );
            ui.painter().rect_stroke(
                dl_rect,
                CornerRadius::same(6),
                Stroke::new(
                    1.0_f32,
                    if dl_resp.hovered() {
                        pal.text_muted
                    } else {
                        pal.border
                    },
                ),
                egui::StrokeKind::Inside,
            );
            draw_lucide_icon(
                ui.painter(),
                dl_rect.center(),
                lucide::DOWNLOAD,
                15.0,
                if dl_resp.hovered() {
                    pal.text_primary
                } else {
                    pal.text_secondary
                },
            );
            if dl_resp
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text("Lưu về máy")
                .clicked()
            {
                if let Some(url) = attachment_download_target(msg) {
                    action = Some(BubbleAction::DownloadFile {
                        url: url.to_string(),
                        file_name: file_name.to_string(),
                    });
                }
            }
        });
    });

    if let Some((page_tex, total_pages)) = preview_page {
        ui.add_space(6.0);
        let [tw, th] = page_tex.size();
        let avail_w = ui.available_width().clamp(160.0, 320.0);
        let aspect = (th.max(1) as f32) / (tw.max(1) as f32);
        let disp_h = (avail_w * aspect).clamp(110.0, 260.0);
        let disp_w = (disp_h / aspect).min(avail_w).max(120.0);
        let frame_resp = egui::Frame::NONE
            .fill(Color32::WHITE)
            .corner_radius(CornerRadius::same(8))
            .stroke(Stroke::new(1.0_f32, pal.border))
            .show(ui, |ui| {
                ui.add(
                    egui::Image::new(page_tex)
                        .fit_to_exact_size(Vec2::new(disp_w, disp_h))
                        .corner_radius(CornerRadius::same(8))
                        .sense(Sense::click()),
                )
            });
        let badge_txt = if total_pages > 1 {
            format!("Trang 1 / {total_pages}")
        } else {
            "Trang 1".to_string()
        };
        let pill_rect = Rect::from_min_size(
            Pos2::new(
                frame_resp.response.rect.right() - 78.0,
                frame_resp.response.rect.bottom() - 24.0,
            ),
            Vec2::new(72.0, 18.0),
        );
        ui.painter().rect_filled(
            pill_rect,
            CornerRadius::same(6),
            Color32::from_rgba_unmultiplied(15, 23, 42, 200),
        );
        ui.painter().text(
            pill_rect.center(),
            egui::Align2::CENTER_CENTER,
            badge_txt,
            FontId::proportional(10.5),
            Color32::WHITE,
        );
        if frame_resp
            .inner
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text("Bấm để mở trình xem tài liệu đầy đủ")
            .clicked()
        {
            action = Some(BubbleAction::OpenDocViewer {
                msg_id: msg.id.clone(),
                file_name: file_name.to_string(),
            });
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let full_resp = ui
                .add(
                    egui::Button::new(
                        RichText::new("Xem đầy đủ").size(12.0).color(pal.text_primary),
                    )
                    .fill(secondary_btn_fill)
                    .stroke(secondary_btn_stroke)
                    .corner_radius(CornerRadius::same(8))
                    .min_size(Vec2::new(92.0, 26.0)),
                )
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text("Mở trình xem trang đầy đủ trong app");
            if full_resp.clicked() {
                action = Some(BubbleAction::OpenDocViewer {
                    msg_id: msg.id.clone(),
                    file_name: file_name.to_string(),
                });
            }
        });
    } else if let Some(text) = preview {
        let snippet = crate::doc_preview::snippet_lines(text, 6);
        ui.add_space(4.0);
        if !snippet.trim().is_empty() {
            egui::Frame::NONE
                .fill(pal.bg_input)
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(10, 8))
                .stroke(Stroke::new(1.0_f32, pal.border))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(
                            snippet
                                .lines()
                                .map(|line| {
                                    let trimmed = line.trim();
                                    if (trimmed.starts_with("---") && trimmed.ends_with("---"))
                                        || (trimmed.starts_with("===") && trimmed.ends_with("==="))
                                    {
                                        format!("• {}", trimmed.trim_matches(['-', '=', ' ']))
                                    } else {
                                        line.to_string()
                                    }
                                })
                                .collect::<Vec<_>>()
                                .join("\n"),
                        )
                        .size(11.5)
                        .color(text_col.linear_multiply(0.8)),
                    );
                });
            ui.add_space(4.0);
        }
        ui.horizontal(|ui| {
            let full_resp = ui
                .add(
                    egui::Button::new(
                        RichText::new("Xem đầy đủ").size(12.0).color(pal.text_primary),
                    )
                    .fill(secondary_btn_fill)
                    .stroke(secondary_btn_stroke)
                    .corner_radius(CornerRadius::same(8))
                    .min_size(Vec2::new(92.0, 26.0)),
                )
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text("Mở toàn bộ nội dung trong app");
            if full_resp.clicked() {
                action = Some(BubbleAction::OpenDocViewer {
                    msg_id: msg.id.clone(),
                    file_name: file_name.to_string(),
                });
            }
        });
    } else if preview_loading {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(
                RichText::new("Đang dựng bản xem trước…")
                    .size(12.0)
                    .color(text_col.linear_multiply(0.7)),
            );
        });
    } else if let Some(err) = preview_error {
        ui.add_space(4.0);
        ui.label(
            RichText::new(format!("Lỗi: {err}"))
                .size(12.0)
                .color(pal.danger_text),
        );
    }
    ui.add_space(4.0);
    action
}
