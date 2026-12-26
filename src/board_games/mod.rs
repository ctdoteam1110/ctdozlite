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

/// Maximum number of declined match tombstones retained to suppress out-of-order invites.
const MAX_DECLINED_MATCH_TOMBSTONES: usize = 256;

/// Monotonic counter used only if the OS CSPRNG fails during match ID generation.
static FALLBACK_ID_COUNTER: AtomicU64 = AtomicU64::new(1);

/// Process-monotonic action ID counter preserved across `reset_on_logout()` calls.
static GLOBAL_ACTION_ID_COUNTER: AtomicU64 = AtomicU64::new(1);

/// Process-monotonic revision counter bumped whenever `pending_invites` or `sessions` membership changes.
static GLOBAL_SIDEBAR_REV_COUNTER: AtomicU64 = AtomicU64::new(1);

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
    /// Board ply at which the local player currently has an unanswered outgoing draw offer.
    pub outgoing_draw_offer_ply: Option<usize>,
    /// Board ply at which the peer currently has an unanswered incoming draw offer.
    pub incoming_draw_offer_ply: Option<usize>,
    /// Whether the local player has sent a rematch offer for `rematch_round`.
    pub outgoing_rematch_offer: bool,
    /// Whether the peer has sent a rematch offer for `rematch_round`.
    pub incoming_rematch_offer: bool,
    /// Identifier of the local player's active outgoing rematch offer, if any.
    outgoing_rematch_offer_id: Option<u32>,
    /// Identifier of the peer's active incoming rematch offer, if any.
    incoming_rematch_offer_id: Option<u32>,
    /// Monotonic counter allocating distinct rematch offer IDs across the match.
    next_rematch_offer_id: u32,
    /// Highest incoming rematch offer ID observed or cancelled during `rematch_round`.
    // Peer offer IDs are strictly monotonic and positive (>= 1), so this O(1) watermark
    // suppresses delayed or out-of-order cancelled incoming offers without FIFO eviction.
    highest_incoming_rematch_offer_id: u32,
    /// Local outgoing rematch offer IDs cancelled during `rematch_round`.
    // Retained for the full finished round (never FIFO-evicted) so any late RematchAccept
    // reconciles both peers; only local cancel_rematch inserts and reset_session_for_rematch clears.
    cancelled_outgoing_rematch_offer_ids: HashSet<u32>,
    /// Counter distinguishing successive rematches within the same `match_id`.
    pub rematch_round: u32,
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

    /// Returns `true` when the local player has an active outgoing draw offer for the current ply.
    pub fn has_outgoing_draw_offer(&self) -> bool {
        self.outgoing_draw_offer_ply == Some(self.board.move_count())
    }

    /// Returns `true` when the peer has an active incoming draw offer for the current ply.
    pub fn has_incoming_draw_offer(&self) -> bool {
        self.incoming_draw_offer_ply == Some(self.board.move_count())
    }

    /// Returns the claimable FIDE draw reason and optional intended legal move, if applicable.
    pub fn claimable_draw(&self) -> Option<(DrawReason, Option<GameMove>)> {
        match &self.board {
            GameBoard::Chess(game) => game
                .claimable_draw_reason()
                .map(|reason| (reason, None))
                .or_else(|| {
                    game.find_claimable_draw_move()
                        .map(|(reason, mv)| (reason, Some(mv)))
                }),
            GameBoard::Caro(_) | GameBoard::Xiangqi(_) => None,
        }
    }

    /// Returns the claimable FIDE draw reason for the current board position, if applicable.
    pub fn claimable_draw_reason(&self) -> Option<DrawReason> {
        self.claimable_draw().map(|(reason, _)| reason)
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
    /// Unique identifier correlating this packet with its transport completion callback.
    pub action_id: u64,
    /// Match identifier used to scope FIFO transmission order per session.
    pub match_id: String,
    /// Destination chat thread identifier.
    pub thread_id: String,
    /// Whether the destination thread is a group conversation.
    pub is_group: bool,
    /// Encoded wire string ready to send as message text.
    pub wire_text: String,
}

/// Thread-scoped Vietnamese toast notification emitted by board game events.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameToast {
    /// Originating chat thread identifier so hosts can enforce hidden-chat PIN locks.
    pub thread_id: String,
    /// Localized Vietnamese notification text.
    pub message: String,
}

#[derive(Debug, Clone)]
struct PendingLocalAction {
    action_id: u64,
    pre_session: Option<GameSession>,
    pre_invite: Option<PendingInvite>,
    pre_open_window: Option<String>,
    post_open_window: Option<String>,
    description_vi: String,
    mutated_by_peer: bool,
}

/// Plugin-wide in-memory state managing invitations, sessions, and outbound queues.
pub struct BoardGamePluginState {
    sessions: HashMap<String, GameSession>,
    pending_invites: HashMap<String, PendingInvite>,
    pending_actions: HashMap<String, PendingLocalAction>,
    open_window_thread: Option<String>,
    /// Default side preference selected when creating a new invite.
    pub preferred_side: PlayerSide,
    sidebar_state_rev: u64,
    outbound_queue: Vec<OutboundGamePacket>,
    toast_queue: Vec<GameToast>,
    seen_msg_ids: VecDeque<String>,
    seen_msg_set: HashSet<String>,
    declined_match_ids: VecDeque<String>,
    declined_match_set: HashSet<String>,
}

impl Default for BoardGamePluginState {
    fn default() -> Self {
        Self {
            sessions: HashMap::new(),
            pending_invites: HashMap::new(),
            pending_actions: HashMap::new(),
            open_window_thread: None,
            preferred_side: PlayerSide::First,
            sidebar_state_rev: GLOBAL_SIDEBAR_REV_COUNTER.fetch_add(1, Ordering::Relaxed),
            outbound_queue: Vec::new(),
            toast_queue: Vec::new(),
            seen_msg_ids: VecDeque::new(),
            seen_msg_set: HashSet::new(),
            declined_match_ids: VecDeque::new(),
            declined_match_set: HashSet::new(),
        }
    }
}

impl BoardGamePluginState {
    /// Creates an empty board games plugin state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns a monotonic revision token bumped whenever pending invitations or sessions change.
    pub fn sidebar_state_revision(&self) -> u64 {
        self.sidebar_state_rev
    }

    /// Returns `true` when `thread_id` currently has a pending invite or game session.
    pub fn has_thread_game_state(&self, thread_id: &str) -> bool {
        self.pending_invites.contains_key(thread_id) || self.sessions.contains_key(thread_id)
    }

    /// Returns `true` when any session is waiting for acceptance or actively playing.
    pub fn has_active_match(&self) -> bool {
        self.sessions
            .values()
            .any(|s| s.phase != SessionPhase::Finished)
    }

