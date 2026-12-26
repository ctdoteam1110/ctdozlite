//! Built-in peer-to-peer board games plugin state machine and game engine dispatch.

pub mod caro;
pub mod chess;
pub mod protocol;
pub mod types;
pub mod xiangqi;

pub use types::*;

use std::collections::{HashMap, HashSet, VecDeque};
use std::fmt::Write as _;
use std::sync::atomic::{AtomicU64, Ordering};

use self::protocol::{ExtractedGameMessage, WirePacket, WirePayload, WIRE_VERSION};

/// Maximum number of processed message IDs retained for deduplication.
const SEEN_MSG_CAP: usize = 2048;

/// Monotonic counter used only if the OS CSPRNG fails during match ID generation.
static FALLBACK_ID_COUNTER: AtomicU64 = AtomicU64::new(1);

/// Concrete game engine instance backing an active or finished session.
#[derive(Debug, Clone)]
pub enum GameBoard {
    /// 15×15 Caro board engine.
    Caro(caro::CaroGame),
    /// 9×10 Xiangqi board engine.
    Xiangqi(xiangqi::XiangqiGame),
    /// 8×8 FIDE Chess board engine.
    Chess(chess::ChessGame),
}

impl GameBoard {
    /// Constructs a fresh starting board for `kind`.
    pub fn new(kind: GameKind) -> Self {
        match kind {
            GameKind::Caro => Self::Caro(caro::CaroGame::new()),
            GameKind::Xiangqi => Self::Xiangqi(xiangqi::XiangqiGame::new()),
            GameKind::Chess => Self::Chess(chess::ChessGame::new()),
        }
    }

    /// Returns the game variant represented by this board.
    pub fn kind(&self) -> GameKind {
        match self {
            Self::Caro(_) => GameKind::Caro,
            Self::Xiangqi(_) => GameKind::Xiangqi,
            Self::Chess(_) => GameKind::Chess,
        }
    }

    /// Returns the side whose turn it is to move.
    pub fn turn(&self) -> PlayerSide {
        match self {
            Self::Caro(g) => g.turn(),
            Self::Xiangqi(g) => g.turn(),
            Self::Chess(g) => g.turn(),
        }
    }

    /// Returns the current engine outcome without session-level overrides.
    pub fn outcome(&self) -> GameOutcome {
        match self {
            Self::Caro(g) => g.outcome(),
            Self::Xiangqi(g) => g.outcome(),
            Self::Chess(g) => g.outcome(),
        }
    }

    /// Returns the number of applied plies/moves in the current game.
    pub fn move_count(&self) -> usize {
        match self {
            Self::Caro(g) => g.move_count(),
            Self::Xiangqi(g) => g.move_count(),
            Self::Chess(g) => g.move_count(),
        }
    }

    /// Validates and applies a move to the underlying game engine.
    pub fn apply_move(&mut self, mv: &GameMove) -> Result<(), String> {
        match self {
            Self::Caro(g) => g.apply_move(mv),
            Self::Xiangqi(g) => g.apply_move(mv),
            Self::Chess(g) => g.apply_move(mv),
        }
    }

    /// Resets the board to its initial starting position for the same game variant.
    pub fn reset(&mut self) {
        *self = Self::new(self.kind());
    }
}

/// Lifecycle phase of a local board game session for a conversation thread.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionPhase {
    /// Outgoing invitation sent; waiting for peer acceptance or decline.
    WaitingAccept,
    /// Match is active and accepts moves, draw offers, or resignation.
    Playing,
    /// Match has ended by board rule, resignation, or draw agreement.
    Finished,
}

