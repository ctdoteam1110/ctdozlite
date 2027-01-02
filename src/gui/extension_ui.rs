//! Native `egui` Host UI Kit (`UiNode` renderer), Extension Sidebar Tab view,
//! Permission Consent Modal, and Extensions Manager Settings UI.

use super::theme::{font_family_semibold, lucide, parse_hex_color, ThemePalette};
use crate::extension_host::{ExtensionRuntimeStatus, UiNode};
use crate::extension_manifest::{ExtensionRegistry, ExtensionTier, RegisteredExtension};
use crate::extension_store::StoreIndex;
use eframe::egui::{
    self, Align, Color32, CornerRadius, CursorIcon, FontId, Id, Layout, Margin, Pos2, Rect,
    RichText, Sense, Stroke, Vec2,
};
use std::collections::HashMap;

/// Action emitted by the Extensions Manager UI in Settings.
pub(super) enum ExtensionUiAction {
    ToggleEnable { ext_id: String, enable: bool },
    RequestConsent { ext_id: String },
    RestartSidecar { ext_id: String },
    Uninstall { ext_id: String },
    ReloadAll,
    OpenExtensionsFolder,
    FetchStoreIndex,
    InstallFromStore { entry_id: String },
    OpenExternalUrl(String),
}

/// View state for the Community Extension Marketplace section.
pub(super) struct ExtensionStoreUiState<'a> {
    pub index: Option<&'a StoreIndex>,
    pub loading: bool,
    pub error: Option<&'a str>,
    pub search: &'a mut String,
    pub category: &'a mut String,
    pub installing_ids: &'a std::collections::HashSet<String>,
}

