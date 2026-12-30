//! Native `egui` UI components for built-in peer-to-peer board games
//! (Caro 15×15, Xiangqi 9×10, and FIDE Chess 8×8).

use super::theme::{font_family_semibold, lucide, ThemePalette};
use crate::board_games::{
    caro::CaroGame,
    chess::{ChessGame, ChessPiece, ChessPieceKind},
    xiangqi::{XiangqiGame, XiangqiPiece, XiangqiPieceKind},
    BoardGamePluginState, BoardPos, DrawReason, GameBoard, GameKind, GameMove, GameOutcome,
    GameSession, PlayerSide, PromotionPiece, SessionPhase,
};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, CursorIcon, FontId, Layout, Margin, Pos2, Rect,
    RichText, Sense, Shape, Stroke, StrokeKind, Vec2,
};

/// Context describing the active conversation thread for board game entry points.
pub(super) struct GameChatContext<'a> {
    /// Active conversation thread identifier.
    pub thread_id: &'a str,
    /// Display name of the peer or group conversation.
    pub peer_name: &'a str,
    /// Whether the conversation is a group thread.
    pub is_group: bool,
    /// Active theme palette tokens.
    pub pal: &'a ThemePalette,
}

/// Immutable snapshot of session metadata extracted before drawing the floating window.
struct SessionSnapshot {
    kind: GameKind,
    peer_name: String,
    local_side: PlayerSide,
    phase: SessionPhase,
    turn: PlayerSide,
    move_count: usize,
    outcome: GameOutcome,
    has_outgoing_draw_offer: bool,
    has_incoming_draw_offer: bool,
    outgoing_rematch_offer: bool,
    incoming_rematch_offer: bool,
    has_pending_outbound: bool,
    claimable_draw: Option<(DrawReason, Option<GameMove>)>,
    status_notice: Option<String>,
    selected_cell: Option<BoardPos>,
    pending_promotion: Option<(BoardPos, BoardPos)>,
}

/// Active session summary shown inside the composer launcher popup.
struct ActiveSessionSummary {
    kind: GameKind,
    phase: SessionPhase,
    local_side: PlayerSide,
    turn: PlayerSide,
}

/// Incoming invite summary copied out before mutating plugin state.
struct InviteSummary {
    peer_name: String,
    game: GameKind,
    host_side: PlayerSide,
}

/// Deferred user interaction collected while borrowing session state immutably.
enum WindowAction {
    MakeMove(GameMove),
    SelectCell(Option<BoardPos>),
    SetPendingPromotion(Option<(BoardPos, BoardPos)>),
    CancelInvite,
    Resign,
    OfferDraw,
    RespondDraw(bool),
    ClaimDraw(Option<GameMove>),
    RequestRematch,
    AcceptRematch,
    DeclineRematch,
    CancelRematch,
    Minimize,
}

/// Shared layout parameters passed to board painting helpers.
struct BoardRenderState<'a> {
    local_side: PlayerSide,
    can_move: bool,
    selected_cell: Option<BoardPos>,
    pal: &'a ThemePalette,
}

/// Renders the composer toolbar button and popup menu for launching P2P board games.
pub(super) fn render_chat_game_button(
    ui: &mut egui::Ui,
    plugin: &mut BoardGamePluginState,
    chat: &GameChatContext<'_>,
) {
    let pal = chat.pal;
    let has_active = plugin.active_session(chat.thread_id).is_some();
    let has_invite = plugin.pending_invite(chat.thread_id).is_some();
    let highlighted = has_active || has_invite;

    let (rect, resp) = ui.allocate_exact_size(Vec2::new(30.0, 28.0), Sense::click());
    let (bg, stroke_col, icon_col) = if highlighted {
        (
            if resp.hovered() {
                pal.primary.gamma_multiply(0.24)
            } else {
                pal.soft_tint(pal.primary)
            },
            pal.soft_stroke(pal.primary),
            pal.primary_hover,
        )
    } else {
        (
            if resp.hovered() {
                pal.bg_hover
            } else {
                Color32::TRANSPARENT
            },
            pal.border,
            pal.text_secondary,
        )
    };

    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(6), bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(6),
        Stroke::new(1.0_f32, stroke_col),
        StrokeKind::Middle,
    );
    draw_gamepad_icon(painter, rect.center(), 17.0, icon_col);

    if has_invite {
        painter.circle_filled(
            Pos2::new(rect.right() - 4.5, rect.top() + 4.5),
            3.5,
            pal.danger,
        );
    } else if has_active {
        painter.circle_filled(
            Pos2::new(rect.right() - 4.5, rect.top() + 4.5),
            3.0,
            pal.accent_online,
        );
    }

    let resp = resp
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text("Chơi game P2P (Cờ Caro, Cờ Tướng, Cờ Vua)");

    let popup_id = ui.make_persistent_id(("board_games_launcher_popup", chat.thread_id));
    let err_id = egui::Id::unique(("board_games_popup_err", chat.thread_id));

    egui::Popup::from_toggle_button_response(&resp)
        .id(popup_id)
        .align(egui::RectAlign::TOP_START)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.set_min_width(292.0);
            ui.set_max_width(312.0);
            render_launcher_popup_contents(ui, plugin, chat, err_id);
        });
}

/// Renders an inline banner above the composer when an incoming game invite awaits response.
pub(super) fn render_incoming_invite_banner(
    ui: &mut egui::Ui,
    plugin: &mut BoardGamePluginState,
    chat: &GameChatContext<'_>,
) {
    let invite = match plugin.pending_invite(chat.thread_id) {
        Some(inv) => InviteSummary {
            peer_name: inv.peer_name.clone(),
            game: inv.game,
            host_side: inv.host_side,
        },
        None => return,
    };
    let pal = chat.pal;
    let user_side = invite.host_side.opposite();

    let invite_controls_enabled = !plugin.has_pending_outbound(chat.thread_id);
    let mut accept_clicked = false;
    let mut decline_clicked = false;

    egui::Frame::NONE
        .fill(pal.soft_tint(pal.primary))
        .stroke(Stroke::new(1.0_f32, pal.soft_stroke(pal.primary)))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (icon_rect, _) = ui.allocate_exact_size(Vec2::new(22.0, 22.0), Sense::hover());
                draw_gamepad_icon(ui.painter(), icon_rect.center(), 18.0, pal.primary_hover);
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.label(
                        RichText::new(format!(
                            "{} mời chơi {}",
                            invite.peer_name,
                            invite.game.display_name_vi()
                        ))
                        .font(FontId::new(13.0, font_family_semibold()))
                        .color(pal.text_primary),
                    );
                    ui.label(
                        RichText::new(format!(
                            "Bạn sẽ cầm {}",
                            invite.game.side_label_vi(user_side)
                        ))
                        .size(11.5)
                        .color(pal.text_secondary),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add_enabled(
                            invite_controls_enabled,
                            secondary_button(&format!("{} Từ chối", lucide::X), pal, false),
                        )
                        .on_hover_cursor(if invite_controls_enabled {
                            CursorIcon::PointingHand
                        } else {
                            CursorIcon::Default
                        })
                        .clicked()
                    {
                        decline_clicked = true;
                    }
                    if ui
                        .add_enabled(
                            invite_controls_enabled,
                            primary_button(&format!("{} Chấp nhận", lucide::CHECK), pal),
                        )
                        .on_hover_cursor(if invite_controls_enabled {
                            CursorIcon::PointingHand
                        } else {
                            CursorIcon::Default
                        })
                        .clicked()
                    {
                        accept_clicked = true;
                    }
                });
            });
        });

    if accept_clicked {
        let _ = plugin.accept_invite(chat.thread_id);
    } else if decline_clicked {
        let _ = plugin.decline_invite(chat.thread_id);
    }
}

