//! Standard Xiangqi (Chinese chess) rules engine.

use super::types::{BoardPos, GameMove, GameOutcome, PlayerSide, WinReason};

/// Number of ranks (rows) on a standard Xiangqi board.
pub const ROWS: usize = 10;
/// Number of files (columns) on a standard Xiangqi board.
pub const COLS: usize = 9;

const ROWS_ISIZE: isize = 10;
const COLS_ISIZE: isize = 9;
const BACK_RANK: [XiangqiPieceKind; COLS] = [
    XiangqiPieceKind::Chariot,
    XiangqiPieceKind::Horse,
    XiangqiPieceKind::Elephant,
    XiangqiPieceKind::Advisor,
    XiangqiPieceKind::General,
    XiangqiPieceKind::Advisor,
    XiangqiPieceKind::Elephant,
    XiangqiPieceKind::Horse,
    XiangqiPieceKind::Chariot,
];
const ORTHO_DIRS: [(isize, isize); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];
const DIAG_DIRS: [(isize, isize); 4] = [(-1, -1), (-1, 1), (1, -1), (1, 1)];
const ELEPHANT_STEPS: [(isize, isize); 4] = [(-2, -2), (-2, 2), (2, -2), (2, 2)];
const HORSE_STEPS: [(isize, isize); 8] = [
    (-2, -1),
    (-2, 1),
    (2, -1),
    (2, 1),
    (-1, -2),
    (-1, 2),
    (1, -2),
    (1, 2),
];

type Board = [[Option<XiangqiPiece>; COLS]; ROWS];

/// Kinds of pieces in standard Xiangqi.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum XiangqiPieceKind {
    /// General (king), confined to the palace.
    General,
    /// Advisor (guard), moves diagonally inside the palace.
    Advisor,
    /// Elephant (minister), moves two diagonals without crossing the river.
    Elephant,
    /// Horse (knight), moves in an L-shape and can be hobbled.
    Horse,
    /// Chariot (rook), slides orthogonally.
    Chariot,
    /// Cannon, slides orthogonally and jumps one screen to capture.
    Cannon,
    /// Soldier (pawn), advances forward and may move sideways after the river.
    Soldier,
}

/// A Xiangqi piece owned by one side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct XiangqiPiece {
    /// Player side controlling this piece.
    pub side: PlayerSide,
    /// Movement kind of this piece.
    pub kind: XiangqiPieceKind,
}

impl XiangqiPiece {
    /// Returns the Vietnamese display label for this piece.
    pub fn label_vi(self) -> &'static str {
        match self.kind {
            XiangqiPieceKind::General => "Tướng",
            XiangqiPieceKind::Advisor => "Sĩ",
            XiangqiPieceKind::Elephant => "Tượng",
            XiangqiPieceKind::Horse => "Mã",
            XiangqiPieceKind::Chariot => "Xe",
            XiangqiPieceKind::Cannon => "Pháo",
            XiangqiPieceKind::Soldier => "Tốt",
        }
    }
}

/// Full state machine for a standard 10x9 Xiangqi match.
#[derive(Debug, Clone)]
pub struct XiangqiGame {
    board: Board,
    turn: PlayerSide,
    outcome: GameOutcome,
    move_count: usize,
    captured_by_first: Vec<XiangqiPiece>,
    captured_by_second: Vec<XiangqiPiece>,
    last_move: Option<(BoardPos, BoardPos)>,
}

impl Default for XiangqiGame {
    fn default() -> Self {
        Self::new()
    }
}

