use std::sync::LazyLock;

use crate::position::Position;
use crate::types::*;

struct Zobrist {
    piece_square: [[u64; NSQ]; 5],
    side: u64,
}

static ZOBRIST: LazyLock<Zobrist> = LazyLock::new(|| {
    let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut next = || {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    };

    let mut piece_square = [[0u64; NSQ]; 5];
    for code in 1..=4 {
        for sq in 0..NSQ {
            piece_square[code][sq] = next();
        }
    }
    let side = next();
    Zobrist { piece_square, side }
});

pub fn position_key(position: &Position) -> u64 {
    let mut key = 0u64;
    for (sq, &piece) in position.squares.iter().enumerate() {
        if piece != EMPTY {
            key ^= ZOBRIST.piece_square[piece as usize][sq];
        }
    }
    if position.side == Side::Dark {
        key ^= ZOBRIST.side;
    }
    key
}