/// Renders the floating interactive board game window for the currently opened session thread.
pub(super) fn render_game_window(
    ctx: &egui::Context,
    plugin: &mut BoardGamePluginState,
    pal: &ThemePalette,
) {
    let thread_id = match plugin.open_window_thread() {
        Some(tid) => tid.to_string(),
        None => return,
    };

    let has_pending_outbound = plugin.has_pending_outbound(&thread_id);
    let snapshot = match plugin.active_session(&thread_id) {
        Some(session) => snapshot_session(session, has_pending_outbound),
        None => {
            plugin.close_session_window();
            return;
        }
    };

    let screen = ctx.content_rect();
    let board_dim = compute_board_dimensions(snapshot.kind, screen);
    let win_title = format!(
        "{} — {}",
        snapshot.kind.display_name_vi(),
        snapshot.peer_name
    );
    let default_x = (screen.center().x - board_dim.x * 0.5).max(16.0);
    let default_y = (screen.center().y - (board_dim.y + 185.0) * 0.5).max(20.0);

    let mut open = true;
    let mut deferred_action: Option<WindowAction> = None;

    egui::Window::new(win_title)
        .id(egui::Id::unique("board_game_floating_window"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_pos(Pos2::new(default_x, default_y))
        .show(ctx, |ui| {
            let content_w = board_dim.x.max(320.0);
            ui.set_min_width(content_w);
            ui.set_max_width(content_w);

            render_window_header(ui, &snapshot, pal);

            if let Some(session) = plugin.active_session(&thread_id) {
                render_captured_strip(ui, &session.board, snapshot.local_side, pal);
            }

            if let Some(ref notice) = snapshot.status_notice {
                ui.add_space(4.0);
                render_notice_banner(ui, notice, &snapshot, pal);
            }
            if snapshot.has_pending_outbound {
                ui.add_space(3.0);
                ui.label(
                    RichText::new("Đang đồng bộ thao tác qua kênh chat ẩn…")
                        .size(11.0)
                        .color(pal.warning),
                );
            }

            ui.add_space(6.0);
            let can_move = !snapshot.has_pending_outbound
                && snapshot.phase == SessionPhase::Playing
                && snapshot.turn == snapshot.local_side;
            let render_state = BoardRenderState {
                local_side: snapshot.local_side,
                can_move,
                selected_cell: snapshot.selected_cell,
                pal,
            };

            if let Some(session) = plugin.active_session(&thread_id) {
                if let Some(action) = render_board(ui, &session.board, board_dim, &render_state) {
                    deferred_action = Some(action);
                }
            }

            if let Some((from, to)) = snapshot.pending_promotion {
                if can_move && snapshot.kind == GameKind::Chess {
                    ui.add_space(6.0);
                    if let Some(action) =
                        render_promotion_picker(ui, from, to, snapshot.local_side, pal)
                    {
                        deferred_action = Some(action);
                    }
                }
            }

            ui.add_space(8.0);
            if let Some(action) = render_window_footer(ui, &snapshot, pal) {
                deferred_action = Some(action);
            }

            ui.add_space(4.0);
            ui.with_layout(Layout::top_down(Align::Center), |ui| {
                ui.label(
                    RichText::new("Truyền trạng thái qua kênh chat ẩn")
                        .size(11.0)
                        .color(pal.text_muted),
                );
            });
        });

    if !open {
        plugin.close_session_window();
        return;
    }

    if let Some(action) = deferred_action {
        apply_window_action(plugin, &thread_id, action);
    }
}

/// Renders the contents inside the game launcher popup anchored to the composer button.
fn render_launcher_popup_contents(
    ui: &mut egui::Ui,
    plugin: &mut BoardGamePluginState,
    chat: &GameChatContext<'_>,
    err_id: egui::Id,
) {
    let pal = chat.pal;
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.label(
            RichText::new("Trò chơi bàn cờ P2P")
                .font(FontId::new(14.0, font_family_semibold()))
                .color(pal.text_primary),
        );
        ui.label(
            RichText::new("Chơi 1-1 qua tin nhắn giao thức ẩn")
                .size(11.5)
                .color(pal.text_muted),
        );
        ui.add(
            egui::Label::new(
                RichText::new(
                    "Lưu ý: đối phương dùng ứng dụng Zalo chính thức (không cài ctdozlite) sẽ thấy chuỗi văn bản [[CTDOZ_GAME_V1:...]].",
                )
                .size(10.5)
                .color(pal.warning),
            )
            .wrap(),
        );

        let stored_err = ui.ctx().data(|d| d.get_temp::<String>(err_id));
        if let Some(ref err_msg) = stored_err {
            egui::Frame::NONE
                .fill(pal.soft_tint(pal.danger))
                .stroke(Stroke::new(1.0_f32, pal.soft_stroke(pal.danger)))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::symmetric(8, 6))
                .show(ui, |ui| {
                    ui.add(
                        egui::Label::new(RichText::new(err_msg).size(11.5).color(pal.danger_text))
                            .wrap(),
                    );
                });
        }

        let active_summary = plugin
            .active_session(chat.thread_id)
            .map(|s| ActiveSessionSummary {
                kind: s.board.kind(),
                phase: s.phase,
                local_side: s.local_side,
                turn: s.board.turn(),
            });

        if let Some(active) = active_summary {
            let status_hint = match active.phase {
                SessionPhase::WaitingAccept => "Đang chờ đối thủ chấp nhận…",
                SessionPhase::Playing if active.turn == active.local_side => "Đến lượt của bạn",
                SessionPhase::Playing => "Đang chờ đối thủ đi nước tiếp theo",
                SessionPhase::Finished => "Ván đấu đã kết thúc",
            };
            let cta_resp = egui::Frame::NONE
                .fill(pal.soft_tint(pal.primary))
                .stroke(Stroke::new(1.0_f32, pal.soft_stroke(pal.primary)))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width().max(220.0));
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.label(
                                RichText::new(format!(
                                    "Mở lại ván {}",
                                    active.kind.display_name_vi()
                                ))
                                .font(FontId::new(12.5, font_family_semibold()))
                                .color(pal.primary_hover),
                            );
                            ui.label(
                                RichText::new(status_hint)
                                    .size(11.0)
                                    .color(pal.text_secondary),
                            );
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(lucide::CHEVRON_RIGHT)
                                    .size(13.0)
                                    .color(pal.primary_hover),
                            );
                        });
                    });
                })
                .response
                .interact(Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            if cta_resp.clicked() {
                ui.ctx().data_mut(|d| d.remove::<String>(err_id));
                plugin.open_session_window(chat.thread_id);
                ui.close();
                return;
            }
        }

        let invite_summary = plugin
            .pending_invite(chat.thread_id)
            .map(|inv| InviteSummary {
                peer_name: inv.peer_name.clone(),
                game: inv.game,
                host_side: inv.host_side,
            });
        if let Some(inv) = invite_summary {
            let invite_controls_enabled = !plugin.has_pending_outbound(chat.thread_id);
            let mut accept_inv = false;
            let mut decline_inv = false;
            egui::Frame::NONE
                .fill(pal.soft_tint(pal.warning))
                .stroke(Stroke::new(1.0_f32, pal.soft_stroke(pal.warning)))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width().max(220.0));
                    ui.label(
                        RichText::new(format!(
                            "{} mời chơi {}",
                            inv.peer_name,
                            inv.game.display_name_vi()
                        ))
                        .font(FontId::new(12.5, font_family_semibold()))
                        .color(pal.text_primary),
                    );
                    ui.label(
                        RichText::new(format!(
                            "Bạn cầm {}",
                            inv.game.side_label_vi(inv.host_side.opposite())
                        ))
                        .size(11.0)
                        .color(pal.text_secondary),
                    );
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(
                                invite_controls_enabled,
                                primary_button(&format!("{} Chấp nhận", lucide::CHECK), pal),
                            )
                            .on_hover_cursor(if invite_controls_enabled {
                                CursorIcon::PointingHand
                            } else {
                                CursorIcon::Default
                            })
                            .clicked()
                        {
                            accept_inv = true;
                        }
                        if ui
                            .add_enabled(
                                invite_controls_enabled,
                                secondary_button(&format!("{} Từ chối", lucide::X), pal, false),
                            )
                            .on_hover_cursor(if invite_controls_enabled {
                                CursorIcon::PointingHand
                            } else {
                                CursorIcon::Default
                            })
                            .clicked()
                        {
                            decline_inv = true;
                        }
                    });
                });
            if accept_inv {
                match plugin.accept_invite(chat.thread_id) {
                    Ok(()) => {
                        ui.ctx().data_mut(|d| d.remove::<String>(err_id));
                        ui.close();
                        return;
                    }
                    Err(err) => {
                        ui.ctx().data_mut(|d| d.insert_temp(err_id, err));
                    }
                }
            } else if decline_inv {
                match plugin.decline_invite(chat.thread_id) {
                    Ok(()) => {
                        ui.ctx().data_mut(|d| d.remove::<String>(err_id));
                        ui.close();
                        return;
                    }
                    Err(err) => {
                        ui.ctx().data_mut(|d| d.insert_temp(err_id, err));
                    }
                }
            }
        }

        ui.separator();

        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Chọn lượt:")
                    .size(12.0)
                    .color(pal.text_secondary),
            );
            let first_selected = plugin.preferred_side == PlayerSide::First;
            if ui
                .add(toggle_chip("Đi trước", first_selected, pal))
                .on_hover_cursor(CursorIcon::PointingHand)
                .clicked()
            {
                plugin.preferred_side = PlayerSide::First;
            }
            if ui
                .add(toggle_chip("Đi sau", !first_selected, pal))
                .on_hover_cursor(CursorIcon::PointingHand)
                .clicked()
            {
                plugin.preferred_side = PlayerSide::Second;
            }
        });

        ui.add_space(2.0);
        for kind in GameKind::all() {
            if render_game_card(ui, kind, pal) {
                match plugin.create_invite(
                    chat.thread_id,
                    chat.peer_name,
                    chat.is_group,
                    kind,
                    plugin.preferred_side,
                ) {
                    Ok(()) => {
                        ui.ctx().data_mut(|d| d.remove::<String>(err_id));
                        ui.close();
                        return;
                    }
                    Err(err) => {
                        ui.ctx().data_mut(|d| d.insert_temp(err_id, err));
                    }
                }
            }
        }
    });
}