    /// Returns `true` when disabling or resetting the plugin would discard an active match,
    /// pending invitation, rematch offer, or unsettled outbound transport action.
    pub fn has_blocking_state_for_disable(&self) -> bool {
        !self.pending_actions.is_empty()
            || !self.pending_invites.is_empty()
            || self.sessions.values().any(|s| {
                s.phase != SessionPhase::Finished
                    || s.incoming_rematch_offer
                    || s.outgoing_rematch_offer
            })
    }

    /// Returns `true` when an outbound packet for `thread_id` is still awaiting transport settlement.
    pub fn has_pending_outbound(&self, thread_id: &str) -> bool {
        self.pending_actions.contains_key(thread_id)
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
        if is_group {
            return Err("Trò chơi bàn cờ P2P chỉ hỗ trợ cuộc trò chuyện 1-1.".to_string());
        }
        self.ensure_no_pending_outbound(thread_id)?;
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
        let snapshot = self.capture_pending_snapshot(
            thread_id,
            format!("lời mời chơi {}", game.display_name_vi()),
        );
        self.pending_invites.remove(thread_id);
        let session = GameSession {
            match_id: match_id.clone(),
            thread_id: thread_id.to_string(),
            peer_name: peer_name.to_string(),
            is_group,
            local_side,
            phase: SessionPhase::WaitingAccept,
            board: GameBoard::new(game),
            seq: 0,
            forced_outcome: None,
            outgoing_draw_offer_ply: None,
            incoming_draw_offer_ply: None,
            outgoing_rematch_offer: false,
            incoming_rematch_offer: false,
            outgoing_rematch_offer_id: None,
            incoming_rematch_offer_id: None,
            next_rematch_offer_id: 0,
            highest_incoming_rematch_offer_id: 0,
            cancelled_outgoing_rematch_offer_ids: HashSet::new(),
            rematch_round: 0,
            status_notice: Some(format!(
                "Đã gửi lời mời chơi {} cho {peer_name}. Đang chờ phản hồi…",
                game.display_name_vi()
            )),
            selected_cell: None,
            pending_promotion: None,
        };
        self.sessions.insert(thread_id.to_string(), session);
        self.bump_sidebar_state_rev();
        self.open_window_thread = Some(thread_id.to_string());
        self.enqueue_tracked_packet(thread_id, &match_id, is_group, wire_text, snapshot);
        Ok(())
    }

    /// Cancels an outgoing `WaitingAccept` invitation and notifies the peer.
    pub fn cancel_invite(&mut self, thread_id: &str) {
        if self.pending_actions.contains_key(thread_id) {
            if let Some(session) = self.sessions.get_mut(thread_id) {
                session.status_notice =
                    Some("Đang gửi thao tác trước tới máy chủ, vui lòng chờ giây lát.".to_string());
            }
            return;
        }
        let should_remove = self
            .sessions
            .get(thread_id)
            .is_some_and(|s| s.phase == SessionPhase::WaitingAccept);
        if !should_remove {
            return;
        }
        let snapshot = self.capture_pending_snapshot(thread_id, "thao tác hủy lời mời".to_string());
        if let Some(session) = self.sessions.remove(thread_id) {
            let next_seq = session.seq.saturating_add(1);
            if let Ok(wire_text) =
                encode_for_queue(&session.match_id, next_seq, WirePayload::Decline)
            {
                self.bump_sidebar_state_rev();
                if self.open_window_thread.as_deref() == Some(thread_id) {
                    self.open_window_thread = None;
                }
                self.enqueue_tracked_packet(
                    &session.thread_id,
                    &session.match_id,
                    session.is_group,
                    wire_text,
                    snapshot,
                );
            } else {
                self.sessions.insert(thread_id.to_string(), session);
            }
        }
    }

    /// Accepts an incoming pending invitation, starts play, and opens the game window.
    pub fn accept_invite(&mut self, thread_id: &str) -> Result<(), String> {
        self.ensure_no_pending_outbound(thread_id)?;
        let invite = self
            .pending_invites
            .get(thread_id)
            .ok_or_else(|| "Không có lời mời nào đang chờ.".to_string())?
            .clone();
        if self
            .sessions
            .get(thread_id)
            .is_some_and(|s| s.phase == SessionPhase::WaitingAccept && s.match_id < invite.match_id)
        {
            if self.pending_invites.remove(thread_id).is_some() {
                self.bump_sidebar_state_rev();
            }
            return Err("Lời mời của bạn đang được ưu tiên để tránh xung đột ván đấu.".to_string());
        }
        let wire_text = encode_for_queue(
            &invite.match_id,
            0,
            WirePayload::Accept { game: invite.game },
        )?;
        let snapshot = self.capture_pending_snapshot(
            thread_id,
            format!("xác nhận chơi {}", invite.game.display_name_vi()),
        );
        if self.pending_invites.remove(thread_id).is_some() {
            self.bump_sidebar_state_rev();
        }
        let local_side = invite.host_side.opposite();
        let match_id = invite.match_id.clone();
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
            outgoing_draw_offer_ply: None,
            incoming_draw_offer_ply: None,
            outgoing_rematch_offer: false,
            incoming_rematch_offer: false,
            outgoing_rematch_offer_id: None,
            incoming_rematch_offer_id: None,
            next_rematch_offer_id: 0,
            highest_incoming_rematch_offer_id: 0,
            cancelled_outgoing_rematch_offer_ids: HashSet::new(),
            rematch_round: 0,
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
        self.enqueue_tracked_packet(
            &invite.thread_id,
            &match_id,
            invite.is_group,
            wire_text,
            snapshot,
        );
        Ok(())
    }

    /// Declines an incoming pending invitation and notifies the host.
    pub fn decline_invite(&mut self, thread_id: &str) -> Result<(), String> {
        self.ensure_no_pending_outbound(thread_id)?;
        let invite = self
            .pending_invites
            .get(thread_id)
            .ok_or_else(|| "Không có lời mời nào đang chờ.".to_string())?
            .clone();
        let wire_text = encode_for_queue(&invite.match_id, 0, WirePayload::Decline)?;
        let snapshot =
            self.capture_pending_snapshot(thread_id, "thao tác từ chối lời mời".to_string());
        if self.pending_invites.remove(thread_id).is_some() {
            self.bump_sidebar_state_rev();
        }
        self.enqueue_tracked_packet(
            &invite.thread_id,
            &invite.match_id,
            invite.is_group,
            wire_text,
            snapshot,
        );
        Ok(())
    }

    /// Validates, applies, and queues a local move on the active match.
    pub fn make_local_move(&mut self, thread_id: &str, mv: GameMove) -> Result<(), String> {
        self.ensure_no_pending_outbound(thread_id)?;
        let snapshot = self.capture_pending_snapshot(thread_id, "nước đi".to_string());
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
        session.outgoing_draw_offer_ply = None;
        session.incoming_draw_offer_ply = None;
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
        let match_id = session.match_id.clone();
        let is_group = session.is_group;
        self.enqueue_tracked_packet(&target_thread, &match_id, is_group, wire_text, snapshot);
        Ok(())
    }

