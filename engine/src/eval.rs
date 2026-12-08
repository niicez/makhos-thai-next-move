use crate::position::Position;
use crate::types::*;

// Tuning constants; deliberately simple for v1.
pub const MAN_VALUE: i32 = 100;
pub const KING_VALUE: i32 = 320;
pub const ADVANCEMENT_VALUE: i32 = 4;

/// Evaluation from the perspective of the side to move.
pub fn evaluate(position: &Position) -> i32 {
    let mut score = 0;

    for (sq, &piece) in position.squares.iter().enumerate() {
        if piece == EMPTY {
            continue;
        }
        let side = match side_of(piece) {
            Some(side) => side,
            None => continue,
        };
        let value = if is_king(piece) {
            KING_VALUE
        } else {
            let row = row_of(sq as u8) as i32;
            let advancement = match side {
                Side::Light => row,
                Side::Dark => 7 - row,
            };
            MAN_VALUE + advancement * ADVANCEMENT_VALUE
        };
        match side {
            Side::Light => score += value,
            Side::Dark => score -= value,
        }
    }

    match position.side {
        Side::Light => score,
        Side::Dark => -score,
    }
}