/// Renders a single clickable game selection card inside the launcher popup.
fn render_game_card(ui: &mut egui::Ui, kind: GameKind, pal: &ThemePalette) -> bool {
    let width = ui.available_width().max(240.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 54.0), Sense::click());
    let hovered = resp.hovered();
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        CornerRadius::same(8),
        if hovered {
            pal.bg_hover
        } else {
            pal.bg_elevated
        },
    );
    painter.rect_stroke(
        rect,
        CornerRadius::same(8),
        Stroke::new(1.0_f32, if hovered { pal.primary } else { pal.border }),
        StrokeKind::Middle,
    );

    let icon_rect = Rect::from_min_size(
        Pos2::new(rect.left() + 8.0, rect.center().y - 20.0),
        Vec2::new(40.0, 40.0),
    );
    draw_game_card_icon(painter, icon_rect, kind, pal);

    let text_x = icon_rect.right() + 10.0;
    painter.text(
        Pos2::new(text_x, rect.top() + 18.0),
        Align2::LEFT_CENTER,
        kind.display_name_vi(),
        FontId::new(13.0, font_family_semibold()),
        pal.text_primary,
    );
    painter.text(
        Pos2::new(text_x, rect.top() + 36.0),
        Align2::LEFT_CENTER,
        kind.subtitle_vi(),
        FontId::proportional(11.0),
        pal.text_secondary,
    );
    painter.text(
        Pos2::new(rect.right() - 12.0, rect.center().y),
        Align2::RIGHT_CENTER,
        lucide::CHEVRON_RIGHT,
        FontId::proportional(13.0),
        if hovered {
            pal.primary_hover
        } else {
            pal.text_muted
        },
    );

    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// Captures an immutable snapshot of session state for safe UI rendering.
fn snapshot_session(session: &GameSession, has_pending_outbound: bool) -> SessionSnapshot {
    SessionSnapshot {
        kind: session.board.kind(),
        peer_name: session.peer_name.clone(),
        local_side: session.local_side,
        phase: session.phase,
        turn: session.board.turn(),
        move_count: session.board.move_count(),
        outcome: session.effective_outcome(),
        has_outgoing_draw_offer: session.has_outgoing_draw_offer(),
        has_incoming_draw_offer: session.has_incoming_draw_offer(),
        outgoing_rematch_offer: session.outgoing_rematch_offer,
        incoming_rematch_offer: session.incoming_rematch_offer,
        has_pending_outbound,
        claimable_draw: session.claimable_draw(),
        status_notice: session.status_notice.clone(),
        selected_cell: session.selected_cell,
        pending_promotion: session.pending_promotion,
    }
}

/// Executes a deferred window interaction against `BoardGamePluginState`.
fn apply_window_action(plugin: &mut BoardGamePluginState, thread_id: &str, action: WindowAction) {
    match action {
        WindowAction::MakeMove(mv) => {
            if let Err(err) = plugin.make_local_move(thread_id, mv) {
                if let Some(session) = plugin.active_session_mut(thread_id) {
                    session.status_notice = Some(err);
                }
            }
        }
        WindowAction::SelectCell(cell) => {
            if let Some(session) = plugin.active_session_mut(thread_id) {
                session.selected_cell = cell;
                session.pending_promotion = None;
            }
        }
        WindowAction::SetPendingPromotion(promo) => {
            if let Some(session) = plugin.active_session_mut(thread_id) {
                session.pending_promotion = promo;
            }
        }
        WindowAction::CancelInvite => {
            plugin.cancel_invite(thread_id);
        }
        WindowAction::Resign => {
            if let Err(err) = plugin.resign(thread_id) {
                if let Some(session) = plugin.active_session_mut(thread_id) {
                    session.status_notice = Some(err);
                }
            }
        }
        WindowAction::OfferDraw => {
            if let Err(err) = plugin.offer_draw(thread_id) {
                if let Some(session) = plugin.active_session_mut(thread_id) {
                    session.status_notice = Some(err);
                }
            }
        }
        WindowAction::RespondDraw(accept) => {
            if let Err(err) = plugin.respond_draw(thread_id, accept) {
                if let Some(session) = plugin.active_session_mut(thread_id) {
                    session.status_notice = Some(err);
                }
            }
        }
        WindowAction::ClaimDraw(intended_move) => {
            if let Err(err) = plugin.claim_draw_with_move(thread_id, intended_move) {
                if let Some(session) = plugin.active_session_mut(thread_id) {
                    session.status_notice = Some(err);
                }
            }
        }
        WindowAction::RequestRematch => {
            if let Err(err) = plugin.request_rematch(thread_id) {
                if let Some(session) = plugin.active_session_mut(thread_id) {
                    session.status_notice = Some(err);
                }
            }
        }
        WindowAction::AcceptRematch => {
            if let Err(err) = plugin.accept_rematch(thread_id) {
                if let Some(session) = plugin.active_session_mut(thread_id) {
                    session.status_notice = Some(err);
                }
            }
        }
        WindowAction::DeclineRematch => {
            if let Err(err) = plugin.decline_rematch(thread_id) {
                if let Some(session) = plugin.active_session_mut(thread_id) {
                    session.status_notice = Some(err);
                }
            }
        }
        WindowAction::CancelRematch => {
            if let Err(err) = plugin.cancel_rematch(thread_id) {
                if let Some(session) = plugin.active_session_mut(thread_id) {
                    session.status_notice = Some(err);
                }
            }
        }
        WindowAction::Minimize => {
            plugin.close_session_window();
        }
    }
}

/// Computes responsive board pixel dimensions bounded safely inside `screen`.
fn compute_board_dimensions(kind: GameKind, screen: Rect) -> Vec2 {
    match kind {
        GameKind::Caro => {
            let max_dim = (screen.width() - 56.0)
                .min(screen.height() - 260.0)
                .max(240.0);
            let side = 450.0_f32.clamp(240.0, max_dim.max(240.0));
            Vec2::new(side, side)
        }
        GameKind::Xiangqi => {
            let max_cell_w = (screen.width() - 56.0) / 9.0;
            let max_cell_h = (screen.height() - 275.0) / 10.0;
            let max_cell = max_cell_w.min(max_cell_h).max(26.0);
            let cell = 46.0_f32.clamp(26.0, max_cell.max(26.0));
            Vec2::new(cell * 9.0, cell * 10.0)
        }
        GameKind::Chess => {
            let max_dim = (screen.width() - 72.0)
                .min(screen.height() - 275.0)
                .max(240.0);
            let side = 432.0_f32.clamp(240.0, max_dim.max(240.0));
            Vec2::new(side, side)
        }
    }
}

/// Renders the match header showing opponent, assigned side, move count, and status badge.
fn render_window_header(ui: &mut egui::Ui, snap: &SessionSnapshot, pal: &ThemePalette) {
    let side_label = snap.kind.side_label_vi(snap.local_side);
    let (status_text, status_color) = match snap.phase {
        SessionPhase::WaitingAccept => ("Đang chờ đối thủ chấp nhận...".to_string(), pal.warning),
        SessionPhase::Playing => match snap.outcome {
            GameOutcome::InCheck(_) => (
                snap.outcome.describe_vi(snap.kind, snap.local_side),
                pal.danger,
            ),
            _ if snap.turn == snap.local_side => ("Lượt của bạn".to_string(), pal.accent_online),
            _ => ("Đợi đối thủ".to_string(), pal.text_secondary),
        },
        SessionPhase::Finished => (
            snap.outcome.describe_vi(snap.kind, snap.local_side),
            match snap.outcome {
                GameOutcome::Won { winner, .. } if winner == snap.local_side => pal.accent_online,
                GameOutcome::Won { .. } => pal.danger,
                _ => pal.warning,
            },
        ),
    };

    ui.horizontal(|ui| {
        ui.label(
            RichText::new(snap.kind.display_name_vi())
                .font(FontId::new(14.5, font_family_semibold()))
                .color(pal.text_primary),
        );
        ui.label(
            RichText::new(format!("đấu với {}", snap.peer_name))
                .size(12.5)
                .color(pal.text_secondary),
        );
    });
    ui.add_space(3.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
        render_pill(
            ui,
            &format!("Bạn: {side_label}"),
            pal.primary_hover,
            pal.primary,
            pal,
        );
        render_pill(
            ui,
            &format!("Nước: {}", snap.move_count),
            pal.text_secondary,
            pal.border,
            pal,
        );
        render_pill(ui, &status_text, status_color, status_color, pal);
    });
}

/// Renders a compact tinted status pill badge.
fn render_pill(
    ui: &mut egui::Ui,
    text: &str,
    text_color: Color32,
    accent: Color32,
    pal: &ThemePalette,
) {
    egui::Frame::NONE
        .fill(pal.soft_tint(accent))
        .stroke(Stroke::new(1.0_f32, pal.soft_stroke(accent)))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.5).color(text_color).strong());
        });
}

/// Renders the optional session notice banner inside the game window.
fn render_notice_banner(
    ui: &mut egui::Ui,
    notice: &str,
    snap: &SessionSnapshot,
    pal: &ThemePalette,
) {
    let accent = match snap.outcome {
        GameOutcome::InCheck(_) => pal.danger,
        GameOutcome::Won { winner, .. } if winner == snap.local_side => pal.accent_online,
        GameOutcome::Won { .. } => pal.danger,
        _ => pal.primary,
    };
    egui::Frame::NONE
        .fill(pal.soft_tint(accent))
        .stroke(Stroke::new(1.0_f32, pal.soft_stroke(accent)))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width().max(200.0));
            ui.add(
                egui::Label::new(RichText::new(notice).size(12.0).color(pal.text_primary)).wrap(),
            );
        });
}

