//! Wire protocol encoding, decoding, and thread message extraction for P2P board games.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use serde::{Deserialize, Serialize};

use super::types::{DrawReason, GameKind, GameMove, PlayerSide};

/// Leading marker identifying a hidden board game protocol message.
pub const WIRE_PREFIX: &str = "[[CTDOZ_GAME_V1:";

/// Trailing marker terminating a hidden board game protocol message.
pub const WIRE_SUFFIX: &str = "]]";

/// Supported protocol schema version.
pub const WIRE_VERSION: u8 = 1;

/// Maximum permitted encoded wire payload length in bytes.
pub const MAX_WIRE_BYTES: usize = 4096;

/// Maximum permitted match identifier length in ASCII bytes.
const MAX_MATCH_ID_LEN: usize = 64;

/// Versioned envelope transported inside a regular chat text message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WirePacket {
    /// Protocol version number (must equal [`WIRE_VERSION`]).
    pub v: u8,
    /// Match identifier shared by both participants.
    pub match_id: String,
    /// Sequence counter for ordering and diagnostics.
    pub seq: u32,
    /// Typed protocol action payload.
    pub payload: WirePayload,
}

/// Action carried inside a [`WirePacket`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WirePayload {
    /// Invite a peer to start a new match.
    Invite {
        /// Selected game variant.
        game: GameKind,
        /// Side requested by the host.
        host_side: PlayerSide,
    },
    /// Accept a pending match invitation.
    Accept {
        /// Game variant agreed upon.
        game: GameKind,
    },
    /// Decline or cancel a pending match invitation.
    Decline,
    /// Submit a game move.
    Move {
        /// Side making the move.
        side: PlayerSide,
        /// Move coordinate and optional promotion data.
        mv: GameMove,
    },
    /// Resign the active match.
    Resign {
        /// Side resigning.
        side: PlayerSide,
    },
    /// Offer a draw during an active match.
    DrawOffer {
        /// Side offering the draw.
        side: PlayerSide,
        /// Board move count when the offer was created, preventing stale offers across moves.
        #[serde(default)]
        board_ply: Option<usize>,
    },
    /// Accept or decline a peer's draw offer.
    DrawResponse {
        /// Side responding to the offer.
        side: PlayerSide,
        /// Whether the draw offer is accepted.
        accept: bool,
        /// Board move count associated with the offer being answered.
        #[serde(default)]
        board_ply: Option<usize>,
    },
    /// Claim a rule-based FIDE draw (fifty-move rule or threefold repetition).
    DrawClaim {
        /// Side claiming the draw.
        side: PlayerSide,
        /// Claimed FIDE draw reason.
        reason: DrawReason,
        /// Board move count at which the claim is valid.
        board_ply: usize,
        /// Optional declared legal move reaching the claimable draw position.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        intended_move: Option<GameMove>,
    },
    /// Offer a rematch after a finished match.
    RematchOffer {
        /// Side proposing the rematch.
        side: PlayerSide,
        /// Rematch round counter scoping offers to the current finished game.
        #[serde(default)]
        round: u32,
        /// Positive per-round offer identifier (>= 1) distinguishing successive offers after cancellations.
        offer_id: u32,
    },
    /// Accept a peer's rematch offer.
    RematchAccept {
        /// Side accepting the rematch.
        side: PlayerSide,
        /// Rematch round counter matching the offer being accepted.
        #[serde(default)]
        round: u32,
        /// Positive per-round offer identifier (>= 1) matching the offer being accepted.
        offer_id: u32,
    },
    /// Decline a peer's incoming rematch offer after a finished match.
    RematchDecline {
        /// Side declining the incoming rematch offer.
        side: PlayerSide,
        /// Rematch round counter matching the offer being declined.
        #[serde(default)]
        round: u32,
        /// Positive per-round offer identifier (>= 1) matching the offer being declined.
        offer_id: u32,
    },
    /// Withdraw the sender's own outgoing rematch offer after a finished match.
    RematchCancel {
        /// Side withdrawing its outgoing rematch offer.
        side: PlayerSide,
        /// Rematch round counter matching the offer being withdrawn.
        #[serde(default)]
        round: u32,
        /// Positive per-round offer identifier (>= 1) matching the offer being withdrawn.
        offer_id: u32,
    },
}

/// Decoded board game packet paired with metadata from its source chat message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractedGameMessage {
    /// Transport message ID used for deduplication.
    pub msg_id: String,
    /// Message timestamp in Unix units as stored on the chat message.
    pub ts: i64,
    /// Whether the message originated from the local account.
    pub is_outgoing: bool,
    /// Validated wire packet payload.
    pub packet: WirePacket,
}

