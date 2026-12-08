use std::fmt;

pub const NSQ: usize = 32;

pub const EMPTY: u8 = 0;
pub const L_MAN: u8 = 1;
pub const L_KING: u8 = 2;
pub const D_MAN: u8 = 3;
pub const D_KING: u8 = 4;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Side {
    Light,
    Dark,
}

impl Side {
    pub fn flip(self) -> Side {
        match self {
            Side::Light => Side::Dark,
            Side::Dark => Side::Light,
        }
    }

    pub fn index(self) -> usize {
        match self {
            Side::Light => 0,
            Side::Dark => 1,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Side::Light => "light",
            Side::Dark => "dark",
        }
    }

    pub fn parse(value: &str) -> Option<Side> {
        match value.to_ascii_lowercase().as_str() {
            "light" | "white" => Some(Side::Light),
            "dark" | "black" => Some(Side::Dark),
            _ => None,
        }
    }
}

pub fn side_of(piece: u8) -> Option<Side> {
    match piece {
        L_MAN | L_KING => Some(Side::Light),
        D_MAN | D_KING => Some(Side::Dark),
        _ => None,
    }
}

pub fn is_king(piece: u8) -> bool {
    piece == L_KING || piece == D_KING
}

pub fn is_man(piece: u8) -> bool {
    piece == L_MAN || piece == D_MAN
}

/// Row 0 is the top of the board (rank 8); row 7 is the bottom (rank 1).
pub fn row_of(sq: u8) -> u8 {
    sq / 4
}

/// Column 0 is file a. Dark squares satisfy (row + column) % 2 == 1.
pub fn col_of(sq: u8) -> u8 {
    let row = row_of(sq);
    let k = sq % 4;
    if row % 2 == 0 {
        2 * k + 1
    } else {
        2 * k
    }
}

pub fn sq_from_rc(row: i8, col: i8) -> Option<u8> {
    if !(0..8).contains(&row) || !(0..8).contains(&col) {
        return None;
    }
    let (row, col) = (row as u8, col as u8);
    if (row + col) % 2 != 1 {
        return None;
    }
    Some(row * 4 + col / 2)
}

/// Square index in the 64-cell API board.
pub fn cell_index(sq: u8) -> usize {
    row_of(sq) as usize * 8 + col_of(sq) as usize
}

pub fn cell_name(cell: usize) -> String {
    let file = (b'a' + (cell % 8) as u8) as char;
    let rank = 8 - cell / 8;
    format!("{file}{rank}")
}

pub const DIRS: [(i8, i8); 4] = [(-1, -1), (-1, 1), (1, -1), (1, 1)];

pub fn neighbor(sq: u8, dir: usize) -> Option<u8> {
    let (dr, dc) = DIRS[dir];
    sq_from_rc(row_of(sq) as i8 + dr, col_of(sq) as i8 + dc)
}

pub fn promotion_row(side: Side) -> u8 {
    match side {
        Side::Light => 7,
        Side::Dark => 0,
    }
}

pub const MAX_PATH: usize = 16;

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Move {
    pub from: u8,
    pub path: [u8; MAX_PATH],
    pub path_len: u8,
    pub captured: [u8; MAX_PATH],
    pub caps_len: u8,
    pub promotes: bool,
}

impl Move {
    pub const EMPTY: Move = Move {
        from: 0,
        path: [0; MAX_PATH],
        path_len: 0,
        captured: [0; MAX_PATH],
        caps_len: 0,
        promotes: false,
    };

    pub fn path_slice(&self) -> &[u8] {
        &self.path[..self.path_len as usize]
    }

    pub fn captured_slice(&self) -> &[u8] {
        &self.captured[..self.caps_len as usize]
    }

    pub fn dest(&self) -> u8 {
        self.path[self.path_len as usize - 1]
    }

    /// A compact hash used only to identify a move inside the transposition table.
    pub fn key(&self) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let mut add = |byte: u8| {
            hash ^= byte as u64;
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        };
        add(self.from);
        add(self.path_len);
        for &sq in self.path_slice() {
            add(sq);
        }
        add(self.caps_len);
        for &sq in self.captured_slice() {
            add(sq);
        }
        add(self.promotes as u8);
        hash
    }
}

impl fmt::Debug for Move {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}->{:?} caps={:?}{}",
            cell_name(cell_index(self.from)),
            self.path_slice()
                .iter()
                .map(|&sq| cell_name(cell_index(sq)))
                .collect::<Vec<_>>(),
            self.captured_slice()
                .iter()
                .map(|&sq| cell_name(cell_index(sq)))
                .collect::<Vec<_>>(),
            if self.promotes { " promotes" } else { "" }
        )
    }
}
