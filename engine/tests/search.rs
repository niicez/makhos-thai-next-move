use makhos_engine::{
    best_move, DrawReason, Limits, Position, SearchStatus, Side,
};

fn board(placements: &[(usize, i8)]) -> [i8; 64] {
    let mut cells = [0i8; 64];
    for &(cell, code) in placements {
        cells[cell] = code;
    }
    cells
}

#[test]
fn finds_forced_triple_capture() {
    let cells = board(&[(8, 1), (17, -1), (35, -1), (53, -1)]);
    let position = Position::from_cells(&cells, Side::Light).unwrap();
    let result = best_move(
        &position,
        &[],
        Limits {
            max_nodes: 500_000,
            max_depth: 8,
            threads: 1,
        },
        None,
    );

    assert_eq!(result.status, SearchStatus::Ok);
    let best = result.best.expect("best move");
    assert_eq!(best.caps_len, 3);
    assert!(best.promotes);
    assert!(result.score > 900_000, "forced win score: {}", result.score);
}

#[test]
fn start_position_searches_within_budget() {
    let position = Position::start();
    let result = best_move(
        &position,
        &[],
        Limits {
            max_nodes: 2_000_000,
            max_depth: 64,
            threads: 1,
        },
        None,
    );

    assert_eq!(result.status, SearchStatus::Ok);
    assert!(result.best.is_some());
    assert!(
        result.nodes <= 2_000_000,
        "node budget exceeded: {}",
        result.nodes
    );
}

#[test]
fn parallel_search_stays_within_budget() {
    let position = Position::start();
    let result = best_move(
        &position,
        &[],
        Limits {
            max_nodes: 1_000_000,
            max_depth: 64,
            threads: 4,
        },
        None,
    );

    assert_eq!(result.status, SearchStatus::Ok);
    assert!(result.best.is_some());
    assert!(
        result.depth >= 1,
        "parallel search completed no depth: {}",
        result.depth
    );
    assert!(
        result.nodes <= 1_000_000,
        "node budget exceeded: {}",
        result.nodes
    );
}

#[test]
fn no_progress_is_a_draw() {
    let mut position = Position::start();
    position.no_progress = 80;
    let result = best_move(
        &position,
        &[],
        Limits {
            max_nodes: 200_000,
            max_depth: 8,
            threads: 1,
        },
        None,
    );
    assert_eq!(
        result.status,
        SearchStatus::Draw(DrawReason::NoProgress)
    );
}

#[test]
fn threefold_is_a_draw() {
    let position = Position::start();
    let key = position.key();
    let result = best_move(
        &position,
        &[key, key],
        Limits {
            max_nodes: 200_000,
            max_depth: 8,
            threads: 1,
        },
        None,
    );
    assert_eq!(result.status, SearchStatus::Draw(DrawReason::Threefold));
}

#[test]
fn no_legal_moves_is_game_over() {
    let cells = board(&[(62, -2), (8, -1)]);
    let position = Position::from_cells(&cells, Side::Light).unwrap();
    let result = best_move(
        &position,
        &[],
        Limits {
            max_nodes: 200_000,
            max_depth: 8,
            threads: 1,
        },
        None,
    );
    assert_eq!(result.status, SearchStatus::GameOver);
}