/// Renders captured piece counts for Xiangqi and Chess.
fn render_captured_strip(
    ui: &mut egui::Ui,
    board: &GameBoard,
    local_side: PlayerSide,
    pal: &ThemePalette,
) {
    let (mine, theirs) = match board {
        GameBoard::Caro(_) => return,
        GameBoard::Xiangqi(game) => (
            format_captured_xiangqi(game.captured_by(local_side)),
            format_captured_xiangqi(game.captured_by(local_side.opposite())),
        ),
        GameBoard::Chess(game) => (
            format_captured_chess(game.captured_by(local_side)),
            format_captured_chess(game.captured_by(local_side.opposite())),
        ),
    };

    ui.add_space(4.0);
    egui::Frame::NONE
        .fill(pal.bg_input_track)
        .stroke(Stroke::new(1.0_f32, pal.border))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(8, 5))
        .show(ui, |ui| {
            ui.set_width(ui.available_width().max(200.0));
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(
                    RichText::new(format!("Bạn đã bắt: {mine}"))
                        .size(11.0)
                        .color(pal.text_secondary),
                );
                ui.label(
                    RichText::new(format!("Đối thủ đã bắt: {theirs}"))
                        .size(11.0)
                        .color(pal.text_muted),
                );
            });
        });
}

/// Summarizes captured Xiangqi pieces using Vietnamese labels ordered by value.
fn format_captured_xiangqi(pieces: &[XiangqiPiece]) -> String {
    if pieces.is_empty() {
        return "Chưa có".to_string();
    }
    let order = [
        (XiangqiPieceKind::Chariot, "Xe"),
        (XiangqiPieceKind::Cannon, "Pháo"),
        (XiangqiPieceKind::Horse, "Mã"),
        (XiangqiPieceKind::Elephant, "Tượng"),
        (XiangqiPieceKind::Advisor, "Sĩ"),
        (XiangqiPieceKind::Soldier, "Tốt"),
        (XiangqiPieceKind::General, "Tướng"),
    ];
    let mut parts = Vec::new();
    for (kind, label) in order {
        let count = pieces.iter().filter(|p| p.kind == kind).count();
        if count > 0 {
            parts.push(format!("{label} ×{count}"));
        }
    }
    parts.join(", ")
}

/// Summarizes captured Chess pieces using Vietnamese labels ordered by value.
fn format_captured_chess(pieces: &[ChessPiece]) -> String {
    if pieces.is_empty() {
        return "Chưa có".to_string();
    }
    let order = [
        (ChessPieceKind::Queen, "Hậu"),
        (ChessPieceKind::Rook, "Xe"),
        (ChessPieceKind::Bishop, "Tượng"),
        (ChessPieceKind::Knight, "Mã"),
        (ChessPieceKind::Pawn, "Tốt"),
        (ChessPieceKind::King, "Vua"),
    ];
    let mut parts = Vec::new();
    for (kind, label) in order {
        let count = pieces.iter().filter(|p| p.kind == kind).count();
        if count > 0 {
            parts.push(format!("{label} ×{count}"));
        }
    }
    parts.join(", ")
}

/// Dispatches board rendering to the concrete game engine renderer.
fn render_board(
    ui: &mut egui::Ui,
    board: &GameBoard,
    size: Vec2,
    state: &BoardRenderState<'_>,
) -> Option<WindowAction> {
    match board {
        GameBoard::Caro(game) => render_caro_board(ui, game, size, state),
        GameBoard::Xiangqi(game) => render_xiangqi_board(ui, game, size, state),
        GameBoard::Chess(game) => render_chess_board(ui, game, size, state),
    }
}

