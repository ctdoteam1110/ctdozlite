use zalo_rust::board_games::caro::{CaroGame, BOARD_SIZE as CARO_SIZE};
use zalo_rust::board_games::chess::{
    ChessGame, ChessPiece, ChessPieceKind, BOARD_SIZE as CHESS_SIZE,
};
use zalo_rust::board_games::protocol::{
    decode_packet, encode_packet, is_game_protocol_text, strip_game_messages_from_thread,
    WirePacket, WirePayload, MAX_WIRE_BYTES, WIRE_PREFIX, WIRE_SUFFIX, WIRE_VERSION,
};
use zalo_rust::board_games::xiangqi::{
    XiangqiGame, XiangqiPiece, XiangqiPieceKind, COLS as XIANGQI_COLS, ROWS as XIANGQI_ROWS,
};
use zalo_rust::board_games::{
    BoardGamePluginState, BoardPos, DrawReason, GameKind, GameMove, GameOutcome, PlayerSide,
    PromotionPiece, SessionPhase, WinReason, BUILTIN_BOARD_GAMES_PLUGIN_ID,
};
use zalo_rust::chat::{ChatMessage, Thread};
use zalo_rust::extension_manifest::{ExtensionRegistry, ExtensionStateStore};
use zalo_rust::store::{MessageStore, StoredMessage, StoredThread};

fn pos(row: u8, col: u8) -> BoardPos {
    BoardPos { row, col }
}

fn place(row: u8, col: u8) -> GameMove {
    GameMove::Place { pos: pos(row, col) }
}

fn step(from: BoardPos, to: BoardPos) -> GameMove {
    GameMove::Step {
        from,
        to,
        promotion: None,
    }
}

fn step_promo(from: BoardPos, to: BoardPos, promotion: Option<PromotionPiece>) -> GameMove {
    GameMove::Step {
        from,
        to,
        promotion,
    }
}

fn sq(alg: &str) -> BoardPos {
    let bytes = alg.as_bytes();
    assert_eq!(bytes.len(), 2, "invalid chess square literal: {alg}");
    let col = bytes[0].wrapping_sub(b'a');
    let rank = bytes[1].wrapping_sub(b'1');
    assert!(col < 8 && rank < 8, "out-of-range chess square: {alg}");
    BoardPos { row: 7 - rank, col }
}

fn play_chess_moves(game: &mut ChessGame, moves: &[&str]) {
    for notation in moves {
        let bytes = notation.as_bytes();
        assert!(
            bytes.len() == 4 || bytes.len() == 5,
            "invalid UCI move literal: {notation}"
        );
        let from = sq(&notation[0..2]);
        let to = sq(&notation[2..4]);
        let promotion = if bytes.len() == 5 {
            match bytes[4] {
                b'q' => Some(PromotionPiece::Queen),
                b'r' => Some(PromotionPiece::Rook),
                b'b' => Some(PromotionPiece::Bishop),
                b'n' => Some(PromotionPiece::Knight),
                _ => panic!("invalid promotion char in {notation}"),
            }
        } else {
            None
        };
        if let Err(err) = game.apply_move(&step_promo(from, to, promotion)) {
            panic!("expected chess move {notation} to succeed, got error: {err}");
        }
    }
}

type XiangqiCoordMove = ((u8, u8), (u8, u8));

fn play_xiangqi_moves(game: &mut XiangqiGame, moves: &[XiangqiCoordMove]) {
    for &((fr, fc), (tr, tc)) in moves {
        if let Err(err) = game.apply_move(&step(pos(fr, fc), pos(tr, tc))) {
            panic!("expected xiangqi move ({fr},{fc})->({tr},{tc}) to succeed, got error: {err}");
        }
    }
}

fn assert_vi_err(result: Result<(), String>, context: &str) {
    match result {
        Ok(()) => panic!("expected error for {context}, but move succeeded"),
        Err(msg) => assert!(
            !msg.trim().is_empty(),
            "expected non-empty Vietnamese error for {context}"
        ),
    }
}

fn play_caro_interleaved(game: &mut CaroGame, first_moves: &[(u8, u8)], second_moves: &[(u8, u8)]) {
    let total = first_moves.len() + second_moves.len();
    for idx in 0..total {
        let (r, c) = if idx % 2 == 0 {
            first_moves[idx / 2]
        } else {
            second_moves[idx / 2]
        };
        if let Err(err) = game.apply_move(&place(r, c)) {
            panic!("expected caro move ({r},{c}) at ply {idx} to succeed, got error: {err}");
        }
    }
}

fn relay_outbound(
    sender: &mut BoardGamePluginState,
    receiver: &mut BoardGamePluginState,
    thread_id: &str,
    peer_name_for_receiver: &str,
    is_group: bool,
    ts_counter: &mut i64,
    msg_id_counter: &mut u64,
) -> usize {
    let outbound = sender.drain_outbound();
    let count = outbound.len();
    for pkt in outbound {
        assert_eq!(pkt.thread_id, thread_id);
        assert_eq!(pkt.is_group, is_group);
        assert!(is_game_protocol_text(&pkt.wire_text));
        *ts_counter += 1;
        *msg_id_counter += 1;
        let mut thread = Thread {
            id: thread_id.to_string(),
            preview: pkt.wire_text.clone(),
            is_group,
            messages: vec![ChatMessage {
                id: format!("gm-{}", *msg_id_counter),
                text: pkt.wire_text,
                ts: *ts_counter,
                is_outgoing: false,
                ..Default::default()
            }],
            ..Default::default()
        };
        let extracted = strip_game_messages_from_thread(&mut thread);
        assert!(
            thread.messages.is_empty(),
            "hidden game packet must be stripped from thread.messages"
        );
        assert_eq!(
            thread.preview, "",
            "game-only thread preview must be cleared"
        );
        assert_eq!(extracted.len(), 1);
        receiver.ingest_extracted(thread_id, peer_name_for_receiver, is_group, extracted, true);
    }
    count
}

#[test]
fn caro_five_in_a_row_wins_all_four_axes_including_middle_gap() {
    let mut horiz = CaroGame::new();
    play_caro_interleaved(
        &mut horiz,
        &[(7, 2), (7, 3), (7, 5), (7, 6), (7, 4)],
        &[(0, 0), (0, 1), (0, 2), (0, 3)],
    );
    assert_eq!(
        horiz.outcome(),
        GameOutcome::Won {
            winner: PlayerSide::First,
            reason: WinReason::FiveInARow,
        }
    );
    assert_eq!(
        horiz.winning_line(),
        &[pos(7, 2), pos(7, 3), pos(7, 4), pos(7, 5), pos(7, 6)]
    );
    assert_eq!(horiz.last_move(), Some(pos(7, 4)));
    assert_eq!(horiz.move_count(), 9);

    let mut vert = CaroGame::new();
    play_caro_interleaved(
        &mut vert,
        &[(0, 0), (0, 1), (0, 2), (0, 3), (0, 10)],
        &[(3, 5), (4, 5), (6, 5), (7, 5), (5, 5)],
    );
    assert_eq!(
        vert.outcome(),
        GameOutcome::Won {
            winner: PlayerSide::Second,
            reason: WinReason::FiveInARow,
        }
    );
    assert_eq!(
        vert.winning_line(),
        &[pos(3, 5), pos(4, 5), pos(5, 5), pos(6, 5), pos(7, 5)]
    );

    let mut diag_down = CaroGame::new();
    play_caro_interleaved(
        &mut diag_down,
        &[(2, 2), (3, 3), (5, 5), (6, 6), (4, 4)],
        &[(1, 0), (1, 1), (1, 2), (1, 3)],
    );
    assert_eq!(
        diag_down.outcome(),
        GameOutcome::Won {
            winner: PlayerSide::First,
            reason: WinReason::FiveInARow,
        }
    );
    assert_eq!(diag_down.winning_line().len(), 5);
    assert_eq!(
        diag_down.winning_line(),
        &[pos(2, 2), pos(3, 3), pos(4, 4), pos(5, 5), pos(6, 6)]
    );

    let mut diag_up = CaroGame::new();
    play_caro_interleaved(
        &mut diag_up,
        &[(2, 10), (3, 9), (5, 7), (6, 6), (4, 8)],
        &[(0, 0), (0, 1), (0, 2), (0, 3)],
    );
    assert_eq!(
        diag_up.outcome(),
        GameOutcome::Won {
            winner: PlayerSide::First,
            reason: WinReason::FiveInARow,
        }
    );
    assert_eq!(
        diag_up.winning_line(),
        &[pos(2, 10), pos(3, 9), pos(4, 8), pos(5, 7), pos(6, 6)]
    );
}

#[test]
fn caro_six_in_a_row_overline_wins_with_exact_contiguous_positions() {
    let mut game = CaroGame::new();
    play_caro_interleaved(
        &mut game,
        &[(7, 2), (7, 3), (7, 4), (7, 6), (7, 7), (7, 5)],
        &[(1, 0), (1, 2), (1, 4), (1, 6), (1, 8)],
    );
    assert_eq!(
        game.outcome(),
        GameOutcome::Won {
            winner: PlayerSide::First,
            reason: WinReason::FiveInARow,
        }
    );
    assert_eq!(
        game.winning_line(),
        &[
            pos(7, 2),
            pos(7, 3),
            pos(7, 4),
            pos(7, 5),
            pos(7, 6),
            pos(7, 7),
        ]
    );
}

