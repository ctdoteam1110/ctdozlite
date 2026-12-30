//! Standard 8x8 FIDE chess game engine with full legal move generation and end-state detection.

use std::collections::HashMap;

use super::types::{
    BoardPos, DrawReason, GameMove, GameOutcome, PlayerSide, PromotionPiece, WinReason,
};

/// Width and height of a standard chess board.
pub const BOARD_SIZE: usize = 8;

type Board = [[Option<ChessPiece>; BOARD_SIZE]; BOARD_SIZE];

const BACK_RANK: [ChessPieceKind; BOARD_SIZE] = [
    ChessPieceKind::Rook,
    ChessPieceKind::Knight,
    ChessPieceKind::Bishop,
    ChessPieceKind::Queen,
    ChessPieceKind::King,
    ChessPieceKind::Bishop,
    ChessPieceKind::Knight,
    ChessPieceKind::Rook,
];

const KNIGHT_OFFSETS: [(i8, i8); 8] = [
    (-2, -1),
    (-2, 1),
    (-1, -2),
    (-1, 2),
    (1, -2),
    (1, 2),
    (2, -1),
    (2, 1),
];

const ORTHOGONAL_DIRS: [(i8, i8); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];
const DIAGONAL_DIRS: [(i8, i8); 4] = [(-1, -1), (-1, 1), (1, -1), (1, 1)];
const ALL_DIRS: [(i8, i8); 8] = [
    (-1, -1),
    (-1, 0),
    (-1, 1),
    (0, -1),
    (0, 1),
    (1, -1),
    (1, 0),
    (1, 1),
];

const PROMOTION_CHOICES: [PromotionPiece; 4] = [
    PromotionPiece::Queen,
    PromotionPiece::Rook,
    PromotionPiece::Bishop,
    PromotionPiece::Knight,
];

/// Chess piece role.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChessPieceKind {
    /// King (`Vua`).
    King,
    /// Queen (`Hậu`).
    Queen,
    /// Rook (`Xe`).
    Rook,
    /// Bishop (`Tượng`).
    Bishop,
    /// Knight (`Mã`).
    Knight,
    /// Pawn (`Tốt`).
    Pawn,
}

/// Chess piece occupying a board square.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChessPiece {
    /// Owning side (`First` is White, `Second` is Black).
    pub side: PlayerSide,
    /// Piece role.
    pub kind: ChessPieceKind,
}

