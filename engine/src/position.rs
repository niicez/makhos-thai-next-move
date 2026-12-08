use crate::types::*;
use crate::zobrist;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Position {
    pub squares: [u8; NSQ],
    pub side: Side,
    pub no_progress: u16,
    /// Number of pieces on the board, maintained incrementally.
    pub piece_count: u8,
}

impl Position {
    pub fn start() -> Position {
        let mut squares = [EMPTY; NSQ];
        // Light occupies the two top rows; Dark occupies the two bottom rows.
        for sq in 0..8 {
            squares[sq] = L_MAN;
        }
        for sq in 24..32 {
            squares[sq] = D_MAN;
        }
        Position {
            squares,
            side: Side::Dark,
            no_progress: 0,
            piece_count: 16,
        }
    }

    /// Build a position from the 64-cell API board.
    /// Codes: 0 empty, 1 light man, 2 light king, -1 dark man, -2 dark king.
    pub fn from_cells(cells: &[i8], side: Side) -> Result<Position, String> {
        if cells.len() != 64 {
            return Err("board must contain exactly 64 cells".to_string());
        }
        let mut squares = [EMPTY; NSQ];
        for (cell, &code) in cells.iter().enumerate() {
            if code == 0 {
                continue;
            }
            let row = (cell / 8) as u8;
            let col = (cell % 8) as u8;
            if (row + col) % 2 != 1 {
                return Err(format!(
                    "piece on a light square at {}",
                    cell_name(cell)
                ));
            }
            let piece = match code {
                1 => L_MAN,
                2 => L_KING,
                -1 => D_MAN,
                -2 => D_KING,
                other => {
                    return Err(format!(
                        "invalid piece code {other} at {}",
                        cell_name(cell)
                    ))
                }
            };
            squares[(row * 4 + col / 2) as usize] = piece;
        }
        let piece_count = squares.iter().filter(|&&piece| piece != EMPTY).count() as u8;
        Ok(Position {
            squares,
            side,
            no_progress: 0,
            piece_count,
        })
    }

    pub fn to_cells(&self) -> [i8; 64] {
        let mut cells = [0i8; 64];
        for (sq, &piece) in self.squares.iter().enumerate() {
            let code = match piece {
                EMPTY => continue,
                L_MAN => 1,
                L_KING => 2,
                D_MAN => -1,
                D_KING => -2,
                _ => continue,
            };
            cells[cell_index(sq as u8)] = code;
        }
        cells
    }

    pub fn key(&self) -> u64 {
        zobrist::position_key(self)
    }

    pub fn apply(&self, mv: &Move) -> Position {
        let mut next = *self;
        let piece = next.squares[mv.from as usize];
        for &captured in mv.captured_slice() {
            next.squares[captured as usize] = EMPTY;
        }
        next.squares[mv.from as usize] = EMPTY;
        let dest = mv.dest();
        let placed = if mv.promotes {
            match side_of(piece) {
                Some(Side::Light) => L_KING,
                Some(Side::Dark) => D_KING,
                None => piece,
            }
        } else {
            piece
        };
        next.squares[dest as usize] = placed;
        next.side = self.side.flip();
        next.piece_count = self.piece_count.saturating_sub(mv.caps_len);
        next.no_progress = if mv.caps_len > 0 || mv.promotes {
            0
        } else {
            self.no_progress.saturating_add(1)
        };
        next
    }

    pub fn piece_counts(&self) -> (usize, usize) {
        let mut light = 0;
        let mut dark = 0;
        for &piece in &self.squares {
            match side_of(piece) {
                Some(Side::Light) => light += 1,
                Some(Side::Dark) => dark += 1,
                None => {}
            }
        }
        (light, dark)
    }
}
