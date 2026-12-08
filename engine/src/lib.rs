//! Rules and search engine for Makhos Thai (Thai checkers).
//!
//! Rules implemented are the standard Thai Sports Association rules:
//! 8x8 board, dark squares only, 8 men per side, Dark moves first, men move
//! and capture forward only, flying kings that must land immediately behind
//! the captured piece, compulsory capture chains with no maximum-capture
//! rule, promotion ends the move, and a side with no legal move loses.

pub mod eval;
pub mod movegen;
pub mod position;
pub mod search;
pub mod tablebase;
pub mod types;
pub mod zobrist;

pub use movegen::{legal_moves, perft};
pub use position::Position;
pub use search::{
    best_move, DrawReason, Limits, SearchResult, SearchSource, SearchStatus, DEFAULT_MAX_NODES, WIN,
};
pub use tablebase::{Tablebase, TbValue, Wdl};
pub use types::{cell_index, Move, Side};