/// Local session state for a board game attached to a single chat thread.
#[derive(Debug, Clone)]
pub struct GameSession {
    /// Shared identifier tying all wire packets to this match.
    pub match_id: String,
    /// Chat thread identifier where wire messages are exchanged.
    pub thread_id: String,
    /// Display name of the peer or group thread.
    pub peer_name: String,
    /// Whether the backing chat thread is a group conversation.
    pub is_group: bool,
    /// Side controlled by the local user.
    pub local_side: PlayerSide,
    /// Current lifecycle phase of this session.
    pub phase: SessionPhase,
    /// Game engine state for this match.
    pub board: GameBoard,
    /// Highest sequence counter observed or sent in this session.
    pub seq: u32,
    /// Session-level outcome override for resignation or draw agreement.
    pub forced_outcome: Option<GameOutcome>,
    /// Side that currently has an unanswered draw offer open.
    pub pending_draw_offer_from: Option<PlayerSide>,
    /// Side that currently has an unanswered rematch offer open.
    pub pending_rematch_from: Option<PlayerSide>,
    /// Optional localized status banner shown inside the game window.
    pub status_notice: Option<String>,
    /// Currently selected source cell for two-step piece movement in the UI.
    pub selected_cell: Option<BoardPos>,
    /// Pending pawn promotion coordinates `(from, to)` awaiting user piece choice.
    pub pending_promotion: Option<(BoardPos, BoardPos)>,
}

impl GameSession {
    /// Returns `forced_outcome` when set, otherwise delegates to `board.outcome()`.
    pub fn effective_outcome(&self) -> GameOutcome {
        self.forced_outcome.unwrap_or_else(|| self.board.outcome())
    }
}

/// Incoming invitation awaiting local user acceptance or decline.
#[derive(Debug, Clone)]
pub struct PendingInvite {
    /// Shared match identifier carried by the invite packet.
    pub match_id: String,
    /// Chat thread identifier that delivered the invite.
    pub thread_id: String,
    /// Display name of the peer or group thread.
    pub peer_name: String,
    /// Whether the backing chat thread is a group conversation.
    pub is_group: bool,
    /// Game variant proposed by the host.
    pub game: GameKind,
    /// Side claimed by the host.
    pub host_side: PlayerSide,
    /// Timestamp when the invite message was received.
    pub received_ts: i64,
}

/// Encoded protocol packet queued for transmission over the chat worker.
#[derive(Debug, Clone)]
pub struct OutboundGamePacket {
    /// Destination chat thread identifier.
    pub thread_id: String,
    /// Whether the destination thread is a group conversation.
    pub is_group: bool,
    /// Encoded wire string ready to send as message text.
    pub wire_text: String,
}

/// Plugin-wide in-memory state managing invitations, sessions, and outbound queues.
pub struct BoardGamePluginState {
    sessions: HashMap<String, GameSession>,
    pending_invites: HashMap<String, PendingInvite>,
    open_window_thread: Option<String>,
    /// Default side preference selected when creating a new invite.
    pub preferred_side: PlayerSide,
    outbound_queue: Vec<OutboundGamePacket>,
    toast_queue: Vec<String>,
    seen_msg_ids: VecDeque<String>,
    seen_msg_set: HashSet<String>,
}

impl Default for BoardGamePluginState {
    fn default() -> Self {
        Self {
            sessions: HashMap::new(),
            pending_invites: HashMap::new(),
            open_window_thread: None,
            preferred_side: PlayerSide::First,
            outbound_queue: Vec::new(),
            toast_queue: Vec::new(),
            seen_msg_ids: VecDeque::new(),
            seen_msg_set: HashSet::new(),
        }
    }
}

impl BoardGamePluginState {
    /// Creates an empty board games plugin state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a new outgoing invitation and opens the game window for `thread_id`.
    pub fn create_invite(
        &mut self,
        thread_id: &str,
        peer_name: &str,
        is_group: bool,
        game: GameKind,
        local_side: PlayerSide,
    ) -> Result<(), String> {
        if thread_id.trim().is_empty() {
            return Err("Không xác định được cuộc trò chuyện để gửi lời mời.".to_string());
        }
        if self
            .sessions
            .get(thread_id)
            .is_some_and(|s| s.phase != SessionPhase::Finished)
        {
            return Err(
                "Đang có ván đấu hoặc lời mời chờ phản hồi trong cuộc trò chuyện này.".to_string(),
            );
        }
        let match_id = generate_match_id();
        let wire_text = encode_for_queue(
            &match_id,
            0,
            WirePayload::Invite {
                game,
                host_side: local_side,
            },
        )?;
        self.pending_invites.remove(thread_id);
        let session = GameSession {
            match_id,
            thread_id: thread_id.to_string(),
            peer_name: peer_name.to_string(),
            is_group,
            local_side,
            phase: SessionPhase::WaitingAccept,
            board: GameBoard::new(game),
            seq: 0,
            forced_outcome: None,
            pending_draw_offer_from: None,
            pending_rematch_from: None,
            status_notice: Some(format!(
                "Đã gửi lời mời chơi {} cho {peer_name}. Đang chờ phản hồi…",
                game.display_name_vi()
            )),
            selected_cell: None,
            pending_promotion: None,
        };
        self.sessions.insert(thread_id.to_string(), session);
        self.open_window_thread = Some(thread_id.to_string());
        self.outbound_queue.push(OutboundGamePacket {
            thread_id: thread_id.to_string(),
            is_group,
            wire_text,
        });
        Ok(())
    }