    /// Resigns an active match on behalf of the local player and notifies the peer.
    pub fn resign(&mut self, thread_id: &str) -> Result<(), String> {
        self.ensure_no_pending_outbound(thread_id)?;
        let snapshot = self.capture_pending_snapshot(thread_id, "thao tác đầu hàng".to_string());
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
        session.outgoing_draw_offer_ply = None;
        session.incoming_draw_offer_ply = None;
        session.selected_cell = None;
        session.pending_promotion = None;
        session.status_notice = Some(outcome.describe_vi(session.board.kind(), session.local_side));
        let target_thread = session.thread_id.clone();
        let match_id = session.match_id.clone();
        let is_group = session.is_group;
        self.enqueue_tracked_packet(&target_thread, &match_id, is_group, wire_text, snapshot);
        Ok(())
    }

    /// Sends a draw offer bound to the current board ply during an active match.
    pub fn offer_draw(&mut self, thread_id: &str) -> Result<(), String> {
        self.ensure_no_pending_outbound(thread_id)?;
        let snapshot = self.capture_pending_snapshot(thread_id, "lời mời hòa".to_string());
        let session = self
            .sessions
            .get_mut(thread_id)
            .ok_or_else(|| "Không tìm thấy ván đấu đang mở.".to_string())?;
        if session.phase != SessionPhase::Playing {
            return Err("Chỉ có thể xin hòa khi ván đấu đang diễn ra.".to_string());
        }
        if session.has_outgoing_draw_offer() {
            return Err("Bạn đã gửi lời mời hòa rồi.".to_string());
        }
        let ply = session.board.move_count();
        let next_seq = session.seq.saturating_add(1);
        let wire_text = encode_for_queue(
            &session.match_id,
            next_seq,
            WirePayload::DrawOffer {
                side: session.local_side,
                board_ply: Some(ply),
            },
        )?;
        session.seq = next_seq;
        session.outgoing_draw_offer_ply = Some(ply);
        session.status_notice = Some("Đã gửi lời mời hòa. Đang chờ đối thủ phản hồi…".to_string());
        let target_thread = session.thread_id.clone();
        let match_id = session.match_id.clone();
        let is_group = session.is_group;
        self.enqueue_tracked_packet(&target_thread, &match_id, is_group, wire_text, snapshot);
        Ok(())
    }

