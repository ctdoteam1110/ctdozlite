//! Shared domain types for built-in peer-to-peer board games.

use serde::{Deserialize, Serialize};

/// Stable built-in plugin identifier registered in the extension manifest registry.
pub const BUILTIN_BOARD_GAMES_PLUGIN_ID: &str = "ctdozlite.board-games";

/// Supported peer-to-peer board game variants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GameKind {
    /// 15×15 Caro (five in a row).
    Caro,
    /// Traditional 9×10 Xiangqi (Chinese chess).
    Xiangqi,
    /// Standard 8×8 FIDE chess.
    Chess,
}

impl GameKind {
    /// Returns all supported board game variants in display order.
    pub fn all() -> [GameKind; 3] {
        [Self::Caro, Self::Xiangqi, Self::Chess]
    }

    /// Returns the localized Vietnamese display name for this game.
    pub fn display_name_vi(self) -> &'static str {
        match self {
            Self::Caro => "Cờ Caro",
            Self::Xiangqi => "Cờ Tướng",
            Self::Chess => "Cờ Vua",
        }
    }

    /// Returns a concise Vietnamese subtitle describing board size and rules.
    pub fn subtitle_vi(self) -> &'static str {
        match self {
            Self::Caro => "15×15 · 5 quân liên tiếp",
            Self::Xiangqi => "9×10 · Cờ tướng truyền thống",
            Self::Chess => "8×8 · Cờ vua quốc tế",
        }
    }

    /// Returns the localized Vietnamese label for a player side in this game.
    pub fn side_label_vi(self, side: PlayerSide) -> &'static str {
        match (self, side) {
            (Self::Caro, PlayerSide::First) => "Quân X",
            (Self::Caro, PlayerSide::Second) => "Quân O",
            (Self::Xiangqi, PlayerSide::First) => "Quân Đỏ",
            (Self::Xiangqi, PlayerSide::Second) => "Quân Đen",
            (Self::Chess, PlayerSide::First) => "Quân Trắng",
            (Self::Chess, PlayerSide::Second) => "Quân Đen",
        }
    }
}

/// Which player side moves first or second in a match.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayerSide {
    /// First-moving side (X in Caro, Red in Xiangqi, White in Chess).
    First,
    /// Second-moving side (O in Caro, Black in Xiangqi, Black in Chess).
    Second,
}

impl PlayerSide {
    /// Returns the opposing side.
    pub fn opposite(self) -> Self {
        match self {
            Self::First => Self::Second,
            Self::Second => Self::First,
        }
    }
}

/// Zero-indexed board coordinate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct BoardPos {
    /// Row index from top (`0`) downward.
    pub row: u8,
    /// Column index from left (`0`) rightward.
    pub col: u8,
}

/// Promotion piece choices for a pawn reaching the back rank in Chess.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PromotionPiece {
    /// Promote to Queen.
    Queen,
    /// Promote to Rook.
    Rook,
    /// Promote to Bishop.
    Bishop,
    /// Promote to Knight.
    Knight,
}

/// Game move payload encoded over the wire and validated by each engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum GameMove {
    /// Place a new stone onto an empty intersection (Caro).
    Place {
        /// Destination intersection.
        pos: BoardPos,
    },
    /// Move an existing piece from one square or intersection to another (Xiangqi, Chess).
    Step {
        /// Source coordinate.
        from: BoardPos,
        /// Destination coordinate.
        to: BoardPos,
        /// Optional pawn promotion piece for Chess.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        promotion: Option<PromotionPiece>,
    },
}

/// Terminal winning condition for a match.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WinReason {
    /// Five or more contiguous stones in Caro.
    FiveInARow,
    /// Checkmate in Xiangqi or Chess.
    Checkmate,
    /// Opponent has no legal moves in Xiangqi (stalemate loses in Xiangqi).
    StalemateWin,
    /// Opponent resigned the match.
    Resign,
}