#[test]
fn caro_rejects_invalid_and_post_finish_moves() {
    let mut game = CaroGame::new();
    assert_eq!(game.turn(), PlayerSide::First);
    assert_eq!(game.cell(pos(15, 0)), None);
    assert_vi_err(
        game.apply_move(&step(pos(0, 0), pos(0, 1))),
        "caro step move",
    );
    assert_vi_err(game.apply_move(&place(15, 0)), "caro row out of bounds");
    assert_vi_err(game.apply_move(&place(0, 15)), "caro col out of bounds");
    assert_vi_err(game.apply_move(&place(20, 20)), "caro both out of bounds");

    assert!(game.apply_move(&place(7, 7)).is_ok());
    assert_eq!(game.cell(pos(7, 7)), Some(PlayerSide::First));
    assert_eq!(game.turn(), PlayerSide::Second);
    assert_vi_err(
        game.apply_move(&place(7, 7)),
        "caro occupied own/opponent cell",
    );

    assert!(game.apply_move(&place(8, 8)).is_ok());
    assert_vi_err(game.apply_move(&place(8, 8)), "caro occupied cell");

    let mut finished = CaroGame::new();
    play_caro_interleaved(
        &mut finished,
        &[(0, 0), (0, 1), (0, 2), (0, 3), (0, 4)],
        &[(1, 0), (1, 1), (1, 2), (1, 3)],
    );
    assert!(finished.outcome().is_finished());
    assert_vi_err(
        finished.apply_move(&place(5, 5)),
        "caro move after game finished",
    );
}

#[test]
fn caro_full_board_draw() {
    let mut first_moves = Vec::new();
    let mut second_moves = Vec::new();
    for r in 0..CARO_SIZE {
        for c in 0..CARO_SIZE {
            let coord = (r as u8, c as u8);
            if ((r / 2) + c) % 2 == 0 {
                first_moves.push(coord);
            } else {
                second_moves.push(coord);
            }
        }
    }
    assert_eq!(first_moves.len(), 113);
    assert_eq!(second_moves.len(), 112);

    let mut game = CaroGame::new();
    play_caro_interleaved(&mut game, &first_moves, &second_moves);
    assert_eq!(game.move_count(), CARO_SIZE * CARO_SIZE);
    assert_eq!(game.outcome(), GameOutcome::Draw(DrawReason::BoardFull));
    assert!(game.winning_line().is_empty());
}

#[test]
fn xiangqi_initial_setup_and_vietnamese_labels() {
    let mut game = XiangqiGame::new();
    assert_eq!(game.turn(), PlayerSide::First);
    assert_eq!(game.outcome(), GameOutcome::Ongoing);

    let mut first_count = 0usize;
    let mut second_count = 0usize;
    for r in 0..XIANGQI_ROWS {
        for c in 0..XIANGQI_COLS {
            if let Some(piece) = game.piece_at(pos(r as u8, c as u8)) {
                match piece.side {
                    PlayerSide::First => first_count += 1,
                    PlayerSide::Second => second_count += 1,
                }
            }
        }
    }
    assert_eq!(first_count, 16);
    assert_eq!(second_count, 16);

    let expected_labels = [
        (XiangqiPieceKind::General, "Tướng"),
        (XiangqiPieceKind::Advisor, "Sĩ"),
        (XiangqiPieceKind::Elephant, "Tượng"),
        (XiangqiPieceKind::Horse, "Mã"),
        (XiangqiPieceKind::Chariot, "Xe"),
        (XiangqiPieceKind::Cannon, "Pháo"),
        (XiangqiPieceKind::Soldier, "Tốt"),
    ];
    for (kind, label) in expected_labels {
        let p = XiangqiPiece {
            side: PlayerSide::First,
            kind,
        };
        assert_eq!(p.label_vi(), label);
    }

    assert_eq!(
        game.piece_at(pos(9, 4)),
        Some(XiangqiPiece {
            side: PlayerSide::First,
            kind: XiangqiPieceKind::General,
        })
    );
    assert_eq!(
        game.piece_at(pos(0, 4)),
        Some(XiangqiPiece {
            side: PlayerSide::Second,
            kind: XiangqiPieceKind::General,
        })
    );
    assert_eq!(
        game.piece_at(pos(7, 1)).map(|p| p.kind),
        Some(XiangqiPieceKind::Cannon)
    );
    assert_eq!(
        game.piece_at(pos(2, 7)).map(|p| p.kind),
        Some(XiangqiPieceKind::Cannon)
    );
    assert_eq!(
        game.piece_at(pos(6, 4)).map(|p| p.kind),
        Some(XiangqiPieceKind::Soldier)
    );
    assert_eq!(
        game.piece_at(pos(3, 0)).map(|p| p.kind),
        Some(XiangqiPieceKind::Soldier)
    );

    assert_vi_err(game.apply_move(&place(5, 5)), "xiangqi place move");
    assert_vi_err(
        game.apply_move(&step_promo(
            pos(6, 4),
            pos(5, 4),
            Some(PromotionPiece::Queen),
        )),
        "xiangqi promotion rejected",
    );
    assert_vi_err(
        game.apply_move(&step(pos(10, 0), pos(9, 0))),
        "xiangqi out of bounds",
    );
    assert_vi_err(
        game.apply_move(&step(pos(5, 5), pos(4, 5))),
        "xiangqi empty origin",
    );
    assert_vi_err(
        game.apply_move(&step(pos(3, 0), pos(4, 0))),
        "xiangqi wrong turn",
    );
    assert_vi_err(
        game.apply_move(&step(pos(9, 0), pos(9, 1))),
        "xiangqi self capture",
    );
}

#[test]
fn xiangqi_general_and_advisor_confined_to_palace() {
    let mut game = XiangqiGame::new();
    play_xiangqi_moves(
        &mut game,
        &[
            ((9, 3), (8, 4)),
            ((0, 3), (1, 4)),
            ((8, 4), (7, 3)),
            ((1, 4), (2, 3)),
        ],
    );

    let red_advisor_moves = game.legal_moves_from(pos(7, 3));
    assert!(red_advisor_moves
        .iter()
        .all(|p| (7..=9).contains(&p.row) && (3..=5).contains(&p.col)));
    assert_vi_err(
        game.apply_move(&step(pos(7, 3), pos(6, 2))),
        "red advisor cannot leave palace diagonally",
    );
    assert_vi_err(
        game.apply_move(&step(pos(7, 3), pos(6, 4))),
        "red advisor cannot leave palace upward",
    );

    play_xiangqi_moves(
        &mut game,
        &[
            ((9, 4), (9, 3)),
            ((0, 4), (0, 3)),
            ((9, 3), (8, 3)),
            ((0, 3), (1, 3)),
        ],
    );
    let red_gen_moves = game.legal_moves_from(pos(8, 3));
    assert!(red_gen_moves
        .iter()
        .all(|p| (7..=9).contains(&p.row) && (3..=5).contains(&p.col)));
    assert_vi_err(
        game.apply_move(&step(pos(8, 3), pos(8, 2))),
        "red general cannot leave palace sideways",
    );

    play_xiangqi_moves(&mut game, &[((8, 3), (8, 4))]);
    let black_advisor_moves = game.legal_moves_from(pos(2, 3));
    assert!(black_advisor_moves
        .iter()
        .all(|p| (0..=2).contains(&p.row) && (3..=5).contains(&p.col)));
    assert_vi_err(
        game.apply_move(&step(pos(2, 3), pos(3, 2))),
        "black advisor cannot leave palace",
    );
    let black_gen_moves = game.legal_moves_from(pos(1, 3));
    assert!(black_gen_moves
        .iter()
        .all(|p| (0..=2).contains(&p.row) && (3..=5).contains(&p.col)));
    assert_vi_err(
        game.apply_move(&step(pos(1, 3), pos(1, 2))),
        "black general cannot leave palace",
    );
}

#[test]
fn xiangqi_flying_general_illegal() {
    let mut blocker_case = XiangqiGame::new();
    play_xiangqi_moves(
        &mut blocker_case,
        &[
            ((6, 4), (5, 4)),
            ((3, 4), (4, 4)),
            ((5, 4), (4, 4)),
            ((0, 0), (1, 0)),
        ],
    );
    assert_vi_err(
        blocker_case.apply_move(&step(pos(4, 4), pos(4, 3))),
        "moving sole blocking soldier exposes flying general",
    );
    assert!(!blocker_case
        .legal_moves_from(pos(4, 4))
        .contains(&pos(4, 3)));

    let mut direct_case = XiangqiGame::new();
    play_xiangqi_moves(
        &mut direct_case,
        &[
            ((9, 3), (8, 4)),
            ((0, 3), (1, 4)),
            ((8, 4), (7, 5)),
            ((0, 4), (0, 3)),
        ],
    );
    let err = direct_case
        .apply_move(&step(pos(9, 4), pos(9, 3)))
        .expect_err("general moving to face enemy general must fail");
    assert!(err.contains("lộ mặt tướng"), "unexpected error: {err}");
}

