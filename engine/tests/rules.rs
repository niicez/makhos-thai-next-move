use makhos_engine::{cell_index, legal_moves, Position, Side};

fn board(placements: &[(usize, i8)]) -> [i8; 64] {
    let mut cells = [0i8; 64];
    for &(cell, code) in placements {
        cells[cell] = code;
    }
    cells
}

#[test]
fn start_position_has_eight_pieces_per_side() {
    assert_eq!(Position::start().piece_counts(), (8, 8));
}

#[test]
fn forced_triple_capture_promotes() {
    // Light man a7; dark men b6, d4, f2.
    let cells = board(&[(8, 1), (17, -1), (35, -1), (53, -1)]);
    let position = Position::from_cells(&cells, Side::Light).unwrap();
    let moves = legal_moves(&position);

    assert_eq!(moves.len(), 1, "capture is compulsory");
    let mv = moves[0];
    assert_eq!(mv.caps_len, 3);
    assert_eq!(mv.path_len, 3);
    assert!(mv.promotes);

    let after = position.apply(&mv);
    let g1 = makhos_engine::types::sq_from_rc(7, 6).unwrap();
    assert_eq!(after.squares[g1 as usize], makhos_engine::types::L_KING);
}

#[test]
fn king_must_land_immediately_behind() {
    // Light king a7; dark man c5. The only capture lands on d4.
    let cells = board(&[(8, 2), (26, -1)]);
    let position = Position::from_cells(&cells, Side::Light).unwrap();
    let moves = legal_moves(&position);

    assert_eq!(moves.len(), 1);
    let mv = moves[0];
    assert_eq!(mv.caps_len, 1);
    assert_eq!(cell_index(mv.dest()), 35);
}

#[test]
fn blocked_landing_forbids_king_capture() {
    // A dark man occupies d4, the square immediately behind c5.
    let cells = board(&[(8, 2), (26, -1), (35, -1)]);
    let position = Position::from_cells(&cells, Side::Light).unwrap();
    let moves = legal_moves(&position);

    assert!(moves.iter().all(|mv| mv.caps_len == 0));
}

#[test]
fn promotion_ends_capture_chain() {
    // Light man e3 captures f2 and promotes on g1. A king would be able to
    // capture d4 afterwards, but promotion must stop the chain.
    let cells = board(&[(44, 1), (53, -1), (35, -1)]);
    let position = Position::from_cells(&cells, Side::Light).unwrap();
    let moves = legal_moves(&position);

    assert_eq!(moves.len(), 1);
    let mv = moves[0];
    assert_eq!(mv.caps_len, 1);
    assert_eq!(mv.path_len, 1);
    assert!(mv.promotes);
}

#[test]
fn men_do_not_capture_backward() {
    // Light man c5; dark man b6 is behind it.
    let cells = board(&[(26, 1), (17, -1)]);
    let position = Position::from_cells(&cells, Side::Light).unwrap();
    let moves = legal_moves(&position);

    assert!(moves.iter().all(|mv| mv.caps_len == 0));
}

#[test]
fn side_with_no_pieces_has_no_moves() {
    let cells = board(&[(62, -2), (8, -1)]);
    let position = Position::from_cells(&cells, Side::Light).unwrap();
    assert!(legal_moves(&position).is_empty());
}

#[test]
fn light_square_pieces_are_rejected() {
    let cells = board(&[(0, 1)]);
    assert!(Position::from_cells(&cells, Side::Light).is_err());
}