impl XiangqiGame {
    /// Creates a new Xiangqi game with the standard 32-piece opening setup.
    /// Red (`PlayerSide::First`) occupies rows `5..=9` and moves first.
    pub fn new() -> Self {
        let mut board: Board = [[None; COLS]; ROWS];

        place_back_rank(&mut board, 0, PlayerSide::Second);
        place_piece(
            &mut board,
            2,
            1,
            PlayerSide::Second,
            XiangqiPieceKind::Cannon,
        );
        place_piece(
            &mut board,
            2,
            7,
            PlayerSide::Second,
            XiangqiPieceKind::Cannon,
        );
        for col in [0_usize, 2, 4, 6, 8] {
            place_piece(
                &mut board,
                3,
                col,
                PlayerSide::Second,
                XiangqiPieceKind::Soldier,
            );
        }

        for col in [0_usize, 2, 4, 6, 8] {
            place_piece(
                &mut board,
                6,
                col,
                PlayerSide::First,
                XiangqiPieceKind::Soldier,
            );
        }
        place_piece(
            &mut board,
            7,
            1,
            PlayerSide::First,
            XiangqiPieceKind::Cannon,
        );
        place_piece(
            &mut board,
            7,
            7,
            PlayerSide::First,
            XiangqiPieceKind::Cannon,
        );
        place_back_rank(&mut board, 9, PlayerSide::First);

        Self {
            board,
            turn: PlayerSide::First,
            outcome: GameOutcome::Ongoing,
            move_count: 0,
            captured_by_first: Vec::new(),
            captured_by_second: Vec::new(),
            last_move: None,
        }
    }

    /// Returns the piece at `pos`, or `None` if empty or out of bounds.
    pub fn piece_at(&self, pos: BoardPos) -> Option<XiangqiPiece> {
        get_cell(&self.board, pos)
    }

    /// Returns the side whose turn it currently is.
    pub fn turn(&self) -> PlayerSide {
        self.turn
    }

    /// Returns the current outcome of the game.
    pub fn outcome(&self) -> GameOutcome {
        self.outcome
    }

    /// Returns the number of plies played so far.
    pub fn move_count(&self) -> usize {
        self.move_count
    }

    /// Returns the list of enemy pieces captured by `side`.
    pub fn captured_by(&self, side: PlayerSide) -> &[XiangqiPiece] {
        match side {
            PlayerSide::First => &self.captured_by_first,
            PlayerSide::Second => &self.captured_by_second,
        }
    }

    /// Returns the origin and destination of the most recent move, if any.
    pub fn last_move(&self) -> Option<(BoardPos, BoardPos)> {
        self.last_move
    }

    /// Returns all legal destination squares from `from` for the side to move.
    /// Returns an empty vector if the game is finished or `from` does not hold
    /// a piece belonging to `self.turn()`.
    pub fn legal_moves_from(&self, from: BoardPos) -> Vec<BoardPos> {
        if self.outcome.is_finished() {
            return Vec::new();
        }
        let Some(piece) = get_cell(&self.board, from) else {
            return Vec::new();
        };
        if piece.side != self.turn {
            return Vec::new();
        }
        legal_targets_for_piece(&self.board, from, piece)
    }

    /// Returns `true` if `side`'s General is currently in check or facing the
    /// opposing General along an unobstructed file.
    pub fn is_in_check(&self, side: PlayerSide) -> bool {
        is_side_in_check(&self.board, side)
    }