#[test]
fn xiangqi_elephant_eye_and_river() {
    let mut game = XiangqiGame::new();
    play_xiangqi_moves(
        &mut game,
        &[
            ((9, 0), (8, 0)),
            ((0, 0), (1, 0)),
            ((8, 0), (8, 1)),
            ((1, 0), (0, 0)),
        ],
    );
    assert_vi_err(
        game.apply_move(&step(pos(9, 2), pos(7, 0))),
        "red elephant blocked by piece at eye (8,1)",
    );
    play_xiangqi_moves(
        &mut game,
        &[
            ((9, 2), (7, 4)),
            ((0, 0), (1, 0)),
            ((7, 4), (5, 2)),
            ((1, 0), (0, 0)),
        ],
    );
    let moves = game.legal_moves_from(pos(5, 2));
    assert!(!moves.contains(&pos(3, 0)));
    assert!(!moves.contains(&pos(3, 4)));
    assert_vi_err(
        game.apply_move(&step(pos(5, 2), pos(3, 4))),
        "red elephant cannot cross river",
    );
}

#[test]
fn xiangqi_horse_hobbling_legs_all_directions() {
    let mut game = XiangqiGame::new();
    assert_vi_err(
        game.apply_move(&step(pos(9, 1), pos(8, 3))),
        "horse east leg blocked by elephant",
    );

    play_xiangqi_moves(&mut game, &[((9, 1), (7, 2)), ((0, 0), (1, 0))]);
    assert_vi_err(
        game.apply_move(&step(pos(7, 2), pos(5, 1))),
        "horse north leg blocked by soldier",
    );
    assert_vi_err(
        game.apply_move(&step(pos(7, 2), pos(5, 3))),
        "horse north leg blocked by soldier",
    );
    assert_vi_err(
        game.apply_move(&step(pos(7, 2), pos(6, 0))),
        "horse west leg blocked by cannon",
    );
    assert_vi_err(
        game.apply_move(&step(pos(7, 2), pos(8, 0))),
        "horse west leg blocked by cannon",
    );

    play_xiangqi_moves(
        &mut game,
        &[
            ((6, 2), (5, 2)),
            ((1, 0), (0, 0)),
            ((7, 2), (5, 3)),
            ((0, 0), (1, 0)),
            ((7, 1), (7, 3)),
            ((1, 0), (0, 0)),
            ((7, 3), (6, 3)),
            ((0, 0), (1, 0)),
        ],
    );
    assert_vi_err(
        game.apply_move(&step(pos(5, 3), pos(7, 2))),
        "horse south leg blocked by cannon",
    );
    assert_vi_err(
        game.apply_move(&step(pos(5, 3), pos(7, 4))),
        "horse south leg blocked by cannon",
    );
}

#[test]
fn xiangqi_chariot_sliding_and_blocked_path() {
    let mut game = XiangqiGame::new();
    assert_vi_err(
        game.apply_move(&step(pos(9, 0), pos(5, 0))),
        "chariot cannot jump over own soldier",
    );
    play_xiangqi_moves(
        &mut game,
        &[
            ((9, 0), (8, 0)),
            ((0, 0), (1, 0)),
            ((8, 0), (8, 5)),
            ((1, 0), (0, 0)),
        ],
    );
    assert_vi_err(
        game.apply_move(&step(pos(8, 5), pos(7, 4))),
        "chariot cannot move diagonally",
    );
    play_xiangqi_moves(&mut game, &[((8, 5), (0, 5))]);
    assert_eq!(
        game.captured_by(PlayerSide::First),
        &[XiangqiPiece {
            side: PlayerSide::Second,
            kind: XiangqiPieceKind::Advisor,
        }]
    );
    assert_eq!(game.outcome(), GameOutcome::InCheck(PlayerSide::Second));
}

#[test]
fn xiangqi_cannon_zero_one_two_screens() {
    let mut game = XiangqiGame::new();
    assert_vi_err(
        game.apply_move(&step(pos(7, 1), pos(1, 1))),
        "cannon non-capture cannot jump over screen",
    );
    assert_vi_err(
        game.apply_move(&step(pos(7, 1), pos(2, 1))),
        "cannon capture requires one screen, zero rejected",
    );

    play_xiangqi_moves(&mut game, &[((7, 1), (7, 4)), ((0, 0), (1, 0))]);
    assert_vi_err(
        game.apply_move(&step(pos(7, 4), pos(0, 4))),
        "cannon capture with 2 screens rejected",
    );
    play_xiangqi_moves(&mut game, &[((7, 4), (3, 4))]);
    assert_eq!(
        game.captured_by(PlayerSide::First),
        &[XiangqiPiece {
            side: PlayerSide::Second,
            kind: XiangqiPieceKind::Soldier,
        }]
    );

    let mut one_screen = XiangqiGame::new();
    play_xiangqi_moves(&mut one_screen, &[((7, 1), (0, 1))]);
    assert_eq!(
        one_screen.captured_by(PlayerSide::First),
        &[XiangqiPiece {
            side: PlayerSide::Second,
            kind: XiangqiPieceKind::Horse,
        }]
    );
}

#[test]
fn xiangqi_soldier_pre_and_post_river_and_no_backward() {
    let mut game = XiangqiGame::new();
    assert_vi_err(
        game.apply_move(&step(pos(6, 0), pos(6, 1))),
        "red soldier cannot move sideways before river",
    );
    assert_vi_err(
        game.apply_move(&step(pos(6, 0), pos(7, 0))),
        "red soldier cannot move backward",
    );

    play_xiangqi_moves(&mut game, &[((6, 0), (5, 0))]);
    assert_vi_err(
        game.apply_move(&step(pos(3, 0), pos(3, 1))),
        "black soldier cannot move sideways before river",
    );
    assert_vi_err(
        game.apply_move(&step(pos(3, 0), pos(2, 0))),
        "black soldier cannot move backward",
    );

    play_xiangqi_moves(
        &mut game,
        &[((3, 0), (4, 0)), ((5, 0), (4, 0)), ((0, 0), (1, 0))],
    );
    assert_vi_err(
        game.apply_move(&step(pos(4, 0), pos(5, 0))),
        "crossed red soldier still cannot move backward",
    );
    let moves = game.legal_moves_from(pos(4, 0));
    assert!(moves.contains(&pos(3, 0)));
    assert!(moves.contains(&pos(4, 1)));
    assert!(!moves.contains(&pos(5, 0)));

    play_xiangqi_moves(&mut game, &[((4, 0), (4, 1)), ((1, 0), (0, 0))]);
    let mid_moves = game.legal_moves_from(pos(4, 1));
    assert!(mid_moves.contains(&pos(3, 1)));
    assert!(mid_moves.contains(&pos(4, 0)));
    assert!(mid_moves.contains(&pos(4, 2)));
    assert!(!mid_moves.contains(&pos(5, 1)));
}

#[test]
fn xiangqi_self_check_in_check_and_checkmate() {
    let mut game = XiangqiGame::new();
    play_xiangqi_moves(
        &mut game,
        &[
            ((9, 0), (8, 0)),
            ((0, 0), (1, 0)),
            ((8, 0), (8, 5)),
            ((1, 0), (1, 6)),
            ((8, 5), (0, 5)),
        ],
    );
    assert_eq!(game.outcome(), GameOutcome::InCheck(PlayerSide::Second));
    assert!(game.is_in_check(PlayerSide::Second));
    assert_vi_err(
        game.apply_move(&step(pos(3, 0), pos(4, 0))),
        "black cannot ignore check",
    );

    let mut mate = XiangqiGame::new();
    play_xiangqi_moves(
        &mut mate,
        &[
            ((9, 0), (8, 0)),
            ((0, 0), (1, 0)),
            ((8, 0), (8, 3)),
            ((1, 0), (1, 5)),
            ((8, 3), (1, 3)),
            ((1, 5), (5, 5)),
            ((9, 8), (8, 8)),
            ((0, 3), (1, 4)),
            ((8, 8), (8, 0)),
            ((1, 4), (2, 3)),
            ((6, 0), (5, 0)),
            ((0, 5), (1, 4)),
            ((5, 0), (4, 0)),
            ((1, 4), (2, 5)),
            ((4, 0), (3, 0)),
            ((0, 1), (2, 2)),
            ((3, 0), (2, 0)),
            ((0, 2), (2, 0)),
            ((1, 3), (1, 6)),
            ((2, 1), (4, 1)),
            ((8, 0), (2, 0)),
            ((4, 1), (4, 6)),
            ((9, 1), (7, 2)),
            ((2, 2), (3, 0)),
            ((2, 0), (0, 0)),
        ],
    );
    assert_eq!(
        mate.outcome(),
        GameOutcome::Won {
            winner: PlayerSide::First,
            reason: WinReason::Checkmate,
        }
    );
    assert_vi_err(
        mate.apply_move(&step(pos(0, 4), pos(1, 4))),
        "xiangqi move after checkmate rejected",
    );
}