impl ChessPiece {
    /// Return the Vietnamese display label for this piece.
    pub fn label_vi(self) -> &'static str {
        match self.kind {
            ChessPieceKind::King => "Vua",
            ChessPieceKind::Queen => "Hậu",
            ChessPieceKind::Rook => "Xe",
            ChessPieceKind::Bishop => "Tượng",
            ChessPieceKind::Knight => "Mã",
            ChessPieceKind::Pawn => "Tốt",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct CastlingRights {
    white_kingside: bool,
    white_queenside: bool,
    black_kingside: bool,
    black_queenside: bool,
}

impl CastlingRights {
    fn all_available() -> Self {
        Self {
            white_kingside: true,
            white_queenside: true,
            black_kingside: true,
            black_queenside: true,
        }
    }

    fn kingside(self, side: PlayerSide) -> bool {
        match side {
            PlayerSide::First => self.white_kingside,
            PlayerSide::Second => self.black_kingside,
        }
    }

    fn queenside(self, side: PlayerSide) -> bool {
        match side {
            PlayerSide::First => self.white_queenside,
            PlayerSide::Second => self.black_queenside,
        }
    }

    fn revoke_side(&mut self, side: PlayerSide) {
        match side {
            PlayerSide::First => {
                self.white_kingside = false;
                self.white_queenside = false;
            }
            PlayerSide::Second => {
                self.black_kingside = false;
                self.black_queenside = false;
            }
        }
    }

    fn revoke_at_corner(&mut self, pos: BoardPos) {
        match (pos.row, pos.col) {
            (7, 0) => self.white_queenside = false,
            (7, 7) => self.white_kingside = false,
            (0, 0) => self.black_queenside = false,
            (0, 7) => self.black_kingside = false,
            _ => {}
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct ChessPositionKey {
    board: Board,
    turn: PlayerSide,
    castling: CastlingRights,
    en_passant_file: Option<u8>,
}

/// Complete state of a standard FIDE chess match.
#[derive(Debug, Clone)]
pub struct ChessGame {
    board: Board,
    turn: PlayerSide,
    outcome: GameOutcome,
    move_count: usize,
    halfmove_clock: u32,
    castling: CastlingRights,
    en_passant_target: Option<BoardPos>,
    position_counts: HashMap<ChessPositionKey, u8>,
    captured_by_first: Vec<ChessPiece>,
    captured_by_second: Vec<ChessPiece>,
    last_move: Option<(BoardPos, BoardPos)>,
}

impl Default for ChessGame {
    fn default() -> Self {
        Self::new()
    }
}

impl ChessGame {
    /// Create a new chess game with the standard 32-piece starting setup.
    pub fn new() -> Self {
        let mut board: Board = [[None; BOARD_SIZE]; BOARD_SIZE];

        for (col, kind) in BACK_RANK.iter().copied().enumerate() {
            set_cell(
                &mut board,
                0,
                col,
                Some(ChessPiece {
                    side: PlayerSide::Second,
                    kind,
                }),
            );
            set_cell(
                &mut board,
                1,
                col,
                Some(ChessPiece {
                    side: PlayerSide::Second,
                    kind: ChessPieceKind::Pawn,
                }),
            );
            set_cell(
                &mut board,
                6,
                col,
                Some(ChessPiece {
                    side: PlayerSide::First,
                    kind: ChessPieceKind::Pawn,
                }),
            );
            set_cell(
                &mut board,
                7,
                col,
                Some(ChessPiece {
                    side: PlayerSide::First,
                    kind,
                }),
            );
        }

        let mut game = Self {
            board,
            turn: PlayerSide::First,
            outcome: GameOutcome::Ongoing,
            move_count: 0,
            halfmove_clock: 0,
            castling: CastlingRights::all_available(),
            en_passant_target: None,
            position_counts: HashMap::new(),
            captured_by_first: Vec::new(),
            captured_by_second: Vec::new(),
            last_move: None,
        };
        let initial_key = game.current_position_key();
        game.position_counts.insert(initial_key, 1);
        game
    }

    /// Return the piece occupying `pos`, or `None` if empty or out of bounds.
    pub fn piece_at(&self, pos: BoardPos) -> Option<ChessPiece> {
        get_cell(&self.board, pos.row as usize, pos.col as usize)
    }

    /// Return the side currently to move (`First` is White, `Second` is Black).
    pub fn turn(&self) -> PlayerSide {
        self.turn
    }

    /// Return the current game outcome.
    pub fn outcome(&self) -> GameOutcome {
        self.outcome
    }

    /// Return the number of plies played so far.
    pub fn move_count(&self) -> usize {
        self.move_count
    }

    /// Return the enemy pieces captured by `side` in chronological order.
    pub fn captured_by(&self, side: PlayerSide) -> &[ChessPiece] {
        match side {
            PlayerSide::First => &self.captured_by_first,
            PlayerSide::Second => &self.captured_by_second,
        }
    }

    /// Return the origin and destination of the most recently played move.
    pub fn last_move(&self) -> Option<(BoardPos, BoardPos)> {
        self.last_move
    }

    /// Return all legal moves originating from `from` for the side to move.
    /// Returns an empty list if the game is finished or `from` does not hold a friendly piece.
    pub fn legal_moves_from(&self, from: BoardPos) -> Vec<GameMove> {
        if self.outcome.is_finished() || !in_bounds(from) {
            return Vec::new();
        }
        let Some(piece) = self.piece_at(from) else {
            return Vec::new();
        };
        if piece.side != self.turn {
            return Vec::new();
        }

        let mut candidates = Vec::new();
        self.collect_pseudo_legal_moves(from, piece, &mut candidates);
        candidates
            .into_iter()
            .filter(|mv| self.move_leaves_king_safe(piece.side, mv))
            .collect()
    }

    /// Return whether moving from `from` to `to` is a legal pawn promotion move.
    pub fn needs_promotion(&self, from: BoardPos, to: BoardPos) -> bool {
        if self.outcome.is_finished() || !in_bounds(from) || !in_bounds(to) {
            return false;
        }
        let Some(piece) = self.piece_at(from) else {
            return false;
        };
        if piece.side != self.turn || piece.kind != ChessPieceKind::Pawn {
            return false;
        }
        if to.row != promotion_row(piece.side) {
            return false;
        }
        self.legal_moves_from(from).iter().any(|mv| {
            matches!(
                mv,
                GameMove::Step {
                    to: mv_to,
                    promotion: Some(_),
                    ..
                } if *mv_to == to
            )
        })
    }

    /// Return whether `side`'s king is currently attacked by the opponent.
    pub fn is_in_check(&self, side: PlayerSide) -> bool {
        is_board_in_check(&self.board, side)
    }

    fn evaluate_claim_on_board(&self, intended_move: Option<&GameMove>) -> Option<(u32, u8)> {
        if self.outcome.is_finished() {
            return None;
        }
        match intended_move {
            None => Some((self.halfmove_clock, self.current_position_count())),
            Some(mv) => {
                let mut cloned = self.clone();
                cloned.apply_move(mv).ok()?;
                if matches!(cloned.outcome(), GameOutcome::Won { .. }) {
                    return None;
                }
                Some((cloned.halfmove_clock, cloned.current_position_count()))
            }
        }
    }

    /// Return whether the side to move may claim a draw under the fifty-move rule.
    pub fn can_claim_fifty_move_draw(&self) -> bool {
        self.can_claim_fifty_move_draw_with_move(None)
    }

    /// Return whether the side to move may claim a fifty-move draw, optionally after `intended_move`.
    pub fn can_claim_fifty_move_draw_with_move(&self, intended_move: Option<&GameMove>) -> bool {
        self.evaluate_claim_on_board(intended_move)
            .is_some_and(|(halfmove, _)| halfmove >= 100)
    }

    /// Return whether the side to move may claim a draw by threefold repetition.
    pub fn can_claim_threefold_repetition(&self) -> bool {
        self.can_claim_threefold_repetition_with_move(None)
    }

    /// Return whether the side to move may claim threefold repetition, optionally after `intended_move`.
    pub fn can_claim_threefold_repetition_with_move(
        &self,
        intended_move: Option<&GameMove>,
    ) -> bool {
        self.evaluate_claim_on_board(intended_move)
            .is_some_and(|(_, count)| count >= 3)
    }

    /// Return the highest-priority claimable FIDE draw reason for the current position, if any.
    pub fn claimable_draw_reason(&self) -> Option<DrawReason> {
        self.claimable_draw_reason_with_move(None)
    }

    /// Return the highest-priority claimable FIDE draw reason, optionally after `intended_move`.
    pub fn claimable_draw_reason_with_move(
        &self,
        intended_move: Option<&GameMove>,
    ) -> Option<DrawReason> {
        if self.can_claim_threefold_repetition_with_move(intended_move) {
            Some(DrawReason::ThreefoldRepetition)
        } else if self.can_claim_fifty_move_draw_with_move(intended_move) {
            Some(DrawReason::FiftyMoveRule)
        } else {
            None
        }
    }

    /// Find an eligible legal intended move allowing a FIDE draw claim before playing it.
    pub fn find_claimable_draw_move(&self) -> Option<(DrawReason, GameMove)> {
        if self.outcome.is_finished()
            || (self.halfmove_clock < 99 && !self.position_counts.values().any(|&c| c >= 2))
        {
            return None;
        }
        let mut fifty_candidate: Option<GameMove> = None;
        for row in 0..8u8 {
            for col in 0..8u8 {
                for mv in self.legal_moves_from(BoardPos { row, col }) {
                    match self.claimable_draw_reason_with_move(Some(&mv)) {
                        Some(DrawReason::ThreefoldRepetition) => {
                            return Some((DrawReason::ThreefoldRepetition, mv));
                        }
                        Some(DrawReason::FiftyMoveRule) if fifty_candidate.is_none() => {
                            fifty_candidate = Some(mv);
                        }
                        _ => {}
                    }
                }
            }
        }
        fifty_candidate.map(|mv| (DrawReason::FiftyMoveRule, mv))
    }

    /// Finalize the match as a draw for an eligible claimable FIDE draw reason on the current board.
    pub fn apply_draw_claim(&mut self, reason: DrawReason) -> Result<(), String> {
        self.apply_draw_claim_with_move(reason, None)
    }

    /// Finalize the match as a draw for an eligible claimable FIDE draw reason, optionally via `intended_move`.
    pub fn apply_draw_claim_with_move(
        &mut self,
        reason: DrawReason,
        intended_move: Option<&GameMove>,
    ) -> Result<(), String> {
        if self.outcome.is_finished() {
            return Err("Ván cờ đã kết thúc.".to_string());
        }
        let evaluated = self.evaluate_claim_on_board(intended_move);
        let eligible = match (reason, evaluated) {
            (DrawReason::FiftyMoveRule, Some((halfmove, _))) => halfmove >= 100,
            (DrawReason::ThreefoldRepetition, Some((_, count))) => count >= 3,
            _ => false,
        };
        if !eligible {
            return Err("Chưa đủ điều kiện yêu cầu hòa theo luật cờ vua.".to_string());
        }
        self.outcome = GameOutcome::Draw(reason);
        Ok(())
    }

    /// Validate and apply `mv` to the current position, updating outcome and turn.
    pub fn apply_move(&mut self, mv: &GameMove) -> Result<(), String> {
        if self.outcome.is_finished() {
            return Err("Ván cờ đã kết thúc.".to_string());
        }

        let (from, to, requested_promotion) = match mv {
            GameMove::Place { .. } => {
                return Err("Cờ vua không hỗ trợ nước đặt quân.".to_string());
            }
            GameMove::Step {
                from,
                to,
                promotion,
            } => (*from, *to, *promotion),
        };

        if !in_bounds(from) || !in_bounds(to) {
            return Err("Tọa độ nước đi nằm ngoài bàn cờ.".to_string());
        }

        let Some(piece) = self.piece_at(from) else {
            return Err("Không có quân cờ ở ô xuất phát.".to_string());
        };
        if piece.side != self.turn {
            return Err("Chưa đến lượt đi của quân này.".to_string());
        }

        let is_promo_move =
            piece.kind == ChessPieceKind::Pawn && to.row == promotion_row(piece.side);
        if !is_promo_move && requested_promotion.is_some() {
            return Err("Chỉ quân Tốt đi đến hàng cuối mới được phong cấp.".to_string());
        }

        let effective_promotion = if is_promo_move {
            Some(requested_promotion.unwrap_or(PromotionPiece::Queen))
        } else {
            None
        };
        let normalized = GameMove::Step {
            from,
            to,
            promotion: effective_promotion,
        };

        let mut pseudo_moves = Vec::new();
        self.collect_pseudo_legal_moves(from, piece, &mut pseudo_moves);
        if !pseudo_moves.contains(&normalized) {
            return Err("Nước đi không hợp lệ theo luật cờ vua.".to_string());
        }
        if !self.move_leaves_king_safe(piece.side, &normalized) {
            return Err("Nước đi này để Vua bị chiếu.".to_string());
        }

        let mover = piece.side;
        let is_en_passant = piece.kind == ChessPieceKind::Pawn
            && from.col != to.col
            && self.piece_at(to).is_none()
            && self.en_passant_target == Some(to);

        let captured_piece = if is_en_passant {
            let cap_pos = BoardPos {
                row: from.row,
                col: to.col,
            };
            let captured = self.piece_at(cap_pos);
            set_cell(
                &mut self.board,
                cap_pos.row as usize,
                cap_pos.col as usize,
                None,
            );
            captured
        } else {
            self.piece_at(to)
        };

        if let Some(captured) = captured_piece {
            match mover {
                PlayerSide::First => self.captured_by_first.push(captured),
                PlayerSide::Second => self.captured_by_second.push(captured),
            }
        }

        if piece.kind == ChessPieceKind::King {
            self.castling.revoke_side(mover);
        } else if piece.kind == ChessPieceKind::Rook {
            self.castling.revoke_at_corner(from);
        }
        if captured_piece.is_some() {
            self.castling.revoke_at_corner(to);
        }

        let placed_kind = effective_promotion.map_or(piece.kind, promotion_kind);
        set_cell(&mut self.board, from.row as usize, from.col as usize, None);
        set_cell(
            &mut self.board,
            to.row as usize,
            to.col as usize,
            Some(ChessPiece {
                side: mover,
                kind: placed_kind,
            }),
        );

        if piece.kind == ChessPieceKind::King && from.col.abs_diff(to.col) == 2 {
            apply_castling_rook(&mut self.board, from.row, to.col);
        }

        if piece.kind == ChessPieceKind::Pawn && from.row.abs_diff(to.row) == 2 {
            let mid_row = (from.row + to.row) / 2;
            self.en_passant_target = Some(BoardPos {
                row: mid_row,
                col: from.col,
            });
        } else {
            self.en_passant_target = None;
        }

        if piece.kind == ChessPieceKind::Pawn || captured_piece.is_some() {
            self.halfmove_clock = 0;
            self.position_counts.clear();
        } else {
            self.halfmove_clock = self.halfmove_clock.saturating_add(1);
        }

        self.last_move = Some((from, to));
        self.move_count = self.move_count.saturating_add(1);
        let opponent = mover.opposite();
        self.turn = opponent;
        let key = self.current_position_key();
        let count = self.position_counts.entry(key).or_insert(0);
        *count = count.saturating_add(1);
        self.outcome = self.evaluate_outcome(mover, opponent);
        Ok(())
    }

    fn current_position_key(&self) -> ChessPositionKey {
        ChessPositionKey {
            board: self.board,
            turn: self.turn,
            castling: self.castling,
            en_passant_file: self.legal_en_passant_file(),
        }
    }

    fn current_position_count(&self) -> u8 {
        let key = self.current_position_key();
        self.position_counts.get(&key).copied().unwrap_or(0)
    }

    fn legal_en_passant_file(&self) -> Option<u8> {
        let ep = self.en_passant_target?;
        let side = self.turn;
        let pawn_row = match side {
            PlayerSide::First => ep.row.checked_add(1)?,
            PlayerSide::Second => ep.row.checked_sub(1)?,
        };
        for col in [ep.col.checked_sub(1), ep.col.checked_add(1)]
            .into_iter()
            .flatten()
        {
            let from = BoardPos { row: pawn_row, col };
            if !in_bounds(from) {
                continue;
            }
            if !matches!(
                self.piece_at(from),
                Some(p) if p.side == side && p.kind == ChessPieceKind::Pawn
            ) {
                continue;
            }
            let mv = GameMove::Step {
                from,
                to: ep,
                promotion: None,
            };
            if self.move_leaves_king_safe(side, &mv) {
                return Some(ep.col);
            }
        }
        None
    }

    fn evaluate_outcome(&self, mover: PlayerSide, opponent: PlayerSide) -> GameOutcome {
        let in_check = self.is_in_check(opponent);
        let has_legal = self.has_any_legal_move(opponent);

        if !has_legal {
            if in_check {
                GameOutcome::Won {
                    winner: mover,
                    reason: WinReason::Checkmate,
                }
            } else {
                GameOutcome::Draw(DrawReason::Stalemate)
            }
        } else if self.current_position_count() >= 5 {
            GameOutcome::Draw(DrawReason::FivefoldRepetition)
        } else if self.halfmove_clock >= 150 {
            GameOutcome::Draw(DrawReason::SeventyFiveMoveRule)
        } else if self.is_insufficient_material() {
            GameOutcome::Draw(DrawReason::InsufficientMaterial)
        } else if in_check {
            GameOutcome::InCheck(opponent)
        } else {
            GameOutcome::Ongoing
        }
    }

    fn has_any_legal_move(&self, side: PlayerSide) -> bool {
        let mut candidates = Vec::new();
        for (row, rank) in self.board.iter().enumerate() {
            for (col, cell) in rank.iter().enumerate() {
                let Some(piece) = *cell else {
                    continue;
                };
                if piece.side != side {
                    continue;
                }
                let (Ok(r), Ok(c)) = (u8::try_from(row), u8::try_from(col)) else {
                    continue;
                };
                let from = BoardPos { row: r, col: c };
                candidates.clear();
                self.collect_pseudo_legal_moves(from, piece, &mut candidates);
                if candidates
                    .iter()
                    .any(|mv| self.move_leaves_king_safe(side, mv))
                {
                    return true;
                }
            }
        }
        false
    }

    fn move_leaves_king_safe(&self, side: PlayerSide, mv: &GameMove) -> bool {
        let GameMove::Step {
            from,
            to,
            promotion,
        } = *mv
        else {
            return false;
        };
        let Some(piece) = get_cell(&self.board, from.row as usize, from.col as usize) else {
            return false;
        };
        let mut next = self.board;

        let is_en_passant = piece.kind == ChessPieceKind::Pawn
            && from.col != to.col
            && get_cell(&next, to.row as usize, to.col as usize).is_none()
            && self.en_passant_target == Some(to);
        if is_en_passant {
            set_cell(&mut next, from.row as usize, to.col as usize, None);
        }

        let placed_kind = promotion.map_or(piece.kind, promotion_kind);
        set_cell(&mut next, from.row as usize, from.col as usize, None);
        set_cell(
            &mut next,
            to.row as usize,
            to.col as usize,
            Some(ChessPiece {
                side: piece.side,
                kind: placed_kind,
            }),
        );

        if piece.kind == ChessPieceKind::King && from.col.abs_diff(to.col) == 2 {
            apply_castling_rook(&mut next, from.row, to.col);
        }

        !is_board_in_check(&next, side)
    }

    fn collect_pseudo_legal_moves(
        &self,
        from: BoardPos,
        piece: ChessPiece,
        out: &mut Vec<GameMove>,
    ) {
        match piece.kind {
            ChessPieceKind::Pawn => self.collect_pawn_moves(from, piece.side, out),
            ChessPieceKind::Knight => {
                collect_step_moves(&self.board, from, piece.side, &KNIGHT_OFFSETS, out)
            }
            ChessPieceKind::Bishop => {
                collect_sliding_moves(&self.board, from, piece.side, &DIAGONAL_DIRS, out)
            }
            ChessPieceKind::Rook => {
                collect_sliding_moves(&self.board, from, piece.side, &ORTHOGONAL_DIRS, out)
            }
            ChessPieceKind::Queen => {
                collect_sliding_moves(&self.board, from, piece.side, &ALL_DIRS, out)
            }
            ChessPieceKind::King => {
                collect_step_moves(&self.board, from, piece.side, &ALL_DIRS, out);
                self.collect_castling_moves(from, piece.side, out);
            }
        }
    }

    fn collect_pawn_moves(&self, from: BoardPos, side: PlayerSide, out: &mut Vec<GameMove>) {
        let dir: i8 = match side {
            PlayerSide::First => -1,
            PlayerSide::Second => 1,
        };
        let start_row = match side {
            PlayerSide::First => 6,
            PlayerSide::Second => 1,
        };
        let promo_row = promotion_row(side);
        let Ok(from_r) = i8::try_from(from.row) else {
            return;
        };
        let Ok(from_c) = i8::try_from(from.col) else {
            return;
        };

        if let Some(one_step) =
            pos_from_i8(from_r + dir, from_c).filter(|p| is_empty(&self.board, p.row, p.col))
        {
            push_pawn_move(from, one_step, promo_row, out);

            if from.row == start_row {
                if let Some(two_step) = pos_from_i8(from_r + dir * 2, from_c)
                    .filter(|p| is_empty(&self.board, p.row, p.col))
                {
                    out.push(GameMove::Step {
                        from,
                        to: two_step,
                        promotion: None,
                    });
                }
            }
        }

        for dc in [-1_i8, 1_i8] {
            let Some(target) = pos_from_i8(from_r + dir, from_c + dc) else {
                continue;
            };
            let occupant = get_cell(&self.board, target.row as usize, target.col as usize);
            let is_enemy_capture = matches!(occupant, Some(p) if p.side != side);
            let is_en_passant = occupant.is_none() && self.en_passant_target == Some(target);
            if is_enemy_capture || is_en_passant {
                push_pawn_move(from, target, promo_row, out);
            }
        }
    }

    fn collect_castling_moves(&self, from: BoardPos, side: PlayerSide, out: &mut Vec<GameMove>) {
        let home = home_row(side);
        if from.row != home || from.col != 4 || is_board_in_check(&self.board, side) {
            return;
        }
        let enemy = side.opposite();

        if self.castling.kingside(side)
            && is_friendly_rook(&self.board, side, home, 7)
            && is_empty(&self.board, home, 5)
            && is_empty(&self.board, home, 6)
            && !is_square_attacked(&self.board, BoardPos { row: home, col: 5 }, enemy)
            && !is_square_attacked(&self.board, BoardPos { row: home, col: 6 }, enemy)
        {
            out.push(GameMove::Step {
                from,
                to: BoardPos { row: home, col: 6 },
                promotion: None,
            });
        }

        if self.castling.queenside(side)
            && is_friendly_rook(&self.board, side, home, 0)
            && is_empty(&self.board, home, 1)
            && is_empty(&self.board, home, 2)
            && is_empty(&self.board, home, 3)
            && !is_square_attacked(&self.board, BoardPos { row: home, col: 3 }, enemy)
            && !is_square_attacked(&self.board, BoardPos { row: home, col: 2 }, enemy)
        {
            out.push(GameMove::Step {
                from,
                to: BoardPos { row: home, col: 2 },
                promotion: None,
            });
        }
    }

    fn is_insufficient_material(&self) -> bool {
        let mut first_bishops: usize = 0;
        let mut second_bishops: usize = 0;
        let mut first_bishop_color: Option<usize> = None;
        let mut second_bishop_color: Option<usize> = None;
        let mut knights: usize = 0;

        for (row, rank) in self.board.iter().enumerate() {
            for (col, cell) in rank.iter().enumerate() {
                let Some(piece) = *cell else {
                    continue;
                };
                match piece.kind {
                    ChessPieceKind::Pawn | ChessPieceKind::Rook | ChessPieceKind::Queen => {
                        return false;
                    }
                    ChessPieceKind::King => {}
                    ChessPieceKind::Knight => {
                        knights += 1;
                    }
                    ChessPieceKind::Bishop => {
                        let color = (row + col) % 2;
                        match piece.side {
                            PlayerSide::First => {
                                first_bishops += 1;
                                first_bishop_color = Some(color);
                            }
                            PlayerSide::Second => {
                                second_bishops += 1;
                                second_bishop_color = Some(color);
                            }
                        }
                    }
                }
            }
        }

        let total_minors = first_bishops + second_bishops + knights;
        if total_minors <= 1 {
            return true;
        }
        knights == 0
            && first_bishops == 1
            && second_bishops == 1
            && first_bishop_color == second_bishop_color
    }
}

fn in_bounds(pos: BoardPos) -> bool {
    (pos.row as usize) < BOARD_SIZE && (pos.col as usize) < BOARD_SIZE
}

fn get_cell(board: &Board, row: usize, col: usize) -> Option<ChessPiece> {
    board
        .get(row)
        .and_then(|rank| rank.get(col))
        .copied()
        .flatten()
}

fn set_cell(board: &mut Board, row: usize, col: usize, piece: Option<ChessPiece>) {
    if let Some(cell) = board.get_mut(row).and_then(|rank| rank.get_mut(col)) {
        *cell = piece;
    }
}

fn is_empty(board: &Board, row: u8, col: u8) -> bool {
    get_cell(board, row as usize, col as usize).is_none()
}

fn is_friendly_rook(board: &Board, side: PlayerSide, row: u8, col: u8) -> bool {
    matches!(
        get_cell(board, row as usize, col as usize),
        Some(piece) if piece.side == side && piece.kind == ChessPieceKind::Rook
    )
}

fn pos_from_i8(row: i8, col: i8) -> Option<BoardPos> {
    let r = u8::try_from(row).ok()?;
    let c = u8::try_from(col).ok()?;
    let pos = BoardPos { row: r, col: c };
    in_bounds(pos).then_some(pos)
}

fn home_row(side: PlayerSide) -> u8 {
    match side {
        PlayerSide::First => 7,
        PlayerSide::Second => 0,
    }
}

fn promotion_row(side: PlayerSide) -> u8 {
    match side {
        PlayerSide::First => 0,
        PlayerSide::Second => 7,
    }
}

fn promotion_kind(piece: PromotionPiece) -> ChessPieceKind {
    match piece {
        PromotionPiece::Queen => ChessPieceKind::Queen,
        PromotionPiece::Rook => ChessPieceKind::Rook,
        PromotionPiece::Bishop => ChessPieceKind::Bishop,
        PromotionPiece::Knight => ChessPieceKind::Knight,
    }
}

fn push_pawn_move(from: BoardPos, to: BoardPos, promo_row: u8, out: &mut Vec<GameMove>) {
    if to.row == promo_row {
        for choice in PROMOTION_CHOICES {
            out.push(GameMove::Step {
                from,
                to,
                promotion: Some(choice),
            });
        }
    } else {
        out.push(GameMove::Step {
            from,
            to,
            promotion: None,
        });
    }
}

fn collect_step_moves(
    board: &Board,
    from: BoardPos,
    side: PlayerSide,
    offsets: &[(i8, i8)],
    out: &mut Vec<GameMove>,
) {
    let Ok(from_r) = i8::try_from(from.row) else {
        return;
    };
    let Ok(from_c) = i8::try_from(from.col) else {
        return;
    };
    for &(dr, dc) in offsets {
        let Some(to) = pos_from_i8(from_r + dr, from_c + dc) else {
            continue;
        };
        match get_cell(board, to.row as usize, to.col as usize) {
            Some(occupant) if occupant.side == side => {}
            _ => out.push(GameMove::Step {
                from,
                to,
                promotion: None,
            }),
        }
    }
}

fn collect_sliding_moves(
    board: &Board,
    from: BoardPos,
    side: PlayerSide,
    dirs: &[(i8, i8)],
    out: &mut Vec<GameMove>,
) {
    let Ok(from_r) = i8::try_from(from.row) else {
        return;
    };
    let Ok(from_c) = i8::try_from(from.col) else {
        return;
    };
    for &(dr, dc) in dirs {
        let mut r = from_r + dr;
        let mut c = from_c + dc;
        while let Some(to) = pos_from_i8(r, c) {
            match get_cell(board, to.row as usize, to.col as usize) {
                None => out.push(GameMove::Step {
                    from,
                    to,
                    promotion: None,
                }),
                Some(occupant) => {
                    if occupant.side != side {
                        out.push(GameMove::Step {
                            from,
                            to,
                            promotion: None,
                        });
                    }
                    break;
                }
            }
            r += dr;
            c += dc;
        }
    }
}

fn apply_castling_rook(board: &mut Board, row: u8, king_to_col: u8) {
    let (rook_from_col, rook_to_col) = match king_to_col {
        6 => (7_usize, 5_usize),
        2 => (0_usize, 3_usize),
        _ => return,
    };
    let rook = get_cell(board, row as usize, rook_from_col);
    set_cell(board, row as usize, rook_from_col, None);
    set_cell(board, row as usize, rook_to_col, rook);
}

fn find_king(board: &Board, side: PlayerSide) -> Option<BoardPos> {
    for (row, rank) in board.iter().enumerate() {
        for (col, cell) in rank.iter().enumerate() {
            if matches!(
                *cell,
                Some(piece) if piece.side == side && piece.kind == ChessPieceKind::King
            ) {
                let r = u8::try_from(row).ok()?;
                let c = u8::try_from(col).ok()?;
                return Some(BoardPos { row: r, col: c });
            }
        }
    }
    None
}

fn is_board_in_check(board: &Board, side: PlayerSide) -> bool {
    match find_king(board, side) {
        Some(king_pos) => is_square_attacked(board, king_pos, side.opposite()),
        None => false,
    }
}

fn is_square_attacked(board: &Board, target: BoardPos, by_side: PlayerSide) -> bool {
    let Ok(tr) = i8::try_from(target.row) else {
        return false;
    };
    let Ok(tc) = i8::try_from(target.col) else {
        return false;
    };

    let has_attacker = |pos: Option<BoardPos>, kind: ChessPieceKind| -> bool {
        matches!(
            pos.and_then(|p| get_cell(board, p.row as usize, p.col as usize)),
            Some(piece) if piece.side == by_side && piece.kind == kind
        )
    };

    let pawn_src_row = match by_side {
        PlayerSide::First => tr + 1,
        PlayerSide::Second => tr - 1,
    };
    for dc in [-1_i8, 1_i8] {
        if has_attacker(pos_from_i8(pawn_src_row, tc + dc), ChessPieceKind::Pawn) {
            return true;
        }
    }

    for &(dr, dc) in &KNIGHT_OFFSETS {
        if has_attacker(pos_from_i8(tr + dr, tc + dc), ChessPieceKind::Knight) {
            return true;
        }
    }

    for &(dr, dc) in &ALL_DIRS {
        if has_attacker(pos_from_i8(tr + dr, tc + dc), ChessPieceKind::King) {
            return true;
        }
    }

    if is_ray_attacked(
        board,
        (tr, tc),
        by_side,
        &ORTHOGONAL_DIRS,
        ChessPieceKind::Rook,
    ) {
        return true;
    }
    is_ray_attacked(
        board,
        (tr, tc),
        by_side,
        &DIAGONAL_DIRS,
        ChessPieceKind::Bishop,
    )
}

fn is_ray_attacked(
    board: &Board,
    target: (i8, i8),
    by_side: PlayerSide,
    dirs: &[(i8, i8)],
    slider_kind: ChessPieceKind,
) -> bool {
    let (tr, tc) = target;
    for &(dr, dc) in dirs {
        let mut r = tr + dr;
        let mut c = tc + dc;
        while let Some(pos) = pos_from_i8(r, c) {
            if let Some(piece) = get_cell(board, pos.row as usize, pos.col as usize) {
                if piece.side == by_side
                    && (piece.kind == slider_kind || piece.kind == ChessPieceKind::Queen)
                {
                    return true;
                }
                break;
            }
            r += dr;
            c += dc;
        }
    }
    false
}