/// Render a declarative [`UiNode`] tree natively in `egui` using `pal`.
/// Returns `Some(action_id)` when the user clicks a button/list item or presses Enter in a `TextInput`.
pub(super) fn render_ui_node(
    ui: &mut egui::Ui,
    node: &UiNode,
    pal: &ThemePalette,
    fields: &mut HashMap<String, String>,
) -> Option<String> {
    let mut triggered: Option<String> = None;
    match node {
        UiNode::Column { children } => {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                for ch in children {
                    if let Some(act) = render_ui_node(ui, ch, pal, fields) {
                        triggered = Some(act);
                    }
                }
            });
        }
        UiNode::Row { children } => {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                for ch in children {
                    if let Some(act) = render_ui_node(ui, ch, pal, fields) {
                        triggered = Some(act);
                    }
                }
            });
        }
        UiNode::Split {
            left_width,
            left,
            right,
        } => {
            let avail = ui.available_size();
            let lw = f32::from(*left_width).clamp(160.0, (avail.x * 0.45).max(160.0));
            let rw = (avail.x - lw - 12.0).max(180.0);
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    Vec2::new(lw, avail.y.max(200.0)),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.set_min_width(lw);
                        ui.set_max_width(lw);
                        if let Some(act) = render_ui_node(ui, left, pal, fields) {
                            triggered = Some(act);
                        }
                    },
                );
                let (sep_rect, _) =
                    ui.allocate_exact_size(Vec2::new(1.0, avail.y.max(200.0)), Sense::hover());
                ui.painter()
                    .rect_filled(sep_rect, CornerRadius::ZERO, pal.border);
                ui.add_space(6.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(rw, avail.y.max(200.0)),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.set_min_width(rw);
                        ui.set_max_width(rw);
                        if let Some(act) = render_ui_node(ui, right, pal, fields) {
                            triggered = Some(act);
                        }
                    },
                );
            });
        }
        UiNode::Scroll { id, children } => {
            let salt = if id.is_empty() { "ext_scroll" } else { id.as_str() };
            egui::ScrollArea::vertical()
                .id_salt(("ext_ui_scroll", salt))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for ch in children {
                        if let Some(act) = render_ui_node(ui, ch, pal, fields) {
                            triggered = Some(act);
                        }
                    }
                });
        }
        UiNode::Card { children } => {
            egui::Frame::NONE
                .fill(pal.bg_elevated)
                .stroke(Stroke::new(1.0_f32, pal.border))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(12))
                .show(ui, |ui| {
                    for ch in children {
                        if let Some(act) = render_ui_node(ui, ch, pal, fields) {
                            triggered = Some(act);
                        }
                    }
                });
        }
        UiNode::Divider => {
            ui.separator();
        }
        UiNode::Heading { text } => {
            ui.label(
                RichText::new(text)
                    .font(FontId::new(15.5, font_family_semibold()))
                    .color(pal.text_primary),
            );
        }
        UiNode::Text { text } => {
            ui.add(
                egui::Label::new(RichText::new(text).size(13.5).color(pal.text_primary)).wrap(),
            );
        }
        UiNode::Muted { text } => {
            ui.add(
                egui::Label::new(RichText::new(text).size(12.0).color(pal.text_secondary)).wrap(),
            );
        }
        UiNode::Badge { text } => {
            egui::Frame::NONE
                .fill(pal.soft_tint(pal.primary))
                .stroke(Stroke::new(1.0_f32, pal.soft_stroke(pal.primary)))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::symmetric(8, 3))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(text)
                            .size(11.5)
                            .color(pal.primary_hover)
                            .strong(),
                    );
                });
        }
        UiNode::Banner { text, tone } => {
            let accent = match tone.as_str() {
                "danger" | "error" => pal.danger,
                "warning" => pal.warning,
                "success" => pal.accent_online,
                _ => pal.primary,
            };
            egui::Frame::NONE
                .fill(pal.soft_tint(accent))
                .stroke(Stroke::new(1.0_f32, pal.soft_stroke(accent)))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.add(egui::Label::new(RichText::new(text).size(12.5).color(pal.text_primary)).wrap());
                });
        }
        UiNode::EmptyState { title, subtitle } => {
            ui.vertical_centered(|ui| {
                ui.add_space(36.0);
                ui.label(
                    RichText::new(title)
                        .font(FontId::new(15.0, font_family_semibold()))
                        .color(pal.text_primary),
                );
                if !subtitle.is_empty() {
                    ui.add_space(6.0);
                    ui.label(RichText::new(subtitle).size(12.5).color(pal.text_secondary));
                }
            });
        }
        UiNode::ListItem {
            id: _,
            title,
            subtitle,
            meta,
            badge,
            selected,
            action_id,
        } => {
            let w = ui.available_width().max(120.0);
            let h = if subtitle.is_empty() { 38.0 } else { 54.0 };
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
            let fill = if *selected {
                pal.bg_selected
            } else if resp.hovered() {
                pal.bg_hover
            } else {
                Color32::TRANSPARENT
            };
            ui.painter().rect_filled(rect, CornerRadius::same(8), fill);
            ui.painter().text(
                Pos2::new(rect.left() + 10.0, rect.top() + 15.0),
                egui::Align2::LEFT_CENTER,
                title,
                FontId::new(13.0, font_family_semibold()),
                pal.text_primary,
            );
            if !meta.is_empty() {
                ui.painter().text(
                    Pos2::new(rect.right() - 10.0, rect.top() + 15.0),
                    egui::Align2::RIGHT_CENTER,
                    meta,
                    FontId::proportional(11.0),
                    pal.text_muted,
                );
            }
            if !subtitle.is_empty() {
                ui.painter().text(
                    Pos2::new(rect.left() + 10.0, rect.top() + 36.0),
                    egui::Align2::LEFT_CENTER,
                    subtitle,
                    FontId::proportional(11.5),
                    pal.text_secondary,
                );
            }
            if !badge.is_empty() {
                let bc = Pos2::new(rect.right() - 18.0, rect.bottom() - 16.0);
                ui.painter().circle_filled(bc, 9.0, pal.primary);
                ui.painter().text(
                    bc,
                    egui::Align2::CENTER_CENTER,
                    badge,
                    FontId::new(10.0, font_family_semibold()),
                    pal.primary_fg,
                );
            }
            if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                triggered = Some(action_id.clone());
            }
        }
        UiNode::Button {
            label,
            variant,
            action_id,
        } => {
            let is_primary = variant == "primary";
            let is_danger = variant == "danger";
            let btn = egui::Button::new(
                RichText::new(label)
                    .size(12.5)
                    .color(if is_primary {
                        pal.primary_fg
                    } else if is_danger {
                        pal.danger_text
                    } else {
                        pal.text_primary
                    })
                    .strong(),
            )
            .fill(if is_primary {
                pal.primary
            } else if is_danger {
                pal.soft_tint(pal.danger)
            } else {
                pal.bg_elevated
            })
            .stroke(Stroke::new(
                1.0_f32,
                if is_primary {
                    pal.primary
                } else if is_danger {
                    pal.soft_stroke(pal.danger)
                } else {
                    pal.border
                },
            ))
            .corner_radius(CornerRadius::same(8))
            .min_size(Vec2::new(72.0, 30.0));
            if ui
                .add(btn)
                .on_hover_cursor(CursorIcon::PointingHand)
                .clicked()
            {
                triggered = Some(action_id.clone());
            }
        }
        UiNode::TextInput {
            field_id,
            placeholder,
            submit_action_id,
        } => {
            let buf = fields.entry(field_id.clone()).or_default();
            let resp = ui.add(
                egui::TextEdit::singleline(buf)
                    .hint_text(placeholder)
                    .desired_width(ui.available_width().clamp(140.0, 520.0))
                    .margin(Margin::symmetric(10, 7)),
            );
            if let Some(act) = submit_action_id {
                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    triggered = Some(act.clone());
                }
            }
        }
        UiNode::Toggle {
            field_id,
            label,
            value,
            action_id,
        } => {
            let cur = fields
                .get(field_id)
                .map(|s| s == "true")
                .unwrap_or(*value);
            let mut next = cur;
            if ui.checkbox(&mut next, label).changed() {
                fields.insert(
                    field_id.clone(),
                    if next { "true" } else { "false" }.to_string(),
                );
                triggered = Some(action_id.clone());
            }
        }
        UiNode::Grid {
            cols,
            rows,
            cell_size,
            style,
            cells,
        } => {
            let c_cnt = usize::from((*cols).clamp(1, 19));
            let r_cnt = usize::from((*rows).clamp(1, 19));
            let avail_w = ui.available_width().max(180.0);
            let is_chess = style == "chess";
            let is_xiangqi = style == "xiangqi";
            let is_caro = style == "caro";
            let coord_pad = if is_chess && c_cnt == 8 && r_cnt == 8 { 20.0 } else { 0.0 };
            let desired_cell = f32::from(*cell_size).clamp(22.0, 62.0);
            let cell = desired_cell
                .min(((avail_w - 28.0 - coord_pad) / c_cnt as f32).max(20.0))
                .floor();
            let board_w = cell * c_cnt as f32;
            let board_h = cell * r_cnt as f32;
            let alloc_size = Vec2::new(board_w + coord_pad, board_h + coord_pad);

            let frame_fill = if is_xiangqi || is_caro {
                if pal.is_dark {
                    Color32::from_rgb(56, 44, 32)
                } else {
                    Color32::from_rgb(236, 208, 165)
                }
            } else if is_chess {
                Color32::from_rgb(52, 42, 34)
            } else {
                pal.bg_elevated
            };
            let frame_stroke = if is_chess {
                Stroke::new(1.5_f32, Color32::from_rgb(108, 86, 66))
            } else {
                Stroke::new(1.5_f32, pal.border)
            };

            let total_w = alloc_size.x + 23.0;
            let left_pad = ((avail_w - total_w) * 0.5).max(0.0);
            ui.horizontal(|ui| {
                if left_pad > 0.0 {
                    ui.add_space(left_pad);
                }
                egui::Frame::NONE
                    .fill(frame_fill)
                    .stroke(frame_stroke)
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                    let (outer_rect, _) = ui.allocate_exact_size(alloc_size, Sense::hover());
                    let board_rect = Rect::from_min_size(
                        Pos2::new(outer_rect.left() + coord_pad, outer_rect.top()),
                        Vec2::new(board_w, board_h),
                    );
                    let painter = ui.painter();
                    let line_col = if is_xiangqi || is_caro {
                        if pal.is_dark {
                            Color32::from_rgba_unmultiplied(235, 205, 160, 125)
                        } else {
                            Color32::from_rgba_unmultiplied(110, 74, 38, 160)
                        }
                    } else {
                        pal.border.gamma_multiply(0.75)
                    };

                    if is_chess && c_cnt == 8 && r_cnt == 8 {
                        let coord_col = Color32::from_rgb(208, 198, 182);
                        let coord_font = FontId::proportional(11.0);
                        let files = ['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h'];
                        for (c, ch) in files.iter().enumerate() {
                            painter.text(
                                Pos2::new(
                                    board_rect.left() + (c as f32 + 0.5) * cell,
                                    board_rect.bottom() + coord_pad * 0.55,
                                ),
                                egui::Align2::CENTER_CENTER,
                                ch.to_string(),
                                coord_font.clone(),
                                coord_col,
                            );
                        }
                        for r in 0..8usize {
                            painter.text(
                                Pos2::new(
                                    outer_rect.left() + coord_pad * 0.45,
                                    board_rect.top() + (r as f32 + 0.5) * cell,
                                ),
                                egui::Align2::CENTER_CENTER,
                                (8 - r).to_string(),
                                coord_font.clone(),
                                coord_col,
                            );
                        }
                    }

                    if is_xiangqi && r_cnt == 10 && c_cnt == 9 {
                        let half = cell * 0.5;
                        for r in 0..r_cnt {
                            let y = board_rect.top() + r as f32 * cell + half;
                            painter.line_segment(
                                [
                                    Pos2::new(board_rect.left() + half, y),
                                    Pos2::new(board_rect.right() - half, y),
                                ],
                                Stroke::new(1.0_f32, line_col),
                            );
                        }
                        for c in 0..c_cnt {
                            let x = board_rect.left() + c as f32 * cell + half;
                            if c == 0 || c == c_cnt - 1 {
                                painter.line_segment(
                                    [
                                        Pos2::new(x, board_rect.top() + half),
                                        Pos2::new(x, board_rect.bottom() - half),
                                    ],
                                    Stroke::new(1.0_f32, line_col),
                                );
                            } else {
                                painter.line_segment(
                                    [
                                        Pos2::new(x, board_rect.top() + half),
                                        Pos2::new(x, board_rect.top() + 4.0 * cell + half),
                                    ],
                                    Stroke::new(1.0_f32, line_col),
                                );
                                painter.line_segment(
                                    [
                                        Pos2::new(x, board_rect.top() + 5.0 * cell + half),
                                        Pos2::new(x, board_rect.bottom() - half),
                                    ],
                                    Stroke::new(1.0_f32, line_col),
                                );
                            }
                        }
                        let pt_xq = |r: usize, c: usize| {
                            Pos2::new(
                                board_rect.left() + c as f32 * cell + half,
                                board_rect.top() + r as f32 * cell + half,
                            )
                        };
                        painter.line_segment([pt_xq(0, 3), pt_xq(2, 5)], Stroke::new(1.0_f32, line_col));
                        painter.line_segment([pt_xq(0, 5), pt_xq(2, 3)], Stroke::new(1.0_f32, line_col));
                        painter.line_segment([pt_xq(7, 3), pt_xq(9, 5)], Stroke::new(1.0_f32, line_col));
                        painter.line_segment([pt_xq(7, 5), pt_xq(9, 3)], Stroke::new(1.0_f32, line_col));
                        let river_y = board_rect.top() + 5.0 * cell;
                        painter.text(
                            Pos2::new(board_rect.center().x, river_y),
                            egui::Align2::CENTER_CENTER,
                            "Sở Hà  ·  Hán Giới",
                            FontId::proportional((cell * 0.34).clamp(9.0, 14.0)),
                            line_col,
                        );
                    }

                    for idx in 0..(c_cnt * r_cnt) {
                        let r = idx / c_cnt;
                        let c = idx % c_cnt;
                        let cell_rect = Rect::from_min_size(
                            Pos2::new(
                                board_rect.left() + c as f32 * cell,
                                board_rect.top() + r as f32 * cell,
                            ),
                            Vec2::splat(cell),
                        );
                        let cell_data = cells.get(idx);
                        let action_id = cell_data.map(|d| d.action_id.as_str()).unwrap_or("");
                        let resp = ui.interact(
                            cell_rect,
                            Id::new(("ext_grid_cell", r, c, action_id)),
                            if action_id.is_empty() {
                                Sense::hover()
                            } else {
                                Sense::click()
                            },
                        );

                        if is_chess {
                            let dark_sq = (r + c) % 2 == 1;
                            let sq_col = if dark_sq {
                                Color32::from_rgb(122, 152, 108)
                            } else {
                                Color32::from_rgb(240, 232, 210)
                            };
                            painter.rect_filled(cell_rect, CornerRadius::ZERO, sq_col);
                        } else if !is_xiangqi {
                            painter.rect_stroke(
                                cell_rect,
                                CornerRadius::ZERO,
                                Stroke::new(0.8_f32, line_col),
                                egui::StrokeKind::Inside,
                            );
                        }

                        if let Some(d) = cell_data {
                            if d.highlighted {
                                painter.rect_filled(
                                    cell_rect,
                                    CornerRadius::ZERO,
                                    Color32::from_rgba_unmultiplied(245, 198, 66, 105),
                                );
                            }
                            if d.selected {
                                painter.rect_filled(
                                    cell_rect,
                                    CornerRadius::ZERO,
                                    pal.primary.gamma_multiply(0.30),
                                );
                                painter.rect_stroke(
                                    cell_rect.shrink(1.0),
                                    CornerRadius::ZERO,
                                    Stroke::new(2.2_f32, pal.primary),
                                    egui::StrokeKind::Inside,
                                );
                            } else if resp.hovered() && !action_id.is_empty() {
                                painter.rect_filled(
                                    cell_rect,
                                    CornerRadius::ZERO,
                                    Color32::from_rgba_unmultiplied(255, 255, 255, 34),
                                );
                            }
                            if !d.label.is_empty() {
                                if is_xiangqi {
                                    let is_red = d.tone == "red";
                                    let piece_r = (cell * 0.42).max(8.0);
                                    let ring_col = if is_red {
                                        Color32::from_rgb(192, 36, 36)
                                    } else {
                                        Color32::from_rgb(30, 34, 42)
                                    };
                                    painter.circle_filled(
                                        cell_rect.center() + Vec2::new(0.0, 1.5),
                                        piece_r,
                                        Color32::from_rgba_unmultiplied(0, 0, 0, 65),
                                    );
                                    painter.circle_filled(
                                        cell_rect.center(),
                                        piece_r,
                                        Color32::from_rgb(249, 238, 212),
                                    );
                                    painter.circle_stroke(
                                        cell_rect.center(),
                                        piece_r,
                                        Stroke::new(1.8_f32, ring_col),
                                    );
                                    painter.circle_stroke(
                                        cell_rect.center(),
                                        (piece_r - 3.0).max(5.0),
                                        Stroke::new(0.9_f32, ring_col.gamma_multiply(0.6)),
                                    );
                                    painter.text(
                                        cell_rect.center(),
                                        egui::Align2::CENTER_CENTER,
                                        &d.label,
                                        FontId::new(
                                            (cell * 0.46).clamp(11.0, 22.0),
                                            font_family_semibold(),
                                        ),
                                        ring_col,
                                    );
                                } else if is_chess {
                                    draw_chess_piece_silhouette(
                                        painter,
                                        cell_rect.center(),
                                        cell,
                                        &d.label,
                                        d.tone == "white",
                                    );
                                } else {
                                    let fg = match d.tone.as_str() {
                                        "red" => Color32::from_rgb(239, 68, 68),
                                        "blue" => Color32::from_rgb(59, 130, 246),
                                        "black" => Color32::from_rgb(20, 24, 31),
                                        "white" => Color32::WHITE,
                                        "accent" => pal.primary,
                                        "muted" => pal.text_muted,
                                        _ => pal.text_primary,
                                    };
                                    painter.text(
                                        cell_rect.center(),
                                        egui::Align2::CENTER_CENTER,
                                        &d.label,
                                        FontId::new(
                                            (cell * 0.56).clamp(12.0, 28.0),
                                            font_family_semibold(),
                                        ),
                                        fg,
                                    );
                                }
                            }
                        }

                        if !action_id.is_empty()
                            && resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
                        {
                            triggered = Some(action_id.to_string());
                        }
                    }
                    });
            });
        }
    }
    triggered
}

