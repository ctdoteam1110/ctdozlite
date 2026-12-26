//! Five-in-a-row (Caro) board game engine on a 15x15 grid.

use super::types::{BoardPos, DrawReason, GameMove, GameOutcome, PlayerSide, WinReason};

/// Number of rows and columns on a standard Caro board.
pub const BOARD_SIZE: usize = 15;

const WIN_LENGTH: usize = 5;
const AXES: [(i8, i8); 4] = [(0, 1), (1, 0), (1, 1), (1, -1)];

/// Stateful 15x15 Caro game supporting placement, win-line detection, and board-full draws.
#[derive(Debug, Clone)]
pub struct CaroGame {
    cells: [[Option<PlayerSide>; BOARD_SIZE]; BOARD_SIZE],
    turn: PlayerSide,
    outcome: GameOutcome,
    winning_line: Vec<BoardPos>,
    move_count: usize,
    last_move: Option<BoardPos>,
}

impl Default for CaroGame {
    fn default() -> Self {
        Self::new()
    }
}

impl CaroGame {
    /// Creates an empty Caro board with `PlayerSide::First` to move.
    pub fn new() -> Self {
        Self {
            cells: [[None; BOARD_SIZE]; BOARD_SIZE],
            turn: PlayerSide::First,
            outcome: GameOutcome::Ongoing,
            winning_line: Vec::new(),
            move_count: 0,
            last_move: None,
        }
    }

    /// Returns the stone occupying `pos`, or `None` if the cell is empty or out of bounds.
    pub fn cell(&self, pos: BoardPos) -> Option<PlayerSide> {
        self.cells
            .get(usize::from(pos.row))
            .and_then(|row| row.get(usize::from(pos.col)))
            .copied()
            .flatten()
    }

    /// Returns the player side scheduled to move next.
    pub fn turn(&self) -> PlayerSide {
        self.turn
    }

    /// Returns the current outcome of the game.
    pub fn outcome(&self) -> GameOutcome {
        self.outcome
    }

    /// Returns the ordered contiguous winning stones once a player reaches five in a row.
    pub fn winning_line(&self) -> &[BoardPos] {
        &self.winning_line
    }

    /// Returns the total number of stones placed on the board.
    pub fn move_count(&self) -> usize {
        self.move_count
    }

    /// Returns the position of the most recently placed stone, if any.
    pub fn last_move(&self) -> Option<BoardPos> {
        self.last_move
    }

    /// Validates and applies a placement move for the active player.
    pub fn apply_move(&mut self, mv: &GameMove) -> Result<(), String> {
        if self.outcome.is_finished() {
            return Err("Ván cờ Caro đã kết thúc.".to_string());
        }

        let pos = match mv {
            GameMove::Place { pos } => *pos,
            GameMove::Step { .. } => {
                return Err("Cờ Caro chỉ hỗ trợ nước đặt quân.".to_string());
            }
        };

        let Some(slot) = self
            .cells
            .get_mut(usize::from(pos.row))
            .and_then(|row| row.get_mut(usize::from(pos.col)))
        else {
            return Err(format!(
                "Vị trí ({}, {}) nằm ngoài bàn cờ Caro 15×15.",
                pos.row, pos.col
            ));
        };

        if slot.is_some() {
            return Err("Ô này đã có quân cờ.".to_string());
        }

        let mover = self.turn;
        *slot = Some(mover);
        self.move_count += 1;
        self.last_move = Some(pos);

        for (dr, dc) in AXES {
            let line = self.collect_axis_line(pos, dr, dc, mover);
            if line.len() >= WIN_LENGTH {
                self.winning_line = line;
                self.outcome = GameOutcome::Won {
                    winner: mover,
                    reason: WinReason::FiveInARow,
                };
                return Ok(());
            }
        }

        if self.move_count == BOARD_SIZE * BOARD_SIZE {
            self.outcome = GameOutcome::Draw(DrawReason::BoardFull);
            return Ok(());
        }

        self.turn = mover.opposite();
        Ok(())
    }

    fn extend_direction(
        &self,
        origin: BoardPos,
        dr: i8,
        dc: i8,
        side: PlayerSide,
    ) -> Vec<BoardPos> {
        let mut stones = Vec::new();
        let mut current = origin;
        while let Some(next) = step_pos(current, dr, dc) {
            if self.cell(next) == Some(side) {
                stones.push(next);
                current = next;
            } else {
                break;
            }
        }
        stones
    }

    fn collect_axis_line(
        &self,
        origin: BoardPos,
        dr: i8,
        dc: i8,
        side: PlayerSide,
    ) -> Vec<BoardPos> {
        let mut line = self.extend_direction(origin, -dr, -dc, side);
        line.reverse();
        line.push(origin);
        line.extend(self.extend_direction(origin, dr, dc, side));
        line
    }
}

fn step_pos(pos: BoardPos, dr: i8, dc: i8) -> Option<BoardPos> {
    let row = i16::from(pos.row).checked_add(i16::from(dr))?;
    let col = i16::from(pos.col).checked_add(i16::from(dc))?;
    let row_u8 = u8::try_from(row).ok()?;
    let col_u8 = u8::try_from(col).ok()?;
    if usize::from(row_u8) >= BOARD_SIZE || usize::from(col_u8) >= BOARD_SIZE {
        return None;
    }
    Some(BoardPos {
        row: row_u8,
        col: col_u8,
    })
}