    /// Cancels an outgoing `WaitingAccept` invitation and notifies the peer.
    pub fn cancel_invite(&mut self, thread_id: &str) {
        let should_remove = self
            .sessions
            .get(thread_id)
            .is_some_and(|s| s.phase == SessionPhase::WaitingAccept);
        if !should_remove {
            return;
        }
        if let Some(session) = self.sessions.remove(thread_id) {
            let next_seq = session.seq.saturating_add(1);
            if let Ok(wire_text) =
                encode_for_queue(&session.match_id, next_seq, WirePayload::Decline)
            {
                self.outbound_queue.push(OutboundGamePacket {
                    thread_id: session.thread_id,
                    is_group: session.is_group,
                    wire_text,
                });
            }
            if self.open_window_thread.as_deref() == Some(thread_id) {
                self.open_window_thread = None;
            }
        }
    }

    /// Accepts an incoming pending invitation, starts play, and opens the game window.
    pub fn accept_invite(&mut self, thread_id: &str) -> Result<(), String> {
        let invite = self
            .pending_invites
            .get(thread_id)
            .ok_or_else(|| "Không có lời mời nào đang chờ.".to_string())?
            .clone();
        let wire_text = encode_for_queue(
            &invite.match_id,
            0,
            WirePayload::Accept { game: invite.game },
        )?;
        self.pending_invites.remove(thread_id);
        let local_side = invite.host_side.opposite();
        let session = GameSession {
            match_id: invite.match_id,
            thread_id: invite.thread_id.clone(),
            peer_name: invite.peer_name.clone(),
            is_group: invite.is_group,
            local_side,
            phase: SessionPhase::Playing,
            board: GameBoard::new(invite.game),
            seq: 0,
            forced_outcome: None,
            pending_draw_offer_from: None,
            pending_rematch_from: None,
            status_notice: Some(format!(
                "Đã bắt đầu ván {} với {} — bạn cầm {}.",
                invite.game.display_name_vi(),
                invite.peer_name,
                invite.game.side_label_vi(local_side)
            )),
            selected_cell: None,
            pending_promotion: None,
        };
        self.sessions.insert(thread_id.to_string(), session);
        self.open_window_thread = Some(thread_id.to_string());
        self.outbound_queue.push(OutboundGamePacket {
            thread_id: invite.thread_id,
            is_group: invite.is_group,
            wire_text,
        });
        Ok(())
    }

    /// Declines an incoming pending invitation and notifies the host.
    pub fn decline_invite(&mut self, thread_id: &str) -> Result<(), String> {
        let invite = self
            .pending_invites
            .get(thread_id)
            .ok_or_else(|| "Không có lời mời nào đang chờ.".to_string())?;
        let wire_text = encode_for_queue(&invite.match_id, 0, WirePayload::Decline)?;
        let target_thread = invite.thread_id.clone();
        let is_group = invite.is_group;
        self.pending_invites.remove(thread_id);
        self.outbound_queue.push(OutboundGamePacket {
            thread_id: target_thread,
            is_group,
            wire_text,
        });
        Ok(())
    }