    /// Validates and applies a move, updating turn order, captures, and outcome.
    pub fn apply_move(&mut self, mv: &GameMove) -> Result<(), String> {
        if self.outcome.is_finished() {
            return Err("Ván cờ tướng đã kết thúc.".to_string());
        }
        let (from, to, promotion) = match mv {
            GameMove::Step {
                from,
                to,
                promotion,
            } => (*from, *to, *promotion),
            GameMove::Place { .. } => {
                return Err("Cờ tướng chỉ hỗ trợ nước đi di chuyển quân.".to_string());
            }
        };
        if promotion.is_some() {
            return Err("Cờ tướng không hỗ trợ phong cấp quân cờ.".to_string());
        }
        if !pos_is_valid(from) || !pos_is_valid(to) {
            return Err("Tọa độ nước đi nằm ngoài bàn cờ tướng.".to_string());
        }
        let Some(piece) = get_cell(&self.board, from) else {
            return Err("Ô xuất phát không có quân cờ.".to_string());
        };
        if piece.side != self.turn {
            return Err("Chưa đến lượt đi của quân này.".to_string());
        }
        if from == to {
            return Err("Vị trí đến phải khác vị trí xuất phát.".to_string());
        }
        let target = get_cell(&self.board, to);
        if target.is_some_and(|p| p.side == piece.side) {
            return Err("Không thể ăn quân cùng phe.".to_string());
        }
        if !is_pseudo_legal_move(&self.board, from, to, piece) {
            return Err("Nước đi không hợp lệ theo luật cờ tướng.".to_string());
        }

        let next_board = simulate_move(&self.board, from, to, piece);
        if is_side_in_check(&next_board, piece.side) {
            if generals_face_each_other(&next_board)
                && !is_attacked_by_non_general(&next_board, piece.side)
            {
                return Err("Nước đi phạm luật lộ mặt tướng.".to_string());
            }
            return Err("Nước đi khiến tướng của bạn bị chiếu.".to_string());
        }

        self.board = next_board;
        if let Some(captured) = target {
            match piece.side {
                PlayerSide::First => self.captured_by_first.push(captured),
                PlayerSide::Second => self.captured_by_second.push(captured),
            }
        }
        self.move_count += 1;
        self.last_move = Some((from, to));

        let opponent = piece.side.opposite();
        self.turn = opponent;
        let in_check = is_side_in_check(&self.board, opponent);
        let has_reply = has_any_legal_move(&self.board, opponent);
        self.outcome = if !has_reply {
            let reason = if in_check {
                WinReason::Checkmate
            } else {
                WinReason::StalemateWin
            };
            GameOutcome::Won {
                winner: piece.side,
                reason,
            }
        } else if in_check {
            GameOutcome::InCheck(opponent)
        } else {
            GameOutcome::Ongoing
        };
        Ok(())
    }
}

fn place_back_rank(board: &mut Board, row: usize, side: PlayerSide) {
    for (col, kind) in BACK_RANK.iter().copied().enumerate() {
        place_piece(board, row, col, side, kind);
    }
}

fn place_piece(
    board: &mut Board,
    row: usize,
    col: usize,
    side: PlayerSide,
    kind: XiangqiPieceKind,
) {
    if let Some(slot) = board.get_mut(row).and_then(|r| r.get_mut(col)) {
        *slot = Some(XiangqiPiece { side, kind });
    }
}

fn pos_is_valid(pos: BoardPos) -> bool {
    usize::from(pos.row) < ROWS && usize::from(pos.col) < COLS
}

fn to_board_pos(row: isize, col: isize) -> Option<BoardPos> {
    if !(0..ROWS_ISIZE).contains(&row) || !(0..COLS_ISIZE).contains(&col) {
        return None;
    }
    let row_u8 = u8::try_from(row).ok()?;
    let col_u8 = u8::try_from(col).ok()?;
    Some(BoardPos {
        row: row_u8,
        col: col_u8,
    })
}

fn get_cell(board: &Board, pos: BoardPos) -> Option<XiangqiPiece> {
    board
        .get(usize::from(pos.row))
        .and_then(|r| r.get(usize::from(pos.col)))
        .copied()
        .flatten()
}

fn set_cell(board: &mut Board, pos: BoardPos, value: Option<XiangqiPiece>) {
    if let Some(slot) = board
        .get_mut(usize::from(pos.row))
        .and_then(|r| r.get_mut(usize::from(pos.col)))
    {
        *slot = value;
    }
}

fn simulate_move(board: &Board, from: BoardPos, to: BoardPos, piece: XiangqiPiece) -> Board {
    let mut next = *board;
    set_cell(&mut next, from, None);
    set_cell(&mut next, to, Some(piece));
    next
}

fn in_palace(side: PlayerSide, row: usize, col: usize) -> bool {
    if !(3..=5).contains(&col) {
        return false;
    }
    match side {
        PlayerSide::First => (7..=9).contains(&row),
        PlayerSide::Second => (0..=2).contains(&row),
    }
}

fn on_own_side(side: PlayerSide, row: usize) -> bool {
    match side {
        PlayerSide::First => (5..ROWS).contains(&row),
        PlayerSide::Second => row <= 4,
    }
}