fn is_valid_match_id(match_id: &str) -> bool {
    !match_id.is_empty()
        && match_id.len() <= MAX_MATCH_ID_LEN
        && match_id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn is_valid_payload(payload: &WirePayload) -> bool {
    match payload {
        WirePayload::RematchOffer { offer_id, .. }
        | WirePayload::RematchAccept { offer_id, .. }
        | WirePayload::RematchDecline { offer_id, .. }
        | WirePayload::RematchCancel { offer_id, .. } => *offer_id > 0,
        _ => true,
    }
}

/// Returns `true` when `text` is wrapped in the board game protocol markers.
pub fn is_game_protocol_text(text: &str) -> bool {
    let trimmed = text.trim();
    trimmed.len() >= WIRE_PREFIX.len() + WIRE_SUFFIX.len()
        && trimmed.starts_with(WIRE_PREFIX)
        && trimmed.ends_with(WIRE_SUFFIX)
}

/// Validates and encodes a [`WirePacket`] into its delimited text representation.
pub fn encode_packet(packet: &WirePacket) -> Result<String, String> {
    if packet.v != WIRE_VERSION {
        return Err("Phiên bản gói tin trò chơi không được hỗ trợ.".to_string());
    }
    if !is_valid_match_id(&packet.match_id) {
        return Err("Mã ván đấu không hợp lệ.".to_string());
    }
    if !is_valid_payload(&packet.payload) {
        return Err("Mã lời mời tái đấu không hợp lệ.".to_string());
    }
    let json = serde_json::to_vec(packet)
        .map_err(|e| format!("Không thể mã hóa gói tin trò chơi: {e}"))?;
    let encoded = URL_SAFE_NO_PAD.encode(json);
    let wire = format!("{WIRE_PREFIX}{encoded}{WIRE_SUFFIX}");
    if wire.len() > MAX_WIRE_BYTES {
        return Err("Gói tin trò chơi vượt quá giới hạn kích thước.".to_string());
    }
    Ok(wire)
}

/// Parses and validates a delimited protocol message, returning `None` if malformed.
pub fn decode_packet(text: &str) -> Option<WirePacket> {
    let trimmed = text.trim();
    if trimmed.len() > MAX_WIRE_BYTES || !is_game_protocol_text(trimmed) {
        return None;
    }
    let body = trimmed
        .strip_prefix(WIRE_PREFIX)?
        .strip_suffix(WIRE_SUFFIX)?;
    if body.is_empty() {
        return None;
    }
    let raw = URL_SAFE_NO_PAD.decode(body).ok()?;
    let packet: WirePacket = serde_json::from_slice(&raw).ok()?;
    if packet.v != WIRE_VERSION
        || !is_valid_match_id(&packet.match_id)
        || !is_valid_payload(&packet.payload)
    {
        return None;
    }
    Some(packet)
}

/// Removes hidden board game packets from `thread.messages` and sanitizes `thread.preview` and `thread.time`.
///
/// Valid decoded packets are returned sorted by `(ts, seq)` so callers ingest them in order.
pub fn strip_game_messages_from_thread(
    thread: &mut crate::chat::Thread,
) -> Vec<ExtractedGameMessage> {
    let mut extracted = Vec::new();
    let mut kept = Vec::with_capacity(thread.messages.len());
    for msg in thread.messages.drain(..) {
        if is_game_protocol_text(&msg.text) {
            if let Some(packet) = decode_packet(&msg.text) {
                extracted.push(ExtractedGameMessage {
                    msg_id: msg.id,
                    ts: msg.ts,
                    is_outgoing: msg.is_outgoing,
                    packet,
                });
            }
        } else {
            kept.push(msg);
        }
    }
    thread.messages = kept;
    extracted.sort_by_key(|item| (item.ts, item.packet.seq));
    if is_game_protocol_text(&thread.preview) {
        if let Some(last_visible) = thread.messages.iter().rev().find(|m| {
            !crate::chat::is_hidden_deleted_or_empty_message(m) && !m.text.trim().is_empty()
        }) {
            thread.preview = last_visible.text.clone();
            thread.time = last_visible.time.clone();
        } else {
            thread.preview.clear();
            thread.time.clear();
        }
    }
    extracted
}

/// Returns `true` when `thread` should be retained after stripping hidden game packets.
///
/// Threads that became empty after stripping are dropped unless they hold a live pending
/// invitation or game session so first-contact peers still appear in the sidebar.
pub fn should_retain_thread_after_strip(
    stripped_game: bool,
    thread: &crate::chat::Thread,
    has_game_state: bool,
) -> bool {
    has_game_state || !(stripped_game && thread.messages.is_empty() && thread.preview.is_empty())
}