    /// Validates, applies, and queues a local move on the active match.
    pub fn make_local_move(&mut self, thread_id: &str, mv: GameMove) -> Result<(), String> {
        let session = self
            .sessions
            .get_mut(thread_id)
            .ok_or_else(|| "Không tìm thấy ván đấu đang mở.".to_string())?;
        if session.phase != SessionPhase::Playing {
            return Err("Ván đấu chưa bắt đầu hoặc đã kết thúc.".to_string());
        }
        if session.board.turn() != session.local_side {
            return Err("Chưa đến lượt của bạn.".to_string());
        }
        let next_seq = session.seq.saturating_add(1);
        let wire_text = encode_for_queue(
            &session.match_id,
            next_seq,
            WirePayload::Move {
                side: session.local_side,
                mv,
            },
        )?;
        session.board.apply_move(&mv)?;
        session.seq = next_seq;
        session.selected_cell = None;
        session.pending_promotion = None;
        session.pending_draw_offer_from = None;
        let outcome = session.effective_outcome();
        if outcome.is_finished() {
            session.phase = SessionPhase::Finished;
            session.status_notice =
                Some(outcome.describe_vi(session.board.kind(), session.local_side));
        } else if matches!(outcome, GameOutcome::InCheck(_)) {
            session.status_notice =
                Some(outcome.describe_vi(session.board.kind(), session.local_side));
        } else {
            session.status_notice = None;
        }
        let target_thread = session.thread_id.clone();
        let is_group = session.is_group;
        self.outbound_queue.push(OutboundGamePacket {
            thread_id: target_thread,
            is_group,
            wire_text,
        });
        Ok(())
    }

    /// Resigns an active match on behalf of the local player and notifies the peer.
    pub fn resign(&mut self, thread_id: &str) -> Result<(), String> {
        let session = self
            .sessions
            .get_mut(thread_id)
            .ok_or_else(|| "Không tìm thấy ván đấu đang mở.".to_string())?;
        if session.phase != SessionPhase::Playing {
            return Err("Chỉ có thể đầu hàng khi ván đấu đang diễn ra.".to_string());
        }
        let next_seq = session.seq.saturating_add(1);
        let wire_text = encode_for_queue(
            &session.match_id,
            next_seq,
            WirePayload::Resign {
                side: session.local_side,
            },
        )?;
        let outcome = GameOutcome::Won {
            winner: session.local_side.opposite(),
            reason: WinReason::Resign,
        };
        session.seq = next_seq;
        session.forced_outcome = Some(outcome);
        session.phase = SessionPhase::Finished;
        session.pending_draw_offer_from = None;
        session.selected_cell = None;
        session.pending_promotion = None;
        session.status_notice = Some(outcome.describe_vi(session.board.kind(), session.local_side));
        let target_thread = session.thread_id.clone();
        let is_group = session.is_group;
        self.outbound_queue.push(OutboundGamePacket {
            thread_id: target_thread,
            is_group,
            wire_text,
        });
        Ok(())
    }

    /// Sends a draw offer during an active match.
    pub fn offer_draw(&mut self, thread_id: &str) -> Result<(), String> {
        let session = self
            .sessions
            .get_mut(thread_id)
            .ok_or_else(|| "Không tìm thấy ván đấu đang mở.".to_string())?;
        if session.phase != SessionPhase::Playing {
            return Err("Chỉ có thể xin hòa khi ván đấu đang diễn ra.".to_string());
        }
        if session.pending_draw_offer_from == Some(session.local_side) {
            return Err("Bạn đã gửi lời mời hòa rồi.".to_string());
        }
        let next_seq = session.seq.saturating_add(1);
        let wire_text = encode_for_queue(
            &session.match_id,
            next_seq,
            WirePayload::DrawOffer {
                side: session.local_side,
            },
        )?;
        session.seq = next_seq;
        session.pending_draw_offer_from = Some(session.local_side);
        session.status_notice = Some("Đã gửi lời mời hòa. Đang chờ đối thủ phản hồi…".to_string());
        let target_thread = session.thread_id.clone();
        let is_group = session.is_group;
        self.outbound_queue.push(OutboundGamePacket {
            thread_id: target_thread,
            is_group,
            wire_text,
        });
        Ok(())
    }