fn soldier_forward_step(side: PlayerSide) -> isize {
    match side {
        PlayerSide::First => -1,
        PlayerSide::Second => 1,
    }
}

fn count_between(board: &Board, from: BoardPos, to: BoardPos) -> Option<usize> {
    let fr = isize::from(from.row);
    let fc = isize::from(from.col);
    let tr = isize::from(to.row);
    let tc = isize::from(to.col);
    let dr = tr - fr;
    let dc = tc - fc;
    if (dr == 0) == (dc == 0) {
        return None;
    }
    let step_r = dr.signum();
    let step_c = dc.signum();
    let mut r = fr + step_r;
    let mut c = fc + step_c;
    let mut count = 0_usize;
    while (r, c) != (tr, tc) {
        let pos = to_board_pos(r, c)?;
        if get_cell(board, pos).is_some() {
            count += 1;
        }
        r += step_r;
        c += step_c;
    }
    Some(count)
}

fn is_pseudo_legal_move(board: &Board, from: BoardPos, to: BoardPos, piece: XiangqiPiece) -> bool {
    if !pos_is_valid(from) || !pos_is_valid(to) || from == to {
        return false;
    }
    let target = get_cell(board, to);
    if target.is_some_and(|p| p.side == piece.side) {
        return false;
    }

    let fr = isize::from(from.row);
    let fc = isize::from(from.col);
    let tr = isize::from(to.row);
    let tc = isize::from(to.col);
    let dr = tr - fr;
    let dc = tc - fc;
    let adr = dr.abs();
    let adc = dc.abs();
    let from_row = usize::from(from.row);
    let to_row = usize::from(to.row);
    let to_col = usize::from(to.col);

    match piece.kind {
        XiangqiPieceKind::General => adr + adc == 1 && in_palace(piece.side, to_row, to_col),
        XiangqiPieceKind::Advisor => adr == 1 && adc == 1 && in_palace(piece.side, to_row, to_col),
        XiangqiPieceKind::Elephant => {
            if adr != 2 || adc != 2 || !on_own_side(piece.side, to_row) {
                return false;
            }
            let Some(eye) = to_board_pos(fr + dr / 2, fc + dc / 2) else {
                return false;
            };
            get_cell(board, eye).is_none()
        }
        XiangqiPieceKind::Horse => {
            let leg_pos = if adr == 2 && adc == 1 {
                to_board_pos(fr + dr.signum(), fc)
            } else if adr == 1 && adc == 2 {
                to_board_pos(fr, fc + dc.signum())
            } else {
                None
            };
            let Some(leg) = leg_pos else {
                return false;
            };
            get_cell(board, leg).is_none()
        }
        XiangqiPieceKind::Chariot => count_between(board, from, to) == Some(0),
        XiangqiPieceKind::Cannon => {
            let expected = if target.is_some() { 1 } else { 0 };
            count_between(board, from, to) == Some(expected)
        }
        XiangqiPieceKind::Soldier => {
            let fwd = soldier_forward_step(piece.side);
            if dr == fwd && dc == 0 {
                true
            } else {
                !on_own_side(piece.side, from_row) && dr == 0 && adc == 1
            }
        }
    }
}

fn find_general(board: &Board, side: PlayerSide) -> Option<BoardPos> {
    for (row_idx, row) in board.iter().enumerate() {
        for (col_idx, cell) in row.iter().enumerate() {
            let Some(piece) = cell else {
                continue;
            };
            if piece.side == side && piece.kind == XiangqiPieceKind::General {
                let row_u8 = u8::try_from(row_idx).ok()?;
                let col_u8 = u8::try_from(col_idx).ok()?;
                return Some(BoardPos {
                    row: row_u8,
                    col: col_u8,
                });
            }
        }
    }
    None
}

fn generals_face_each_other(board: &Board) -> bool {
    let (Some(first), Some(second)) = (
        find_general(board, PlayerSide::First),
        find_general(board, PlayerSide::Second),
    ) else {
        return false;
    };
    first.col == second.col && count_between(board, first, second) == Some(0)
}