#[test]
fn xiangqi_stalemate_win() {
    let mut game = XiangqiGame::new();
    play_xiangqi_moves(
        &mut game,
        &[
            ((6, 4), (5, 4)),
            ((3, 4), (4, 4)),
            ((5, 4), (4, 4)),
            ((0, 0), (1, 0)),
            ((9, 0), (8, 0)),
            ((1, 0), (1, 2)),
            ((8, 0), (8, 3)),
            ((0, 3), (1, 4)),
            ((8, 3), (4, 3)),
            ((1, 4), (2, 3)),
            ((4, 3), (2, 3)),
            ((1, 2), (1, 5)),
            ((2, 3), (2, 1)),
            ((0, 4), (0, 3)),
            ((2, 1), (2, 7)),
            ((1, 5), (1, 2)),
            ((2, 7), (2, 8)),
            ((0, 3), (1, 3)),
            ((2, 8), (3, 8)),
            ((1, 3), (0, 3)),
            ((3, 8), (3, 6)),
            ((0, 3), (1, 3)),
            ((3, 6), (3, 2)),
            ((1, 3), (0, 3)),
            ((3, 2), (3, 0)),
            ((0, 3), (1, 3)),
            ((3, 0), (0, 0)),
            ((1, 3), (2, 3)),
            ((0, 0), (0, 1)),
            ((2, 3), (1, 3)),
            ((0, 1), (0, 2)),
            ((1, 3), (2, 3)),
            ((0, 2), (0, 5)),
            ((2, 3), (1, 3)),
            ((0, 5), (0, 6)),
            ((1, 3), (2, 3)),
            ((0, 6), (0, 7)),
            ((2, 3), (1, 3)),
            ((0, 7), (0, 8)),
            ((1, 3), (2, 3)),
            ((0, 8), (0, 0)),
            ((2, 3), (1, 3)),
            ((0, 0), (2, 0)),
            ((1, 3), (0, 3)),
            ((4, 4), (4, 3)),
            ((1, 2), (1, 0)),
            ((2, 0), (1, 0)),
        ],
    );
    assert!(!game.is_in_check(PlayerSide::Second));
    assert_eq!(
        game.outcome(),
        GameOutcome::Won {
            winner: PlayerSide::First,
            reason: WinReason::StalemateWin,
        }
    );
}

#[test]
fn chess_initial_setup_and_vietnamese_labels() {
    let mut game = ChessGame::new();
    assert_eq!(game.turn(), PlayerSide::First);
    assert_eq!(game.outcome(), GameOutcome::Ongoing);

    let mut white = 0usize;
    let mut black = 0usize;
    for r in 0..CHESS_SIZE {
        for c in 0..CHESS_SIZE {
            if let Some(p) = game.piece_at(pos(r as u8, c as u8)) {
                match p.side {
                    PlayerSide::First => white += 1,
                    PlayerSide::Second => black += 1,
                }
            }
        }
    }
    assert_eq!(white, 16);
    assert_eq!(black, 16);

    for (kind, expected) in [
        (ChessPieceKind::King, "Vua"),
        (ChessPieceKind::Queen, "Hậu"),
        (ChessPieceKind::Rook, "Xe"),
        (ChessPieceKind::Bishop, "Tượng"),
        (ChessPieceKind::Knight, "Mã"),
        (ChessPieceKind::Pawn, "Tốt"),
    ] {
        assert_eq!(
            ChessPiece {
                side: PlayerSide::First,
                kind,
            }
            .label_vi(),
            expected
        );
    }

    assert_vi_err(game.apply_move(&place(4, 4)), "chess place move");
    assert_vi_err(
        game.apply_move(&step(pos(8, 0), pos(7, 0))),
        "chess out of bounds",
    );
    assert_vi_err(
        game.apply_move(&step(sq("e4"), sq("e5"))),
        "chess empty origin",
    );
    assert_vi_err(
        game.apply_move(&step(sq("e7"), sq("e5"))),
        "chess wrong turn",
    );
}

#[test]
fn chess_pawn_moves_captures_and_en_passant() {
    let mut game = ChessGame::new();
    play_chess_moves(&mut game, &["a2a3", "h7h6"]);
    assert_vi_err(
        game.apply_move(&step(sq("a3"), sq("a5"))),
        "pawn cannot 2-step after first move",
    );

    play_chess_moves(&mut game, &["e2e4", "d7d5", "e4d5"]);
    assert_eq!(
        game.captured_by(PlayerSide::First),
        &[ChessPiece {
            side: PlayerSide::Second,
            kind: ChessPieceKind::Pawn,
        }]
    );

    let mut ep = ChessGame::new();
    play_chess_moves(&mut ep, &["e2e4", "a7a6", "e4e5", "d7d5"]);
    assert!(ep
        .legal_moves_from(sq("e5"))
        .contains(&step(sq("e5"), sq("d6"))));
    play_chess_moves(&mut ep, &["e5d6"]);
    assert_eq!(ep.piece_at(sq("d5")), None);
    assert_eq!(
        ep.piece_at(sq("d6")),
        Some(ChessPiece {
            side: PlayerSide::First,
            kind: ChessPieceKind::Pawn,
        })
    );
    assert_eq!(ep.captured_by(PlayerSide::First).len(), 1);

    let mut ep_expired = ChessGame::new();
    play_chess_moves(
        &mut ep_expired,
        &["e2e4", "a7a6", "e4e5", "d7d5", "g1f3", "b8c6"],
    );
    assert_vi_err(
        ep_expired.apply_move(&step(sq("e5"), sq("d6"))),
        "en passant expires after 1 ply",
    );

    let mut ep_pinned = ChessGame::new();
    play_chess_moves(
        &mut ep_pinned,
        &[
            "d2d4", "h7h6", "d4d5", "h6h5", "f2f3", "a7a6", "e1f2", "c7c6", "f2g3", "d8a5", "g3f4",
            "b7b6", "f4f5", "e7e5",
        ],
    );
    assert!(!ep_pinned
        .legal_moves_from(sq("d5"))
        .contains(&step(sq("d5"), sq("e6"))));
    assert_vi_err(
        ep_pinned.apply_move(&step(sq("d5"), sq("e6"))),
        "en passant respecting horizontal pin must fail",
    );
}

#[test]
fn chess_promotion_all_choices_default_and_validation() {
    let mut base = ChessGame::new();
    assert_vi_err(
        base.apply_move(&step_promo(sq("e2"), sq("e4"), Some(PromotionPiece::Queen))),
        "promotion on non-promoting move must fail",
    );
    assert!(!base.needs_promotion(sq("e2"), sq("e4")));
    assert!(!base.needs_promotion(sq("a7"), sq("a8")));

    play_chess_moves(
        &mut base,
        &[
            "a2a4", "h7h5", "a4a5", "h5h4", "a5a6", "h4h3", "a6b7", "h3g2",
        ],
    );
    assert!(base.needs_promotion(sq("b7"), sq("a8")));
    assert!(base.needs_promotion(sq("b7"), sq("c8")));
    assert!(!base.needs_promotion(sq("b7"), sq("b8")));

    for (promo, expected_kind) in [
        (Some(PromotionPiece::Queen), ChessPieceKind::Queen),
        (Some(PromotionPiece::Rook), ChessPieceKind::Rook),
        (Some(PromotionPiece::Bishop), ChessPieceKind::Bishop),
        (Some(PromotionPiece::Knight), ChessPieceKind::Knight),
        (None, ChessPieceKind::Queen),
    ] {
        let mut clone = base.clone();
        assert!(clone
            .apply_move(&step_promo(sq("b7"), sq("a8"), promo))
            .is_ok());
        assert_eq!(
            clone.piece_at(sq("a8")),
            Some(ChessPiece {
                side: PlayerSide::First,
                kind: expected_kind,
            })
        );
    }
}