/// Renders the interactive 15×15 Caro board on a warm wood surface.
fn render_caro_board(
    ui: &mut egui::Ui,
    game: &CaroGame,
    size: Vec2,
    state: &BoardRenderState<'_>,
) -> Option<WindowAction> {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let painter = ui.painter();

    let wood_outer = Color32::from_rgb(138, 94, 48);
    let wood_fill = Color32::from_rgb(232, 198, 138);
    let wood_grain = Color32::from_rgba_unmultiplied(186, 142, 82, 42);
    let grid_col = Color32::from_rgb(108, 74, 38);

    painter.rect_filled(rect, CornerRadius::same(8), wood_fill);
    let pad = (rect.width() / 16.0).clamp(14.0, 24.0);
    let grid_span = (rect.width() - pad * 2.0).max(140.0);
    let step = grid_span / 14.0;
    let origin = Pos2::new(rect.left() + pad, rect.top() + pad);

    for i in 0..10 {
        let y = rect.top() + (i as f32 + 0.5) * (rect.height() / 10.0);
        painter.line_segment(
            [
                Pos2::new(rect.left() + 4.0, y),
                Pos2::new(rect.right() - 4.0, y),
            ],
            Stroke::new(1.0_f32, wood_grain),
        );
    }

    painter.rect_stroke(
        rect,
        CornerRadius::same(8),
        Stroke::new(2.5_f32, wood_outer),
        StrokeKind::Inside,
    );

    for i in 0..15 {
        let offset = i as f32 * step;
        let x = origin.x + offset;
        let y = origin.y + offset;
        let stroke_w = if i == 0 || i == 14 { 1.5_f32 } else { 1.0_f32 };
        painter.line_segment(
            [Pos2::new(x, origin.y), Pos2::new(x, origin.y + grid_span)],
            Stroke::new(stroke_w, grid_col),
        );
        painter.line_segment(
            [Pos2::new(origin.x, y), Pos2::new(origin.x + grid_span, y)],
            Stroke::new(stroke_w, grid_col),
        );
    }

    for (r, c) in [(3u8, 3u8), (3, 11), (7, 7), (11, 3), (11, 11)] {
        let center = Pos2::new(origin.x + c as f32 * step, origin.y + r as f32 * step);
        painter.circle_filled(center, (step * 0.13).clamp(2.2, 4.0), grid_col);
    }

    let win_line = game.winning_line();
    if win_line.len() >= 2 {
        if let (Some(first), Some(last)) = (win_line.first(), win_line.last()) {
            let p1 = Pos2::new(
                origin.x + first.col as f32 * step,
                origin.y + first.row as f32 * step,
            );
            let p2 = Pos2::new(
                origin.x + last.col as f32 * step,
                origin.y + last.row as f32 * step,
            );
            painter.line_segment(
                [p1, p2],
                Stroke::new(
                    (step * 0.28).clamp(5.0, 9.0),
                    Color32::from_rgba_unmultiplied(245, 158, 11, 130),
                ),
            );
        }
        for pos in win_line {
            let center = Pos2::new(
                origin.x + pos.col as f32 * step,
                origin.y + pos.row as f32 * step,
            );
            painter.circle_filled(
                center,
                step * 0.48,
                Color32::from_rgba_unmultiplied(250, 204, 21, 95),
            );
        }
    }

    let last_move = game.last_move();
    for r in 0..15u8 {
        for c in 0..15u8 {
            let pos = BoardPos { row: r, col: c };
            if let Some(side) = game.cell(pos) {
                let center = Pos2::new(origin.x + c as f32 * step, origin.y + r as f32 * step);
                if last_move == Some(pos) {
                    painter.circle_stroke(
                        center,
                        step * 0.45,
                        Stroke::new(2.2_f32, Color32::from_rgb(217, 119, 6)),
                    );
                }
                draw_caro_stone(painter, center, step * 0.36, side, 255);
            }
        }
    }

    let hover_cell = if state.can_move {
        resp.hover_pos()
            .and_then(|ptr| hit_test_grid(ptr, origin, step, 15, 15, step * 0.48))
    } else {
        None
    };

    if let Some(pos) = hover_cell {
        if game.cell(pos).is_none() {
            let center = Pos2::new(
                origin.x + pos.col as f32 * step,
                origin.y + pos.row as f32 * step,
            );
            painter.circle_stroke(
                center,
                step * 0.42,
                Stroke::new(1.3_f32, state.pal.primary.gamma_multiply(0.55)),
            );
            draw_caro_stone(painter, center, step * 0.33, state.local_side, 110);
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
    }

    if state.can_move && resp.clicked() {
        if let Some(ptr) = resp.interact_pointer_pos() {
            if let Some(pos) = hit_test_grid(ptr, origin, step, 15, 15, step * 0.48) {
                if game.cell(pos).is_none() {
                    return Some(WindowAction::MakeMove(GameMove::Place { pos }));
                }
            }
        }
    }

    None
}

/// Draws a Caro `X` (First) or `O` (Second) stone centered at `center`.
fn draw_caro_stone(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    side: PlayerSide,
    alpha: u8,
) {
    let halo = Color32::from_rgba_unmultiplied(255, 252, 244, alpha.saturating_mul(2) / 3);
    match side {
        PlayerSide::First => {
            let col = Color32::from_rgba_unmultiplied(29, 78, 216, alpha);
            let r = radius * 0.85;
            let a1 = Pos2::new(center.x - r, center.y - r);
            let b1 = Pos2::new(center.x + r, center.y + r);
            let a2 = Pos2::new(center.x - r, center.y + r);
            let b2 = Pos2::new(center.x + r, center.y - r);
            painter.line_segment([a1, b1], Stroke::new(4.6_f32, halo));
            painter.line_segment([a2, b2], Stroke::new(4.6_f32, halo));
            painter.line_segment([a1, b1], Stroke::new(2.7_f32, col));
            painter.line_segment([a2, b2], Stroke::new(2.7_f32, col));
        }
        PlayerSide::Second => {
            let col = Color32::from_rgba_unmultiplied(185, 28, 28, alpha);
            painter.circle_stroke(center, radius * 0.82, Stroke::new(4.4_f32, halo));
            painter.circle_stroke(center, radius * 0.82, Stroke::new(2.6_f32, col));
        }
    }
}

/// Renders the interactive 9×10 Xiangqi board flipped when playing Black.
fn render_xiangqi_board(
    ui: &mut egui::Ui,
    game: &XiangqiGame,
    size: Vec2,
    state: &BoardRenderState<'_>,
) -> Option<WindowAction> {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let painter = ui.painter();

    let cell = (rect.width() / 9.0).min(rect.height() / 10.0);
    let origin = Pos2::new(rect.left() + cell * 0.5, rect.top() + cell * 0.5);
    let flipped = state.local_side == PlayerSide::Second;

    let to_screen = |pos: BoardPos| -> Pos2 {
        let (sr, sc) = if flipped {
            (9 - pos.row, 8 - pos.col)
        } else {
            (pos.row, pos.col)
        };
        Pos2::new(origin.x + sc as f32 * cell, origin.y + sr as f32 * cell)
    };

    let board_bg = Color32::from_rgb(238, 206, 154);
    let wood_border = Color32::from_rgb(122, 79, 40);
    let line_col = Color32::from_rgb(96, 62, 30);

    painter.rect_filled(rect, CornerRadius::same(8), board_bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(8),
        Stroke::new(2.5_f32, wood_border),
        StrokeKind::Inside,
    );

    let outer_grid = Rect::from_min_max(
        origin,
        Pos2::new(origin.x + 8.0 * cell, origin.y + 9.0 * cell),
    );
    painter.rect_stroke(
        outer_grid.expand(3.0),
        CornerRadius::ZERO,
        Stroke::new(1.5_f32, line_col),
        StrokeKind::Middle,
    );

    let river_rect = Rect::from_min_max(
        Pos2::new(origin.x, origin.y + 4.0 * cell),
        Pos2::new(origin.x + 8.0 * cell, origin.y + 5.0 * cell),
    );
    painter.rect_filled(
        river_rect,
        CornerRadius::ZERO,
        Color32::from_rgba_unmultiplied(180, 148, 102, 48),
    );
    painter.text(
        river_rect.center(),
        Align2::CENTER_CENTER,
        "Sở Hà  ·  Hán Giới",
        FontId::new((cell * 0.34).clamp(11.0, 16.0), font_family_semibold()),
        Color32::from_rgba_unmultiplied(105, 68, 32, 210),
    );

    for r in 0..10 {
        let y = origin.y + r as f32 * cell;
        painter.line_segment(
            [Pos2::new(origin.x, y), Pos2::new(origin.x + 8.0 * cell, y)],
            Stroke::new(1.1_f32, line_col),
        );
    }

    for c in 0..9 {
        let x = origin.x + c as f32 * cell;
        if c == 0 || c == 8 {
            painter.line_segment(
                [Pos2::new(x, origin.y), Pos2::new(x, origin.y + 9.0 * cell)],
                Stroke::new(1.2_f32, line_col),
            );
        } else {
            painter.line_segment(
                [Pos2::new(x, origin.y), Pos2::new(x, origin.y + 4.0 * cell)],
                Stroke::new(1.1_f32, line_col),
            );
            painter.line_segment(
                [
                    Pos2::new(x, origin.y + 5.0 * cell),
                    Pos2::new(x, origin.y + 9.0 * cell),
                ],
                Stroke::new(1.1_f32, line_col),
            );
        }
    }

    for top_r in [0u8, 7u8] {
        let p_tl = Pos2::new(origin.x + 3.0 * cell, origin.y + top_r as f32 * cell);
        let p_br = Pos2::new(origin.x + 5.0 * cell, origin.y + (top_r + 2) as f32 * cell);
        let p_tr = Pos2::new(origin.x + 5.0 * cell, origin.y + top_r as f32 * cell);
        let p_bl = Pos2::new(origin.x + 3.0 * cell, origin.y + (top_r + 2) as f32 * cell);
        painter.line_segment([p_tl, p_br], Stroke::new(1.0_f32, line_col));
        painter.line_segment([p_tr, p_bl], Stroke::new(1.0_f32, line_col));
    }

    if let Some((from, to)) = game.last_move() {
        let marker_col = Color32::from_rgb(217, 119, 6);
        draw_corner_markers(painter, to_screen(from), cell * 0.46, marker_col);
        draw_corner_markers(painter, to_screen(to), cell * 0.46, marker_col);
    }

    for side in [PlayerSide::First, PlayerSide::Second] {
        if game.is_in_check(side) {
            if let Some(gpos) = find_xiangqi_general(game, side) {
                let c = to_screen(gpos);
                painter.circle_filled(
                    c,
                    cell * 0.50,
                    Color32::from_rgba_unmultiplied(220, 38, 38, 130),
                );
            }
        }
    }

    let legal_targets = if state.can_move {
        state
            .selected_cell
            .map(|sel| game.legal_moves_from(sel))
            .unwrap_or_default()
    } else {
        Vec::new()
    };

    for r in 0..10u8 {
        for c in 0..9u8 {
            let pos = BoardPos { row: r, col: c };
            if let Some(piece) = game.piece_at(pos) {
                let center = to_screen(pos);
                let selected = state.selected_cell == Some(pos);
                draw_xiangqi_token(painter, center, cell * 0.42, piece, selected, state.pal);
            }
        }
    }

    for target in &legal_targets {
        let center = to_screen(*target);
        if game.piece_at(*target).is_some() {
            painter.circle_stroke(
                center,
                cell * 0.46,
                Stroke::new(2.8_f32, Color32::from_rgba_unmultiplied(16, 185, 129, 225)),
            );
        } else {
            painter.circle_filled(
                center,
                cell * 0.14,
                Color32::from_rgba_unmultiplied(16, 185, 129, 210),
            );
        }
    }

    if state.can_move {
        if let Some(ptr) = resp.hover_pos() {
            if hit_test_grid(ptr, origin, cell, 10, 9, cell * 0.48).is_some() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
        }
    }

    if state.can_move && resp.clicked() {
        if let Some(ptr) = resp.interact_pointer_pos() {
            if let Some(screen_pos) = hit_test_grid(ptr, origin, cell, 10, 9, cell * 0.48) {
                let engine_pos = if flipped {
                    BoardPos {
                        row: 9 - screen_pos.row,
                        col: 8 - screen_pos.col,
                    }
                } else {
                    screen_pos
                };
                if let Some(from) = state.selected_cell {
                    if legal_targets.contains(&engine_pos) {
                        return Some(WindowAction::MakeMove(GameMove::Step {
                            from,
                            to: engine_pos,
                            promotion: None,
                        }));
                    }
                    if from == engine_pos {
                        return Some(WindowAction::SelectCell(None));
                    }
                }
                if let Some(piece) = game.piece_at(engine_pos) {
                    if piece.side == state.local_side {
                        return Some(WindowAction::SelectCell(Some(engine_pos)));
                    }
                }
                return Some(WindowAction::SelectCell(None));
            }
        }
    }

    None
}

/// Finds the current board position of `side`'s General in Xiangqi.
fn find_xiangqi_general(game: &XiangqiGame, side: PlayerSide) -> Option<BoardPos> {
    for r in 0..10u8 {
        for c in 0..9u8 {
            let pos = BoardPos { row: r, col: c };
            if let Some(piece) = game.piece_at(pos) {
                if piece.side == side && piece.kind == XiangqiPieceKind::General {
                    return Some(pos);
                }
            }
        }
    }
    None
}

/// Draws a circular ivory Xiangqi token with double inner rings and Vietnamese label.
fn draw_xiangqi_token(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    piece: XiangqiPiece,
    selected: bool,
    pal: &ThemePalette,
) {
    let accent = match piece.side {
        PlayerSide::First => Color32::from_rgb(185, 28, 28),
        PlayerSide::Second => Color32::from_rgb(36, 40, 48),
    };
    if selected {
        painter.circle_stroke(center, radius + 3.5, Stroke::new(2.8_f32, pal.primary));
    }
    painter.circle_filled(
        Pos2::new(center.x + 1.2, center.y + 1.8),
        radius,
        Color32::from_rgba_unmultiplied(40, 26, 12, 75),
    );
    painter.circle_filled(center, radius, Color32::from_rgb(252, 244, 224));
    painter.circle_stroke(center, radius, Stroke::new(1.8_f32, accent));
    painter.circle_stroke(center, radius * 0.84, Stroke::new(1.0_f32, accent));
    let label = piece.label_vi();
    let font_size = if label.chars().count() >= 5 {
        (radius * 0.50).clamp(8.5, 11.0)
    } else {
        (radius * 0.58).clamp(9.5, 12.5)
    };
    painter.text(
        center,
        Align2::CENTER_CENTER,
        label,
        FontId::new(font_size, font_family_semibold()),
        accent,
    );
}

/// Draws subtle L-shaped corner brackets centered around `center`.
fn draw_corner_markers(painter: &egui::Painter, center: Pos2, half: f32, color: Color32) {
    let arm = half * 0.34;
    let stroke = Stroke::new(2.0_f32, color);
    for (sx, sy) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let corner = Pos2::new(center.x + sx * half, center.y + sy * half);
        painter.line_segment([corner, Pos2::new(corner.x - sx * arm, corner.y)], stroke);
        painter.line_segment([corner, Pos2::new(corner.x, corner.y - sy * arm)], stroke);
    }
}