fn draw_chess_piece_silhouette(
    painter: &egui::Painter,
    center: Pos2,
    sq_size: f32,
    kind: &str,
    is_white: bool,
) {
    let r = sq_size * 0.40;
    let (fill, outline) = if is_white {
        (
            Color32::from_rgb(252, 250, 245),
            Color32::from_rgb(30, 35, 42),
        )
    } else {
        (
            Color32::from_rgb(34, 38, 46),
            Color32::from_rgb(225, 222, 212),
        )
    };
    let pt = |nx: f32, ny: f32| Pos2::new(center.x + nx * r, center.y + ny * r);
    let stroke_w = (sq_size * 0.036).clamp(1.0, 1.8);
    let stroke = Stroke::new(stroke_w, outline);

    painter.circle_filled(
        Pos2::new(center.x, center.y + r * 0.72),
        r * 0.48,
        Color32::from_rgba_unmultiplied(15, 23, 42, 42),
    );

    let draw_base = || {
        painter.add(egui::Shape::convex_polygon(
            vec![
                pt(-0.58, 0.80),
                pt(0.58, 0.80),
                pt(0.48, 0.56),
                pt(-0.48, 0.56),
            ],
            fill,
            stroke,
        ));
        painter.add(egui::Shape::convex_polygon(
            vec![
                pt(-0.42, 0.56),
                pt(0.42, 0.56),
                pt(0.32, 0.36),
                pt(-0.32, 0.36),
            ],
            fill,
            stroke,
        ));
    };

    match kind {
        "K" => {
            painter.line_segment(
                [pt(0.0, -0.92), pt(0.0, -0.46)],
                Stroke::new(stroke_w * 1.4, outline),
            );
            painter.line_segment(
                [pt(-0.19, -0.73), pt(0.19, -0.73)],
                Stroke::new(stroke_w * 1.4, outline),
            );
            painter.add(egui::Shape::convex_polygon(
                vec![
                    pt(-0.22, -0.44),
                    pt(0.22, -0.44),
                    pt(0.34, -0.20),
                    pt(-0.34, -0.20),
                ],
                fill,
                stroke,
            ));
            painter.circle_filled(pt(-0.32, -0.02), r * 0.24, fill);
            painter.circle_stroke(pt(-0.32, -0.02), r * 0.24, stroke);
            painter.circle_filled(pt(0.32, -0.02), r * 0.24, fill);
            painter.circle_stroke(pt(0.32, -0.02), r * 0.24, stroke);
            painter.add(egui::Shape::convex_polygon(
                vec![
                    pt(-0.28, -0.24),
                    pt(0.28, -0.24),
                    pt(0.36, 0.36),
                    pt(-0.36, 0.36),
                ],
                fill,
                stroke,
            ));
            draw_base();
        }
        "Q" => {
            let tips = [
                (-0.62_f32, -0.42_f32),
                (-0.34, -0.58),
                (0.0, -0.70),
                (0.34, -0.58),
                (0.62, -0.42),
            ];
            let base_xs = [-0.46_f32, -0.20, 0.0, 0.20, 0.46];
            for (idx, (tx, ty)) in tips.iter().enumerate() {
                let bx = base_xs.get(idx).copied().unwrap_or(0.0);
                painter.add(egui::Shape::convex_polygon(
                    vec![pt(bx - 0.14, 0.12), pt(*tx, *ty), pt(bx + 0.14, 0.12)],
                    fill,
                    stroke,
                ));
                painter.circle_filled(pt(*tx, *ty - 0.06), r * 0.09, fill);
                painter.circle_stroke(pt(*tx, *ty - 0.06), r * 0.09, stroke);
            }
            painter.add(egui::Shape::convex_polygon(
                vec![
                    pt(-0.44, 0.02),
                    pt(0.44, 0.02),
                    pt(0.34, 0.36),
                    pt(-0.34, 0.36),
                ],
                fill,
                stroke,
            ));
            draw_base();
        }
        "R" => {
            painter.add(egui::Shape::convex_polygon(
                vec![
                    pt(-0.48, -0.34),
                    pt(0.48, -0.34),
                    pt(0.42, -0.10),
                    pt(-0.42, -0.10),
                ],
                fill,
                stroke,
            ));
            for cx in [-0.34_f32, 0.0, 0.34] {
                let merlon = Rect::from_min_max(pt(cx - 0.12, -0.62), pt(cx + 0.12, -0.34));
                painter.rect_filled(merlon, CornerRadius::ZERO, fill);
                painter.rect_stroke(merlon, CornerRadius::ZERO, stroke, egui::StrokeKind::Middle);
            }
            painter.add(egui::Shape::convex_polygon(
                vec![
                    pt(-0.34, -0.10),
                    pt(0.34, -0.10),
                    pt(0.38, 0.36),
                    pt(-0.38, 0.36),
                ],
                fill,
                stroke,
            ));
            draw_base();
        }
        "B" => {
            painter.circle_filled(pt(0.0, -0.76), r * 0.11, fill);
            painter.circle_stroke(pt(0.0, -0.76), r * 0.11, stroke);
            painter.add(egui::Shape::convex_polygon(
                vec![
                    pt(0.0, -0.66),
                    pt(0.32, -0.28),
                    pt(0.30, 0.02),
                    pt(0.18, 0.18),
                    pt(-0.18, 0.18),
                    pt(-0.30, 0.02),
                    pt(-0.32, -0.28),
                ],
                fill,
                stroke,
            ));
            painter.line_segment(
                [pt(-0.04, -0.38), pt(0.24, -0.12)],
                Stroke::new(stroke_w * 1.15, outline),
            );
            let collar = Rect::from_min_max(pt(-0.26, 0.18), pt(0.26, 0.36));
            painter.rect_filled(collar, CornerRadius::same(2), fill);
            painter.rect_stroke(collar, CornerRadius::same(2), stroke, egui::StrokeKind::Middle);
            draw_base();
        }
        "N" => {
            painter.add(egui::Shape::convex_polygon(
                vec![pt(-0.10, -0.68), pt(0.06, -0.44), pt(-0.14, -0.36)],
                fill,
                stroke,
            ));
            painter.add(egui::Shape::convex_polygon(
                vec![
                    pt(-0.10, -0.48),
                    pt(0.24, -0.40),
                    pt(0.46, -0.06),
                    pt(0.40, 0.36),
                    pt(-0.28, 0.36),
                    pt(-0.24, -0.06),
                ],
                fill,
                stroke,
            ));
            painter.add(egui::Shape::convex_polygon(
                vec![
                    pt(-0.12, -0.46),
                    pt(-0.52, -0.12),
                    pt(-0.54, 0.08),
                    pt(-0.28, 0.14),
                    pt(-0.02, -0.06),
                ],
                fill,
                stroke,
            ));
            painter.circle_filled(pt(-0.18, -0.22), (r * 0.065).max(1.2), outline);
            draw_base();
        }
        _ => {
            painter.circle_filled(pt(0.0, -0.36), r * 0.25, fill);
            painter.circle_stroke(pt(0.0, -0.36), r * 0.25, stroke);
            let collar = Rect::from_min_max(pt(-0.22, -0.10), pt(0.22, 0.02));
            painter.rect_filled(collar, CornerRadius::same(2), fill);
            painter.rect_stroke(collar, CornerRadius::same(2), stroke, egui::StrokeKind::Middle);
            painter.add(egui::Shape::convex_polygon(
                vec![
                    pt(-0.18, 0.02),
                    pt(0.18, 0.02),
                    pt(0.34, 0.56),
                    pt(-0.34, 0.56),
                ],
                fill,
                stroke,
            ));
            painter.add(egui::Shape::convex_polygon(
                vec![
                    pt(-0.46, 0.80),
                    pt(0.46, 0.80),
                    pt(0.38, 0.56),
                    pt(-0.38, 0.56),
                ],
                fill,
                stroke,
            ));
        }
    }
}

