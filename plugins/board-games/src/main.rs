//! Zero-bloat Tier-2 JSON-RPC 2.0 sidecar plugin for ctdozlite:
//! Caro (15x15), Chess (8x8), and Xiangqi (9x10) rendered natively via `UiNode::Grid`.

use serde_json::{json, Value};
use std::io::{self, BufRead, Write};

#[derive(Clone, Copy, PartialEq, Eq)]
enum GameKind {
    Caro,
    Chess,
    Xiangqi,
}

#[derive(Clone)]
struct CaroState {
    board: [u8; 225],
    turn: u8,
    winner: u8,
    history: Vec<usize>,
    last_move_text: String,
}

impl CaroState {
    fn new() -> Self {
        Self {
            board: [0; 225],
            turn: 1,
            winner: 0,
            history: Vec::new(),
            last_move_text: String::new(),
        }
    }

    fn play(&mut self, r: usize, c: usize) -> Option<String> {
        if self.winner != 0 || r >= 15 || c >= 15 {
            return None;
        }
        let idx = r * 15 + c;
        if self.board[idx] != 0 {
            return None;
        }
        let piece = self.turn;
        self.board[idx] = piece;
        self.history.push(idx);
        let col_ch = (b'A' + c as u8) as char;
        let mark = if piece == 1 { "X" } else { "O" };
        self.last_move_text = format!("[Caro] {mark} đi {col_ch}{}", r + 1);
        if self.check_win(r, c, piece) {
            self.winner = piece;
            return Some(format!("Người chơi {mark} thắng ván Caro!"));
        }
        self.turn = if piece == 1 { 2 } else { 1 };
        None
    }

    fn undo(&mut self) -> bool {
        if let Some(idx) = self.history.pop() {
            let piece = self.board[idx];
            self.board[idx] = 0;
            self.winner = 0;
            self.turn = if piece == 2 { 2 } else { 1 };
            self.last_move_text.clear();
            true
        } else {
            false
        }
    }