    /// Accepts or rejects a peer's pending draw offer.
    pub fn respond_draw(&mut self, thread_id: &str, accept: bool) -> Result<(), String> {
        let session = self
            .sessions
            .get_mut(thread_id)
            .ok_or_else(|| "Không tìm thấy ván đấu đang mở.".to_string())?;
        if session.phase != SessionPhase::Playing {
            return Err("Ván đấu không ở trạng thái đang diễn ra.".to_string());
        }
        if session.pending_draw_offer_from != Some(session.local_side.opposite()) {
            return Err("Không có lời mời hòa nào từ đối thủ.".to_string());
        }
        let next_seq = session.seq.saturating_add(1);
        let wire_text = encode_for_queue(
            &session.match_id,
            next_seq,
            WirePayload::DrawResponse {
                side: session.local_side,
                accept,
            },
        )?;
        session.seq = next_seq;
        session.pending_draw_offer_from = None;
        if accept {
            let outcome = GameOutcome::Draw(DrawReason::Agreement);
            session.forced_outcome = Some(outcome);
            session.phase = SessionPhase::Finished;
            session.selected_cell = None;
            session.pending_promotion = None;
            session.status_notice =
                Some(outcome.describe_vi(session.board.kind(), session.local_side));
        } else {
            session.status_notice = Some("Bạn đã từ chối lời mời hòa.".to_string());
        }
        let target_thread = session.thread_id.clone();
        let is_group = session.is_group;
        self.outbound_queue.push(OutboundGamePacket {
            thread_id: target_thread,
            is_group,
            wire_text,
        });
        Ok(())
    }

    /// Proposes a rematch with swapped sides after a finished match.
    pub fn request_rematch(&mut self, thread_id: &str) -> Result<(), String> {
        let session = self
            .sessions
            .get_mut(thread_id)
            .ok_or_else(|| "Không tìm thấy ván đấu.".to_string())?;
        if session.phase != SessionPhase::Finished {
            return Err("Chỉ có thể mời tái đấu sau khi ván đấu kết thúc.".to_string());
        }
        let next_seq = session.seq.saturating_add(1);
        let wire_text = encode_for_queue(
            &session.match_id,
            next_seq,
            WirePayload::RematchOffer {
                side: session.local_side,
            },
        )?;
        session.seq = next_seq;
        session.pending_rematch_from = Some(session.local_side);
        session.status_notice =
            Some("Đã gửi lời mời tái đấu. Đang chờ đối thủ phản hồi…".to_string());
        let target_thread = session.thread_id.clone();
        let is_group = session.is_group;
        self.outbound_queue.push(OutboundGamePacket {
            thread_id: target_thread,
            is_group,
            wire_text,
        });
        Ok(())
    }

    /// Accepts a peer's rematch offer, swaps sides, and resets the board for play.
    pub fn accept_rematch(&mut self, thread_id: &str) -> Result<(), String> {
        let session = self
            .sessions
            .get_mut(thread_id)
            .ok_or_else(|| "Không tìm thấy ván đấu.".to_string())?;
        if session.phase != SessionPhase::Finished {
            return Err("Ván đấu chưa kết thúc.".to_string());
        }
        if session.pending_rematch_from != Some(session.local_side.opposite()) {
            return Err("Không có lời mời tái đấu nào từ đối thủ.".to_string());
        }
        let next_seq = session.seq.saturating_add(1);
        let wire_text = encode_for_queue(
            &session.match_id,
            next_seq,
            WirePayload::RematchAccept {
                side: session.local_side,
            },
        )?;
        session.seq = next_seq;
        reset_session_for_rematch(session);
        session.status_notice = Some(format!(
            "Bắt đầu ván tái đấu {} — bạn cầm {}.",
            session.board.kind().display_name_vi(),
            session.board.kind().side_label_vi(session.local_side)
        ));
        let target_thread = session.thread_id.clone();
        let is_group = session.is_group;
        self.outbound_queue.push(OutboundGamePacket {
            thread_id: target_thread,
            is_group,
            wire_text,
        });
        Ok(())
    }