/// Renders the interactive 8×8 FIDE Chess board with vector piece silhouettes.
fn render_chess_board(
    ui: &mut egui::Ui,
    game: &ChessGame,
    size: Vec2,
    state: &BoardRenderState<'_>,
) -> Option<WindowAction> {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let painter = ui.painter();

    let margin = 18.0_f32;
    let inner_size = (rect.width().min(rect.height()) - margin - 2.0).max(160.0);
    let sq = inner_size / 8.0;
    let board_rect = Rect::from_min_size(
        Pos2::new(rect.left() + margin, rect.top() + 2.0),
        Vec2::new(inner_size, inner_size),
    );
    let flipped = state.local_side == PlayerSide::Second;

    let light_sq = Color32::from_rgb(240, 232, 210);
    let dark_sq = Color32::from_rgb(122, 152, 108);
    let border_col = Color32::from_rgb(86, 68, 52);

    let square_rect = |pos: BoardPos| -> Rect {
        let (sr, sc) = if flipped {
            (7 - pos.row, 7 - pos.col)
        } else {
            (pos.row, pos.col)
        };
        Rect::from_min_size(
            Pos2::new(
                board_rect.left() + sc as f32 * sq,
                board_rect.top() + sr as f32 * sq,
            ),
            Vec2::new(sq, sq),
        )
    };

    painter.rect_filled(board_rect.expand(2.0), CornerRadius::same(4), border_col);

    for sr in 0..8u8 {
        for sc in 0..8u8 {
            let is_light = (sr + sc) % 2 == 0;
            let cell_rect = Rect::from_min_size(
                Pos2::new(
                    board_rect.left() + sc as f32 * sq,
                    board_rect.top() + sr as f32 * sq,
                ),
                Vec2::new(sq, sq),
            );
            painter.rect_filled(
                cell_rect,
                CornerRadius::ZERO,
                if is_light { light_sq } else { dark_sq },
            );
        }
    }

    if let Some((from, to)) = game.last_move() {
        let tint = Color32::from_rgba_unmultiplied(245, 198, 66, 95);
        painter.rect_filled(square_rect(from), CornerRadius::ZERO, tint);
        painter.rect_filled(square_rect(to), CornerRadius::ZERO, tint);
    }

    if let Some(sel) = state.selected_cell {
        let srect = square_rect(sel);
        painter.rect_filled(
            srect,
            CornerRadius::ZERO,
            state.pal.primary.gamma_multiply(0.32),
        );
        painter.rect_stroke(
            srect,
            CornerRadius::ZERO,
            Stroke::new(2.2_f32, state.pal.primary),
            StrokeKind::Inside,
        );
    }

    for side in [PlayerSide::First, PlayerSide::Second] {
        if game.is_in_check(side) {
            if let Some(kpos) = find_chess_king(game, side) {
                let krect = square_rect(kpos);
                painter.circle_filled(
                    krect.center(),
                    sq * 0.46,
                    Color32::from_rgba_unmultiplied(220, 38, 38, 138),
                );
            }
        }
    }

    let coord_font = FontId::proportional(10.5);
    let files = ['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h'];
    for sc in 0..8usize {
        let file_idx = if flipped { 7 - sc } else { sc };
        if let Some(ch) = files.get(file_idx) {
            painter.text(
                Pos2::new(
                    board_rect.left() + (sc as f32 + 0.5) * sq,
                    board_rect.bottom() + 9.0,
                ),
                Align2::CENTER_CENTER,
                ch.to_string(),
                coord_font.clone(),
                state.pal.text_secondary,
            );
        }
    }
    for sr in 0..8usize {
        let rank_num = if flipped { sr + 1 } else { 8 - sr };
        painter.text(
            Pos2::new(
                rect.left() + margin * 0.45,
                board_rect.top() + (sr as f32 + 0.5) * sq,
            ),
            Align2::CENTER_CENTER,
            rank_num.to_string(),
            coord_font.clone(),
            state.pal.text_secondary,
        );
    }

    for r in 0..8u8 {
        for c in 0..8u8 {
            let pos = BoardPos { row: r, col: c };
            if let Some(piece) = game.piece_at(pos) {
                let center = square_rect(pos).center();
                draw_chess_piece_vector(painter, center, sq, piece);
            }
        }
    }

    let mut unique_targets: Vec<BoardPos> = Vec::new();
    if state.can_move {
        if let Some(sel) = state.selected_cell {
            for mv in game.legal_moves_from(sel) {
                if let GameMove::Step { to, .. } = mv {
                    if !unique_targets.contains(&to) {
                        unique_targets.push(to);
                    }
                }
            }
        }
    }

    let selected_is_pawn = state
        .selected_cell
        .and_then(|sel| game.piece_at(sel))
        .is_some_and(|p| p.kind == ChessPieceKind::Pawn);

    for target in &unique_targets {
        let trect = square_rect(*target);
        let is_en_passant = selected_is_pawn
            && state
                .selected_cell
                .is_some_and(|from| from.col != target.col);
        if game.piece_at(*target).is_some() || is_en_passant {
            painter.circle_stroke(
                trect.center(),
                sq * 0.43,
                Stroke::new(3.0_f32, Color32::from_rgba_unmultiplied(15, 23, 42, 120)),
            );
        } else {
            painter.circle_filled(
                trect.center(),
                sq * 0.16,
                Color32::from_rgba_unmultiplied(15, 23, 42, 115),
            );
        }
    }

    if state.can_move {
        if let Some(ptr) = resp.hover_pos() {
            if board_rect.contains(ptr) {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
        }
    }

    if state.can_move && resp.clicked() {
        if let Some(ptr) = resp.interact_pointer_pos() {
            if board_rect.contains(ptr) {
                let sc = ((ptr.x - board_rect.left()) / sq).floor() as i32;
                let sr = ((ptr.y - board_rect.top()) / sq).floor() as i32;
                if (0..8).contains(&sc) && (0..8).contains(&sr) {
                    let engine_pos = if flipped {
                        BoardPos {
                            row: (7 - sr) as u8,
                            col: (7 - sc) as u8,
                        }
                    } else {
                        BoardPos {
                            row: sr as u8,
                            col: sc as u8,
                        }
                    };
                    if let Some(from) = state.selected_cell {
                        if unique_targets.contains(&engine_pos) {
                            if game.needs_promotion(from, engine_pos) {
                                return Some(WindowAction::SetPendingPromotion(Some((
                                    from, engine_pos,
                                ))));
                            }
                            return Some(WindowAction::MakeMove(GameMove::Step {
                                from,
                                to: engine_pos,
                                promotion: None,
                            }));
                        }
                        if from == engine_pos {
                            return Some(WindowAction::SelectCell(None));
                        }
                    }
                    if let Some(piece) = game.piece_at(engine_pos) {
                        if piece.side == state.local_side {
                            return Some(WindowAction::SelectCell(Some(engine_pos)));
                        }
                    }
                    return Some(WindowAction::SelectCell(None));
                }
            }
        }
    }

    None
}

/// Finds the square holding `side`'s King in Chess.
fn find_chess_king(game: &ChessGame, side: PlayerSide) -> Option<BoardPos> {
    for r in 0..8u8 {
        for c in 0..8u8 {
            let pos = BoardPos { row: r, col: c };
            if let Some(piece) = game.piece_at(pos) {
                if piece.side == side && piece.kind == ChessPieceKind::King {
                    return Some(pos);
                }
            }
        }
    }
    None
}

/// Renders the inline promotion piece picker bar for a pending Chess pawn promotion.
fn render_promotion_picker(
    ui: &mut egui::Ui,
    from: BoardPos,
    to: BoardPos,
    side: PlayerSide,
    pal: &ThemePalette,
) -> Option<WindowAction> {
    let mut action: Option<WindowAction> = None;
    egui::Frame::NONE
        .fill(pal.soft_tint(pal.warning))
        .stroke(Stroke::new(1.0_f32, pal.soft_stroke(pal.warning)))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.set_width(ui.available_width().max(240.0));
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                ui.label(
                    RichText::new("Phong cấp:")
                        .font(FontId::new(12.5, font_family_semibold()))
                        .color(pal.text_primary),
                );
                let choices = [
                    (PromotionPiece::Queen, ChessPieceKind::Queen, "Hậu"),
                    (PromotionPiece::Rook, ChessPieceKind::Rook, "Xe"),
                    (PromotionPiece::Bishop, ChessPieceKind::Bishop, "Tượng"),
                    (PromotionPiece::Knight, ChessPieceKind::Knight, "Mã"),
                ];
                for (promo, kind, label) in choices {
                    let (btn_rect, resp) =
                        ui.allocate_exact_size(Vec2::new(72.0, 30.0), Sense::click());
                    let painter = ui.painter();
                    painter.rect_filled(
                        btn_rect,
                        CornerRadius::same(6),
                        if resp.hovered() {
                            pal.bg_hover
                        } else {
                            pal.bg_elevated
                        },
                    );
                    painter.rect_stroke(
                        btn_rect,
                        CornerRadius::same(6),
                        Stroke::new(
                            1.0_f32,
                            if resp.hovered() {
                                pal.primary
                            } else {
                                pal.border
                            },
                        ),
                        StrokeKind::Middle,
                    );
                    draw_chess_piece_vector(
                        painter,
                        Pos2::new(btn_rect.left() + 15.0, btn_rect.center().y),
                        24.0,
                        ChessPiece { side, kind },
                    );
                    painter.text(
                        Pos2::new(btn_rect.left() + 29.0, btn_rect.center().y),
                        Align2::LEFT_CENTER,
                        label,
                        FontId::proportional(11.5),
                        pal.text_primary,
                    );
                    if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        action = Some(WindowAction::MakeMove(GameMove::Step {
                            from,
                            to,
                            promotion: Some(promo),
                        }));
                    }
                }
                if ui
                    .add(secondary_button("Hủy", pal, false))
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .clicked()
                {
                    action = Some(WindowAction::SetPendingPromotion(None));
                }
            });
        });
    action
}