    fn check_win(&self, r: usize, c: usize, p: u8) -> bool {
        const DIRS: [(isize, isize); 4] = [(0, 1), (1, 0), (1, 1), (1, -1)];
        for (dr, dc) in DIRS {
            let mut cnt = 1usize;
            for sign in [-1isize, 1isize] {
                let mut nr = r as isize + dr * sign;
                let mut nc = c as isize + dc * sign;
                while (0..15).contains(&nr) && (0..15).contains(&nc) {
                    if self.board[nr as usize * 15 + nc as usize] == p {
                        cnt += 1;
                        nr += dr * sign;
                        nc += dc * sign;
                    } else {
                        break;
                    }
                }
            }
            if cnt >= 5 {
                return true;
            }
        }
        false
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    First,
    Second,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ChessPieceKind {
    King,
    Queen,
    Rook,
    Bishop,
    Knight,
    Pawn,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct ChessPiece {
    side: Side,
    kind: ChessPieceKind,
}

impl ChessPiece {
    fn glyph(self) -> &'static str {
        match self.kind {
            ChessPieceKind::King => "K",
            ChessPieceKind::Queen => "Q",
            ChessPieceKind::Rook => "R",
            ChessPieceKind::Bishop => "B",
            ChessPieceKind::Knight => "N",
            ChessPieceKind::Pawn => "P",
        }
    }
}

#[derive(Clone)]
struct ChessState {
    board: [Option<ChessPiece>; 64],
    turn: Side,
    selected: Option<usize>,
    last_from: Option<usize>,
    last_to: Option<usize>,
    winner: Option<Side>,
    history: Vec<(usize, usize, Option<ChessPiece>, Option<ChessPiece>)>,
    last_move_text: String,
}

impl ChessState {
    fn new() -> Self {
        let mut board = [None; 64];
        let back = [
            ChessPieceKind::Rook,
            ChessPieceKind::Knight,
            ChessPieceKind::Bishop,
            ChessPieceKind::Queen,
            ChessPieceKind::King,
            ChessPieceKind::Bishop,
            ChessPieceKind::Knight,
            ChessPieceKind::Rook,
        ];
        for c in 0..8 {
            board[c] = Some(ChessPiece {
                side: Side::Second,
                kind: back[c],
            });
            board[8 + c] = Some(ChessPiece {
                side: Side::Second,
                kind: ChessPieceKind::Pawn,
            });
            board[48 + c] = Some(ChessPiece {
                side: Side::First,
                kind: ChessPieceKind::Pawn,
            });
            board[56 + c] = Some(ChessPiece {
                side: Side::First,
                kind: back[c],
            });
        }
        Self {
            board,
            turn: Side::First,
            selected: None,
            last_from: None,
            last_to: None,
            winner: None,
            history: Vec::new(),
            last_move_text: String::new(),
        }
    }

    fn path_clear(&self, fr: isize, fc: isize, tr: isize, tc: isize) -> bool {
        let dr = (tr - fr).signum();
        let dc = (tc - fc).signum();
        let mut r = fr + dr;
        let mut c = fc + dc;
        while r != tr || c != tc {
            if self.board[(r as usize) * 8 + (c as usize)].is_some() {
                return false;
            }
            r += dr;
            c += dc;
        }
        true
    }

    fn can_move(&self, from: usize, to: usize) -> bool {
        let Some(p) = self.board[from] else {
            return false;
        };
        if p.side != self.turn || from == to {
            return false;
        }
        if self.board[to].is_some_and(|dst| dst.side == p.side) {
            return false;
        }
        let (fr, fc) = ((from / 8) as isize, (from % 8) as isize);
        let (tr, tc) = ((to / 8) as isize, (to % 8) as isize);
        let dr = tr - fr;
        let dc = tc - fc;
        let adr = dr.abs();
        let adc = dc.abs();
        match p.kind {
            ChessPieceKind::King => adr <= 1 && adc <= 1,
            ChessPieceKind::Queen => {
                (adr == adc || dr == 0 || dc == 0) && self.path_clear(fr, fc, tr, tc)
            }
            ChessPieceKind::Rook => (dr == 0 || dc == 0) && self.path_clear(fr, fc, tr, tc),
            ChessPieceKind::Bishop => adr == adc && self.path_clear(fr, fc, tr, tc),
            ChessPieceKind::Knight => (adr == 2 && adc == 1) || (adr == 1 && adc == 2),
            ChessPieceKind::Pawn => {
                let dir = if p.side == Side::First { -1 } else { 1 };
                let start_row = if p.side == Side::First { 6 } else { 1 };
                if dc == 0 && self.board[to].is_none() {
                    dr == dir || (fr == start_row && dr == dir * 2 && self.path_clear(fr, fc, tr, tc))
                } else {
                    adc == 1 && dr == dir && self.board[to].is_some()
                }
            }
        }
    }

    fn click(&mut self, r: usize, c: usize) -> Option<String> {
        if self.winner.is_some() || r >= 8 || c >= 8 {
            return None;
        }
        let idx = r * 8 + c;
        if let Some(sel) = self.selected {
            if sel == idx {
                self.selected = None;
                return None;
            }
            if self.board[idx].is_some_and(|p| p.side == self.turn) {
                self.selected = Some(idx);
                return None;
            }
            if !self.can_move(sel, idx) {
                return Some("Nước đi không hợp lệ.".to_string());
            }
            let mut moved = self.board[sel];
            let captured = self.board[idx];
            if let Some(ref mut p) = moved {
                if p.kind == ChessPieceKind::Pawn && (r == 0 || r == 7) {
                    p.kind = ChessPieceKind::Queen;
                }
            }
            self.history.push((sel, idx, self.board[sel], captured));
            self.board[idx] = moved;
            self.board[sel] = None;
            self.selected = None;
            self.last_from = Some(sel);
            self.last_to = Some(idx);
            let sq = |i: usize| format!("{}{}", (b'a' + (i % 8) as u8) as char, 8 - (i / 8));
            let side_lbl = if self.turn == Side::First { "Trắng" } else { "Đen" };
            self.last_move_text = format!("[Cờ Vua] {side_lbl}: {}→{}", sq(sel), sq(idx));
            if captured.is_some_and(|cap| cap.kind == ChessPieceKind::King) {
                self.winner = Some(self.turn);
                return Some(format!("Bên {side_lbl} thắng ván Cờ Vua!"));
            }
            self.turn = if self.turn == Side::First {
                Side::Second
            } else {
                Side::First
            };
            None
        } else if self.board[idx].is_some_and(|p| p.side == self.turn) {
            self.selected = Some(idx);
            None
        } else {
            None
        }
    }

    fn undo(&mut self) -> bool {
        if let Some((from, to, orig, cap)) = self.history.pop() {
            self.board[from] = orig;
            self.board[to] = cap;
            self.selected = None;
            self.winner = None;
            self.last_from = None;
            self.last_to = None;
            self.turn = if self.turn == Side::First {
                Side::Second
            } else {
                Side::First
            };
            self.last_move_text.clear();
            true
        } else {
            false
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum XiangqiKind {
    General,
    Advisor,
    Elephant,
    Horse,
    Chariot,
    Cannon,
    Soldier,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct XiangqiPiece {
    side: Side,
    kind: XiangqiKind,
}

impl XiangqiPiece {
    fn glyph(self) -> &'static str {
        match (self.side, self.kind) {
            (Side::First, XiangqiKind::General) => "帥",
            (Side::First, XiangqiKind::Advisor) => "仕",
            (Side::First, XiangqiKind::Elephant) => "相",
            (Side::First, XiangqiKind::Horse) => "傌",
            (Side::First, XiangqiKind::Chariot) => "俥",
            (Side::First, XiangqiKind::Cannon) => "炮",
            (Side::First, XiangqiKind::Soldier) => "兵",
            (Side::Second, XiangqiKind::General) => "將",
            (Side::Second, XiangqiKind::Advisor) => "士",
            (Side::Second, XiangqiKind::Elephant) => "象",
            (Side::Second, XiangqiKind::Horse) => "馬",
            (Side::Second, XiangqiKind::Chariot) => "車",
            (Side::Second, XiangqiKind::Cannon) => "砲",
            (Side::Second, XiangqiKind::Soldier) => "卒",
        }
    }
}

#[derive(Clone)]
struct XiangqiState {
    board: [Option<XiangqiPiece>; 90],
    turn: Side,
    selected: Option<usize>,
    last_from: Option<usize>,
    last_to: Option<usize>,
    winner: Option<Side>,
    history: Vec<(usize, usize, Option<XiangqiPiece>, Option<XiangqiPiece>)>,
    last_move_text: String,
}

impl XiangqiState {
    fn new() -> Self {
        let mut board = [None; 90];
        let back = [
            XiangqiKind::Chariot,
            XiangqiKind::Horse,
            XiangqiKind::Elephant,
            XiangqiKind::Advisor,
            XiangqiKind::General,
            XiangqiKind::Advisor,
            XiangqiKind::Elephant,
            XiangqiKind::Horse,
            XiangqiKind::Chariot,
        ];
        for c in 0..9 {
            board[c] = Some(XiangqiPiece {
                side: Side::Second,
                kind: back[c],
            });
            board[9 * 9 + c] = Some(XiangqiPiece {
                side: Side::First,
                kind: back[c],
            });
        }
        for c in [1usize, 7] {
            board[2 * 9 + c] = Some(XiangqiPiece {
                side: Side::Second,
                kind: XiangqiKind::Cannon,
            });
            board[7 * 9 + c] = Some(XiangqiPiece {
                side: Side::First,
                kind: XiangqiKind::Cannon,
            });
        }
        for c in [0usize, 2, 4, 6, 8] {
            board[3 * 9 + c] = Some(XiangqiPiece {
                side: Side::Second,
                kind: XiangqiKind::Soldier,
            });
            board[6 * 9 + c] = Some(XiangqiPiece {
                side: Side::First,
                kind: XiangqiKind::Soldier,
            });
        }
        Self {
            board,
            turn: Side::First,
            selected: None,
            last_from: None,
            last_to: None,
            winner: None,
            history: Vec::new(),
            last_move_text: String::new(),
        }
    }

    fn count_between(&self, fr: isize, fc: isize, tr: isize, tc: isize) -> usize {
        let dr = (tr - fr).signum();
        let dc = (tc - fc).signum();
        let mut r = fr + dr;
        let mut c = fc + dc;
        let mut cnt = 0;
        while r != tr || c != tc {
            if self.board[(r as usize) * 9 + (c as usize)].is_some() {
                cnt += 1;
            }
            r += dr;
            c += dc;
        }
        cnt
    }

    fn can_move(&self, from: usize, to: usize) -> bool {
        let Some(p) = self.board[from] else {
            return false;
        };
        if p.side != self.turn || from == to {
            return false;
        }
        if self.board[to].is_some_and(|dst| dst.side == p.side) {
            return false;
        }
        let (fr, fc) = ((from / 9) as isize, (from % 9) as isize);
        let (tr, tc) = ((to / 9) as isize, (to % 9) as isize);
        let dr = tr - fr;
        let dc = tc - fc;
        let adr = dr.abs();
        let adc = dc.abs();
        let in_palace = |side: Side, r: isize, c: isize| -> bool {
            (3..=5).contains(&c)
                && match side {
                    Side::First => (7..=9).contains(&r),
                    Side::Second => (0..=2).contains(&r),
                }
        };
        match p.kind {
            XiangqiKind::General => in_palace(p.side, tr, tc) && (adr + adc == 1),
            XiangqiKind::Advisor => in_palace(p.side, tr, tc) && adr == 1 && adc == 1,
            XiangqiKind::Elephant => {
                let own_half = match p.side {
                    Side::First => tr >= 5,
                    Side::Second => tr <= 4,
                };
                if !own_half || adr != 2 || adc != 2 {
                    return false;
                }
                let eye = ((fr + tr) / 2) as usize * 9 + ((fc + tc) / 2) as usize;
                self.board[eye].is_none()
            }
            XiangqiKind::Horse => {
                if !((adr == 2 && adc == 1) || (adr == 1 && adc == 2)) {
                    return false;
                }
                let leg_r = if adr == 2 { fr + dr.signum() } else { fr };
                let leg_c = if adc == 2 { fc + dc.signum() } else { fc };
                self.board[(leg_r as usize) * 9 + (leg_c as usize)].is_none()
            }
            XiangqiKind::Chariot => {
                (dr == 0 || dc == 0) && self.count_between(fr, fc, tr, tc) == 0
            }
            XiangqiKind::Cannon => {
                if dr != 0 && dc != 0 {
                    return false;
                }
                let mid = self.count_between(fr, fc, tr, tc);
                if self.board[to].is_some() {
                    mid == 1
                } else {
                    mid == 0
                }
            }
            XiangqiKind::Soldier => {
                let forward = if p.side == Side::First { -1 } else { 1 };
                let crossed = match p.side {
                    Side::First => fr <= 4,
                    Side::Second => fr >= 5,
                };
                if dr == forward && dc == 0 {
                    true
                } else {
                    crossed && dr == 0 && adc == 1
                }
            }
        }
    }

    fn click(&mut self, r: usize, c: usize) -> Option<String> {
        if self.winner.is_some() || r >= 10 || c >= 9 {
            return None;
        }
        let idx = r * 9 + c;
        if let Some(sel) = self.selected {
            if sel == idx {
                self.selected = None;
                return None;
            }
            if self.board[idx].is_some_and(|p| p.side == self.turn) {
                self.selected = Some(idx);
                return None;
            }
            if !self.can_move(sel, idx) {
                return Some("Nước đi Cờ Tướng không hợp lệ.".to_string());
            }
            let moved = self.board[sel];
            let captured = self.board[idx];
            self.history.push((sel, idx, moved, captured));
            self.board[idx] = moved;
            self.board[sel] = None;
            self.selected = None;
            self.last_from = Some(sel);
            self.last_to = Some(idx);
            let side_lbl = if self.turn == Side::First { "Đỏ" } else { "Đen" };
            let glyph = moved.map(XiangqiPiece::glyph).unwrap_or("");
            self.last_move_text = format!(
                "[Cờ Tướng] {side_lbl} {glyph}: ({},{})→({},{})",
                (sel % 9) + 1,
                (sel / 9) + 1,
                c + 1,
                r + 1
            );
            if captured.is_some_and(|cap| cap.kind == XiangqiKind::General) {
                self.winner = Some(self.turn);
                return Some(format!("Bên {side_lbl} thắng ván Cờ Tướng!"));
            }
            self.turn = if self.turn == Side::First {
                Side::Second
            } else {
                Side::First
            };
            None
        } else if self.board[idx].is_some_and(|p| p.side == self.turn) {
            self.selected = Some(idx);
            None
        } else {
            None
        }
    }

    fn undo(&mut self) -> bool {
        if let Some((from, to, orig, cap)) = self.history.pop() {
            self.board[from] = orig;
            self.board[to] = cap;
            self.selected = None;
            self.winner = None;
            self.last_from = None;
            self.last_to = None;
            self.turn = if self.turn == Side::First {
                Side::Second
            } else {
                Side::First
            };
            self.last_move_text.clear();
            true
        } else {
            false
        }
    }
}

struct AppState {
    game: GameKind,
    caro: CaroState,
    chess: ChessState,
    xiangqi: XiangqiState,
}

impl AppState {
    fn new() -> Self {
        Self {
            game: GameKind::Caro,
            caro: CaroState::new(),
            chess: ChessState::new(),
            xiangqi: XiangqiState::new(),
        }
    }

    fn last_move_draft(&self) -> Option<String> {
        let s = match self.game {
            GameKind::Caro => &self.caro.last_move_text,
            GameKind::Chess => &self.chess.last_move_text,
            GameKind::Xiangqi => &self.xiangqi.last_move_text,
        };
        if s.is_empty() {
            None
        } else {
            Some(s.clone())
        }
    }

    fn render_tree(&self) -> Value {
        let (title, status_banner, banner_tone, grid_node) = match self.game {
            GameKind::Caro => {
                let last_idx = self.caro.history.last().copied();
                let cells: Vec<Value> = (0..225)
                    .map(|idx| {
                        let r = idx / 15;
                        let c = idx % 15;
                        let (label, tone) = match self.caro.board[idx] {
                            1 => ("X", "blue"),
                            2 => ("O", "red"),
                            _ => ("", ""),
                        };
                        json!({
                            "label": label,
                            "tone": tone,
                            "selected": false,
                            "highlighted": last_idx == Some(idx),
                            "action_id": format!("cell:{r}:{c}")
                        })
                    })
                    .collect();
                let (banner, tone) = if self.caro.winner == 1 {
                    ("Người chơi X đã thắng (5 quân liên tiếp)!".to_string(), "success")
                } else if self.caro.winner == 2 {
                    ("Người chơi O đã thắng (5 quân liên tiếp)!".to_string(), "success")
                } else {
                    let who = if self.caro.turn == 1 { "X (Xanh)" } else { "O (Đỏ)" };
                    (
                        format!("Lượt hiện tại: {who} · Đã đi {} nước", self.caro.history.len()),
                        "info",
                    )
                };
                (
                    "Caro 15×15",
                    banner,
                    tone,
                    json!({
                        "type": "grid",
                        "cols": 15,
                        "rows": 15,
                        "cell_size": 30,
                        "style": "caro",
                        "cells": cells
                    }),
                )
            }
            GameKind::Chess => {
                let cells: Vec<Value> = (0..64)
                    .map(|idx| {
                        let r = idx / 8;
                        let c = idx % 8;
                        let (label, tone) = match self.chess.board[idx] {
                            Some(p) => (
                                p.glyph(),
                                if p.side == Side::First { "white" } else { "black" },
                            ),
                            None => ("", ""),
                        };
                        json!({
                            "label": label,
                            "tone": tone,
                            "selected": self.chess.selected == Some(idx),
                            "highlighted": self.chess.last_from == Some(idx) || self.chess.last_to == Some(idx),
                            "action_id": format!("cell:{r}:{c}")
                        })
                    })
                    .collect();
                let (banner, tone) = match self.chess.winner {
                    Some(Side::First) => ("Bên Trắng thắng ván Cờ Vua!".to_string(), "success"),
                    Some(Side::Second) => ("Bên Đen thắng ván Cờ Vua!".to_string(), "success"),
                    None => {
                        let who = if self.chess.turn == Side::First {
                            "Trắng"
                        } else {
                            "Đen"
                        };
                        (
                            format!("Lượt hiện tại: {who} · Đã đi {} nước", self.chess.history.len()),
                            "info",
                        )
                    }
                };
                (
                    "Cờ Vua 8×8",
                    banner,
                    tone,
                    json!({
                        "type": "grid",
                        "cols": 8,
                        "rows": 8,
                        "cell_size": 48,
                        "style": "chess",
                        "cells": cells
                    }),
                )
            }
            GameKind::Xiangqi => {
                let cells: Vec<Value> = (0..90)
                    .map(|idx| {
                        let r = idx / 9;
                        let c = idx % 9;
                        let (label, tone) = match self.xiangqi.board[idx] {
                            Some(p) => (
                                p.glyph(),
                                if p.side == Side::First { "red" } else { "black" },
                            ),
                            None => ("", ""),
                        };
                        json!({
                            "label": label,
                            "tone": tone,
                            "selected": self.xiangqi.selected == Some(idx),
                            "highlighted": self.xiangqi.last_from == Some(idx) || self.xiangqi.last_to == Some(idx),
                            "action_id": format!("cell:{r}:{c}")
                        })
                    })
                    .collect();
                let (banner, tone) = match self.xiangqi.winner {
                    Some(Side::First) => ("Bên Đỏ thắng ván Cờ Tướng!".to_string(), "success"),
                    Some(Side::Second) => ("Bên Đen thắng ván Cờ Tướng!".to_string(), "success"),
                    None => {
                        let who = if self.xiangqi.turn == Side::First {
                            "Đỏ (帥)"
                        } else {
                            "Đen (將)"
                        };
                        (
                            format!(
                                "Lượt hiện tại: {who} · Đã đi {} nước",
                                self.xiangqi.history.len()
                            ),
                            "info",
                        )
                    }
                };
                (
                    "Cờ Tướng 9×10",
                    banner,
                    tone,
                    json!({
                        "type": "grid",
                        "cols": 9,
                        "rows": 10,
                        "cell_size": 42,
                        "style": "xiangqi",
                        "cells": cells
                    }),
                )
            }
        };

        let mut toolbar = vec![
            json!({
                "type": "button",
                "label": "Caro 15×15",
                "variant": if self.game == GameKind::Caro { "primary" } else { "default" },
                "action_id": "mode:caro"
            }),
            json!({
                "type": "button",
                "label": "Cờ Vua",
                "variant": if self.game == GameKind::Chess { "primary" } else { "default" },
                "action_id": "mode:chess"
            }),
            json!({
                "type": "button",
                "label": "Cờ Tướng",
                "variant": if self.game == GameKind::Xiangqi { "primary" } else { "default" },
                "action_id": "mode:xiangqi"
            }),
            json!({
                "type": "button",
                "label": "Đi lại",
                "variant": "default",
                "action_id": "game:undo"
            }),
            json!({
                "type": "button",
                "label": "Ván mới",
                "variant": "danger",
                "action_id": "game:reset"
            }),
        ];
        if self.last_move_draft().is_some() {
            toolbar.push(json!({
                "type": "button",
                "label": "Gửi nước đi vào chat",
                "variant": "primary",
                "action_id": "game:share_move"
            }));
        }

        json!({
            "type": "scroll",
            "id": "board_games_sidecar_scroll",
            "children": [
                {
                    "type": "column",
                    "children": [
                        {
                            "type": "row",
                            "children": [
                                { "type": "heading", "text": format!("Cờ Bàn Tier-2 · {title}") },
                                { "type": "badge", "text": "Sidecar · +0 KB core" }
                            ]
                        },
                        {
                            "type": "row",
                            "children": toolbar
                        },
                        {
                            "type": "banner",
                            "text": status_banner,
                            "tone": banner_tone
                        },
                        grid_node,
                        {
                            "type": "muted",
                            "text": "Bấm trực tiếp vào ô trên bàn cờ để đánh/chọn quân. Có thể dùng lệnh /caro, /covua, /cotuong từ ô chat."
                        }
                    ]
                }
            ]
        })
    }

    fn handle_action(&mut self, action_id: &str) -> (Option<String>, Option<String>) {
        match action_id {
            "mode:caro" => {
                self.game = GameKind::Caro;
                (None, None)
            }
            "mode:chess" => {
                self.game = GameKind::Chess;
                (None, None)
            }
            "mode:xiangqi" => {
                self.game = GameKind::Xiangqi;
                (None, None)
            }
            "game:reset" => {
                match self.game {
                    GameKind::Caro => self.caro = CaroState::new(),
                    GameKind::Chess => self.chess = ChessState::new(),
                    GameKind::Xiangqi => self.xiangqi = XiangqiState::new(),
                }
                (Some("Đã tạo ván mới!".to_string()), None)
            }
            "game:undo" => {
                let ok = match self.game {
                    GameKind::Caro => self.caro.undo(),
                    GameKind::Chess => self.chess.undo(),
                    GameKind::Xiangqi => self.xiangqi.undo(),
                };
                if ok {
                    (None, None)
                } else {
                    (Some("Chưa có nước đi nào để hoàn tác.".to_string()), None)
                }
            }
            "game:share_move" => {
                if let Some(draft) = self.last_move_draft() {
                    (
                        Some("Đã điền nước đi vào ô soạn thảo chat!".to_string()),
                        Some(draft),
                    )
                } else {
                    (Some("Hãy đi ít nhất 1 nước trước.".to_string()), None)
                }
            }
            other => {
                if let Some(rest) = other.strip_prefix("cell:") {
                    let mut parts = rest.split(':');
                    if let (Some(rs), Some(cs)) = (parts.next(), parts.next()) {
                        if let (Ok(r), Ok(c)) = (rs.parse::<usize>(), cs.parse::<usize>()) {
                            let toast = match self.game {
                                GameKind::Caro => self.caro.play(r, c),
                                GameKind::Chess => self.chess.click(r, c),
                                GameKind::Xiangqi => self.xiangqi.click(r, c),
                            };
                            return (toast, None);
                        }
                    }
                }
                (None, None)
            }
        }
    }
}

fn main() {
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    let mut state = AppState::new();

    for line in stdin.lock().lines() {
        let Ok(raw) = line else {
            break;
        };
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(req) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };
        let id = req.get("id").cloned();
        let method = req.get("method").and_then(Value::as_str).unwrap_or("");
        let params = req.get("params").cloned().unwrap_or(Value::Null);

        let reply: Option<Value> = match method {
            "init" => id.map(|req_id| {
                json!({
                    "jsonrpc": "2.0",
                    "id": req_id,
                    "result": {
                        "ready": true,
                        "ok": true,
                        "name": "ctdozlite-board-games",
                        "version": env!("CARGO_PKG_VERSION")
                    }
                })
            }),
            "ui.render" => id.map(|req_id| {
                json!({
                    "jsonrpc": "2.0",
                    "id": req_id,
                    "result": {
                        "tab_id": "main",
                        "tree": state.render_tree()
                    }
                })
            }),
            "ui.event" | "ui.action" => {
                let action_id = params
                    .get("action_id")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let (toast, draft) = state.handle_action(action_id);
                id.map(|req_id| {
                    let mut res = json!({
                        "tab_id": "main",
                        "tree": state.render_tree()
                    });
                    if let Some(t) = toast {
                        res["toast"] = json!(t);
                    }
                    if let Some(d) = draft {
                        res["draft"] = json!(d);
                    }
                    json!({
                        "jsonrpc": "2.0",
                        "id": req_id,
                        "result": res
                    })
                })
            }
            "command.invoke" | "slash.invoke" => {
                let cmd = params
                    .get("command")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim_start_matches('/');
                match cmd {
                    "caro" => state.game = GameKind::Caro,
                    "covua" => state.game = GameKind::Chess,
                    "cotuong" => state.game = GameKind::Xiangqi,
                    _ => {}
                }
                id.map(|req_id| {
                    json!({
                        "jsonrpc": "2.0",
                        "id": req_id,
                        "result": {
                            "tab_id": "main",
                            "tree": state.render_tree(),
                            "toast": format!("Đã chuyển sang bàn /{cmd}")
                        }
                    })
                })
            }
            "shutdown" => {
                if let Some(req_id) = id {
                    let _ = writeln!(
                        stdout,
                        "{}",
                        json!({"jsonrpc":"2.0","id":req_id,"result":{"ok":true}})
                    );
                    let _ = stdout.flush();
                }
                break;
            }
            _ => id.map(|req_id| {
                json!({
                    "jsonrpc": "2.0",
                    "id": req_id,
                    "error": { "code": -32601, "message": "method not found" }
                })
            }),
        };

        if let Some(resp) = reply {
            if let Ok(encoded) = serde_json::to_string(&resp) {
                if writeln!(stdout, "{encoded}").is_err() || stdout.flush().is_err() {
                    break;
                }
            }
        }
    }
}