#[test]
fn chess_castling_kingside_queenside_and_revocations() {
    let mut k_side = ChessGame::new();
    play_chess_moves(
        &mut k_side,
        &[
            "e2e4", "e7e5", "g1f3", "g8f6", "f1e2", "f8e7", "e1g1", "e8g8",
        ],
    );
    assert_eq!(
        k_side.piece_at(sq("g1")),
        Some(ChessPiece {
            side: PlayerSide::First,
            kind: ChessPieceKind::King,
        })
    );
    assert_eq!(
        k_side.piece_at(sq("f1")),
        Some(ChessPiece {
            side: PlayerSide::First,
            kind: ChessPieceKind::Rook,
        })
    );
    assert_eq!(
        k_side.piece_at(sq("g8")),
        Some(ChessPiece {
            side: PlayerSide::Second,
            kind: ChessPieceKind::King,
        })
    );
    assert_eq!(
        k_side.piece_at(sq("f8")),
        Some(ChessPiece {
            side: PlayerSide::Second,
            kind: ChessPieceKind::Rook,
        })
    );

    let mut q_side = ChessGame::new();
    play_chess_moves(
        &mut q_side,
        &[
            "d2d4", "d7d5", "b1c3", "b8c6", "c1f4", "c8f5", "d1d3", "d8d6", "e1c1", "e8c8",
        ],
    );
    assert_eq!(
        q_side.piece_at(sq("c1")).map(|p| p.kind),
        Some(ChessPieceKind::King)
    );
    assert_eq!(
        q_side.piece_at(sq("d1")).map(|p| p.kind),
        Some(ChessPieceKind::Rook)
    );
    assert_eq!(
        q_side.piece_at(sq("c8")).map(|p| p.kind),
        Some(ChessPieceKind::King)
    );
    assert_eq!(
        q_side.piece_at(sq("d8")).map(|p| p.kind),
        Some(ChessPieceKind::Rook)
    );

    let mut out_of_check = ChessGame::new();
    play_chess_moves(
        &mut out_of_check,
        &[
            "e2e4", "e7e5", "g1f3", "f7f6", "f1e2", "d8e7", "d2d3", "e7b4",
        ],
    );
    assert_vi_err(
        out_of_check.apply_move(&step(sq("e1"), sq("g1"))),
        "cannot castle out of check",
    );

    let mut through_check = ChessGame::new();
    play_chess_moves(
        &mut through_check,
        &["e2e4", "b7b6", "g2g3", "c8a6", "f1h3", "e7e6", "g1f3"],
    );
    assert!(!through_check.is_in_check(PlayerSide::First));
    assert_vi_err(
        through_check.apply_move(&step(sq("e1"), sq("g1"))),
        "cannot castle through attacked f1 square",
    );

    let mut into_check = ChessGame::new();
    play_chess_moves(
        &mut into_check,
        &[
            "e2e4", "c7c6", "g1h3", "d8b6", "f1e2", "a7a6", "f2f4", "a6a5",
        ],
    );
    assert!(!into_check.is_in_check(PlayerSide::First));
    assert_vi_err(
        into_check.apply_move(&step(sq("e1"), sq("g1"))),
        "cannot castle into attacked g1 square",
    );

    let mut b1_attacked = ChessGame::new();
    play_chess_moves(
        &mut b1_attacked,
        &[
            "c2c4", "d7d5", "d2d4", "c8f5", "b1c3", "a7a6", "c1f4", "a6a5", "d1d2", "a5a4",
        ],
    );
    play_chess_moves(&mut b1_attacked, &["e1c1"]);
    assert_eq!(
        b1_attacked.piece_at(sq("c1")).map(|p| p.kind),
        Some(ChessPieceKind::King)
    );
    assert_eq!(
        b1_attacked.piece_at(sq("d1")).map(|p| p.kind),
        Some(ChessPieceKind::Rook)
    );

    let mut king_moved = ChessGame::new();
    play_chess_moves(
        &mut king_moved,
        &[
            "e2e4", "e7e5", "g1f3", "g8f6", "f1e2", "f8e7", "e1f1", "a7a6", "f1e1", "a6a5",
        ],
    );
    assert_vi_err(
        king_moved.apply_move(&step(sq("e1"), sq("g1"))),
        "castling revoked after king moved",
    );

    let mut rook_moved = ChessGame::new();
    play_chess_moves(
        &mut rook_moved,
        &[
            "e2e4", "e7e5", "g1f3", "g8f6", "f1e2", "f8e7", "h1g1", "a7a6", "g1h1", "a6a5",
        ],
    );
    assert_vi_err(
        rook_moved.apply_move(&step(sq("e1"), sq("g1"))),
        "castling revoked after rook moved",
    );

    let mut cap_corner = ChessGame::new();
    play_chess_moves(
        &mut cap_corner,
        &[
            "b2b3", "e7e5", "c1b2", "d7d6", "b2e5", "g8f6", "e5f6", "d8f6", "h2h4", "f6a1", "h4h5",
            "a1a2", "h1h4", "a2b2", "h4a4", "b2e5", "a4a1", "e5f6", "b1c3", "f6e7", "d2d3", "e7d8",
            "d1d2", "d8e7",
        ],
    );
    assert_eq!(
        cap_corner.piece_at(sq("a1")),
        Some(ChessPiece {
            side: PlayerSide::First,
            kind: ChessPieceKind::Rook,
        })
    );
    assert_vi_err(
        cap_corner.apply_move(&step(sq("e1"), sq("c1"))),
        "castling revoked after original corner rook was captured",
    );
}

#[test]
fn chess_pinned_piece_cannot_expose_king() {
    let mut game = ChessGame::new();
    play_chess_moves(&mut game, &["e2e4", "e7e5", "d2d3", "f8b4", "b1c3", "g8f6"]);
    assert_vi_err(
        game.apply_move(&step(sq("c3"), sq("d5"))),
        "knight pinned by b4 bishop cannot expose e1 king",
    );
    assert!(game.legal_moves_from(sq("c3")).is_empty());
}

#[test]
fn chess_fools_mate_and_scholars_mate() {
    let mut fools = ChessGame::new();
    play_chess_moves(&mut fools, &["f2f3", "e7e5", "g2g4", "d8h4"]);
    assert_eq!(
        fools.outcome(),
        GameOutcome::Won {
            winner: PlayerSide::Second,
            reason: WinReason::Checkmate,
        }
    );
    assert_vi_err(
        fools.apply_move(&step(sq("e2"), sq("e3"))),
        "cannot move after fools mate",
    );

    let mut scholars = ChessGame::new();
    play_chess_moves(
        &mut scholars,
        &["e2e4", "e7e5", "d1h5", "b8c6", "f1c4", "g8f6", "h5f7"],
    );
    assert_eq!(
        scholars.outcome(),
        GameOutcome::Won {
            winner: PlayerSide::First,
            reason: WinReason::Checkmate,
        }
    );
}

#[test]
fn chess_stalemate_draw() {
    let mut game = ChessGame::new();
    play_chess_moves(
        &mut game,
        &[
            "e2e3", "a7a5", "d1h5", "a8a6", "h5a5", "h7h5", "h2h4", "a6h6", "a5c7", "f7f6", "c7d7",
            "e8f7", "d7b7", "d8d3", "b7b8", "d3h7", "b8c8", "f7g6", "c8e6",
        ],
    );
    assert_eq!(game.outcome(), GameOutcome::Draw(DrawReason::Stalemate));
}

#[test]
fn chess_fifty_move_rule_draw() {
    let mut game = ChessGame::new();
    for cycle in 0..25 {
        play_chess_moves(&mut game, &["g1f3", "g8f6", "f3g1"]);
        if cycle == 24 {
            assert_eq!(game.outcome(), GameOutcome::Ongoing);
        }
        play_chess_moves(&mut game, &["f6g8"]);
    }
    assert_eq!(game.move_count(), 100);
    assert_eq!(game.outcome(), GameOutcome::Draw(DrawReason::FiftyMoveRule));
}

