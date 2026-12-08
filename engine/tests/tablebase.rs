use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use makhos_engine::tablebase::{self, pack_key, Config, Tablebase, Wdl};
use makhos_engine::{best_move, Limits, Position, SearchSource, SearchStatus, Side};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!(
        "makhos-tb-{name}-{}-{nanos}",
        std::process::id()
    ))
}

#[test]
fn generates_two_piece_tables_and_probes_a_draw() {
    let dir = temp_dir("2");
    let stats = tablebase::generate_up_to(&dir, 2).expect("generate");
    assert!(stats.configs >= 1);

    let tablebase = Tablebase::open(&dir);

    // Light king a7 (cell 8), Dark king g1 (cell 62), Light to move.
    let mut cells = [0i8; 64];
    cells[8] = 2;
    cells[62] = -2;
    let position = Position::from_cells(&cells, Side::Light).unwrap();

    let value = tablebase
        .probe(&position)
        .expect("position covered by the 2-piece tablebase");
    assert_eq!(value.wdl, Wdl::Draw);

    let result = best_move(
        &position,
        &[],
        Limits {
            max_nodes: 100_000,
            max_depth: 8,
            threads: 1,
        },
        Some(&tablebase),
    );
    assert_eq!(result.status, SearchStatus::Ok);
    assert_eq!(result.source, SearchSource::Tablebase);
    assert!(result.proven);
    assert_eq!(result.score, 0);
    assert!(result.best.is_some());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn missing_tables_return_none() {
    let dir = temp_dir("empty");
    let tablebase = Tablebase::open(&dir);
    let position = Position::start();
    assert!(tablebase.probe(&position).is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn key_is_independent_of_placement_order() {
    let mut first = [0i8; 64];
    first[8] = 2;
    first[62] = -2;

    let mut second = [0i8; 64];
    second[62] = -2;
    second[8] = 2;

    let a = Position::from_cells(&first, Side::Light).unwrap();
    let b = Position::from_cells(&second, Side::Light).unwrap();
    assert_eq!(pack_key(&a), pack_key(&b));
}

#[test]
fn config_rejects_large_and_illegal_positions() {
    let start = Position::start();
    assert!(Config::of(&start).is_none(), "16 pieces are not covered");

    let mut cells = [0i8; 64];
    cells[62] = 1; // Light man on g1, its promotion row
    cells[8] = -2;
    let illegal = Position::from_cells(&cells, Side::Light).unwrap();
    assert!(Config::of(&illegal).is_none());
}
