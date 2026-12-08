use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::eval::evaluate;
use crate::movegen::{legal_moves, MoveList};
use crate::position::Position;
use crate::types::*;

pub const WIN: i32 = 1_000_000;
const INF: i32 = WIN + 100;
const WIN_THRESHOLD: i32 = WIN - 100_000;
const MAX_QDEPTH: u32 = 24;
const NO_PROGRESS_LIMIT: u16 = 80;
const TT_SIZE: usize = 1 << 16;
const TT_EXACT: u8 = 0;
const TT_LOWER: u8 = 1;
const TT_UPPER: u8 = 2;

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub time_ms: u64,
    pub max_depth: u32,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            time_ms: 1000,
            max_depth: 64,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawReason {
    Threefold,
    NoProgress,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchStatus {
    Ok,
    Draw(DrawReason),
    GameOver,
}

#[derive(Clone, Debug)]
pub struct SearchResult {
    pub status: SearchStatus,
    pub best: Option<Move>,
    pub score: i32,
    pub depth: u32,
    pub nodes: u64,
    pub time_ms: u64,
}

#[derive(Clone, Copy)]
struct Entry {
    key: u64,
    best_key: u64,
    score: i32,
    depth: u8,
    bound: u8,
    valid: bool,
}

impl Default for Entry {
    fn default() -> Self {
        Self {
            key: 0,
            best_key: 0,
            score: 0,
            depth: 0,
            bound: TT_EXACT,
            valid: false,
        }
    }
}

fn rank(mv: &Move, tt_best_key: u64) -> (u8, u8, u8, u8, u64) {
    let tt_flag = if tt_best_key != 0 && mv.key() == tt_best_key {
        1
    } else {
        0
    };
    (
        tt_flag,
        mv.caps_len,
        mv.promotes as u8,
        255u8.saturating_sub(mv.from),
        u64::MAX.wrapping_sub(mv.key()),
    )
}

fn order_moves(moves: &mut MoveList, tt_best_key: u64) {
    moves
        .as_mut_slice()
        .sort_unstable_by(|a, b| rank(b, tt_best_key).cmp(&rank(a, tt_best_key)));
}

struct Searcher {
    tt: Vec<Entry>,
    repetition: HashMap<u64, u8>,
    nodes: u64,
    start: Instant,
    budget: Duration,
    timed_out: bool,
}

impl Searcher {
    fn new(previous_keys: &[u64], current_key: u64, budget: Duration) -> Self {
        let mut repetition = HashMap::new();
        for &key in previous_keys {
            let count = repetition.entry(key).or_insert(0u8);
            *count = count.saturating_add(1);
        }
        let count = repetition.entry(current_key).or_insert(0u8);
        *count = count.saturating_add(1);

        Self {
            tt: vec![Entry::default(); TT_SIZE],
            repetition,
            nodes: 0,
            start: Instant::now(),
            budget,
            timed_out: false,
        }
    }

    fn push(&mut self, key: u64) {
        let count = self.repetition.entry(key).or_insert(0u8);
        *count = count.saturating_add(1);
    }

    fn pop(&mut self, key: u64) {
        if let Some(count) = self.repetition.get_mut(&key) {
            *count = count.saturating_sub(1);
            if *count == 0 {
                self.repetition.remove(&key);
            }
        }
    }

    fn repetition_count(&self, key: u64) -> u8 {
        *self.repetition.get(&key).unwrap_or(&0)
    }

    fn check_time(&mut self) {
        if self.start.elapsed() >= self.budget {
            self.timed_out = true;
        }
    }

    fn tt_probe(&self, key: u64) -> Option<Entry> {
        let entry = self.tt[(key as usize) & (TT_SIZE - 1)];
        if entry.valid && entry.key == key {
            Some(entry)
        } else {
            None
        }
    }

    fn tt_best_key(&self, key: u64) -> u64 {
        self.tt_probe(key).map(|entry| entry.best_key).unwrap_or(0)
    }

    fn tt_store(&mut self, key: u64, depth: u32, score: i32, bound: u8, best_key: u64) {
        let index = (key as usize) & (TT_SIZE - 1);
        self.tt[index] = Entry {
            key,
            best_key,
            score,
            depth: depth.min(255) as u8,
            bound,
            valid: true,
        };
    }

    fn negamax(
        &mut self,
        position: &Position,
        depth: u32,
        mut alpha: i32,
        beta: i32,
        ply: i32,
    ) -> i32 {
        self.nodes += 1;
        if self.nodes & 2047 == 0 {
            self.check_time();
        }
        if self.timed_out {
            return 0;
        }

        let mut moves = legal_moves(position);
        if moves.is_empty() {
            return -WIN + ply;
        }

        let key = position.key();
        if position.no_progress >= NO_PROGRESS_LIMIT {
            return 0;
        }
        if self.repetition_count(key) >= 3 {
            return 0;
        }

        if depth == 0 {
            return self.quiescence(position, alpha, beta, ply, MAX_QDEPTH);
        }

        if let Some(entry) = self.tt_probe(key) {
            if entry.depth as u32 >= depth && entry.score.abs() < WIN_THRESHOLD {
                let cutoff = match entry.bound {
                    TT_EXACT => true,
                    TT_LOWER => entry.score >= beta,
                    TT_UPPER => entry.score <= alpha,
                    _ => false,
                };
                if cutoff {
                    return entry.score;
                }
            }
        }

        let tt_key = self.tt_best_key(key);
        order_moves(&mut moves, tt_key);

        let alpha_original = alpha;
        let mut best = -INF;
        let mut best_key = 0u64;
        let mut first = true;

        for &mv in moves.iter() {
            let child = position.apply(&mv);
            let child_key = child.key();
            self.push(child_key);

            let score = if first {
                -self.negamax(&child, depth - 1, -beta, -alpha, ply + 1)
            } else {
                let probe = -self.negamax(&child, depth - 1, -alpha - 1, -alpha, ply + 1);
                if probe > alpha && probe < beta {
                    -self.negamax(&child, depth - 1, -beta, -alpha, ply + 1)
                } else {
                    probe
                }
            };

            self.pop(child_key);
            if self.timed_out {
                return 0;
            }

            if score > best {
                best = score;
                best_key = mv.key();
            }
            if best > alpha {
                alpha = best;
            }
            if alpha >= beta {
                break;
            }
            first = false;
        }

        let bound = if best <= alpha_original {
            TT_UPPER
        } else if best >= beta {
            TT_LOWER
        } else {
            TT_EXACT
        };
        self.tt_store(key, depth, best, bound, best_key);
        best
    }

    fn quiescence(
        &mut self,
        position: &Position,
        mut alpha: i32,
        beta: i32,
        ply: i32,
        qdepth: u32,
    ) -> i32 {
        self.nodes += 1;
        if self.nodes & 2047 == 0 {
            self.check_time();
        }
        if self.timed_out {
            return 0;
        }

        let mut moves = legal_moves(position);
        if moves.is_empty() {
            return -WIN + ply;
        }

        let key = position.key();
        if position.no_progress >= NO_PROGRESS_LIMIT {
            return 0;
        }
        if self.repetition_count(key) >= 3 {
            return 0;
        }

        // With compulsory captures, a position is quiet iff no capture exists.
        if moves[0].caps_len == 0 || qdepth == 0 {
            return evaluate(position);
        }

        order_moves(&mut moves, 0);
        let mut best = -INF;

        for &mv in moves.iter() {
            let child = position.apply(&mv);
            let child_key = child.key();
            self.push(child_key);
            let score = -self.quiescence(&child, -beta, -alpha, ply + 1, qdepth - 1);
            self.pop(child_key);
            if self.timed_out {
                return 0;
            }
            if score > best {
                best = score;
            }
            if best > alpha {
                alpha = best;
            }
            if alpha >= beta {
                break;
            }
        }

        best
    }
}

pub fn best_move(position: &Position, previous_keys: &[u64], limits: Limits) -> SearchResult {
    let start = Instant::now();
    let budget = Duration::from_millis(limits.time_ms.max(1));
    let current_key = position.key();
    let mut searcher = Searcher::new(previous_keys, current_key, budget);

    let mut moves = legal_moves(position);
    if moves.is_empty() {
        return SearchResult {
            status: SearchStatus::GameOver,
            best: None,
            score: -WIN,
            depth: 0,
            nodes: 0,
            time_ms: 0,
        };
    }
    if position.no_progress >= NO_PROGRESS_LIMIT {
        return SearchResult {
            status: SearchStatus::Draw(DrawReason::NoProgress),
            best: None,
            score: 0,
            depth: 0,
            nodes: 0,
            time_ms: 0,
        };
    }
    if searcher.repetition_count(current_key) >= 3 {
        return SearchResult {
            status: SearchStatus::Draw(DrawReason::Threefold),
            best: None,
            score: 0,
            depth: 0,
            nodes: 0,
            time_ms: 0,
        };
    }

    order_moves(&mut moves, 0);

    let mut best = moves[0];
    let mut best_score = 0;
    let mut depth_done = 0;

    for depth in 1..=limits.max_depth.max(1) {
        let mut alpha = -INF;
        let mut iter_best: Option<Move> = None;
        let mut iter_score = -INF;
        let mut completed = true;

        for &mv in moves.iter() {
            let child = position.apply(&mv);
            let child_key = child.key();
            searcher.push(child_key);
            let score = -searcher.negamax(&child, depth - 1, -INF, -alpha, 1);
            searcher.pop(child_key);

            if searcher.timed_out {
                completed = false;
                break;
            }
            if score > iter_score {
                iter_score = score;
                iter_best = Some(mv);
            }
            if score > alpha {
                alpha = score;
            }
        }

        if !completed {
            break;
        }

        if let Some(found) = iter_best {
            best = found;
        }
        best_score = iter_score;
        depth_done = depth;

        if let Some(index) = moves.iter().position(|&mv| mv == best) {
            moves.as_mut_slice().swap(0, index);
        }

        if best_score.abs() > WIN_THRESHOLD {
            break;
        }
        if start.elapsed() >= budget {
            break;
        }
    }

    SearchResult {
        status: SearchStatus::Ok,
        best: Some(best),
        score: best_score,
        depth: depth_done,
        nodes: searcher.nodes,
        time_ms: start.elapsed().as_millis() as u64,
    }
}