    /// Accepts or rejects a peer's pending draw offer for the current board ply.
    pub fn respond_draw(&mut self, thread_id: &str, accept: bool) -> Result<(), String> {
        self.ensure_no_pending_outbound(thread_id)?;
        let desc = if accept {
            "phản hồi đồng ý hòa"
        } else {
            "phản hồi từ chối hòa"
        };
        let snapshot = self.capture_pending_snapshot(thread_id, desc.to_string());
        let session = self
            .sessions
            .get_mut(thread_id)
            .ok_or_else(|| "Không tìm thấy ván đấu đang mở.".to_string())?;
        if session.phase != SessionPhase::Playing {
            return Err("Ván đấu không ở trạng thái đang diễn ra.".to_string());
        }
        if !session.has_incoming_draw_offer() {
            return Err("Không có lời mời hòa nào từ đối thủ.".to_string());
        }
        let ply = session.board.move_count();
        let next_seq = session.seq.saturating_add(1);
        let wire_text = encode_for_queue(
            &session.match_id,
            next_seq,
            WirePayload::DrawResponse {
                side: session.local_side,
                accept,
                board_ply: Some(ply),
            },
        )?;
        session.seq = next_seq;
        session.incoming_draw_offer_ply = None;
        if accept {
            let outcome = GameOutcome::Draw(DrawReason::Agreement);
            session.outgoing_draw_offer_ply = None;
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
        let match_id = session.match_id.clone();
        let is_group = session.is_group;
        self.enqueue_tracked_packet(&target_thread, &match_id, is_group, wire_text, snapshot);
        Ok(())
    }

    /// Claims an eligible FIDE rule-based draw for the current position or a legal intended move.
    pub fn claim_draw(&mut self, thread_id: &str) -> Result<(), String> {
        let intended_move = self
            .sessions
            .get(thread_id)
            .and_then(|s| s.claimable_draw())
            .and_then(|(_, mv)| mv);
        self.claim_draw_with_move(thread_id, intended_move)
    }

    /// Claims an eligible FIDE rule-based draw, optionally declaring `intended_move` without playing it.
    pub fn claim_draw_with_move(
        &mut self,
        thread_id: &str,
        intended_move: Option<GameMove>,
    ) -> Result<(), String> {
        self.ensure_no_pending_outbound(thread_id)?;
        let snapshot =
            self.capture_pending_snapshot(thread_id, "yêu cầu hòa theo luật".to_string());
        let session = self
            .sessions
            .get_mut(thread_id)
            .ok_or_else(|| "Không tìm thấy ván đấu đang mở.".to_string())?;
        if session.phase != SessionPhase::Playing {
            return Err("Chỉ có thể yêu cầu hòa khi ván đấu đang diễn ra.".to_string());
        }
        if session.board.turn() != session.local_side {
            return Err("Chỉ có thể yêu cầu hòa khi đến lượt của bạn.".to_string());
        }
        let reason = match &session.board {
            GameBoard::Chess(game) => game
                .claimable_draw_reason_with_move(intended_move.as_ref())
                .ok_or_else(|| "Chưa đủ điều kiện yêu cầu hòa theo luật cờ vua.".to_string())?,
            GameBoard::Caro(_) | GameBoard::Xiangqi(_) => {
                return Err("Trò chơi này không hỗ trợ yêu cầu hòa tự động.".to_string());
            }
        };
        let ply = session.board.move_count();
        let next_seq = session.seq.saturating_add(1);
        let wire_text = encode_for_queue(
            &session.match_id,
            next_seq,
            WirePayload::DrawClaim {
                side: session.local_side,
                reason,
                board_ply: ply,
                intended_move,
            },
        )?;
        match &mut session.board {
            GameBoard::Chess(game) => {
                game.apply_draw_claim_with_move(reason, intended_move.as_ref())?
            }
            GameBoard::Caro(_) | GameBoard::Xiangqi(_) => {
                return Err("Trò chơi này không hỗ trợ yêu cầu hòa tự động.".to_string());
            }
        }
        let outcome = session.effective_outcome();
        session.seq = next_seq;
        session.phase = SessionPhase::Finished;
        session.outgoing_draw_offer_ply = None;
        session.incoming_draw_offer_ply = None;
        session.selected_cell = None;
        session.pending_promotion = None;
        session.status_notice = Some(outcome.describe_vi(session.board.kind(), session.local_side));
        let target_thread = session.thread_id.clone();
        let match_id = session.match_id.clone();
        let is_group = session.is_group;
        self.enqueue_tracked_packet(&target_thread, &match_id, is_group, wire_text, snapshot);
        Ok(())
    }

    /// Proposes a rematch with swapped sides after a finished match.
    pub fn request_rematch(&mut self, thread_id: &str) -> Result<(), String> {
        self.ensure_no_pending_outbound(thread_id)?;
        let snapshot = self.capture_pending_snapshot(thread_id, "lời mời tái đấu".to_string());
        let session = self
            .sessions
            .get_mut(thread_id)
            .ok_or_else(|| "Không tìm thấy ván đấu.".to_string())?;
        if session.phase != SessionPhase::Finished {
            return Err("Chỉ có thể mời tái đấu sau khi ván đấu kết thúc.".to_string());
        }
        if session.outgoing_rematch_offer {
            return Err("Bạn đã gửi lời mời tái đấu rồi.".to_string());
        }
        let next_seq = session.seq.saturating_add(1);
        let round = session.rematch_round;
        let offer_id = session
            .next_rematch_offer_id
            .checked_add(1)
            .ok_or_else(|| "Đã đạt giới hạn số lần mời tái đấu cho ván này.".to_string())?;
        let wire_text = encode_for_queue(
            &session.match_id,
            next_seq,
            WirePayload::RematchOffer {
                side: session.local_side,
                round,
                offer_id,
            },
        )?;
        session.seq = next_seq;
        session.next_rematch_offer_id = offer_id;
        session.outgoing_rematch_offer = true;
        session.outgoing_rematch_offer_id = Some(offer_id);
        session.status_notice =
            Some("Đã gửi lời mời tái đấu. Đang chờ đối thủ phản hồi…".to_string());
        let target_thread = session.thread_id.clone();
        let match_id = session.match_id.clone();
        let is_group = session.is_group;
        self.enqueue_tracked_packet(&target_thread, &match_id, is_group, wire_text, snapshot);
        Ok(())
    }

    /// Accepts a peer's rematch offer, swaps sides, and resets the board for play.
    pub fn accept_rematch(&mut self, thread_id: &str) -> Result<(), String> {
        self.ensure_no_pending_outbound(thread_id)?;
        let snapshot = self.capture_pending_snapshot(thread_id, "xác nhận tái đấu".to_string());
        let session = self
            .sessions
            .get_mut(thread_id)
            .ok_or_else(|| "Không tìm thấy ván đấu.".to_string())?;
        if session.phase != SessionPhase::Finished {
            return Err("Ván đấu chưa kết thúc.".to_string());
        }
        if !session.incoming_rematch_offer {
            return Err("Không có lời mời tái đấu nào từ đối thủ.".to_string());
        }
        let offer_id = session
            .incoming_rematch_offer_id
            .ok_or_else(|| "Không có lời mời tái đấu nào từ đối thủ.".to_string())?;
        let next_seq = session.seq.saturating_add(1);
        let round = session.rematch_round;
        let wire_text = encode_for_queue(
            &session.match_id,
            next_seq,
            WirePayload::RematchAccept {
                side: session.local_side,
                round,
                offer_id,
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
        let match_id = session.match_id.clone();
        let is_group = session.is_group;
        self.enqueue_tracked_packet(&target_thread, &match_id, is_group, wire_text, snapshot);
        Ok(())
    }

    /// Declines a peer's incoming rematch offer for the current finished round.
    pub fn decline_rematch(&mut self, thread_id: &str) -> Result<(), String> {
        self.ensure_no_pending_outbound(thread_id)?;
        let snapshot = self.capture_pending_snapshot(thread_id, "từ chối tái đấu".to_string());
        let session = self
            .sessions
            .get_mut(thread_id)
            .ok_or_else(|| "Không tìm thấy ván đấu.".to_string())?;
        if session.phase != SessionPhase::Finished {
            return Err("Ván đấu chưa kết thúc.".to_string());
        }
        if !session.incoming_rematch_offer {
            return Err("Không có lời mời tái đấu nào từ đối thủ.".to_string());
        }
        let offer_id = session
            .incoming_rematch_offer_id
            .ok_or_else(|| "Không có lời mời tái đấu nào từ đối thủ.".to_string())?;
        let next_seq = session.seq.saturating_add(1);
        let round = session.rematch_round;
        let wire_text = encode_for_queue(
            &session.match_id,
            next_seq,
            WirePayload::RematchDecline {
                side: session.local_side,
                round,
                offer_id,
            },
        )?;
        session.seq = next_seq;
        session.incoming_rematch_offer = false;
        session.incoming_rematch_offer_id = None;
        session.status_notice = Some("Bạn đã từ chối lời mời tái đấu.".to_string());
        let target_thread = session.thread_id.clone();
        let match_id = session.match_id.clone();
        let is_group = session.is_group;
        self.enqueue_tracked_packet(&target_thread, &match_id, is_group, wire_text, snapshot);
        Ok(())
    }

    /// Withdraws the local player's outgoing rematch offer for the current finished round.
    pub fn cancel_rematch(&mut self, thread_id: &str) -> Result<(), String> {
        self.ensure_no_pending_outbound(thread_id)?;
        let snapshot = self.capture_pending_snapshot(thread_id, "hủy lời mời tái đấu".to_string());
        let session = self
            .sessions
            .get_mut(thread_id)
            .ok_or_else(|| "Không tìm thấy ván đấu.".to_string())?;
        if session.phase != SessionPhase::Finished {
            return Err("Ván đấu chưa kết thúc.".to_string());
        }
        if !session.outgoing_rematch_offer {
            return Err("Bạn chưa gửi lời mời tái đấu nào.".to_string());
        }
        let offer_id = session
            .outgoing_rematch_offer_id
            .ok_or_else(|| "Bạn chưa gửi lời mời tái đấu nào.".to_string())?;
        let next_seq = session.seq.saturating_add(1);
        let round = session.rematch_round;
        let wire_text = encode_for_queue(
            &session.match_id,
            next_seq,
            WirePayload::RematchCancel {
                side: session.local_side,
                round,
                offer_id,
            },
        )?;
        session.seq = next_seq;
        session.outgoing_rematch_offer = false;
        session.outgoing_rematch_offer_id = None;
        session
            .cancelled_outgoing_rematch_offer_ids
            .insert(offer_id);
        session.status_notice = Some("Bạn đã hủy lời mời tái đấu.".to_string());
        let target_thread = session.thread_id.clone();
        let match_id = session.match_id.clone();
        let is_group = session.is_group;
        self.enqueue_tracked_packet(&target_thread, &match_id, is_group, wire_text, snapshot);
        Ok(())
    }

    /// Marks the outbound transport action identified by `action_id` as acknowledged by the server.
    pub fn confirm_outbound_sent(&mut self, thread_id: &str, action_id: u64) {
        if self
            .pending_actions
            .get(thread_id)
            .is_some_and(|pending| pending.action_id == action_id)
        {
            self.pending_actions.remove(thread_id);
        }
    }

    /// Reverts definite non-delivery failures or flags uncertain/conflicted sends without losing sync.
    pub fn handle_outbound_failed(
        &mut self,
        thread_id: &str,
        action_id: u64,
        failure_kind: OutboundFailureKind,
        error: &str,
    ) {
        let is_match = self
            .pending_actions
            .get(thread_id)
            .is_some_and(|pending| pending.action_id == action_id);
        if !is_match {
            return;
        }
        let Some(pending) = self.pending_actions.remove(thread_id) else {
            return;
        };
        if pending.mutated_by_peer {
            if let Some(session) = self.sessions.get_mut(thread_id) {
                session.status_notice = Some(format!(
                    "Gửi {} thất bại khi có cập nhật từ đối thủ ({error}). Hãy tạo ván mới nếu trạng thái lệch.",
                    pending.description_vi
                ));
            }
            self.push_toast(
                thread_id,
                format!(
                    "Gửi {} thất bại khi có cập nhật từ đối thủ.",
                    pending.description_vi
                ),
            );
        } else if failure_kind == OutboundFailureKind::NotDelivered {
            match pending.pre_session {
                Some(prev) => {
                    self.sessions.insert(thread_id.to_string(), prev);
                }
                None => {
                    self.sessions.remove(thread_id);
                }
            }
            match pending.pre_invite {
                Some(prev) => {
                    self.pending_invites.insert(thread_id.to_string(), prev);
                }
                None => {
                    self.pending_invites.remove(thread_id);
                }
            }
            self.bump_sidebar_state_rev();
            if pending.post_open_window != pending.pre_open_window
                && self.open_window_thread == pending.post_open_window
            {
                self.open_window_thread = pending.pre_open_window;
            }
            if self.open_window_thread.as_deref() == Some(thread_id)
                && !self.sessions.contains_key(thread_id)
            {
                self.open_window_thread = None;
            }
            if let Some(session) = self.sessions.get_mut(thread_id) {
                session.status_notice = Some(format!(
                    "Không gửi được {} ({error}). Đã hoàn tác để bạn thử lại.",
                    pending.description_vi
                ));
            }
            self.push_toast(
                thread_id,
                format!("Không gửi được {} — đã hoàn tác.", pending.description_vi),
            );
        } else {
            if let Some(session) = self.sessions.get_mut(thread_id) {
                session.status_notice = Some(format!(
                    "Chưa xác nhận được việc gửi {} ({error}). Trạng thái cục bộ được giữ nguyên — hãy kiểm tra bàn cờ hoặc tạo ván mới nếu lệch với đối thủ.",
                    pending.description_vi
                ));
            }
            self.push_toast(
                thread_id,
                format!(
                    "Chưa xác nhận được việc gửi {} — hãy kiểm tra đồng bộ với đối thủ.",
                    pending.description_vi
                ),
            );
        }
    }

    /// Applies extracted incoming protocol messages to local plugin state.
    ///
    /// Historical batches (`is_live == false`), group-chat packets (`is_group == true`),
    /// duplicate message IDs, and outgoing echoes are ignored so reconnecting, loading history,
    /// or crafted group messages never spawn invites or block disabling the plugin.
    pub fn ingest_extracted(
        &mut self,
        thread_id: &str,
        peer_name: &str,
        is_group: bool,
        extracted: Vec<ExtractedGameMessage>,
        is_live: bool,
    ) {
        if !is_live || is_group {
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

    /// Drains all thread-scoped Vietnamese toast notifications emitted by game events.
    pub fn drain_toasts(&mut self) -> Vec<GameToast> {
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

    fn ensure_no_pending_outbound(&self, thread_id: &str) -> Result<(), String> {
        if self.pending_actions.contains_key(thread_id) {
            return Err("Đang gửi thao tác trước tới máy chủ, vui lòng chờ giây lát.".to_string());
        }
        Ok(())
    }

    fn capture_pending_snapshot(
        &mut self,
        thread_id: &str,
        description_vi: String,
    ) -> PendingLocalAction {
        let action_id = GLOBAL_ACTION_ID_COUNTER.fetch_add(1, Ordering::Relaxed);
        PendingLocalAction {
            action_id,
            pre_session: self.sessions.get(thread_id).cloned(),
            pre_invite: self.pending_invites.get(thread_id).cloned(),
            pre_open_window: self.open_window_thread.clone(),
            post_open_window: None,
            description_vi,
            mutated_by_peer: false,
        }
    }

    fn enqueue_tracked_packet(
        &mut self,
        thread_id: &str,
        match_id: &str,
        is_group: bool,
        wire_text: String,
        mut snapshot: PendingLocalAction,
    ) {
        let action_id = snapshot.action_id;
        snapshot.post_open_window = self.open_window_thread.clone();
        self.pending_actions.insert(thread_id.to_string(), snapshot);
        self.outbound_queue.push(OutboundGamePacket {
            action_id,
            match_id: match_id.to_string(),
            thread_id: thread_id.to_string(),
            is_group,
            wire_text,
        });
    }

    fn push_toast(&mut self, thread_id: &str, message: String) {
        self.toast_queue.push(GameToast {
            thread_id: thread_id.to_string(),
            message,
        });
    }

    fn bump_sidebar_state_rev(&mut self) {
        self.sidebar_state_rev = GLOBAL_SIDEBAR_REV_COUNTER.fetch_add(1, Ordering::Relaxed);
    }

    fn mark_peer_mutation(&mut self, thread_id: &str) {
        if let Some(pending) = self.pending_actions.get_mut(thread_id) {
            pending.mutated_by_peer = true;
        }
    }

    fn merge_incoming_rematch_cancel_into_pending_snapshot(
        &mut self,
        thread_id: &str,
        match_id: &str,
        packet_seq: u32,
        side: PlayerSide,
        round: u32,
        offer_id: u32,
    ) {
        if let Some(pending) = self.pending_actions.get_mut(thread_id) {
            if let Some(pre) = pending.pre_session.as_mut() {
                if pre.match_id == match_id
                    && pre.phase == SessionPhase::Finished
                    && pre.rematch_round == round
                    && side == pre.local_side.opposite()
                {
                    pre.seq = pre.seq.max(packet_seq);
                    if pre.incoming_rematch_offer_id == Some(offer_id) {
                        pre.incoming_rematch_offer = false;
                        pre.incoming_rematch_offer_id = None;
                    }
                    pre.highest_incoming_rematch_offer_id =
                        pre.highest_incoming_rematch_offer_id.max(offer_id);
                }
            }
        }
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

    fn declined_match_key(thread_id: &str, match_id: &str) -> String {
        format!("{thread_id}\0{match_id}")
    }

    fn record_declined_match(&mut self, thread_id: &str, match_id: &str) {
        let key = Self::declined_match_key(thread_id, match_id);
        if self.declined_match_set.insert(key.clone()) {
            self.declined_match_ids.push_back(key);
            while self.declined_match_ids.len() > MAX_DECLINED_MATCH_TOMBSTONES {
                if let Some(evicted) = self.declined_match_ids.pop_front() {
                    self.declined_match_set.remove(&evicted);
                }
            }
        }
    }

    fn is_declined_match(&self, thread_id: &str, match_id: &str) -> bool {
        let key = Self::declined_match_key(thread_id, match_id);
        self.declined_match_set.contains(&key)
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
                if self.is_declined_match(thread_id, &packet.match_id) {
                    return;
                }
                if let Some(existing) = self.sessions.get(thread_id) {
                    if existing.match_id == packet.match_id
                        && existing.phase != SessionPhase::Finished
                    {
                        return;
                    }
                    if existing.phase == SessionPhase::WaitingAccept {
                        if existing.match_id < packet.match_id {
                            return;
                        }
                        self.sessions.remove(thread_id);
                        self.pending_actions.remove(thread_id);
                        if self.open_window_thread.as_deref() == Some(thread_id) {
                            self.open_window_thread = None;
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
                        self.bump_sidebar_state_rev();
                        self.push_toast(
                            thread_id,
                            format!(
                                "Hai bên cùng gửi lời mời — đã giữ lời mời chơi {} của {peer_name}.",
                                game.display_name_vi()
                            ),
                        );
                        return;
                    }
                }
                self.mark_peer_mutation(thread_id);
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
                self.bump_sidebar_state_rev();
                self.push_toast(
                    thread_id,
                    format!("{peer_name} mời bạn chơi {}.", game.display_name_vi()),
                );
            }
            WirePayload::Accept { game } => {
                let accepted = {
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
                    true
                };
                if accepted {
                    self.pending_actions.remove(thread_id);
                    self.push_toast(
                        thread_id,
                        format!("{peer_name} đã chấp nhận ván {}.", game.display_name_vi()),
                    );
                }
            }
            WirePayload::Decline => {
                self.record_declined_match(thread_id, &packet.match_id);
                let remove_waiting = self.sessions.get(thread_id).is_some_and(|s| {
                    s.match_id == packet.match_id && s.phase == SessionPhase::WaitingAccept
                });
                if remove_waiting {
                    self.pending_actions.remove(thread_id);
                    self.sessions.remove(thread_id);
                    self.bump_sidebar_state_rev();
                    if self.open_window_thread.as_deref() == Some(thread_id) {
                        self.open_window_thread = None;
                    }
                    self.push_toast(
                        thread_id,
                        format!("{peer_name} đã từ chối lời mời chơi cờ."),
                    );
                    return;
                }
                let remove_pending = self
                    .pending_invites
                    .get(thread_id)
                    .is_some_and(|inv| inv.match_id == packet.match_id);
                if remove_pending {
                    self.mark_peer_mutation(thread_id);
                    self.pending_invites.remove(thread_id);
                    self.bump_sidebar_state_rev();
                    self.push_toast(thread_id, format!("{peer_name} đã hủy lời mời chơi cờ."));
                }
            }
            WirePayload::Move { side, mv } => {
                let (applied, toast_text) = {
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
                        session.outgoing_draw_offer_ply = None;
                        session.incoming_draw_offer_ply = None;
                        let outcome = session.effective_outcome();
                        let toast = if outcome.is_finished() {
                            session.phase = SessionPhase::Finished;
                            session.selected_cell = None;
                            session.pending_promotion = None;
                            let desc =
                                outcome.describe_vi(session.board.kind(), session.local_side);
                            session.status_notice = Some(desc.clone());
                            Some(format!(
                                "{} — {desc}",
                                session.board.kind().display_name_vi()
                            ))
                        } else if matches!(outcome, GameOutcome::InCheck(_)) {
                            let desc =
                                outcome.describe_vi(session.board.kind(), session.local_side);
                            session.status_notice = Some(desc.clone());
                            Some(format!(
                                "{} — {desc}",
                                session.board.kind().display_name_vi()
                            ))
                        } else {
                            session.status_notice = None;
                            None
                        };
                        (true, toast)
                    } else {
                        session.status_notice =
                            Some("Nhận được nước đi không hợp lệ từ đối thủ.".to_string());
                        (false, None)
                    }
                };
                if applied {
                    self.mark_peer_mutation(thread_id);
                }
                if let Some(text) = toast_text {
                    self.push_toast(thread_id, text);
                }
            }
            WirePayload::Resign { side } => {
                let game_name = {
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
                    session.outgoing_draw_offer_ply = None;
                    session.incoming_draw_offer_ply = None;
                    session.selected_cell = None;
                    session.pending_promotion = None;
                    session.status_notice =
                        Some(outcome.describe_vi(session.board.kind(), session.local_side));
                    session.board.kind().display_name_vi()
                };
                self.mark_peer_mutation(thread_id);
                self.push_toast(
                    thread_id,
                    format!("{peer_name} đã đầu hàng ván {game_name}."),
                );
            }
            WirePayload::DrawOffer { side, board_ply } => {
                let game_name = {
                    let Some(session) = self.sessions.get_mut(thread_id) else {
                        return;
                    };
                    let cur_ply = session.board.move_count();
                    if session.match_id != packet.match_id
                        || session.phase != SessionPhase::Playing
                        || side != session.local_side.opposite()
                        || board_ply.is_some_and(|p| p != cur_ply)
                    {
                        return;
                    }
                    session.seq = session.seq.max(packet.seq);
                    session.incoming_draw_offer_ply = Some(cur_ply);
                    session.status_notice = Some(format!("{peer_name} đề nghị hòa ván đấu."));
                    session.board.kind().display_name_vi()
                };
                self.mark_peer_mutation(thread_id);
                self.push_toast(
                    thread_id,
                    format!("{peer_name} đề nghị hòa ván {game_name}."),
                );
            }
            WirePayload::DrawResponse {
                side,
                accept,
                board_ply,
            } => {
                let crossed_confirmed = accept
                    && self.sessions.get(thread_id).is_some_and(|session| {
                        let ply = session.board.move_count();
                        session.match_id == packet.match_id
                            && session.phase == SessionPhase::Finished
                            && session.forced_outcome
                                == Some(GameOutcome::Draw(DrawReason::Agreement))
                            && side == session.local_side.opposite()
                            && board_ply.is_none_or(|p| p == ply)
                            && self.pending_actions.get(thread_id).is_some_and(|pending| {
                                pending.pre_session.as_ref().is_some_and(|pre| {
                                    pre.match_id == packet.match_id
                                        && pre.phase == SessionPhase::Playing
                                        && pre.board.move_count() == ply
                                        && pre.has_outgoing_draw_offer()
                                })
                            })
                    });
                if crossed_confirmed {
                    if let Some(session) = self.sessions.get_mut(thread_id) {
                        session.seq = session.seq.max(packet.seq);
                    }
                    self.pending_actions.remove(thread_id);
                    return;
                }
                let toast_text = {
                    let Some(session) = self.sessions.get_mut(thread_id) else {
                        return;
                    };
                    let cur_ply = session.board.move_count();
                    if session.match_id != packet.match_id
                        || session.phase != SessionPhase::Playing
                        || side != session.local_side.opposite()
                        || board_ply.is_some_and(|p| p != cur_ply)
                        || !session.has_outgoing_draw_offer()
                    {
                        return;
                    }
                    session.seq = session.seq.max(packet.seq);
                    session.outgoing_draw_offer_ply = None;
                    if accept {
                        let outcome = GameOutcome::Draw(DrawReason::Agreement);
                        session.incoming_draw_offer_ply = None;
                        session.forced_outcome = Some(outcome);
                        session.phase = SessionPhase::Finished;
                        session.selected_cell = None;
                        session.pending_promotion = None;
                        session.status_notice =
                            Some(outcome.describe_vi(session.board.kind(), session.local_side));
                        format!(
                            "{peer_name} đã đồng ý hòa ván {}.",
                            session.board.kind().display_name_vi()
                        )
                    } else {
                        session.status_notice =
                            Some(format!("{peer_name} đã từ chối lời mời hòa."));
                        format!("{peer_name} đã từ chối lời mời hòa.")
                    }
                };
                self.mark_peer_mutation(thread_id);
                self.push_toast(thread_id, toast_text);
            }
            WirePayload::DrawClaim {
                side,
                reason,
                board_ply,
                intended_move,
            } => {
                let toast_text = {
                    let Some(session) = self.sessions.get_mut(thread_id) else {
                        return;
                    };
                    if session.match_id != packet.match_id
                        || session.phase != SessionPhase::Playing
                        || side != session.local_side.opposite()
                        || session.board.turn() != side
                        || board_ply != session.board.move_count()
                    {
                        return;
                    }
                    let applied = match &mut session.board {
                        GameBoard::Chess(game) => game
                            .apply_draw_claim_with_move(reason, intended_move.as_ref())
                            .is_ok(),
                        GameBoard::Caro(_) | GameBoard::Xiangqi(_) => false,
                    };
                    if !applied {
                        return;
                    }
                    session.seq = session.seq.max(packet.seq);
                    session.phase = SessionPhase::Finished;
                    session.outgoing_draw_offer_ply = None;
                    session.incoming_draw_offer_ply = None;
                    session.selected_cell = None;
                    session.pending_promotion = None;
                    let outcome = session.effective_outcome();
                    let desc = outcome.describe_vi(session.board.kind(), session.local_side);
                    session.status_notice = Some(desc.clone());
                    format!("{} — {desc}", session.board.kind().display_name_vi())
                };
                self.mark_peer_mutation(thread_id);
                self.push_toast(thread_id, toast_text);
            }
            WirePayload::RematchOffer {
                side,
                round,
                offer_id,
            } => {
                if offer_id == 0 {
                    return;
                }
                let game_name = {
                    let Some(session) = self.sessions.get_mut(thread_id) else {
                        return;
                    };
                    if session.match_id != packet.match_id
                        || session.phase != SessionPhase::Finished
                        || side != session.local_side.opposite()
                        || round != session.rematch_round
                    {
                        return;
                    }
                    if offer_id <= session.highest_incoming_rematch_offer_id {
                        return;
                    }
                    session.seq = session.seq.max(packet.seq);
                    session.highest_incoming_rematch_offer_id = offer_id;
                    session.incoming_rematch_offer = true;
                    session.incoming_rematch_offer_id = Some(offer_id);
                    session.status_notice = Some(format!(
                        "{peer_name} mời tái đấu ván {}.",
                        session.board.kind().display_name_vi()
                    ));
                    session.board.kind().display_name_vi()
                };
                self.mark_peer_mutation(thread_id);
                self.push_toast(
                    thread_id,
                    format!("{peer_name} mời tái đấu ván {game_name}."),
                );
            }
            WirePayload::RematchAccept {
                side,
                round,
                offer_id,
            } => {
                if offer_id == 0 {
                    return;
                }
                let crossed_confirmed = self.sessions.get(thread_id).is_some_and(|session| {
                    session.match_id == packet.match_id
                        && session.phase == SessionPhase::Playing
                        && session.rematch_round == round.saturating_add(1)
                        && round < session.rematch_round
                        && self.pending_actions.get(thread_id).is_some_and(|pending| {
                            pending.pre_session.as_ref().is_some_and(|pre| {
                                pre.match_id == packet.match_id
                                    && pre.phase == SessionPhase::Finished
                                    && pre.rematch_round == round
                                    && side == pre.local_side.opposite()
                                    && (pre.outgoing_rematch_offer_id == Some(offer_id)
                                        || pre
                                            .cancelled_outgoing_rematch_offer_ids
                                            .contains(&offer_id))
                            })
                        })
                });
                if crossed_confirmed {
                    if let Some(session) = self.sessions.get_mut(thread_id) {
                        session.seq = session.seq.max(packet.seq);
                    }
                    self.pending_actions.remove(thread_id);
                    return;
                }
                let game_name = {
                    let Some(session) = self.sessions.get_mut(thread_id) else {
                        return;
                    };
                    if session.match_id != packet.match_id
                        || session.phase != SessionPhase::Finished
                        || side != session.local_side.opposite()
                        || round != session.rematch_round
                    {
                        return;
                    }
                    let matched_active = session.outgoing_rematch_offer
                        && session.outgoing_rematch_offer_id == Some(offer_id);
                    let matched_cancelled = session
                        .cancelled_outgoing_rematch_offer_ids
                        .contains(&offer_id);
                    if !matched_active && !matched_cancelled {
                        return;
                    }
                    session.seq = session.seq.max(packet.seq);
                    reset_session_for_rematch(session);
                    session.status_notice = Some(if matched_active {
                        format!(
                            "{peer_name} đã chấp nhận tái đấu — bạn cầm {}.",
                            session.board.kind().side_label_vi(session.local_side)
                        )
                    } else {
                        format!(
                            "{peer_name} đã chấp nhận tái đấu trước khi nhận lệnh hủy — bạn cầm {}.",
                            session.board.kind().side_label_vi(session.local_side)
                        )
                    });
                    session.board.kind().display_name_vi()
                };
                let reconcile_pending =
                    self.pending_actions.get(thread_id).is_some_and(|pending| {
                        pending.pre_session.as_ref().is_some_and(|pre| {
                            pre.match_id == packet.match_id
                                && pre.phase == SessionPhase::Finished
                                && pre.rematch_round == round
                        })
                    });
                if reconcile_pending {
                    self.pending_actions.remove(thread_id);
                } else {
                    self.mark_peer_mutation(thread_id);
                }
                self.push_toast(
                    thread_id,
                    format!("{peer_name} đã chấp nhận tái đấu ván {game_name}."),
                );
            }
            WirePayload::RematchDecline {
                side,
                round,
                offer_id,
            } => {
                if offer_id == 0 {
                    return;
                }
                let crossed_confirmed = self.sessions.get(thread_id).is_some_and(|session| {
                    session.match_id == packet.match_id
                        && session.phase == SessionPhase::Finished
                        && side == session.local_side.opposite()
                        && round == session.rematch_round
                        && session.outgoing_rematch_offer_id != Some(offer_id)
                        && self.pending_actions.get(thread_id).is_some_and(|pending| {
                            pending.pre_session.as_ref().is_some_and(|pre| {
                                pre.match_id == packet.match_id
                                    && pre.phase == SessionPhase::Finished
                                    && pre.rematch_round == round
                                    && pre.outgoing_rematch_offer_id == Some(offer_id)
                            })
                        })
                });
                if crossed_confirmed {
                    if let Some(session) = self.sessions.get_mut(thread_id) {
                        session.seq = session.seq.max(packet.seq);
                        session
                            .cancelled_outgoing_rematch_offer_ids
                            .remove(&offer_id);
                    }
                    self.pending_actions.remove(thread_id);
                    return;
                }
                let stale_cancelled = self.sessions.get_mut(thread_id).is_some_and(|session| {
                    if session.match_id == packet.match_id
                        && session.phase == SessionPhase::Finished
                        && side == session.local_side.opposite()
                        && round == session.rematch_round
                        && session
                            .cancelled_outgoing_rematch_offer_ids
                            .remove(&offer_id)
                    {
                        session.seq = session.seq.max(packet.seq);
                        true
                    } else {
                        false
                    }
                });
                if stale_cancelled {
                    if let Some(pending) = self.pending_actions.get_mut(thread_id) {
                        if let Some(pre) = pending.pre_session.as_mut() {
                            if pre.match_id == packet.match_id
                                && pre.phase == SessionPhase::Finished
                                && pre.rematch_round == round
                                && side == pre.local_side.opposite()
                            {
                                pre.seq = pre.seq.max(packet.seq);
                                pre.cancelled_outgoing_rematch_offer_ids.remove(&offer_id);
                            }
                        }
                    }
                    return;
                }
                let game_name = {
                    let Some(session) = self.sessions.get_mut(thread_id) else {
                        return;
                    };
                    if session.match_id != packet.match_id
                        || session.phase != SessionPhase::Finished
                        || side != session.local_side.opposite()
                        || round != session.rematch_round
                        || !session.outgoing_rematch_offer
                        || session.outgoing_rematch_offer_id != Some(offer_id)
                    {
                        return;
                    }
                    session.seq = session.seq.max(packet.seq);
                    session.outgoing_rematch_offer = false;
                    session.outgoing_rematch_offer_id = None;
                    session.status_notice =
                        Some(format!("{peer_name} đã từ chối lời mời tái đấu."));
                    session.board.kind().display_name_vi()
                };
                self.mark_peer_mutation(thread_id);
                self.push_toast(
                    thread_id,
                    format!("{peer_name} đã từ chối lời mời tái đấu ván {game_name}."),
                );
            }
            WirePayload::RematchCancel {
                side,
                round,
                offer_id,
            } => {
                if offer_id == 0 {
                    return;
                }
                let accept_wins = self.sessions.get(thread_id).is_some_and(|session| {
                    session.match_id == packet.match_id
                        && session.phase == SessionPhase::Playing
                        && session.rematch_round == round.saturating_add(1)
                        && round < session.rematch_round
                });
                if accept_wins {
                    if let Some(session) = self.sessions.get_mut(thread_id) {
                        session.seq = session.seq.max(packet.seq);
                    }
                    self.merge_incoming_rematch_cancel_into_pending_snapshot(
                        thread_id,
                        &packet.match_id,
                        packet.seq,
                        side,
                        round,
                        offer_id,
                    );
                    return;
                }
                let crossed_confirmed = self.sessions.get(thread_id).is_some_and(|session| {
                    session.match_id == packet.match_id
                        && session.phase == SessionPhase::Finished
                        && side == session.local_side.opposite()
                        && round == session.rematch_round
                        && session.incoming_rematch_offer_id != Some(offer_id)
                        && self.pending_actions.get(thread_id).is_some_and(|pending| {
                            pending.pre_session.as_ref().is_some_and(|pre| {
                                pre.match_id == packet.match_id
                                    && pre.phase == SessionPhase::Finished
                                    && pre.rematch_round == round
                                    && pre.incoming_rematch_offer_id == Some(offer_id)
                            })
                        })
                });
                if crossed_confirmed {
                    if let Some(session) = self.sessions.get_mut(thread_id) {
                        session.seq = session.seq.max(packet.seq);
                        session.highest_incoming_rematch_offer_id =
                            session.highest_incoming_rematch_offer_id.max(offer_id);
                    }
                    self.pending_actions.remove(thread_id);
                    return;
                }
                let cleared_game_name = {
                    let Some(session) = self.sessions.get_mut(thread_id) else {
                        return;
                    };
                    if session.match_id != packet.match_id
                        || session.phase != SessionPhase::Finished
                        || side != session.local_side.opposite()
                        || round != session.rematch_round
                    {
                        return;
                    }
                    session.seq = session.seq.max(packet.seq);
                    session.highest_incoming_rematch_offer_id =
                        session.highest_incoming_rematch_offer_id.max(offer_id);
                    if !session.incoming_rematch_offer
                        || session.incoming_rematch_offer_id != Some(offer_id)
                    {
                        None
                    } else {
                        session.incoming_rematch_offer = false;
                        session.incoming_rematch_offer_id = None;
                        session.status_notice =
                            Some(format!("{peer_name} đã hủy lời mời tái đấu."));
                        Some(session.board.kind().display_name_vi())
                    }
                };
                let Some(cleared_game_name) = cleared_game_name else {
                    // Preserve any pending outbound request's rollback path while keeping
                    // the out-of-order cancel watermark if that request later rolls back.
                    self.merge_incoming_rematch_cancel_into_pending_snapshot(
                        thread_id,
                        &packet.match_id,
                        packet.seq,
                        side,
                        round,
                        offer_id,
                    );
                    return;
                };
                self.mark_peer_mutation(thread_id);
                self.push_toast(
                    thread_id,
                    format!("{peer_name} đã hủy lời mời tái đấu ván {cleared_game_name}."),
                );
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
    session.outgoing_draw_offer_ply = None;
    session.incoming_draw_offer_ply = None;
    session.outgoing_rematch_offer = false;
    session.incoming_rematch_offer = false;
    session.outgoing_rematch_offer_id = None;
    session.incoming_rematch_offer_id = None;
    session.highest_incoming_rematch_offer_id = 0;
    session.cancelled_outgoing_rematch_offer_ids.clear();
    session.rematch_round = session.rematch_round.saturating_add(1);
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