/// Terminal draw condition for a match.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DrawReason {
    /// All board intersections are filled in Caro.
    BoardFull,
    /// Side to move has no legal moves and is not in check (Chess).
    Stalemate,
    /// Neither side has sufficient mating material (Chess).
    InsufficientMaterial,
    /// Fifty consecutive moves by each player (100 half-moves) without a pawn move or capture (claimable in Chess).
    FiftyMoveRule,
    /// Seventy-five consecutive moves by each player (150 half-moves) without a pawn move or capture (automatic in Chess).
    SeventyFiveMoveRule,
    /// Same position occurred three times (claimable in Chess).
    ThreefoldRepetition,
    /// Same position occurred five times (automatic in Chess).
    FivefoldRepetition,
    /// Both players agreed to a draw.
    Agreement,
}

/// Current lifecycle status or terminal result of a game board.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GameOutcome {
    /// Match is in progress with neither side in check.
    Ongoing,
    /// Match is in progress and the indicated side is currently in check.
    InCheck(PlayerSide),
    /// Match ended with a winner.
    Won {
        /// Winning player side.
        winner: PlayerSide,
        /// Reason the winner prevailed.
        reason: WinReason,
    },
    /// Match ended in a draw.
    Draw(DrawReason),
}

impl GameOutcome {
    /// Returns `true` when the outcome represents a completed match.
    pub fn is_finished(self) -> bool {
        matches!(self, Self::Won { .. } | Self::Draw(_))
    }

    /// Formats a user-facing Vietnamese description relative to `local_side`.
    pub fn describe_vi(self, kind: GameKind, local_side: PlayerSide) -> String {
        match self {
            Self::Ongoing => "Ván đấu đang diễn ra.".to_string(),
            Self::InCheck(side) => {
                let label = kind.side_label_vi(side);
                if side == local_side {
                    format!("Bạn ({label}) đang bị chiếu!")
                } else {
                    format!("Đối thủ ({label}) đang bị chiếu!")
                }
            }
            Self::Won { winner, reason } => {
                let label = kind.side_label_vi(winner);
                let won = winner == local_side;
                let detail = match (won, reason) {
                    (true, WinReason::FiveInARow) => "đủ 5 quân liên tiếp",
                    (false, WinReason::FiveInARow) => "đối thủ đủ 5 quân liên tiếp",
                    (true, WinReason::Checkmate) => "chiếu bí",
                    (false, WinReason::Checkmate) => "bị chiếu bí",
                    (true, WinReason::StalemateWin) => "đối thủ hết nước đi",
                    (false, WinReason::StalemateWin) => "hết nước đi",
                    (true, WinReason::Resign) => "đối thủ đầu hàng",
                    (false, WinReason::Resign) => "đã đầu hàng",
                };
                if won {
                    format!("Bạn thắng ({label}) — {detail}.")
                } else {
                    format!("Bạn thua ({label} thắng) — {detail}.")
                }
            }
            Self::Draw(reason) => {
                let detail = match reason {
                    DrawReason::BoardFull => "bàn cờ đã đầy",
                    DrawReason::Stalemate => "hết nước đi hợp lệ",
                    DrawReason::InsufficientMaterial => "không đủ lực lượng chiếu bí",
                    DrawReason::FiftyMoveRule => "luật 50 nước",
                    DrawReason::SeventyFiveMoveRule => "luật 75 nước",
                    DrawReason::ThreefoldRepetition => "lặp lại thế cờ 3 lần",
                    DrawReason::FivefoldRepetition => "lặp lại thế cờ 5 lần",
                    DrawReason::Agreement => "theo thỏa thuận",
                };
                format!("Hòa — {detail}.")
            }
        }
    }
}

/// Classifies whether a failed outbound send guarantees non-delivery to the peer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutboundFailureKind {
    /// Request was rejected locally, failed to connect, or was explicitly rejected by the server.
    NotDelivered,
    /// Request may have reached the server (for example, timeout or dropped response body).
    DeliveryUncertain,
}