#[test]
fn chess_insufficient_material_draws_and_opposite_bishops() {
    let mut opp_bishops = ChessGame::new();
    play_chess_moves(
        &mut opp_bishops,
        &[
            "g2g4", "g7g5", "h2h4", "g5h4", "h1h4", "h7h5", "h4h5", "h8h5", "g4h5", "e7e5", "e2e4",
            "f7f5", "e4f5", "e5e4", "d2d4", "d7d6", "d4d5", "c8f5", "f2f4", "c7c5", "c2c4", "b7b5",
            "c4b5", "c5c4", "f1c4", "e4e3", "c1e3", "f5b1", "a1b1", "a7a6", "b5a6", "a8a6", "c4a6",
            "d8h4", "e3f2", "h4f4", "d1f3", "f4f3", "g1f3", "f8h6", "b2b4", "h6c1", "a6b7", "c1e3",
            "b4b5", "e3f2", "e1d1", "f2c5", "b5b6", "c5b6", "b7c6", "b8d7", "c6d7", "e8d8", "d7e6",
            "b6d4", "e6g8", "d4c5", "g8e6", "c5a3", "e6d7", "a3c5", "d7c6", "c5a3", "c6d7", "a3c1",
            "b1b6", "c1f4", "b6d6", "f4d6", "a2a4", "d6b4", "h5h6", "b4c5", "a4a5", "c5d4", "a5a6",
            "d4a7", "h6h7", "a7d4", "a6a7", "d4a7", "d5d6", "a7e3", "f3h2", "e3h6", "h2f1", "h6g7",
            "d7b5", "g7h8", "d6d7", "h8g7", "f1g3", "g7h6", "b5c4", "d8d7", "g3e4", "h6g7", "e4f2",
            "g7h8", "c4d5", "h8g7", "d5b7", "g7h8", "b7c8", "d7e8", "f2e4", "h8d4", "c8e6", "d4e3",
            "e4d2", "e3d2", "e6d7", "e8f7", "d7c8", "d2h6", "c8h3", "h6g7", "h3e6", "f7g6", "e6f7",
            "g6h7",
        ],
    );
    assert_eq!(opp_bishops.outcome(), GameOutcome::Ongoing);

    let mut same_bishops = ChessGame::new();
    play_chess_moves(
        &mut same_bishops,
        &[
            "g2g4", "g7g5", "h2h4", "g5h4", "h1h4", "h7h5", "h4h5", "h8h5", "g4h5", "e7e5", "e2e4",
            "f7f5", "e4f5", "e5e4", "d2d4", "d7d6", "d4d5", "c8f5", "f2f4", "c7c5", "c2c4", "b7b5",
            "c4b5", "c5c4", "f1c4", "e4e3", "c1e3", "f5b1", "e3a7", "b1a2", "a7b8", "d8b8", "b5b6",
            "b8b6", "f4f5", "b6b2", "h5h6", "f8h6", "f5f6", "g8f6", "d1h5", "f6h5", "a1b1", "a2b1",
            "c4a2", "b2g2", "g1e2", "g2d5", "a2d5", "h6d2", "e1d2", "b1d3", "d5a8", "d3e2", "a8c6",
            "e8d8", "c6d5", "e2f1", "d5c6", "d6d5", "c6d5", "h5f4", "d5e4", "f4h5", "e4h7", "h5f6",
            "h7g6", "f6h5", "g6h5",
        ],
    );
    assert_eq!(
        same_bishops.outcome(),
        GameOutcome::Draw(DrawReason::InsufficientMaterial)
    );

    let mut kb_vs_k = ChessGame::new();
    play_chess_moves(
        &mut kb_vs_k,
        &[
            "g2g4", "g7g5", "h2h4", "g5h4", "h1h4", "h7h5", "h4h5", "h8h5", "g4h5", "e7e5", "e2e4",
            "f7f5", "e4f5", "e5e4", "d2d4", "d7d6", "d4d5", "c8f5", "f2f4", "c7c5", "c2c4", "b7b5",
            "c4b5", "c5c4", "f1c4", "e4e3", "c1e3", "f5b1", "a1b1", "a7a6", "b5a6", "a8a6", "c4a6",
            "d8h4", "e3f2", "h4f4", "d1f3", "f4f3", "g1f3", "f8h6", "b2b4", "h6c1", "b1c1", "g8h6",
            "b4b5", "h6g4", "b5b6", "g4f2", "e1f2", "b8c6", "c1c6", "e8e7", "c6d6", "e7d6", "a2a4",
            "d6d5", "a4a5", "d5c5", "h5h6", "c5c6", "b6b7", "c6c7", "h6h7", "c7b8", "f3d2", "b8a7",
            "d2b1", "a7b8", "b1d2", "b8a7", "d2f1", "a7b8", "a6d3", "b8b7", "a5a6", "b7b6", "a6a7",
            "b6a7", "d3c2", "a7b7", "c2f5", "b7c7", "f5e6", "c7d6", "f1d2", "d6e7", "d2b1", "e7f8",
            "b1d2", "f8g7", "d2b3", "g7h7", "e6d5", "h7g6", "d5c6", "g6f5", "c6b5", "f5f4", "b5d7",
            "f4e5", "d7e8", "e5d5", "b3a1", "d5c4", "a1c2", "c4c3", "c2e3", "c3d3", "e8b5", "d3e4",
            "b5c6", "e4d4", "c6a8", "d4d3", "e3d5", "d3d4", "d5c7", "d4c5", "a8c6", "c5d6", "c6d5",
            "d6c7",
        ],
    );
    assert_eq!(
        kb_vs_k.outcome(),
        GameOutcome::Draw(DrawReason::InsufficientMaterial)
    );

    let mut kn_vs_k = ChessGame::new();
    play_chess_moves(
        &mut kn_vs_k,
        &[
            "g2g4", "g7g5", "h2h4", "g5h4", "h1h4", "h7h5", "h4h5", "h8h5", "g4h5", "e7e5", "e2e4",
            "f7f5", "e4f5", "e5e4", "d2d4", "d7d6", "d4d5", "c8f5", "f2f4", "c7c5", "c2c4", "b7b5",
            "c4b5", "c5c4", "f1c4", "e4e3", "c1e3", "f5b1", "a1b1", "a7a6", "b5a6", "a8a6", "c4a6",
            "b8a6", "a2a4", "d8a5", "b2b4", "a6b4", "b1b4", "a5b4", "d1d2", "b4f4", "e3f4", "f8h6",
            "f4h6", "g8h6", "d2h6", "e8d7", "h6d6", "d7d6", "h5h6", "d6d5", "h6h7", "d5c4", "a4a5",
            "c4b5", "a5a6", "b5a6", "g1e2", "a6b6", "e2g3", "b6c7", "g3h5", "c7d7", "h5f4", "d7e7",
            "f4d3", "e7f7", "d3b2", "f7g6", "b2d3", "g6h7",
        ],
    );
    assert_eq!(
        kn_vs_k.outcome(),
        GameOutcome::Draw(DrawReason::InsufficientMaterial)
    );

    let mut k_vs_k = ChessGame::new();
    play_chess_moves(
        &mut k_vs_k,
        &[
            "g2g4", "g7g5", "h2h4", "g5h4", "h1h4", "h7h5", "h4h5", "h8h5", "g4h5", "e7e5", "e2e4",
            "f7f5", "e4f5", "e5e4", "d2d4", "d7d6", "d4d5", "c8f5", "f2f4", "c7c5", "c2c4", "b7b5",
            "c4b5", "c5c4", "f1c4", "e4e3", "c1e3", "f5b1", "a1b1", "a7a6", "b5a6", "a8a6", "c4a6",
            "b8a6", "a2a4", "d8a5", "b2b4", "a6b4", "b1b4", "a5b4", "d1d2", "b4f4", "e3f4", "f8h6",
            "f4h6", "g8h6", "d2h6", "e8d7", "h6d6", "d7d6", "h5h6", "d6d5", "h6h7", "d5c4", "a4a5",
            "c4b5", "a5a6", "b5a6", "g1e2", "a6b5", "e2g3", "b5c6", "g3h5", "c6d5", "h5f4", "d5d4",
            "f4d3", "d4d3", "e1d1", "d3d4", "d1e1", "d4e5", "e1d2", "e5f6", "d2e1", "f6g7", "e1d1",
            "g7h7",
        ],
    );
    assert_eq!(
        k_vs_k.outcome(),
        GameOutcome::Draw(DrawReason::InsufficientMaterial)
    );
}

#[test]
fn wire_protocol_roundtrip_all_variants() {
    let payloads = vec![
        WirePayload::Invite {
            game: GameKind::Caro,
            host_side: PlayerSide::First,
        },
        WirePayload::Accept {
            game: GameKind::Xiangqi,
        },
        WirePayload::Decline,
        WirePayload::Move {
            side: PlayerSide::First,
            mv: place(7, 7),
        },
        WirePayload::Move {
            side: PlayerSide::Second,
            mv: step_promo(sq("a2"), sq("a1"), Some(PromotionPiece::Knight)),
        },
        WirePayload::Resign {
            side: PlayerSide::Second,
        },
        WirePayload::DrawOffer {
            side: PlayerSide::First,
        },
        WirePayload::DrawResponse {
            side: PlayerSide::Second,
            accept: true,
        },
        WirePayload::DrawResponse {
            side: PlayerSide::First,
            accept: false,
        },
        WirePayload::RematchOffer {
            side: PlayerSide::First,
        },
        WirePayload::RematchAccept {
            side: PlayerSide::Second,
        },
    ];

    for (idx, payload) in payloads.into_iter().enumerate() {
        let packet = WirePacket {
            v: WIRE_VERSION,
            match_id: format!("match_id-{idx}"),
            seq: idx as u32,
            payload,
        };
        let encoded = match encode_packet(&packet) {
            Ok(s) => s,
            Err(e) => panic!("encode failed for variant {idx}: {e}"),
        };
        assert!(is_game_protocol_text(&encoded));
        let decoded = decode_packet(&encoded);
        assert_eq!(decoded, Some(packet));
    }
}

#[test]
fn wire_protocol_is_game_protocol_text_checks() {
    let packet = WirePacket {
        v: WIRE_VERSION,
        match_id: "valid-match_1".to_string(),
        seq: 1,
        payload: WirePayload::Decline,
    };
    let wire = match encode_packet(&packet) {
        Ok(s) => s,
        Err(e) => panic!("encode failed: {e}"),
    };
    assert!(is_game_protocol_text(&wire));
    assert!(is_game_protocol_text(&format!("  \n{wire}\t  ")));

    assert!(!is_game_protocol_text("Xin chào bạn"));
    assert!(!is_game_protocol_text(WIRE_PREFIX));
    assert!(!is_game_protocol_text(WIRE_SUFFIX));
    assert!(!is_game_protocol_text(&format!("hello {wire}")));
    assert!(!is_game_protocol_text(&format!("{wire} trailing")));
}

#[test]
fn wire_protocol_rejects_invalid_packets() {
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    use base64::Engine as _;

    let wrong_ver = WirePacket {
        v: WIRE_VERSION + 1,
        match_id: "abc".to_string(),
        seq: 0,
        payload: WirePayload::Decline,
    };
    assert!(encode_packet(&wrong_ver).is_err());
    if let Ok(raw) = serde_json::to_vec(&wrong_ver) {
        let wire = format!("{WIRE_PREFIX}{}{WIRE_SUFFIX}", URL_SAFE_NO_PAD.encode(raw));
        assert_eq!(decode_packet(&wire), None);
    }

    let oversized = format!(
        "{WIRE_PREFIX}{}{WIRE_SUFFIX}",
        "A".repeat(MAX_WIRE_BYTES + 10)
    );
    assert_eq!(decode_packet(&oversized), None);

    assert_eq!(
        decode_packet(&format!("{WIRE_PREFIX}!!!invalid!!!{WIRE_SUFFIX}")),
        None
    );

    let invalid_json_b64 = URL_SAFE_NO_PAD.encode(b"{not json");
    assert_eq!(
        decode_packet(&format!("{WIRE_PREFIX}{invalid_json_b64}{WIRE_SUFFIX}")),
        None
    );

    assert_eq!(decode_packet(&format!("{WIRE_PREFIX}{WIRE_SUFFIX}")), None);

    let max_valid = WirePacket {
        v: WIRE_VERSION,
        match_id: "a".repeat(64),
        seq: 1,
        payload: WirePayload::Decline,
    };
    assert!(encode_packet(&max_valid).is_ok());

    for bad_id in ["", "../bad", "has space", &"x".repeat(65)] {
        let pkt = WirePacket {
            v: WIRE_VERSION,
            match_id: bad_id.to_string(),
            seq: 1,
            payload: WirePayload::Decline,
        };
        assert!(encode_packet(&pkt).is_err(), "expected {bad_id:?} rejected");
        if let Ok(raw) = serde_json::to_vec(&pkt) {
            let wire = format!("{WIRE_PREFIX}{}{WIRE_SUFFIX}", URL_SAFE_NO_PAD.encode(raw));
            assert_eq!(
                decode_packet(&wire),
                None,
                "expected decode rejection for {bad_id:?}"
            );
        }
    }
}