    /// Applies extracted incoming protocol messages to local plugin state.
    ///
    /// Historical batches (`is_live == false`), duplicate message IDs, and outgoing echoes
    /// are ignored so reconnecting or loading history never spawns stale matches.
    pub fn ingest_extracted(
        &mut self,
        thread_id: &str,
        peer_name: &str,
        is_group: bool,
        extracted: Vec<ExtractedGameMessage>,
        is_live: bool,
    ) {
        if !is_live {
            return;
        }
        for msg in extracted {
            if !self.record_seen_msg_id(&msg.msg_id) || msg.is_outgoing {
                continue;
            }
            self.apply_incoming_packet(thread_id, peer_name, is_group, msg);
        }
    }

    /// Drains all encoded packets waiting to be sent through the chat worker.
    pub fn drain_outbound(&mut self) -> Vec<OutboundGamePacket> {
        std::mem::take(&mut self.outbound_queue)
    }

    /// Drains all user-facing Vietnamese toast notifications emitted by incoming events.
    pub fn drain_toasts(&mut self) -> Vec<String> {
        std::mem::take(&mut self.toast_queue)
    }

    /// Returns an immutable reference to the session attached to `thread_id`, if any.
    pub fn active_session(&self, thread_id: &str) -> Option<&GameSession> {
        self.sessions.get(thread_id)
    }

    /// Returns a mutable reference to the session attached to `thread_id`, if any.
    pub fn active_session_mut(&mut self, thread_id: &str) -> Option<&mut GameSession> {
        self.sessions.get_mut(thread_id)
    }

    /// Returns any pending incoming invitation attached to `thread_id`.
    pub fn pending_invite(&self, thread_id: &str) -> Option<&PendingInvite> {
        self.pending_invites.get(thread_id)
    }

    /// Returns the thread ID whose floating game window is currently open.
    pub fn open_window_thread(&self) -> Option<&str> {
        self.open_window_thread.as_deref()
    }

    /// Opens the floating game window for `thread_id` if a session exists for it.
    pub fn open_session_window(&mut self, thread_id: &str) {
        if self.sessions.contains_key(thread_id) {
            self.open_window_thread = Some(thread_id.to_string());
        }
    }

    /// Closes the currently open floating game window without terminating the session.
    pub fn close_session_window(&mut self) {
        self.open_window_thread = None;
    }

    /// Clears all in-memory sessions, invitations, queues, and dedup history on logout.
    pub fn reset_on_logout(&mut self) {
        *self = Self::default();
    }

    fn record_seen_msg_id(&mut self, msg_id: &str) -> bool {
        if msg_id.is_empty() {
            return true;
        }
        if self.seen_msg_set.contains(msg_id) {
            return false;
        }
        while self.seen_msg_ids.len() >= SEEN_MSG_CAP {
            if let Some(evicted) = self.seen_msg_ids.pop_front() {
                self.seen_msg_set.remove(&evicted);
            }
        }
        let owned = msg_id.to_string();
        self.seen_msg_set.insert(owned.clone());
        self.seen_msg_ids.push_back(owned);
        true
    }

