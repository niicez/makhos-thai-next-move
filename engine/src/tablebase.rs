//! Endgame tablebases for Makhos Thai.
//!
//! The generator produces distance-to-win (DTM) tables for positions with
//! 3–4 pieces. Values are from the side-to-move perspective:
//! `Win(n)` = the side to move wins in `n` plies, `Loss(n)` = it loses in
//! `n` plies, `Draw` = neither side can force a result.
//!
//! Tables are theoretical: threefold repetition is handled by the search,
//! and the 80-ply no-progress rule is applied at probe time (see
//! [`probe_with_progress`]).

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::movegen::legal_moves;
use crate::position::Position;
use crate::types::*;

pub const MAX_TB_PIECES: u8 = 4;
pub const TB_NO_PROGRESS_LIMIT: u16 = 80;

const MAGIC: &[u8; 5] = b"MKTB1";
const DTM_MASK: u16 = 0x3FFF;
const WDL_DRAW: u16 = 1;
const WDL_WIN: u16 = 2;
const WDL_LOSS: u16 = 3;

/// Piece counts in the order Light men, Light kings, Dark men, Dark kings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Config {
    pub counts: [u8; 4],
}

impl Config {
    pub fn total(&self) -> u8 {
        self.counts.iter().sum()
    }

    pub fn men(&self) -> u8 {
        self.counts[0] + self.counts[2]
    }

    pub fn light(&self) -> u8 {
        self.counts[0] + self.counts[1]
    }

    pub fn dark(&self) -> u8 {
        self.counts[2] + self.counts[3]
    }

    pub fn file_name(&self) -> String {
        format!(
            "tb-{}-{}-{}-{}.bin",
            self.counts[0], self.counts[1], self.counts[2], self.counts[3]
        )
    }