#[test]
fn strip_game_messages_from_thread_filters_sorts_and_sanitizes_preview() {
    let p1 = match encode_packet(&WirePacket {
        v: WIRE_VERSION,
        match_id: "m1".to_string(),
        seq: 2,
        payload: WirePayload::Decline,
    }) {
        Ok(s) => s,
        Err(e) => panic!("encode failed: {e}"),
    };
    let p2 = match encode_packet(&WirePacket {
        v: WIRE_VERSION,
        match_id: "m1".to_string(),
        seq: 1,
        payload: WirePayload::Accept {
            game: GameKind::Caro,
        },
    }) {
        Ok(s) => s,
        Err(e) => panic!("encode failed: {e}"),
    };
    let malformed = format!("{WIRE_PREFIX}!!!broken!!!{WIRE_SUFFIX}");

    let mut thread = Thread {
        id: "100".to_string(),
        preview: p1.clone(),
        messages: vec![
            ChatMessage {
                id: "real-1".to_string(),
                text: "Chào bạn".to_string(),
                ts: 10,
                ..Default::default()
            },
            ChatMessage {
                id: "g-late".to_string(),
                text: p1,
                ts: 20,
                ..Default::default()
            },
            ChatMessage {
                id: "g-early".to_string(),
                text: p2,
                ts: 20,
                ..Default::default()
            },
            ChatMessage {
                id: "g-bad".to_string(),
                text: malformed,
                ts: 25,
                ..Default::default()
            },
            ChatMessage {
                id: "real-2".to_string(),
                text: "Tin thật cuối".to_string(),
                ts: 30,
                ..Default::default()
            },
        ],
        ..Default::default()
    };

    let extracted = strip_game_messages_from_thread(&mut thread);
    assert_eq!(thread.messages.len(), 2);
    assert_eq!(thread.messages[0].id, "real-1");
    assert_eq!(thread.messages[1].id, "real-2");
    assert_eq!(thread.preview, "Tin thật cuối");
    assert_eq!(extracted.len(), 2);
    assert_eq!(extracted[0].packet.seq, 1);
    assert_eq!(extracted[1].packet.seq, 2);

    let mut only_game = Thread {
        id: "101".to_string(),
        preview: format!("{WIRE_PREFIX}bad{WIRE_SUFFIX}"),
        messages: vec![ChatMessage {
            id: "g-only".to_string(),
            text: format!("{WIRE_PREFIX}bad{WIRE_SUFFIX}"),
            ts: 50,
            ..Default::default()
        }],
        ..Default::default()
    };
    let extracted_empty = strip_game_messages_from_thread(&mut only_game);
    assert!(only_game.messages.is_empty());
    assert!(extracted_empty.is_empty());
    assert_eq!(only_game.preview, "");
}

#[test]
fn p2p_caro_full_match_five_in_a_row() {
    let tid = "peer-caro-1";
    let mut alice = BoardGamePluginState::new();
    let mut bob = BoardGamePluginState::new();
    let mut ts = 1000;
    let mut mid = 0;

    assert!(alice
        .create_invite(tid, "Bob", false, GameKind::Caro, PlayerSide::First)
        .is_ok());
    relay_outbound(&mut alice, &mut bob, tid, "Alice", false, &mut ts, &mut mid);
    assert!(bob.pending_invite(tid).is_some());

    assert!(bob.accept_invite(tid).is_ok());
    relay_outbound(&mut bob, &mut alice, tid, "Bob", false, &mut ts, &mut mid);
    assert_eq!(
        alice.active_session(tid).map(|s| s.phase),
        Some(SessionPhase::Playing)
    );
    assert_eq!(
        bob.active_session(tid).map(|s| s.phase),
        Some(SessionPhase::Playing)
    );

    let pairs = [
        ((7, 2), (8, 2)),
        ((7, 3), (8, 3)),
        ((7, 4), (8, 4)),
        ((7, 5), (8, 5)),
    ];
    for ((ar, ac), (br, bc)) in pairs {
        assert!(alice.make_local_move(tid, place(ar, ac)).is_ok());
        relay_outbound(&mut alice, &mut bob, tid, "Alice", false, &mut ts, &mut mid);
        assert!(bob.make_local_move(tid, place(br, bc)).is_ok());
        relay_outbound(&mut bob, &mut alice, tid, "Bob", false, &mut ts, &mut mid);
    }

    assert!(alice.make_local_move(tid, place(7, 6)).is_ok());
    relay_outbound(&mut alice, &mut bob, tid, "Alice", false, &mut ts, &mut mid);

    for peer in [&alice, &bob] {
        let s = match peer.active_session(tid) {
            Some(s) => s,
            None => panic!("expected active session"),
        };
        assert_eq!(s.phase, SessionPhase::Finished);
        assert_eq!(s.selected_cell, None);
        assert_eq!(
            s.effective_outcome(),
            GameOutcome::Won {
                winner: PlayerSide::First,
                reason: WinReason::FiveInARow,
            }
        );
    }
}

#[test]
fn p2p_xiangqi_exchange_and_resign() {
    let tid = "peer-xq-1";
    let mut alice = BoardGamePluginState::new();
    let mut bob = BoardGamePluginState::new();
    let mut ts = 2000;
    let mut mid = 100;

    assert!(alice
        .create_invite(tid, "Bob", false, GameKind::Xiangqi, PlayerSide::First)
        .is_ok());
    relay_outbound(&mut alice, &mut bob, tid, "Alice", false, &mut ts, &mut mid);
    assert!(bob.accept_invite(tid).is_ok());
    relay_outbound(&mut bob, &mut alice, tid, "Bob", false, &mut ts, &mut mid);

    assert!(alice
        .make_local_move(tid, step(pos(7, 1), pos(7, 4)))
        .is_ok());
    relay_outbound(&mut alice, &mut bob, tid, "Alice", false, &mut ts, &mut mid);
    assert!(bob.make_local_move(tid, step(pos(0, 1), pos(2, 2))).is_ok());
    relay_outbound(&mut bob, &mut alice, tid, "Bob", false, &mut ts, &mut mid);

    assert!(bob.resign(tid).is_ok());
    relay_outbound(&mut bob, &mut alice, tid, "Bob", false, &mut ts, &mut mid);

    for peer in [&alice, &bob] {
        let s = match peer.active_session(tid) {
            Some(s) => s,
            None => panic!("expected xiangqi session"),
        };
        assert_eq!(s.phase, SessionPhase::Finished);
        assert_eq!(
            s.effective_outcome(),
            GameOutcome::Won {
                winner: PlayerSide::First,
                reason: WinReason::Resign,
            }
        );
    }
}

#[test]
fn p2p_chess_draw_agreement_and_rematch_swaps_sides() {
    let tid = "peer-chess-1";
    let mut alice = BoardGamePluginState::new();
    let mut bob = BoardGamePluginState::new();
    let mut ts = 3000;
    let mut mid = 200;

    assert!(alice
        .create_invite(tid, "Bob", false, GameKind::Chess, PlayerSide::First)
        .is_ok());
    relay_outbound(&mut alice, &mut bob, tid, "Alice", false, &mut ts, &mut mid);
    assert!(bob.accept_invite(tid).is_ok());
    relay_outbound(&mut bob, &mut alice, tid, "Bob", false, &mut ts, &mut mid);

    assert!(alice.make_local_move(tid, step(sq("e2"), sq("e4"))).is_ok());
    relay_outbound(&mut alice, &mut bob, tid, "Alice", false, &mut ts, &mut mid);
    assert!(bob.make_local_move(tid, step(sq("e7"), sq("e5"))).is_ok());
    relay_outbound(&mut bob, &mut alice, tid, "Bob", false, &mut ts, &mut mid);

    assert!(alice.offer_draw(tid).is_ok());
    relay_outbound(&mut alice, &mut bob, tid, "Alice", false, &mut ts, &mut mid);
    assert!(bob.respond_draw(tid, true).is_ok());
    relay_outbound(&mut bob, &mut alice, tid, "Bob", false, &mut ts, &mut mid);

    for peer in [&alice, &bob] {
        let s = match peer.active_session(tid) {
            Some(s) => s,
            None => panic!("expected chess session"),
        };
        assert_eq!(s.phase, SessionPhase::Finished);
        assert_eq!(
            s.effective_outcome(),
            GameOutcome::Draw(DrawReason::Agreement)
        );
    }

    assert!(alice.request_rematch(tid).is_ok());
    relay_outbound(&mut alice, &mut bob, tid, "Alice", false, &mut ts, &mut mid);
    assert!(bob.accept_rematch(tid).is_ok());
    relay_outbound(&mut bob, &mut alice, tid, "Bob", false, &mut ts, &mut mid);

    let a_session = match alice.active_session(tid) {
        Some(s) => s,
        None => panic!("expected alice rematch session"),
    };
    let b_session = match bob.active_session(tid) {
        Some(s) => s,
        None => panic!("expected bob rematch session"),
    };
    assert_eq!(a_session.phase, SessionPhase::Playing);
    assert_eq!(b_session.phase, SessionPhase::Playing);
    assert_eq!(a_session.local_side, PlayerSide::Second);
    assert_eq!(b_session.local_side, PlayerSide::First);
    assert_eq!(a_session.board.move_count(), 0);
    assert_eq!(b_session.board.move_count(), 0);
    assert_eq!(a_session.effective_outcome(), GameOutcome::Ongoing);
    assert_eq!(b_session.effective_outcome(), GameOutcome::Ongoing);
}

