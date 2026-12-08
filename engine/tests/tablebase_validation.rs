use std::path::Path;

use makhos_engine::tablebase::{Config, Tablebase, TbValue, Wdl};
use makhos_engine::{legal_moves, Position, Side};

fn next_rand(state: &mut u64) -> u64 {
    *state = state
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    *state >> 33
}

fn random_position(state: &mut u64, pieces: usize) -> Option<Position> {
    for _ in 0..2000 {
        let mut chosen = Vec::with_capacity(pieces);
        while chosen.len() < pieces {
            let cell = (next_rand(state) % 64) as usize;
            let dark = (cell / 8 + cell % 8) % 2 == 1;
            if dark && !chosen.contains(&cell) {
                chosen.push(cell);
            }
        }

        let light_count = 1 + (next_rand(state) as usize % (pieces - 1));
        let mut cells = [0i8; 64];
        let mut legal = true;

        for (index, &cell) in chosen.iter().enumerate() {
            let light = index < light_count;
            let king = next_rand(state) % 2 == 1;
            let code = match (light, king) {
                (true, true) => 2,
                (true, false) => 1,
                (false, true) => -2,
                (false, false) => -1,
            };
            if code == 1 && cell / 8 == 7 {
                legal = false;
                break;
            }
            if code == -1 && cell / 8 == 0 {
                legal = false;
                break;
            }
            cells[cell] = code;
        }
        if !legal {
            continue;
        }

        let side = if next_rand(state) % 2 == 0 {
            Side::Light
        } else {
            Side::Dark
        };
        if let Ok(position) = Position::from_cells(&cells, side) {
            if Config::of(&position).is_some() {
                return Some(position);
            }
        }
    }
    None
}

fn child_value(tablebase: &Tablebase, position: &Position) -> Result<TbValue, String> {
    let (light, dark) = position.piece_counts();
    if light == 0 || dark == 0 {
        return Ok(TbValue {
            wdl: Wdl::Loss,
            plies: 0,
        });
    }
    tablebase
        .probe(position)
        .ok_or_else(|| "child not covered".to_string())
}

fn check_consistency(tablebase: &Tablebase, position: &Position) -> Result<(), String> {
    let value = tablebase
        .probe(position)
        .ok_or_else(|| "position not covered".to_string())?;
    let moves = legal_moves(position);

    if moves.is_empty() {
        return if value.wdl == Wdl::Loss && value.plies == 0 {
            Ok(())
        } else {
            Err(format!("terminal position has {:?}", value))
        };
    }

    let mut children = Vec::with_capacity(moves.len());
    for &mv in moves.iter() {
        let child = position.apply(&mv);
        children.push(child_value(tablebase, &child)?);
    }

    match value.wdl {
        Wdl::Win => {
            let shortest = children
                .iter()
                .filter(|child| child.wdl == Wdl::Loss)
                .map(|child| child.plies.saturating_add(1))
                .min();
            if shortest != Some(value.plies) {
                return Err(format!(
                    "win in {} has shortest child win {:?}",
                    value.plies, shortest
                ));
            }
        }
        Wdl::Loss => {
            if children.iter().any(|child| child.wdl != Wdl::Win) {
                return Err("loss has a non-winning child".to_string());
            }
            let longest = children
                .iter()
                .map(|child| child.plies.saturating_add(1))
                .max();
            if longest != Some(value.plies) {
                return Err(format!(
                    "loss in {} has longest child win {:?}",
                    value.plies, longest
                ));
            }
        }
        Wdl::Draw => {
            if !children.iter().any(|child| child.wdl == Wdl::Draw) {
                return Err("draw has no drawing child".to_string());
            }
        }
    }

    Ok(())
}

#[test]
fn generated_tablebases_are_self_consistent() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../data/tablebases");
    let dir = dir.as_path();
    if !dir.join("tb-1-0-0-1.bin").exists() {
        eprintln!("skipping: generate tablebases with `makhos-tablegen data/tablebases 4`");
        return;
    }

    let tablebase = Tablebase::open(dir);
    let mut state = 0x1234_5678_9abc_def0u64;
    let mut checked = 0;

    for _ in 0..10_000 {
        let pieces = 2 + (next_rand(&mut state) as usize % 3);
        let Some(position) = random_position(&mut state, pieces) else {
            continue;
        };
        if tablebase.probe(&position).is_none() {
            continue;
        }
        if let Err(error) = check_consistency(&tablebase, &position) {
            panic!("inconsistent position {:?}: {error}", position);
        }
        checked += 1;
        if checked >= 1_000 {
            break;
        }
    }

    assert!(checked >= 500, "only checked {checked} positions");
    println!("checked {checked} random tablebase positions");
}