/// Render the full central view of an active sidecar extension tab (with Restart recovery on crash).
pub(super) fn render_extension_tab_view(
    ui: &mut egui::Ui,
    ext_name: &str,
    status: &ExtensionRuntimeStatus,
    tree: Option<&UiNode>,
    pal: &ThemePalette,
    fields: &mut HashMap<String, String>,
) -> (Option<String>, bool) {
    let mut ui_action: Option<String> = None;
    let mut restart_clicked = false;

    egui::Frame::NONE
        .fill(pal.bg_chat_canvas)
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            match status {
                ExtensionRuntimeStatus::Crashed(err) => {
                    ui.vertical_centered(|ui| {
                        ui.add_space(48.0);
                        ui.label(
                            RichText::new(format!("Tiện ích \"{ext_name}\" đã dừng bất ngờ"))
                                .font(FontId::new(15.5, font_family_semibold()))
                                .color(pal.danger_text),
                        );
                        ui.add_space(6.0);
                        ui.label(RichText::new(err).size(12.5).color(pal.text_secondary));
                        ui.add_space(14.0);
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Khởi động lại Extension")
                                        .size(13.0)
                                        .color(pal.primary_fg)
                                        .strong(),
                                )
                                .fill(pal.primary)
                                .corner_radius(CornerRadius::same(8))
                                .min_size(Vec2::new(180.0, 34.0)),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            restart_clicked = true;
                        }
                    });
                }
                ExtensionRuntimeStatus::Starting | ExtensionRuntimeStatus::Stopped => {
                    ui.vertical_centered(|ui| {
                        ui.add_space(48.0);
                        ui.spinner();
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new(format!("Đang khởi động tiện ích \"{ext_name}\"…"))
                                .size(13.5)
                                .color(pal.text_secondary),
                        );
                    });
                }
                ExtensionRuntimeStatus::Running => {
                    if let Some(node) = tree {
                        ui_action = render_ui_node(ui, node, pal, fields);
                    } else {
                        ui.vertical_centered(|ui| {
                            ui.add_space(48.0);
                            ui.spinner();
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new("Đang tải giao diện tiện ích…")
                                    .size(13.0)
                                    .color(pal.text_secondary),
                            );
                        });
                    }
                }
            }
        });

    (ui_action, restart_clicked)
}