#[test]
fn p2p_ignores_outgoing_echo_duplicates_and_history() {
    let tid = "peer-filter-1";
    let mut alice = BoardGamePluginState::new();
    let mut bob = BoardGamePluginState::new();
    assert!(alice
        .create_invite(tid, "Bob", false, GameKind::Caro, PlayerSide::First)
        .is_ok());
    let inv_wire = alice.drain_outbound()[0].wire_text.clone();

    let extract = |id: &str, wire: &str, is_outgoing: bool| {
        let mut t = Thread {
            id: tid.to_string(),
            messages: vec![ChatMessage {
                id: id.to_string(),
                text: wire.to_string(),
                ts: 100,
                is_outgoing,
                ..Default::default()
            }],
            ..Default::default()
        };
        strip_game_messages_from_thread(&mut t)
    };

    bob.ingest_extracted(
        tid,
        "Alice",
        false,
        extract("hist-1", &inv_wire, false),
        false,
    );
    assert!(bob.pending_invite(tid).is_none());

    bob.ingest_extracted(
        tid,
        "Alice",
        false,
        extract("echo-1", &inv_wire, true),
        true,
    );
    assert!(bob.pending_invite(tid).is_none());

    bob.ingest_extracted(
        tid,
        "Alice",
        false,
        extract("live-1", &inv_wire, false),
        true,
    );
    assert!(bob.pending_invite(tid).is_some());
    assert!(bob.accept_invite(tid).is_ok());
    let mut ts = 200;
    let mut mid = 10;
    relay_outbound(&mut bob, &mut alice, tid, "Bob", false, &mut ts, &mut mid);

    assert!(alice.make_local_move(tid, place(7, 7)).is_ok());
    let mv_wire = alice.drain_outbound()[0].wire_text.clone();
    bob.ingest_extracted(tid, "Alice", false, extract("mv-1", &mv_wire, false), true);
    bob.ingest_extracted(tid, "Alice", false, extract("mv-1", &mv_wire, false), true);
    let b_moves = bob.active_session(tid).map(|s| s.board.move_count());
    assert_eq!(b_moves, Some(1));
}

#[test]
fn p2p_cancel_decline_and_reset_on_logout() {
    let tid = "peer-life-1";
    let mut alice = BoardGamePluginState::new();
    let mut bob = BoardGamePluginState::new();
    let mut ts = 4000;
    let mut mid = 300;

    assert!(alice
        .create_invite(tid, "Bob", false, GameKind::Caro, PlayerSide::First)
        .is_ok());
    assert_eq!(alice.open_window_thread(), Some(tid));
    relay_outbound(&mut alice, &mut bob, tid, "Alice", false, &mut ts, &mut mid);
    assert!(bob.pending_invite(tid).is_some());

    alice.cancel_invite(tid);
    assert!(alice.active_session(tid).is_none());
    assert_eq!(alice.open_window_thread(), None);
    relay_outbound(&mut alice, &mut bob, tid, "Alice", false, &mut ts, &mut mid);
    assert!(bob.pending_invite(tid).is_none());

    assert!(alice
        .create_invite(tid, "Bob", false, GameKind::Chess, PlayerSide::First)
        .is_ok());
    relay_outbound(&mut alice, &mut bob, tid, "Alice", false, &mut ts, &mut mid);
    assert!(bob.decline_invite(tid).is_ok());
    assert!(bob.pending_invite(tid).is_none());
    relay_outbound(&mut bob, &mut alice, tid, "Bob", false, &mut ts, &mut mid);
    assert!(alice.active_session(tid).is_none());

    assert!(alice
        .create_invite(tid, "Bob", false, GameKind::Caro, PlayerSide::First)
        .is_ok());
    alice.reset_on_logout();
    assert!(alice.active_session(tid).is_none());
    assert!(alice.pending_invite(tid).is_none());
    assert_eq!(alice.open_window_thread(), None);
    assert!(alice.drain_outbound().is_empty());
    assert!(alice.drain_toasts().is_empty());
}

#[test]
fn extension_registry_registers_builtin_board_games_and_prevents_shadowing() {
    let tmp = match tempfile::tempdir() {
        Ok(d) => d,
        Err(e) => panic!("failed to create tempdir: {e}"),
    };
    let ext_dir = tmp.path().join("extensions");
    let themes_dir = tmp.path().join("themes");
    let fake_dir = ext_dir.join("fake-board-games");
    assert!(std::fs::create_dir_all(&fake_dir).is_ok());
    let manifest = format!(
        r#"{{
            "manifest_version": 1,
            "id": "{BUILTIN_BOARD_GAMES_PLUGIN_ID}",
            "name": "Fake Shadow",
            "tier": "declarative"
        }}"#
    );
    assert!(std::fs::write(fake_dir.join("manifest.json"), manifest).is_ok());

    let mut state = ExtensionStateStore::default();
    let reg = ExtensionRegistry::discover(&ext_dir, &themes_dir, &mut state);
    let matches: Vec<_> = reg
        .extensions
        .iter()
        .filter(|e| e.manifest.id == BUILTIN_BOARD_GAMES_PLUGIN_ID)
        .collect();
    assert_eq!(
        matches.len(),
        1,
        "external extension must not shadow builtin"
    );
    assert!(matches[0].builtin);
    assert!(matches[0].enabled);

    state.disable(BUILTIN_BOARD_GAMES_PLUGIN_ID);
    let reg_disabled = ExtensionRegistry::discover(&ext_dir, &themes_dir, &mut state);
    let entry = reg_disabled
        .extensions
        .iter()
        .find(|e| e.manifest.id == BUILTIN_BOARD_GAMES_PLUGIN_ID);
    assert!(entry.is_some());
    assert!(entry.is_some_and(|e| e.builtin && !e.enabled));
}

#[test]
fn sqlite_hydrate_thread_summaries_skips_hidden_game_packets() {
    let mut db = match MessageStore::open(":memory:") {
        Ok(s) => s,
        Err(e) => panic!("failed to open in-memory store: {e}"),
    };
    let packet_wire = match encode_packet(&WirePacket {
        v: WIRE_VERSION,
        match_id: "sqlite-m1".to_string(),
        seq: 1,
        payload: WirePayload::Invite {
            game: GameKind::Caro,
            host_side: PlayerSide::First,
        },
    }) {
        Ok(s) => s,
        Err(e) => panic!("encode failed: {e}"),
    };

    let t1 = "1000000000000000001";
    assert!(db
        .upsert_thread(&StoredThread {
            thread_id: t1.to_string(),
            name: "Alice".to_string(),
            last_ts: 2000,
            ..Default::default()
        })
        .is_ok());
    assert!(db
        .upsert_message(&StoredMessage {
            msg_id: "m-real".to_string(),
            thread_id: t1.to_string(),
            sender_id: "u1".to_string(),
            sender_name: "Alice".to_string(),
            text: "Tin nhắn thật".to_string(),
            msg_type: "text".to_string(),
            ts: 1000,
            is_outgoing: false,
            raw_json: "{}".to_string(),
        })
        .is_ok());
    assert!(db
        .upsert_message(&StoredMessage {
            msg_id: "m-game".to_string(),
            thread_id: t1.to_string(),
            sender_id: "u1".to_string(),
            sender_name: "Alice".to_string(),
            text: packet_wire.clone(),
            msg_type: "text".to_string(),
            ts: 2000,
            is_outgoing: false,
            raw_json: "{}".to_string(),
        })
        .is_ok());

    let t2 = "1000000000000000002";
    assert!(db
        .upsert_thread(&StoredThread {
            thread_id: t2.to_string(),
            name: "Bob".to_string(),
            last_ts: 3000,
            ..Default::default()
        })
        .is_ok());
    assert!(db
        .upsert_message(&StoredMessage {
            msg_id: "m-game-only".to_string(),
            thread_id: t2.to_string(),
            sender_id: "u2".to_string(),
            sender_name: "Bob".to_string(),
            text: packet_wire,
            msg_type: "text".to_string(),
            ts: 3000,
            is_outgoing: false,
            raw_json: "{}".to_string(),
        })
        .is_ok());

    let mut threads = Vec::new();
    assert!(db.hydrate_thread_summaries(&mut threads).is_ok());

    let s1 = threads.iter().find(|t| t.id == t1);
    assert!(s1.is_some());
    assert_eq!(s1.map(|t| t.preview.as_str()), Some("Tin nhắn thật"));

    let s2 = threads.iter().find(|t| t.id == t2);
    assert!(s2.is_some());
    assert!(!s2.is_some_and(|t| t.preview.contains(WIRE_PREFIX)));
}