/// Renders footer controls tailored to `WaitingAccept`, `Playing`, and `Finished` phases.
fn render_window_footer(
    ui: &mut egui::Ui,
    snap: &SessionSnapshot,
    pal: &ThemePalette,
) -> Option<WindowAction> {
    let mut action: Option<WindowAction> = None;
    let controls_enabled = !snap.has_pending_outbound;

    match snap.phase {
        SessionPhase::WaitingAccept => {
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(controls_enabled, secondary_button("Hủy lời mời", pal, true))
                    .on_hover_cursor(if controls_enabled {
                        CursorIcon::PointingHand
                    } else {
                        CursorIcon::Default
                    })
                    .clicked()
                {
                    action = Some(WindowAction::CancelInvite);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(secondary_button(
                            &format!("{} Thu nhỏ", lucide::MINUS),
                            pal,
                            false,
                        ))
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                    {
                        action = Some(WindowAction::Minimize);
                    }
                });
            });
        }
        SessionPhase::Playing => {
            if snap.has_incoming_draw_offer {
                egui::Frame::NONE
                    .fill(pal.soft_tint(pal.warning))
                    .stroke(Stroke::new(1.0_f32, pal.soft_stroke(pal.warning)))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(10, 7))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width().max(220.0));
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Đối thủ xin hòa")
                                    .font(FontId::new(12.5, font_family_semibold()))
                                    .color(pal.text_primary),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui
                                    .add_enabled(
                                        controls_enabled,
                                        secondary_button("Từ chối", pal, false),
                                    )
                                    .on_hover_cursor(if controls_enabled {
                                        CursorIcon::PointingHand
                                    } else {
                                        CursorIcon::Default
                                    })
                                    .clicked()
                                {
                                    action = Some(WindowAction::RespondDraw(false));
                                }
                                if ui
                                    .add_enabled(
                                        controls_enabled,
                                        primary_button("Đồng ý hòa", pal),
                                    )
                                    .on_hover_cursor(if controls_enabled {
                                        CursorIcon::PointingHand
                                    } else {
                                        CursorIcon::Default
                                    })
                                    .clicked()
                                {
                                    action = Some(WindowAction::RespondDraw(true));
                                }
                            });
                        });
                    });
                ui.add_space(4.0);
            }
            if snap.turn == snap.local_side {
                if let Some((reason, intended_move)) = snap.claimable_draw {
                    let claim_label = match (reason, intended_move.is_some()) {
                        (DrawReason::ThreefoldRepetition, false) => "Yêu cầu hòa (lặp 3 lần)",
                        (DrawReason::FiftyMoveRule, false) => "Yêu cầu hòa (50 nước)",
                        (DrawReason::ThreefoldRepetition, true) => {
                            "Yêu cầu hòa theo nước đi (lặp 3 lần)"
                        }
                        (DrawReason::FiftyMoveRule, true) => "Yêu cầu hòa theo nước đi (50 nước)",
                        _ => "Yêu cầu hòa theo luật",
                    };
                    if ui
                        .add_enabled(controls_enabled, primary_button(claim_label, pal))
                        .on_hover_cursor(if controls_enabled {
                            CursorIcon::PointingHand
                        } else {
                            CursorIcon::Default
                        })
                        .clicked()
                    {
                        action = Some(WindowAction::ClaimDraw(intended_move));
                    }
                    ui.add_space(4.0);
                }
            }
            ui.horizontal(|ui| {
                let draw_enabled = controls_enabled && !snap.has_outgoing_draw_offer;
                let label = if snap.has_outgoing_draw_offer {
                    "Đã gửi xin hòa"
                } else {
                    "Xin hòa"
                };
                if ui
                    .add_enabled(draw_enabled, secondary_button(label, pal, false))
                    .on_hover_cursor(if draw_enabled {
                        CursorIcon::PointingHand
                    } else {
                        CursorIcon::Default
                    })
                    .clicked()
                {
                    action = Some(WindowAction::OfferDraw);
                }
                if ui
                    .add_enabled(controls_enabled, secondary_button("Đầu hàng", pal, true))
                    .on_hover_cursor(if controls_enabled {
                        CursorIcon::PointingHand
                    } else {
                        CursorIcon::Default
                    })
                    .clicked()
                {
                    action = Some(WindowAction::Resign);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(secondary_button(
                            &format!("{} Thu nhỏ", lucide::MINUS),
                            pal,
                            false,
                        ))
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                    {
                        action = Some(WindowAction::Minimize);
                    }
                });
            });
        }
        SessionPhase::Finished => {
            if snap.incoming_rematch_offer {
                egui::Frame::NONE
                    .fill(pal.soft_tint(pal.primary))
                    .stroke(Stroke::new(1.0_f32, pal.soft_stroke(pal.primary)))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(10, 7))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width().max(220.0));
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Đối thủ mời chơi lại")
                                    .font(FontId::new(12.5, font_family_semibold()))
                                    .color(pal.text_primary),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui
                                    .add_enabled(
                                        controls_enabled,
                                        secondary_button("Từ chối", pal, false),
                                    )
                                    .on_hover_cursor(if controls_enabled {
                                        CursorIcon::PointingHand
                                    } else {
                                        CursorIcon::Default
                                    })
                                    .clicked()
                                {
                                    action = Some(WindowAction::DeclineRematch);
                                }
                                if ui
                                    .add_enabled(
                                        controls_enabled,
                                        primary_button(
                                            &format!("{} Chấp nhận chơi lại", lucide::REFRESH),
                                            pal,
                                        ),
                                    )
                                    .on_hover_cursor(if controls_enabled {
                                        CursorIcon::PointingHand
                                    } else {
                                        CursorIcon::Default
                                    })
                                    .clicked()
                                {
                                    action = Some(WindowAction::AcceptRematch);
                                }
                            });
                        });
                    });
                ui.add_space(4.0);
            }
            ui.horizontal(|ui| {
                if snap.outgoing_rematch_offer {
                    if ui
                        .add_enabled(
                            controls_enabled,
                            secondary_button("Hủy mời chơi lại", pal, false),
                        )
                        .on_hover_cursor(if controls_enabled {
                            CursorIcon::PointingHand
                        } else {
                            CursorIcon::Default
                        })
                        .clicked()
                    {
                        action = Some(WindowAction::CancelRematch);
                    }
                } else if !snap.incoming_rematch_offer {
                    let label = format!("{} Chơi lại", lucide::REFRESH);
                    if ui
                        .add_enabled(controls_enabled, primary_button(&label, pal))
                        .on_hover_cursor(if controls_enabled {
                            CursorIcon::PointingHand
                        } else {
                            CursorIcon::Default
                        })
                        .clicked()
                    {
                        action = Some(WindowAction::RequestRematch);
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(secondary_button("Đóng", pal, false))
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                    {
                        action = Some(WindowAction::Minimize);
                    }
                });
            });
        }
    }

    action
}

/// Finds the closest valid board intersection within `max_dist` pixels of `ptr`.
fn hit_test_grid(
    ptr: Pos2,
    origin: Pos2,
    step: f32,
    rows: usize,
    cols: usize,
    max_dist: f32,
) -> Option<BoardPos> {
    if step <= 0.0 || rows == 0 || cols == 0 {
        return None;
    }
    let col_f = (ptr.x - origin.x) / step;
    let row_f = (ptr.y - origin.y) / step;
    let col = col_f.round() as i32;
    let row = row_f.round() as i32;
    if row < 0 || col < 0 || row as usize >= rows || col as usize >= cols {
        return None;
    }
    let center = Pos2::new(origin.x + col as f32 * step, origin.y + row as f32 * step);
    if ptr.distance(center) <= max_dist {
        Some(BoardPos {
            row: row as u8,
            col: col as u8,
        })
    } else {
        None
    }
}

/// Draws a crisp geometric gamepad silhouette using `egui::Painter` primitives.
fn draw_gamepad_icon(painter: &egui::Painter, center: Pos2, size: f32, color: Color32) {
    let scale = size / 18.0;
    let body = Rect::from_center_size(center, Vec2::new(16.0 * scale, 10.6 * scale));
    let radius = (4.8 * scale).round().clamp(2.0, 8.0) as u8;
    painter.rect_stroke(
        body,
        CornerRadius::same(radius),
        Stroke::new(1.45 * scale, color),
        StrokeKind::Middle,
    );

    let dpad = Pos2::new(center.x - 3.6 * scale, center.y);
    let arm = 2.0 * scale;
    let dpad_stroke = Stroke::new(1.4 * scale, color);
    painter.line_segment(
        [
            Pos2::new(dpad.x - arm, dpad.y),
            Pos2::new(dpad.x + arm, dpad.y),
        ],
        dpad_stroke,
    );
    painter.line_segment(
        [
            Pos2::new(dpad.x, dpad.y - arm),
            Pos2::new(dpad.x, dpad.y + arm),
        ],
        dpad_stroke,
    );

    let dot_r = (1.05 * scale).max(0.9);
    painter.circle_filled(
        Pos2::new(center.x + 2.7 * scale, center.y + 1.0 * scale),
        dot_r,
        color,
    );
    painter.circle_filled(
        Pos2::new(center.x + 4.8 * scale, center.y - 1.0 * scale),
        dot_r,
        color,
    );
}