    fn apply_incoming_packet(
        &mut self,
        thread_id: &str,
        peer_name: &str,
        is_group: bool,
        msg: ExtractedGameMessage,
    ) {
        let packet = msg.packet;
        match packet.payload {
            WirePayload::Invite { game, host_side } => {
                let already_active_same = self.sessions.get(thread_id).is_some_and(|s| {
                    s.match_id == packet.match_id && s.phase != SessionPhase::Finished
                });
                if already_active_same {
                    return;
                }
                self.pending_invites.insert(
                    thread_id.to_string(),
                    PendingInvite {
                        match_id: packet.match_id,
                        thread_id: thread_id.to_string(),
                        peer_name: peer_name.to_string(),
                        is_group,
                        game,
                        host_side,
                        received_ts: msg.ts,
                    },
                );
                self.toast_queue.push(format!(
                    "{peer_name} mời bạn chơi {}.",
                    game.display_name_vi()
                ));
            }
            WirePayload::Accept { game } => {
                let Some(session) = self.sessions.get_mut(thread_id) else {
                    return;
                };
                if session.match_id != packet.match_id
                    || session.phase != SessionPhase::WaitingAccept
                    || session.board.kind() != game
                {
                    return;
                }
                session.phase = SessionPhase::Playing;
                session.seq = session.seq.max(packet.seq);
                session.status_notice = Some(format!(
                    "{peer_name} đã chấp nhận lời mời chơi {}.",
                    game.display_name_vi()
                ));
                self.toast_queue.push(format!(
                    "{peer_name} đã chấp nhận ván {}.",
                    game.display_name_vi()
                ));
            }
            WirePayload::Decline => {
                let remove_waiting = self.sessions.get(thread_id).is_some_and(|s| {
                    s.match_id == packet.match_id && s.phase == SessionPhase::WaitingAccept
                });
                if remove_waiting {
                    self.sessions.remove(thread_id);
                    if self.open_window_thread.as_deref() == Some(thread_id) {
                        self.open_window_thread = None;
                    }
                    self.toast_queue
                        .push(format!("{peer_name} đã từ chối lời mời chơi cờ."));
                    return;
                }
                let remove_pending = self
                    .pending_invites
                    .get(thread_id)
                    .is_some_and(|inv| inv.match_id == packet.match_id);
                if remove_pending {
                    self.pending_invites.remove(thread_id);
                    self.toast_queue
                        .push(format!("{peer_name} đã hủy lời mời chơi cờ."));
                }
            }
            WirePayload::Move { side, mv } => {
                let Some(session) = self.sessions.get_mut(thread_id) else {
                    return;
                };
                if session.match_id != packet.match_id
                    || session.phase != SessionPhase::Playing
                    || side != session.local_side.opposite()
                    || session.board.turn() != side
                {
                    return;
                }
                if session.board.apply_move(&mv).is_ok() {
                    session.seq = session.seq.max(packet.seq);
                    session.pending_draw_offer_from = None;
                    let outcome = session.effective_outcome();
                    if outcome.is_finished() {
                        session.phase = SessionPhase::Finished;
                        session.selected_cell = None;
                        session.pending_promotion = None;
                        let desc = outcome.describe_vi(session.board.kind(), session.local_side);
                        session.status_notice = Some(desc.clone());
                        self.toast_queue.push(format!(
                            "{} — {desc}",
                            session.board.kind().display_name_vi()
                        ));
                    } else if matches!(outcome, GameOutcome::InCheck(_)) {
                        let desc = outcome.describe_vi(session.board.kind(), session.local_side);
                        session.status_notice = Some(desc.clone());
                        self.toast_queue.push(format!(
                            "{} — {desc}",
                            session.board.kind().display_name_vi()
                        ));
                    } else {
                        session.status_notice = None;
                    }
                } else {
                    session.status_notice =
                        Some("Nhận được nước đi không hợp lệ từ đối thủ.".to_string());
                }
            }
            WirePayload::Resign { side } => {
                let Some(session) = self.sessions.get_mut(thread_id) else {
                    return;
                };
                if session.match_id != packet.match_id
                    || session.phase != SessionPhase::Playing
                    || side != session.local_side.opposite()
                {
                    return;
                }
                session.seq = session.seq.max(packet.seq);
                let outcome = GameOutcome::Won {
                    winner: session.local_side,
                    reason: WinReason::Resign,
                };
                session.forced_outcome = Some(outcome);
                session.phase = SessionPhase::Finished;
                session.pending_draw_offer_from = None;
                session.selected_cell = None;
                session.pending_promotion = None;
                session.status_notice =
                    Some(outcome.describe_vi(session.board.kind(), session.local_side));
                self.toast_queue.push(format!(
                    "{peer_name} đã đầu hàng ván {}.",
                    session.board.kind().display_name_vi()
                ));
            }
            WirePayload::DrawOffer { side } => {
                let Some(session) = self.sessions.get_mut(thread_id) else {
                    return;
                };
                if session.match_id != packet.match_id
                    || session.phase != SessionPhase::Playing
                    || side != session.local_side.opposite()
                {
                    return;
                }
                session.seq = session.seq.max(packet.seq);
                session.pending_draw_offer_from = Some(side);
                session.status_notice = Some(format!("{peer_name} đề nghị hòa ván đấu."));
                self.toast_queue.push(format!(
                    "{peer_name} đề nghị hòa ván {}.",
                    session.board.kind().display_name_vi()
                ));
            }
            WirePayload::DrawResponse { side, accept } => {
                let Some(session) = self.sessions.get_mut(thread_id) else {
                    return;
                };
                if session.match_id != packet.match_id
                    || session.phase != SessionPhase::Playing
                    || side != session.local_side.opposite()
                    || session.pending_draw_offer_from != Some(session.local_side)
                {
                    return;
                }
                session.seq = session.seq.max(packet.seq);
                session.pending_draw_offer_from = None;
                if accept {
                    let outcome = GameOutcome::Draw(DrawReason::Agreement);
                    session.forced_outcome = Some(outcome);
                    session.phase = SessionPhase::Finished;
                    session.selected_cell = None;
                    session.pending_promotion = None;
                    session.status_notice =
                        Some(outcome.describe_vi(session.board.kind(), session.local_side));
                    self.toast_queue.push(format!(
                        "{peer_name} đã đồng ý hòa ván {}.",
                        session.board.kind().display_name_vi()
                    ));
                } else {
                    session.status_notice = Some(format!("{peer_name} đã từ chối lời mời hòa."));
                    self.toast_queue
                        .push(format!("{peer_name} đã từ chối lời mời hòa."));
                }
            }
            WirePayload::RematchOffer { side } => {
                let Some(session) = self.sessions.get_mut(thread_id) else {
                    return;
                };
                if session.match_id != packet.match_id
                    || session.phase != SessionPhase::Finished
                    || side != session.local_side.opposite()
                {
                    return;
                }
                session.seq = session.seq.max(packet.seq);
                session.pending_rematch_from = Some(side);
                session.status_notice = Some(format!(
                    "{peer_name} mời tái đấu ván {}.",
                    session.board.kind().display_name_vi()
                ));
                self.toast_queue.push(format!(
                    "{peer_name} mời tái đấu ván {}.",
                    session.board.kind().display_name_vi()
                ));
            }
            WirePayload::RematchAccept { side } => {
                let Some(session) = self.sessions.get_mut(thread_id) else {
                    return;
                };
                if session.match_id != packet.match_id
                    || session.phase != SessionPhase::Finished
                    || side != session.local_side.opposite()
                    || session.pending_rematch_from != Some(session.local_side)
                {
                    return;
                }
                session.seq = session.seq.max(packet.seq);
                reset_session_for_rematch(session);
                session.status_notice = Some(format!(
                    "{peer_name} đã chấp nhận tái đấu — bạn cầm {}.",
                    session.board.kind().side_label_vi(session.local_side)
                ));
                self.toast_queue.push(format!(
                    "{peer_name} đã chấp nhận tái đấu ván {}.",
                    session.board.kind().display_name_vi()
                ));
            }
        }
    }
}

fn encode_for_queue(match_id: &str, seq: u32, payload: WirePayload) -> Result<String, String> {
    let packet = WirePacket {
        v: WIRE_VERSION,
        match_id: match_id.to_string(),
        seq,
        payload,
    };
    protocol::encode_packet(&packet)
}

fn reset_session_for_rematch(session: &mut GameSession) {
    session.local_side = session.local_side.opposite();
    session.board.reset();
    session.forced_outcome = None;
    session.pending_draw_offer_from = None;
    session.pending_rematch_from = None;
    session.selected_cell = None;
    session.pending_promotion = None;
    session.phase = SessionPhase::Playing;
}

fn generate_match_id() -> String {
    let mut bytes = [0u8; 12];
    if getrandom::fill(&mut bytes).is_err() {
        let seq = FALLBACK_ID_COUNTER.fetch_add(1, Ordering::Relaxed);
        let ts = crate::login::unix_now() as u64;
        let pid = u64::from(std::process::id());
        let first = ts ^ seq.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let second = pid ^ seq.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        bytes[..8].copy_from_slice(&first.to_le_bytes());
        bytes[8..].copy_from_slice(&second.to_le_bytes()[..4]);
    }
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}