/// Render the explicit Permission Consent Modal before enabling a Tier-2 sidecar extension.
/// Returns `Some(true)` on Approve, `Some(false)` on Cancel.
pub(super) fn render_permission_consent_modal(
    ctx: &egui::Context,
    ext: &RegisteredExtension,
    pal: &ThemePalette,
) -> Option<bool> {
    let mut decision: Option<bool> = None;
    egui::Window::new("Xác nhận quyền tiện ích mở rộng")
        .order(egui::Order::Tooltip)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .default_width(440.0)
        .show(ctx, |ui| {
            ui.label(
                RichText::new(format!(
                    "Bật tiện ích \"{}\" (v{})?",
                    ext.manifest.name, ext.manifest.version
                ))
                .font(FontId::new(14.5, font_family_semibold()))
                .color(pal.text_primary),
            );
            if !ext.manifest.author.is_empty() {
                ui.label(
                    RichText::new(format!("Tác giả: {}", ext.manifest.author))
                        .size(12.0)
                        .color(pal.text_secondary),
                );
            }
            ui.add_space(8.0);
            egui::Frame::NONE
                .fill(pal.soft_tint(pal.warning))
                .stroke(Stroke::new(1.0_f32, pal.soft_stroke(pal.warning)))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(
                                "Tiện ích Tier-2 chạy tiến trình riêng trên máy tính của bạn. \
                                 ctdozlite không truyền cookie/session Zalo cho tiện ích, nhưng chỉ nên \
                                 bật tiện ích từ nguồn bạn tin tưởng.",
                            )
                            .size(12.0)
                            .color(pal.text_primary),
                        )
                        .wrap(),
                    );
                });
            ui.add_space(10.0);
            ui.label(
                RichText::new("Quyền yêu cầu:")
                    .size(12.5)
                    .color(pal.text_secondary)
                    .strong(),
            );
            ui.add_space(4.0);
            if ext.manifest.permissions.is_empty() {
                ui.label(RichText::new("• Không yêu cầu quyền đặc biệt").size(12.0).color(pal.text_muted));
            } else {
                for perm in &ext.manifest.permissions {
                    ui.label(
                        RichText::new(format!("• {}", perm.label_vi()))
                            .size(12.0)
                            .color(pal.text_primary),
                    );
                }
            }
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                if ui
                    .add(
                        egui::Button::new(RichText::new("Hủy").size(12.5).color(pal.text_primary))
                            .fill(pal.bg_elevated)
                            .stroke(Stroke::new(1.0_f32, pal.border))
                            .corner_radius(CornerRadius::same(8))
                            .min_size(Vec2::new(88.0, 32.0)),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .clicked()
                {
                    decision = Some(false);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Cho phép & Bật")
                                    .size(12.5)
                                    .color(pal.primary_fg)
                                    .strong(),
                            )
                            .fill(pal.primary)
                            .corner_radius(CornerRadius::same(8))
                            .min_size(Vec2::new(130.0, 32.0)),
                        )
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                    {
                        decision = Some(true);
                    }
                });
            });
        });
    decision
}

