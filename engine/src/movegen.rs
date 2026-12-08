use arrayvec::ArrayVec;

use crate::position::Position;
use crate::types::*;

pub const MAX_MOVES: usize = 128;
pub type MoveList = ArrayVec<Move, MAX_MOVES>;

/// All legal moves. Captures are compulsory, so if any capture chain exists
/// only capture chains are returned. There is no maximum-capture rule.
pub fn legal_moves(position: &Position) -> MoveList {
    let mut captures = MoveList::new();
    generate_captures(position, &mut captures);
    if !captures.is_empty() {
        return captures;
    }
    generate_quiet(position)
}

fn generate_captures(position: &Position, list: &mut MoveList) {
    for sq in 0..NSQ {
        let piece = position.squares[sq];
        if piece == EMPTY || side_of(piece) != Some(position.side) {
            continue;
        }
        let mut path = [0u8; MAX_PATH];
        let mut captured = [0u8; MAX_PATH];
        let origin = sq as u8;
        if is_king(piece) {
            generate_king_captures(
                position, origin, origin, &mut path, 0, &mut captured, 0, 0, list,
            );
        } else {
            generate_man_captures(
                position, origin, origin, &mut path, 0, &mut captured, 0, 0, list,
            );
        }
    }
}

/// A square is free for a capture chain if it is empty, has already been
/// captured (captured pieces are removed immediately), or is the moving
/// piece's origin (vacated after its first jump).
fn is_free(position: &Position, sq: u8, captured_mask: u32, origin: u8) -> bool {
    sq == origin || position.squares[sq as usize] == EMPTY || (captured_mask & (1u32 << sq)) != 0
}

fn forward_dirs(side: Side) -> [usize; 2] {
    match side {
        // SW, SE: row increases.
        Side::Light => [2, 3],
        // NW, NE: row decreases.
        Side::Dark => [0, 1],
    }
}

fn make_move(
    from: u8,
    path: &[u8; MAX_PATH],
    path_len: usize,
    captured: &[u8; MAX_PATH],
    caps_len: usize,
    promotes: bool,
) -> Move {
    let mut mv = Move::EMPTY;
    mv.from = from;
    mv.path[..path_len].copy_from_slice(&path[..path_len]);
    mv.path_len = path_len as u8;
    mv.captured[..caps_len].copy_from_slice(&captured[..caps_len]);
    mv.caps_len = caps_len as u8;
    mv.promotes = promotes;
    mv
}

#[allow(clippy::too_many_arguments)]
fn generate_man_captures(
    position: &Position,
    origin: u8,
    from: u8,
    path: &mut [u8; MAX_PATH],
    path_len: usize,
    captured: &mut [u8; MAX_PATH],
    caps_len: usize,
    captured_mask: u32,
    list: &mut MoveList,
) {
    let mut extended = false;

    for &dir in forward_dirs(position.side).iter() {
        let Some(over) = neighbor(from, dir) else {
            continue;
        };
        let over_piece = position.squares[over as usize];
        if over_piece == EMPTY || side_of(over_piece) == Some(position.side) {
            continue;
        }
        if captured_mask & (1u32 << over) != 0 {
            continue;
        }
        let Some(land) = neighbor(over, dir) else {
            continue;
        };
        if !is_free(position, land, captured_mask, origin) {
            continue;
        }

        path[path_len] = land;
        captured[caps_len] = over;
        let new_mask = captured_mask | (1u32 << over);

        // Promotion ends the move immediately, even mid-chain.
        if row_of(land) == promotion_row(position.side) {
            list.push(make_move(
                origin,
                path,
                path_len + 1,
                captured,
                caps_len + 1,
                true,
            ));
        } else {
            generate_man_captures(
                position,
                origin,
                land,
                path,
                path_len + 1,
                captured,
                caps_len + 1,
                new_mask,
                list,
            );
        }
        extended = true;
    }

    if !extended && path_len > 0 {
        list.push(make_move(
            origin, path, path_len, captured, caps_len, false,
        ));
    }
}

#[allow(clippy::too_many_arguments)]
fn generate_king_captures(
    position: &Position,
    origin: u8,
    from: u8,
    path: &mut [u8; MAX_PATH],
    path_len: usize,
    captured: &mut [u8; MAX_PATH],
    caps_len: usize,
    captured_mask: u32,
    list: &mut MoveList,
) {
    let mut extended = false;

    for dir in 0..4 {
        let mut cursor = from;
        loop {
            let Some(next) = neighbor(cursor, dir) else {
                break;
            };
            if is_free(position, next, captured_mask, origin) {
                cursor = next;
                continue;
            }

            // The first blocked square on the ray.
            let piece = position.squares[next as usize];
            if side_of(piece) != Some(position.side) && captured_mask & (1u32 << next) == 0 {
                if let Some(land) = neighbor(next, dir) {
                    if is_free(position, land, captured_mask, origin) {
                        path[path_len] = land;
                        captured[caps_len] = next;
                        let new_mask = captured_mask | (1u32 << next);
                        generate_king_captures(
                            position,
                            origin,
                            land,
                            path,
                            path_len + 1,
                            captured,
                            caps_len + 1,
                            new_mask,
                            list,
                        );
                        extended = true;
                    }
                }
            }
            break;
        }
    }

    if !extended && path_len > 0 {
        list.push(make_move(
            origin, path, path_len, captured, caps_len, false,
        ));
    }
}

fn generate_quiet(position: &Position) -> MoveList {
    let mut list = MoveList::new();

    for sq in 0..NSQ {
        let piece = position.squares[sq];
        if piece == EMPTY || side_of(piece) != Some(position.side) {
            continue;
        }

        if is_king(piece) {
            for dir in 0..4 {
                let mut cursor = sq as u8;
                while let Some(next) = neighbor(cursor, dir) {
                    if position.squares[next as usize] != EMPTY {
                        break;
                    }
                    let mut mv = Move::EMPTY;
                    mv.from = sq as u8;
                    mv.path[0] = next;
                    mv.path_len = 1;
                    list.push(mv);
                    cursor = next;
                }
            }
        } else {
            for &dir in forward_dirs(position.side).iter() {
                let Some(to) = neighbor(sq as u8, dir) else {
                    continue;
                };
                if position.squares[to as usize] != EMPTY {
                    continue;
                }
                let mut mv = Move::EMPTY;
                mv.from = sq as u8;
                mv.path[0] = to;
                mv.path_len = 1;
                mv.promotes = row_of(to) == promotion_row(position.side);
                list.push(mv);
            }
        }
    }

    list
}

/// Perft: counts leaf nodes. Draw rules are intentionally ignored, matching
/// the standard perft definition.
pub fn perft(position: &Position, depth: u32) -> u64 {
    if depth == 0 {
        return 1;
    }
    let moves = legal_moves(position);
    if depth == 1 {
        return moves.len() as u64;
    }
    let mut nodes = 0;
    for &mv in moves.iter() {
        nodes += perft(&position.apply(&mv), depth - 1);
    }
    nodes
}