    /// The tablebase config for a position, or `None` if it is not covered.
    pub fn of(position: &Position) -> Option<Config> {
        if position.piece_count < 2 || position.piece_count > MAX_TB_PIECES {
            return None;
        }
        let mut counts = [0u8; 4];
        for (sq, &piece) in position.squares.iter().enumerate() {
            if piece == EMPTY {
                continue;
            }
            let side = side_of(piece)?;
            if is_man(piece) && row_of(sq as u8) == promotion_row(side) {
                return None;
            }
            let index = match piece {
                L_MAN => 0,
                L_KING => 1,
                D_MAN => 2,
                D_KING => 3,
                _ => return None,
            };
            counts[index] += 1;
        }
        let total: u8 = counts.iter().sum();
        if total < 2 || total > MAX_TB_PIECES {
            return None;
        }
        let config = Config { counts };
        if config.light() == 0 || config.dark() == 0 {
            return None;
        }
        Some(config)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wdl {
    Draw,
    Win,
    Loss,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TbValue {
    pub wdl: Wdl,
    pub plies: u16,
}

impl TbValue {
    fn pack(self) -> u16 {
        let wdl = match self.wdl {
            Wdl::Draw => WDL_DRAW,
            Wdl::Win => WDL_WIN,
            Wdl::Loss => WDL_LOSS,
        };
        (wdl << 14) | (self.plies & DTM_MASK)
    }

    fn unpack(value: u16) -> TbValue {
        let wdl = match value >> 14 {
            WDL_WIN => Wdl::Win,
            WDL_LOSS => Wdl::Loss,
            _ => Wdl::Draw,
        };
        TbValue {
            wdl,
            plies: value & DTM_MASK,
        }
    }
}

/// Compact position key: up to four pieces sorted by square, plus side.
pub fn pack_key(position: &Position) -> u32 {
    let mut pieces: Vec<(u8, u8)> = Vec::with_capacity(MAX_TB_PIECES as usize);
    for (sq, &piece) in position.squares.iter().enumerate() {
        if piece == EMPTY {
            continue;
        }
        let ty = match piece {
            L_MAN => 0,
            L_KING => 1,
            D_MAN => 2,
            D_KING => 3,
            _ => continue,
        };
        pieces.push((sq as u8, ty));
    }
    pieces.sort_unstable_by_key(|&(sq, _)| sq);

    let mut key = (((pieces.len() as u32).saturating_sub(1)) & 0x7) << 28;
    if position.side == Side::Dark {
        key |= 1 << 31;
    }
    for (i, &(sq, ty)) in pieces.iter().enumerate() {
        key |= ((sq as u32) & 0x1F) << (i * 7);
        key |= ((ty as u32) & 0x3) << (i * 7 + 5);
    }
    key
}

/// Apply the 80-ply no-progress rule to a theoretical tablebase value.
pub fn probe_with_progress(value: TbValue, no_progress: u16) -> TbValue {
    let remaining = TB_NO_PROGRESS_LIMIT.saturating_sub(no_progress);
    if value.wdl != Wdl::Draw && value.plies > remaining {
        TbValue {
            wdl: Wdl::Draw,
            plies: 0,
        }
    } else {
        value
    }
}

pub fn score_from_value(value: TbValue, ply: i32, win_score: i32) -> i32 {
    match value.wdl {
        Wdl::Win => win_score - (ply + value.plies as i32),
        Wdl::Loss => -win_score + (ply + value.plies as i32),
        Wdl::Draw => 0,
    }
}

struct ConfigTable {
    entries: Vec<(u32, u16)>,
}

/// Loads generated tablebases lazily from a directory.
pub struct Tablebase {
    dir: PathBuf,
    cache: Mutex<HashMap<Config, Option<Arc<ConfigTable>>>>,
}

impl Tablebase {
    pub fn open(dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: dir.into(),
            cache: Mutex::new(HashMap::new()),
        }
    }

    pub fn probe(&self, position: &Position) -> Option<TbValue> {
        let config = Config::of(position)?;
        let key = pack_key(position);
        let table = self.load(config)?;
        let entries = &table.entries;
        match entries.binary_search_by_key(&key, |entry| entry.0) {
            Ok(index) => Some(TbValue::unpack(entries[index].1)),
            Err(_) => None,
        }
    }

    fn load(&self, config: Config) -> Option<Arc<ConfigTable>> {
        let mut cache = self.cache.lock().ok()?;
        if let Some(entry) = cache.get(&config) {
            return entry.clone();
        }
        let path = self.dir.join(config.file_name());
        let table = read_config_table(&path, &config)
            .ok()
            .map(Arc::new);
        cache.insert(config, table.clone());
        table
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct GenerationStats {
    pub configs: usize,
    pub positions: u64,
}

pub fn generate(dir: &Path) -> Result<GenerationStats, String> {
    generate_up_to(dir, MAX_TB_PIECES)
}

pub fn generate_up_to(dir: &Path, max_pieces: u8) -> Result<GenerationStats, String> {
    fs::create_dir_all(dir).map_err(|error| format!("create {}: {error}", dir.display()))?;

    let mut configs = all_configs(max_pieces);
    configs.sort_by_key(|config| (config.total(), config.men()));

    let mut solved: HashMap<Config, HashMap<u32, u16>> = HashMap::new();
    let mut stats = GenerationStats::default();

    for config in configs {
        eprintln!("solving {:?}", config);
        let values = solve_config(&config, &solved)?;
        stats.configs += 1;
        stats.positions += values.len() as u64;
        write_config(dir, &config, &values)?;
        solved.insert(config, values);
    }

    Ok(stats)
}

fn all_configs(max_pieces: u8) -> Vec<Config> {
    let mut out = Vec::new();
    let max = max_pieces.min(MAX_TB_PIECES) as u8;
    for lm in 0..=max {
        for lk in 0..=max {
            for dm in 0..=max {
                for dk in 0..=max {
                    let total = lm + lk + dm + dk;
                    if total < 2 || total > max {
                        continue;
                    }
                    let config = Config {
                        counts: [lm, lk, dm, dk],
                    };
                    if config.light() == 0 || config.dark() == 0 {
                        continue;
                    }
                    out.push(config);
                }
            }
        }
    }
    out
}

fn piece_for_type(type_index: usize) -> u8 {
    match type_index {
        0 => L_MAN,
        1 => L_KING,
        2 => D_MAN,
        3 => D_KING,
        _ => unreachable!(),
    }
}

fn solve_config(
    config: &Config,
    solved: &HashMap<Config, HashMap<u32, u16>>,
) -> Result<HashMap<u32, u16>, String> {
    let mut positions: Vec<Position> = Vec::new();
    let mut keys: Vec<u32> = Vec::new();
    enumerate_states(config, &mut positions, &mut keys);

    let count = positions.len();
    let mut index: HashMap<u32, u32> = HashMap::with_capacity(count);
    for (i, key) in keys.iter().enumerate() {
        if index.insert(*key, i as u32).is_some() {
            return Err(format!("duplicate tablebase key {key} in {:?}", config));
        }
    }

    let mut values: Vec<u16> = vec![0; count];
    let mut processed: Vec<bool> = vec![false; count];
    let mut terminal: Vec<bool> = vec![false; count];
    let mut remaining: Vec<u16> = vec![0; count];
    let mut loss_max: Vec<u16> = vec![0; count];
    let mut win_event: Vec<u16> = vec![u16::MAX; count];
    let mut edges: Vec<(u32, u32)> = Vec::new();

    for i in 0..count {
        let position = &positions[i];
        let moves = legal_moves(position);
        if moves.is_empty() {
            terminal[i] = true;
            continue;
        }

        for &mv in moves.iter() {
            let child = position.apply(&mv);
            let (light, dark) = child.piece_counts();

            // Capturing the last enemy piece wins immediately.
            if light == 0 || dark == 0 {
                win_event[i] = win_event[i].min(1);
                continue;
            }

            let child_config = Config::of(&child)
                .ok_or_else(|| format!("missing child config in {:?}", config))?;
            let child_key = pack_key(&child);

            if child_config == *config {
                let child_index = *index
                    .get(&child_key)
                    .ok_or_else(|| format!("missing internal child {child_key} in {:?}", config))?;
                edges.push((i as u32, child_index));
                remaining[i] = remaining[i].saturating_add(1);
            } else {
                let child_values = solved.get(&child_config).ok_or_else(|| {
                    format!(
                        "child config {:?} not solved before {:?}",
                        child_config, config
                    )
                })?;
                let packed = *child_values.get(&child_key).ok_or_else(|| {
                    format!(
                        "missing child value {child_key} in {:?}",
                        child_config
                    )
                })?;
                let value = TbValue::unpack(packed);
                match value.wdl {
                    Wdl::Loss => {
                        win_event[i] = win_event[i].min(value.plies.saturating_add(1));
                    }
                    Wdl::Win => {
                        loss_max[i] = loss_max[i].max(value.plies.saturating_add(1));
                    }
                    Wdl::Draw => {
                        remaining[i] = remaining[i].saturating_add(1);
                    }
                }
            }
        }
    }

    // Build reverse edges (child -> parents).
    let mut in_degree = vec![0u32; count];
    for &(_, child) in &edges {
        in_degree[child as usize] += 1;
    }
    let mut offsets = vec![0u32; count + 1];
    for i in 0..count {
        offsets[i + 1] = offsets[i] + in_degree[i];
    }
    let mut cursor = offsets.clone();
    let mut reverse_edges = vec![0u32; edges.len()];
    for &(parent, child) in &edges {
        let slot = cursor[child as usize] as usize;
        reverse_edges[slot] = parent;
        cursor[child as usize] += 1;
    }
    drop(edges);

    let mut buckets: Vec<Vec<u32>> = Vec::new();
    fn schedule(buckets: &mut Vec<Vec<u32>>, plies: u16, state: u32) {
        let index = plies as usize;
        if buckets.len() <= index {
            buckets.resize(index + 1, Vec::new());
        }
        buckets[index].push(state);
    }

    for i in 0..count {
        if terminal[i] {
            values[i] = TbValue {
                wdl: Wdl::Loss,
                plies: 0,
            }
            .pack();
            schedule(&mut buckets, 0, i as u32);
        } else if win_event[i] != u16::MAX {
            schedule(&mut buckets, win_event[i], i as u32);
        } else if remaining[i] == 0 {
            values[i] = TbValue {
                wdl: Wdl::Loss,
                plies: loss_max[i],
            }
            .pack();
            schedule(&mut buckets, loss_max[i], i as u32);
        }
    }

    let mut plies: usize = 0;
    while plies < buckets.len() {
        let states = std::mem::take(&mut buckets[plies]);
        for state in states {
            let si = state as usize;
            if processed[si] {
                continue;
            }
            processed[si] = true;

            let value = if values[si] == 0 {
                // A scheduled external win: the child was a loss for its side.
                let value = TbValue {
                    wdl: Wdl::Win,
                    plies: plies as u16,
                };
                values[si] = value.pack();
                value
            } else {
                TbValue::unpack(values[si])
            };

            for &parent in
                &reverse_edges[offsets[si] as usize..offsets[si + 1] as usize]
            {
                let pi = parent as usize;
                if values[pi] != 0 {
                    continue;
                }
                match value.wdl {
                    Wdl::Loss => {
                        // The child loses, so the parent has a winning move.
                        let win = TbValue {
                            wdl: Wdl::Win,
                            plies: value.plies.saturating_add(1),
                        };
                        values[pi] = win.pack();
                        schedule(&mut buckets, win.plies, parent);
                    }
                    Wdl::Win => {
                        // The child wins, so this move loses for the parent.
                        remaining[pi] = remaining[pi].saturating_sub(1);
                        loss_max[pi] =
                            loss_max[pi].max(value.plies.saturating_add(1));
                        if remaining[pi] == 0 && win_event[pi] == u16::MAX {
                            let loss = TbValue {
                                wdl: Wdl::Loss,
                                plies: loss_max[pi],
                            };
                            values[pi] = loss.pack();
                            schedule(&mut buckets, loss.plies, parent);
                        }
                    }
                    Wdl::Draw => {}
                }
            }
        }
        plies += 1;
    }

    let mut map = HashMap::with_capacity(count);
    for (i, key) in keys.iter().enumerate() {
        let value = if values[i] == 0 {
            TbValue {
                wdl: Wdl::Draw,
                plies: 0,
            }
        } else {
            TbValue::unpack(values[i])
        };
        map.insert(*key, value.pack());
    }
    Ok(map)
}

fn enumerate_states(config: &Config, positions: &mut Vec<Position>, keys: &mut Vec<u32>) {
    let mut squares = [EMPTY; NSQ];
    place_type(0, config, u32::MAX, &mut squares, positions, keys);
}

#[allow(clippy::too_many_arguments)]
fn place_type(
    type_index: usize,
    config: &Config,
    available: u32,
    squares: &mut [u8; NSQ],
    positions: &mut Vec<Position>,
    keys: &mut Vec<u32>,
) {
    if type_index == 4 {
        for sq in 0..NSQ {
            let piece = squares[sq];
            if piece == L_MAN && row_of(sq as u8) == 7 {
                return;
            }
            if piece == D_MAN && row_of(sq as u8) == 0 {
                return;
            }
        }
        for side in [Side::Light, Side::Dark] {
            let position = Position {
                squares: *squares,
                side,
                no_progress: 0,
                piece_count: config.total(),
            };
            keys.push(pack_key(&position));
            positions.push(position);
        }
        return;
    }

    let need = config.counts[type_index] as usize;
    if need == 0 {
        place_type(
            type_index + 1,
            config,
            available,
            squares,
            positions,
            keys,
        );
        return;
    }

    let mut chosen = [0u8; 4];
    choose_and_place(
        type_index,
        need,
        available,
        0,
        &mut chosen,
        0,
        squares,
        config,
        positions,
        keys,
    );
}

#[allow(clippy::too_many_arguments)]
fn choose_and_place(
    type_index: usize,
    need: usize,
    available: u32,
    start: u8,
    chosen: &mut [u8; 4],
    chosen_len: usize,
    squares: &mut [u8; NSQ],
    config: &Config,
    positions: &mut Vec<Position>,
    keys: &mut Vec<u32>,
) {
    if chosen_len == need {
        let piece = piece_for_type(type_index);
        for i in 0..need {
            squares[chosen[i] as usize] = piece;
        }
        place_type(
            type_index + 1,
            config,
            available,
            squares,
            positions,
            keys,
        );
        for i in 0..need {
            squares[chosen[i] as usize] = EMPTY;
        }
        return;
    }

    for sq in start..32 {
        if available & (1u32 << sq) == 0 {
            continue;
        }
        chosen[chosen_len] = sq;
        choose_and_place(
            type_index,
            need,
            available & !(1u32 << sq),
            sq + 1,
            chosen,
            chosen_len + 1,
            squares,
            config,
            positions,
            keys,
        );
    }
}

fn write_config(
    dir: &Path,
    config: &Config,
    values: &HashMap<u32, u16>,
) -> Result<(), String> {
    let path = dir.join(config.file_name());
    let file = File::create(&path).map_err(|error| format!("create {}: {error}", path.display()))?;
    let mut writer = BufWriter::new(file);

    writer
        .write_all(MAGIC)
        .map_err(|error| format!("write {}: {error}", path.display()))?;
    writer
        .write_all(&config.counts)
        .map_err(|error| format!("write {}: {error}", path.display()))?;
    writer
        .write_all(&(values.len() as u32).to_le_bytes())
        .map_err(|error| format!("write {}: {error}", path.display()))?;

    let mut entries: Vec<(u32, u16)> = values.iter().map(|(&key, &value)| (key, value)).collect();
    entries.sort_unstable_by_key(|entry| entry.0);
    for (key, value) in entries {
        writer
            .write_all(&key.to_le_bytes())
            .map_err(|error| format!("write {}: {error}", path.display()))?;
        writer
            .write_all(&value.to_le_bytes())
            .map_err(|error| format!("write {}: {error}", path.display()))?;
    }
    writer
        .flush()
        .map_err(|error| format!("flush {}: {error}", path.display()))?;
    Ok(())
}

fn read_config_table(path: &Path, config: &Config) -> Result<ConfigTable, String> {
    let file = File::open(path).map_err(|error| format!("open {}: {error}", path.display()))?;
    let mut reader = BufReader::new(file);

    let mut magic = [0u8; 5];
    reader
        .read_exact(&mut magic)
        .map_err(|error| format!("read {}: {error}", path.display()))?;
    if magic != *MAGIC {
        return Err(format!("bad tablebase magic in {}", path.display()));
    }

    let mut counts = [0u8; 4];
    reader
        .read_exact(&mut counts)
        .map_err(|error| format!("read {}: {error}", path.display()))?;
    if counts != config.counts {
        return Err(format!("config mismatch in {}", path.display()));
    }

    let mut length_bytes = [0u8; 4];
    reader
        .read_exact(&mut length_bytes)
        .map_err(|error| format!("read {}: {error}", path.display()))?;
    let length = u32::from_le_bytes(length_bytes) as usize;

    let mut entries = Vec::with_capacity(length);
    for _ in 0..length {
        let mut key_bytes = [0u8; 4];
        let mut value_bytes = [0u8; 2];
        reader
            .read_exact(&mut key_bytes)
            .map_err(|error| format!("read {}: {error}", path.display()))?;
        reader
            .read_exact(&mut value_bytes)
            .map_err(|error| format!("read {}: {error}", path.display()))?;
        entries.push((u32::from_le_bytes(key_bytes), u16::from_le_bytes(value_bytes)));
    }

    Ok(ConfigTable { entries })
}