fn is_attacked_by_non_general(board: &Board, side: PlayerSide) -> bool {
    let Some(general_pos) = find_general(board, side) else {
        return false;
    };
    let attacker_side = side.opposite();
    for (row_idx, row) in board.iter().enumerate() {
        let Ok(row_u8) = u8::try_from(row_idx) else {
            continue;
        };
        for (col_idx, cell) in row.iter().enumerate() {
            let Some(piece) = cell else {
                continue;
            };
            if piece.side != attacker_side || piece.kind == XiangqiPieceKind::General {
                continue;
            }
            let Ok(col_u8) = u8::try_from(col_idx) else {
                continue;
            };
            let pos = BoardPos {
                row: row_u8,
                col: col_u8,
            };
            if is_pseudo_legal_move(board, pos, general_pos, *piece) {
                return true;
            }
        }
    }
    false
}

fn is_side_in_check(board: &Board, side: PlayerSide) -> bool {
    generals_face_each_other(board) || is_attacked_by_non_general(board, side)
}

fn push_step_candidates(candidates: &mut Vec<BoardPos>, from: BoardPos, steps: &[(isize, isize)]) {
    let fr = isize::from(from.row);
    let fc = isize::from(from.col);
    for &(dr, dc) in steps {
        if let Some(pos) = to_board_pos(fr + dr, fc + dc) {
            candidates.push(pos);
        }
    }
}

fn push_orthogonal_ray_candidates(candidates: &mut Vec<BoardPos>, from: BoardPos) {
    let fr = isize::from(from.row);
    let fc = isize::from(from.col);
    for &(step_r, step_c) in &ORTHO_DIRS {
        let mut r = fr + step_r;
        let mut c = fc + step_c;
        while let Some(pos) = to_board_pos(r, c) {
            candidates.push(pos);
            r += step_r;
            c += step_c;
        }
    }
}

fn legal_targets_for_piece(board: &Board, from: BoardPos, piece: XiangqiPiece) -> Vec<BoardPos> {
    let mut candidates = Vec::new();
    match piece.kind {
        XiangqiPieceKind::General => push_step_candidates(&mut candidates, from, &ORTHO_DIRS),
        XiangqiPieceKind::Advisor => push_step_candidates(&mut candidates, from, &DIAG_DIRS),
        XiangqiPieceKind::Elephant => push_step_candidates(&mut candidates, from, &ELEPHANT_STEPS),
        XiangqiPieceKind::Horse => push_step_candidates(&mut candidates, from, &HORSE_STEPS),
        XiangqiPieceKind::Chariot | XiangqiPieceKind::Cannon => {
            push_orthogonal_ray_candidates(&mut candidates, from);
        }
        XiangqiPieceKind::Soldier => {
            let fwd = soldier_forward_step(piece.side);
            push_step_candidates(&mut candidates, from, &[(fwd, 0), (0, -1), (0, 1)]);
        }
    }

    let mut legal = Vec::new();
    for to in candidates {
        if !is_pseudo_legal_move(board, from, to, piece) {
            continue;
        }
        let next_board = simulate_move(board, from, to, piece);
        if !is_side_in_check(&next_board, piece.side) {
            legal.push(to);
        }
    }
    legal
}

fn has_any_legal_move(board: &Board, side: PlayerSide) -> bool {
    for (row_idx, row) in board.iter().enumerate() {
        let Ok(row_u8) = u8::try_from(row_idx) else {
            continue;
        };
        for (col_idx, cell) in row.iter().enumerate() {
            let Some(piece) = cell else {
                continue;
            };
            if piece.side != side {
                continue;
            }
            let Ok(col_u8) = u8::try_from(col_idx) else {
                continue;
            };
            let from = BoardPos {
                row: row_u8,
                col: col_u8,
            };
            if !legal_targets_for_piece(board, from, *piece).is_empty() {
                return true;
            }
        }
    }
    false
}