/// Render the "Tiện ích mở rộng (Extensions)" section inside Settings -> Appearance.
pub(super) fn render_extensions_manager_section(
    ui: &mut egui::Ui,
    card_w: f32,
    registry: &ExtensionRegistry,
    statuses: &HashMap<String, ExtensionRuntimeStatus>,
    store_ui: ExtensionStoreUiState<'_>,
    pal: &ThemePalette,
) -> Option<ExtensionUiAction> {
    let mut action: Option<ExtensionUiAction> = None;

    ui.set_min_width(card_w);
    ui.set_max_width(card_w);

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
        if ui
            .add(
                egui::Button::new(
                    RichText::new(format!("{}  Tải lại tiện ích", lucide::REFRESH))
                        .size(12.0)
                        .color(pal.text_primary),
                )
                .fill(pal.bg_input)
                .stroke(Stroke::new(1.0_f32, pal.border))
                .corner_radius(CornerRadius::same(8))
                .min_size(Vec2::new(124.0, 30.0)),
            )
            .on_hover_cursor(CursorIcon::PointingHand)
            .clicked()
        {
            action = Some(ExtensionUiAction::ReloadAll);
        }
        if ui
            .add(
                egui::Button::new(
                    RichText::new(format!("{}  Mở thư mục plugin/extension/", lucide::FOLDER_OPEN))
                        .size(12.0)
                        .color(pal.text_primary),
                )
                .fill(pal.bg_input)
                .stroke(Stroke::new(1.0_f32, pal.border))
                .corner_radius(CornerRadius::same(8))
                .min_size(Vec2::new(150.0, 30.0)),
            )
            .on_hover_cursor(CursorIcon::PointingHand)
            .clicked()
        {
            action = Some(ExtensionUiAction::OpenExtensionsFolder);
        }
        let store_lbl = if store_ui.loading {
            "Đang tải kho cộng đồng…".to_string()
        } else {
            format!("{}  Khám phá kho cộng đồng", lucide::GLOBE)
        };
        if ui
            .add_enabled(
                !store_ui.loading,
                egui::Button::new(
                    RichText::new(store_lbl)
                        .size(12.0)
                        .color(pal.primary_fg)
                        .strong(),
                )
                .fill(pal.primary)
                .corner_radius(CornerRadius::same(8))
                .min_size(Vec2::new(160.0, 30.0)),
            )
            .on_hover_cursor(CursorIcon::PointingHand)
            .clicked()
        {
            action = Some(ExtensionUiAction::FetchStoreIndex);
        }
        if ui
            .add(
                egui::Button::new(
                    RichText::new(format!("{}  Nộp plugin", lucide::EXTERNAL_LINK))
                        .size(11.5)
                        .color(pal.text_secondary),
                )
                .fill(pal.bg_input)
                .stroke(Stroke::new(1.0_f32, pal.border))
                .corner_radius(CornerRadius::same(8))
                .min_size(Vec2::new(98.0, 30.0)),
            )
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text("Hướng dẫn xuất bản plugin lên GitHub Releases và đăng ký vào chợ")
            .clicked()
        {
            action = Some(ExtensionUiAction::OpenExternalUrl(
                crate::extension_store::PLUGIN_SUBMISSION_GUIDE_URL.to_string(),
            ));
        }
    });

    if let Some(err) = store_ui.error {
        ui.add_space(8.0);
        egui::Frame::NONE
            .fill(pal.soft_tint(pal.danger))
            .stroke(Stroke::new(1.0_f32, pal.soft_stroke(pal.danger)))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::symmetric(10, 7))
            .show(ui, |ui| {
                ui.set_min_width((card_w - 22.0).max(180.0));
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("Không tải được kho cộng đồng: {err}"))
                            .size(11.5)
                            .color(pal.danger),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .small_button("Thử lại")
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            action = Some(ExtensionUiAction::FetchStoreIndex);
                        }
                    });
                });
            });
    }

    ui.add_space(10.0);
    if registry.extensions.is_empty() {
        ui.label(
            RichText::new(
                "Chưa cài tiện ích mở rộng nào trong plugin/extension/. Bấm \"Khám phá kho cộng đồng\" \
                 hoặc thả thư mục chứa manifest.json vào plugin/extension/.",
            )
            .size(12.0)
            .color(pal.text_secondary),
        );
    } else {
        for ext in &registry.extensions {
            egui::Frame::NONE
                .fill(pal.bg_input)
                .stroke(Stroke::new(1.0_f32, pal.border))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.set_min_width((card_w - 22.0).max(180.0));
                    ui.horizontal(|ui| {
                        let tier_tag = match ext.manifest.tier {
                            ExtensionTier::Declarative => "Declarative",
                            ExtensionTier::Sidecar => "Sidecar (Rust/App)",
                        };
                        ui.label(
                            RichText::new(&ext.manifest.name)
                                .font(FontId::new(13.0, font_family_semibold()))
                                .color(pal.text_primary),
                        );
                        ui.label(
                            RichText::new(format!("v{} · {tier_tag}", ext.manifest.version))
                                .size(11.0)
                                .color(pal.text_muted),
                        );
                        if ext.manifest.tier == ExtensionTier::Sidecar {
                            let st = statuses
                                .get(&ext.manifest.id)
                                .unwrap_or(&ExtensionRuntimeStatus::Stopped);
                            let (dot_col, st_txt) = match st {
                                ExtensionRuntimeStatus::Running => (pal.accent_online, "Đang chạy"),
                                ExtensionRuntimeStatus::Starting => (pal.warning, "Đang bật…"),
                                ExtensionRuntimeStatus::Crashed(_) => (pal.danger, "Lỗi"),
                                ExtensionRuntimeStatus::Stopped => (pal.text_muted, "Tạm dừng"),
                            };
                            ui.label(RichText::new(format!("● {st_txt}")).size(11.0).color(dot_col));
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if !ext.builtin {
                                if ui
                                    .small_button("Gỡ")
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    action = Some(ExtensionUiAction::Uninstall {
                                        ext_id: ext.manifest.id.clone(),
                                    });
                                }
                            }
                            if ext.manifest.tier == ExtensionTier::Sidecar && ext.enabled {
                                if ui
                                    .small_button("Khởi động lại")
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    action = Some(ExtensionUiAction::RestartSidecar {
                                        ext_id: ext.manifest.id.clone(),
                                    });
                                }
                            }
                            let toggle_lbl = if ext.enabled { "Tắt" } else { "Bật" };
                            if ui
                                .small_button(toggle_lbl)
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                if !ext.enabled && ext.manifest.tier == ExtensionTier::Sidecar {
                                    action = Some(ExtensionUiAction::RequestConsent {
                                        ext_id: ext.manifest.id.clone(),
                                    });
                                } else {
                                    action = Some(ExtensionUiAction::ToggleEnable {
                                        ext_id: ext.manifest.id.clone(),
                                        enable: !ext.enabled,
                                    });
                                }
                            }
                        });
                    });
                    if !ext.manifest.description.is_empty() {
                        ui.label(
                            RichText::new(&ext.manifest.description)
                                .size(11.5)
                                .color(pal.text_secondary),
                        );
                    }
                    if ext.needs_reconsent {
                        ui.label(
                            RichText::new("⚠ Yêu cầu quyền mới — bấm Bật để xem và xác nhận lại.")
                                .size(11.0)
                                .color(pal.warning),
                        );
                    }
                });
            ui.add_space(6.0);
        }
    }

    if let Some(store) = store_ui.index {
        ui.add_space(10.0);
        ui.separator();
        ui.add_space(6.0);
        let q = store_ui.search.trim().to_ascii_lowercase();
        let active_cat = store_ui.category.as_str();
        let filtered: Vec<_> = store
            .extensions
            .iter()
            .filter(|item| {
                let cat_ok = match active_cat {
                    "" => true,
                    "sidecar" => item.tier == ExtensionTier::Sidecar,
                    other => item.category.eq_ignore_ascii_case(other),
                };
                if !cat_ok {
                    return false;
                }
                if q.is_empty() {
                    return true;
                }
                item.id.to_ascii_lowercase().contains(&q)
                    || item.name.to_lowercase().contains(&q)
                    || item.author.to_lowercase().contains(&q)
                    || item.description.to_lowercase().contains(&q)
                    || item.category.to_ascii_lowercase().contains(&q)
            })
            .collect();

        ui.label(
            RichText::new(format!(
                "Kho cộng đồng ({}/{} tiện ích)",
                filtered.len(),
                store.extensions.len()
            ))
            .font(FontId::new(13.0, font_family_semibold()))
            .color(pal.text_primary),
        );
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
            ui.add(
                egui::TextEdit::singleline(store_ui.search)
                    .hint_text("Tìm theo tên, tác giả, mô tả…")
                    .desired_width((card_w * 0.48).max(160.0).min(280.0))
                    .margin(Margin::symmetric(8, 5)),
            );
            for (key, label) in [
                ("", "Tất cả"),
                ("theme", "Giao diện"),
                ("productivity", "Tiện ích"),
                ("sidecar", "Sidecar"),
            ] {
                let selected = store_ui.category.as_str() == key;
                let chip = egui::Button::new(
                    RichText::new(label)
                        .size(11.5)
                        .color(if selected {
                            pal.primary_fg
                        } else {
                            pal.text_secondary
                        }),
                )
                .fill(if selected { pal.primary } else { pal.bg_input })
                .stroke(Stroke::new(
                    1.0_f32,
                    if selected { pal.primary } else { pal.border },
                ))
                .corner_radius(CornerRadius::same(12))
                .min_size(Vec2::new(0.0, 26.0));
                if ui
                    .add(chip)
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .clicked()
                {
                    *store_ui.category = key.to_string();
                }
            }
        });
        ui.add_space(6.0);
        if filtered.is_empty() {
            ui.label(
                RichText::new("Không tìm thấy tiện ích phù hợp bộ lọc.")
                    .size(12.0)
                    .color(pal.text_muted),
            );
        }
        for item in filtered {
            let installed_ver = registry
                .extensions
                .iter()
                .find(|e| e.manifest.id == item.id)
                .map(|e| e.manifest.version.as_str());
            let is_installing = store_ui.installing_ids.contains(&item.id);
            let app_ok = crate::extension_store::app_version_satisfies_min(
                env!("CARGO_PKG_VERSION"),
                &item.min_app_version,
            );
            let platform_ok = item.resolve_package_for_current_platform().is_some();
            egui::Frame::NONE
                .fill(pal.bg_input)
                .stroke(Stroke::new(1.0_f32, pal.border))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.set_min_width((card_w - 22.0).max(180.0));
                    ui.horizontal(|ui| {
                        for hex in item.preview_colors.iter().take(3) {
                            if let Some(c) = parse_hex_color(hex) {
                                let (r, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
                                ui.painter().circle_filled(r.center(), 5.0, c);
                            }
                        }
                        ui.label(
                            RichText::new(&item.name)
                                .font(FontId::new(12.5, font_family_semibold()))
                                .color(pal.text_primary),
                        );
                        ui.label(
                            RichText::new(format!("v{} · {}", item.version, item.author))
                                .size(11.0)
                                .color(pal.text_muted),
                        );
                        let tier_badge = match item.tier {
                            ExtensionTier::Declarative => "Tier-1 · 0 MB",
                            ExtensionTier::Sidecar => "Tier-2 · Sidecar",
                        };
                        ui.label(
                            RichText::new(tier_badge)
                                .size(10.5)
                                .color(pal.primary_hover),
                        );
                        if !item.permissions.is_empty() {
                            let tip = item
                                .permissions
                                .iter()
                                .map(|p| format!("• {}", p.label_vi()))
                                .collect::<Vec<_>>()
                                .join("\n");
                            ui.label(
                                RichText::new(format!("{} quyền", item.permissions.len()))
                                    .size(10.5)
                                    .color(pal.warning),
                            )
                            .on_hover_text(tip);
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            if is_installing {
                                ui.add_enabled(false, egui::Button::new("Đang cài…").small());
                            } else if !app_ok {
                                ui.add_enabled(
                                    false,
                                    egui::Button::new(format!("Cần v{}", item.min_app_version))
                                        .small(),
                                );
                            } else if !platform_ok {
                                ui.add_enabled(false, egui::Button::new("Chưa hỗ trợ OS").small());
                            } else if installed_ver.is_some_and(|cur| {
                                crate::extension_store::version_is_newer(&item.version, cur)
                            }) {
                                let upd = egui::Button::new(
                                    RichText::new("Cập nhật")
                                        .size(11.0)
                                        .color(pal.primary_fg)
                                        .strong(),
                                )
                                .fill(pal.primary)
                                .corner_radius(CornerRadius::same(6));
                                if ui
                                    .add(upd)
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    action = Some(ExtensionUiAction::InstallFromStore {
                                        entry_id: item.id.clone(),
                                    });
                                }
                            } else if installed_ver.is_some() {
                                if ui
                                    .small_button("Cài lại")
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    action = Some(ExtensionUiAction::InstallFromStore {
                                        entry_id: item.id.clone(),
                                    });
                                }
                                ui.label(
                                    RichText::new(format!("{} Đã cài", lucide::CHECK))
                                        .size(11.0)
                                        .color(pal.accent_online),
                                );
                            } else {
                                let inst = egui::Button::new(
                                    RichText::new("Cài đặt")
                                        .size(11.0)
                                        .color(pal.primary_fg)
                                        .strong(),
                                )
                                .fill(pal.primary)
                                .corner_radius(CornerRadius::same(6));
                                if ui
                                    .add(inst)
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    action = Some(ExtensionUiAction::InstallFromStore {
                                        entry_id: item.id.clone(),
                                    });
                                }
                            }
                            if !item.homepage.is_empty()
                                && crate::extension_store::is_allowed_store_url(&item.homepage)
                            {
                                if ui
                                    .small_button(format!("GitHub {}", lucide::EXTERNAL_LINK))
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    action = Some(ExtensionUiAction::OpenExternalUrl(
                                        item.homepage.clone(),
                                    ));
                                }
                            }
                        });
                    });
                    if !item.description.is_empty() {
                        ui.label(
                            RichText::new(&item.description)
                                .size(11.5)
                                .color(pal.text_secondary),
                        );
                    }
                });
            ui.add_space(6.0);
        }
    }

    if !registry.warnings.is_empty() {
        ui.add_space(6.0);
        for w in registry.warnings.iter().take(3) {
            ui.label(RichText::new(format!("⚠ {w}")).size(11.0).color(pal.warning));
        }
    }

    action
}