/// Draws the miniature game icon badge shown inside each launcher game card.
fn draw_game_card_icon(painter: &egui::Painter, rect: Rect, kind: GameKind, pal: &ThemePalette) {
    let center = rect.center();
    match kind {
        GameKind::Caro => {
            painter.rect_filled(
                rect,
                CornerRadius::same(8),
                Color32::from_rgb(245, 224, 180),
            );
            painter.rect_stroke(
                rect,
                CornerRadius::same(8),
                Stroke::new(1.0_f32, Color32::from_rgb(176, 130, 74)),
                StrokeKind::Inside,
            );
            let x_c = Pos2::new(center.x - 7.5, center.y - 5.5);
            let r = 5.0;
            let xs = Stroke::new(2.2_f32, Color32::from_rgb(29, 78, 216));
            painter.line_segment(
                [
                    Pos2::new(x_c.x - r, x_c.y - r),
                    Pos2::new(x_c.x + r, x_c.y + r),
                ],
                xs,
            );
            painter.line_segment(
                [
                    Pos2::new(x_c.x - r, x_c.y + r),
                    Pos2::new(x_c.x + r, x_c.y - r),
                ],
                xs,
            );
            painter.circle_stroke(
                Pos2::new(center.x + 7.5, center.y + 6.0),
                5.3,
                Stroke::new(2.2_f32, Color32::from_rgb(185, 28, 28)),
            );
        }
        GameKind::Xiangqi => {
            painter.rect_filled(
                rect,
                CornerRadius::same(8),
                Color32::from_rgb(238, 206, 154),
            );
            painter.rect_stroke(
                rect,
                CornerRadius::same(8),
                Stroke::new(1.0_f32, Color32::from_rgb(138, 94, 48)),
                StrokeKind::Inside,
            );
            let crimson = Color32::from_rgb(185, 28, 28);
            painter.circle_filled(center, 15.5, Color32::from_rgb(252, 244, 224));
            painter.circle_stroke(center, 15.5, Stroke::new(1.5_f32, crimson));
            painter.circle_stroke(center, 12.8, Stroke::new(0.9_f32, crimson));
            painter.text(
                center,
                Align2::CENTER_CENTER,
                "Tướng",
                FontId::new(8.2, font_family_semibold()),
                crimson,
            );
        }
        GameKind::Chess => {
            painter.rect_filled(
                rect,
                CornerRadius::same(8),
                if pal.is_dark {
                    Color32::from_rgb(92, 118, 84)
                } else {
                    Color32::from_rgb(220, 232, 212)
                },
            );
            painter.rect_stroke(
                rect,
                CornerRadius::same(8),
                Stroke::new(1.0_f32, Color32::from_rgb(92, 118, 84)),
                StrokeKind::Inside,
            );
            draw_chess_piece_vector(
                painter,
                center,
                34.0,
                ChessPiece {
                    side: PlayerSide::First,
                    kind: ChessPieceKind::King,
                },
            );
        }
    }
}

/// Draws a Chess piece silhouette using convex geometric primitives and crisp outlines.
fn draw_chess_piece_vector(painter: &egui::Painter, center: Pos2, sq_size: f32, piece: ChessPiece) {
    let r = sq_size * 0.40;
    let (fill, outline) = match piece.side {
        PlayerSide::First => (
            Color32::from_rgb(252, 250, 245),
            Color32::from_rgb(30, 35, 42),
        ),
        PlayerSide::Second => (
            Color32::from_rgb(34, 38, 46),
            Color32::from_rgb(225, 222, 212),
        ),
    };
    let pt = |nx: f32, ny: f32| Pos2::new(center.x + nx * r, center.y + ny * r);
    let stroke_w = (sq_size * 0.036).clamp(1.0, 1.8);
    let stroke = Stroke::new(stroke_w, outline);

    painter.circle_filled(
        Pos2::new(center.x, center.y + r * 0.72),
        r * 0.48,
        Color32::from_rgba_unmultiplied(15, 23, 42, 40),
    );

    let draw_base = || {
        painter.add(Shape::convex_polygon(
            vec![
                pt(-0.58, 0.80),
                pt(0.58, 0.80),
                pt(0.48, 0.56),
                pt(-0.48, 0.56),
            ],
            fill,
            stroke,
        ));
        painter.add(Shape::convex_polygon(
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

    match piece.kind {
        ChessPieceKind::King => {
            painter.line_segment(
                [pt(0.0, -0.92), pt(0.0, -0.46)],
                Stroke::new(stroke_w * 1.4, outline),
            );
            painter.line_segment(
                [pt(-0.19, -0.73), pt(0.19, -0.73)],
                Stroke::new(stroke_w * 1.4, outline),
            );
            painter.add(Shape::convex_polygon(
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
            painter.add(Shape::convex_polygon(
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
        ChessPieceKind::Queen => {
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
                painter.add(Shape::convex_polygon(
                    vec![pt(bx - 0.14, 0.12), pt(*tx, *ty), pt(bx + 0.14, 0.12)],
                    fill,
                    stroke,
                ));
                painter.circle_filled(pt(*tx, *ty - 0.06), r * 0.09, fill);
                painter.circle_stroke(pt(*tx, *ty - 0.06), r * 0.09, stroke);
            }
            painter.add(Shape::convex_polygon(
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
        ChessPieceKind::Rook => {
            painter.add(Shape::convex_polygon(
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
                painter.rect_stroke(merlon, CornerRadius::ZERO, stroke, StrokeKind::Middle);
            }
            painter.add(Shape::convex_polygon(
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
        ChessPieceKind::Bishop => {
            painter.circle_filled(pt(0.0, -0.76), r * 0.11, fill);
            painter.circle_stroke(pt(0.0, -0.76), r * 0.11, stroke);
            painter.add(Shape::convex_polygon(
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
            painter.rect_stroke(collar, CornerRadius::same(2), stroke, StrokeKind::Middle);
            draw_base();
        }
        ChessPieceKind::Knight => {
            painter.add(Shape::convex_polygon(
                vec![pt(-0.10, -0.68), pt(0.06, -0.44), pt(-0.14, -0.36)],
                fill,
                stroke,
            ));
            painter.add(Shape::convex_polygon(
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
            painter.add(Shape::convex_polygon(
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
        ChessPieceKind::Pawn => {
            painter.circle_filled(pt(0.0, -0.36), r * 0.25, fill);
            painter.circle_stroke(pt(0.0, -0.36), r * 0.25, stroke);
            let collar = Rect::from_min_max(pt(-0.22, -0.10), pt(0.22, 0.02));
            painter.rect_filled(collar, CornerRadius::same(2), fill);
            painter.rect_stroke(collar, CornerRadius::same(2), stroke, StrokeKind::Middle);
            painter.add(Shape::convex_polygon(
                vec![
                    pt(-0.18, 0.02),
                    pt(0.18, 0.02),
                    pt(0.34, 0.56),
                    pt(-0.34, 0.56),
                ],
                fill,
                stroke,
            ));
            painter.add(Shape::convex_polygon(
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

/// Builds a primary accent action button matching the application design tokens.
fn primary_button(label: &str, pal: &ThemePalette) -> egui::Button<'static> {
    egui::Button::new(
        RichText::new(label)
            .size(12.0)
            .color(pal.primary_fg)
            .strong(),
    )
    .fill(pal.primary)
    .stroke(Stroke::new(1.0_f32, pal.primary))
    .corner_radius(CornerRadius::same(6))
    .min_size(Vec2::new(72.0, 28.0))
}

/// Builds a secondary outline or danger-tinted button matching the application design tokens.
fn secondary_button(label: &str, pal: &ThemePalette, danger: bool) -> egui::Button<'static> {
    let (fill, stroke_col, fg) = if danger {
        (
            pal.soft_tint(pal.danger),
            pal.soft_stroke(pal.danger),
            pal.danger_text,
        )
    } else {
        (pal.bg_elevated, pal.border, pal.text_primary)
    };
    egui::Button::new(RichText::new(label).size(12.0).color(fg))
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, stroke_col))
        .corner_radius(CornerRadius::same(6))
        .min_size(Vec2::new(64.0, 28.0))
}

/// Builds a compact toggle chip for selecting first/second player turn.
fn toggle_chip(label: &str, selected: bool, pal: &ThemePalette) -> egui::Button<'static> {
    let (fill, stroke_col, fg) = if selected {
        (
            pal.soft_tint(pal.primary),
            pal.soft_stroke(pal.primary),
            pal.primary_hover,
        )
    } else {
        (pal.bg_elevated, pal.border, pal.text_secondary)
    };
    egui::Button::new(RichText::new(label).size(11.5).color(fg).strong())
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, stroke_col))
        .corner_radius(CornerRadius::same(6))
        .min_size(Vec2::new(68.0, 24.0))
}
