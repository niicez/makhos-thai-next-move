# Makhos Thai Engine — Algorithms and Configuration Reference

Source of truth: the code in this repository. Values and behavior were verified on **2026-12-10** against the working tree, which includes the frontend node-budget slider. This document covers the engine in depth and the server/client settings that affect search. Rules research, rule-profile history, and UI-only features (numeric square labels, move trace) are out of scope.

## Contents

1. [System map](#1-system-map)
2. [Position and rules model](#2-position-and-rules-model)
3. [Move generation](#3-move-generation)
4. [Evaluation](#4-evaluation)
5. [Search](#5-search)
6. [Zobrist hashing](#6-zobrist-hashing)
7. [Tablebases](#7-tablebases)
8. [Configuration reference](#8-configuration-reference)
9. [Calculator integration](#9-calculator-integration)
10. [Tuning playbook](#10-tuning-playbook)
11. [Improvement roadmap](#11-improvement-roadmap)
12. [Measurement and validation](#12-measurement-and-validation)
13. [Known limitations](#13-known-limitations)
14. [Notation and glossary](#14-notation-and-glossary)

---

## 1. System map

| Path | Responsibility |
|---|---|
| `engine/src/types.rs` | Piece codes, sides, 32-square mapping, moves, square/neighbor helpers. |
| `engine/src/position.rs` | Position representation, 64-cell API conversion, `apply`, incremental piece count and no-progress counter. |
| `engine/src/movegen.rs` | Legal move generation (compulsory captures, flying kings, promotion) and perft. |
| `engine/src/eval.rs` | Heuristic evaluation from the side-to-move perspective. |
| `engine/src/search.rs` | Iterative deepening, negamax alpha-beta/PVS, quiescence, move ordering, transposition table, repetition handling, tablebase probes, root-parallel search, node budget. |
| `engine/src/tablebase.rs` | 3–4 piece DTM/WDL tablebase generation, file format, lazy probing. |
| `engine/src/zobrist.rs` | Deterministic Zobrist position keys. |
| `server/src/main.rs` | CLI (`--host`, `--port`, `--tablebase-dir`, `--threads`), default thread count. |
| `server/src/api.rs` | Axum endpoints, request/response DTOs, search semaphore, request limits. |
| `web/app.js` | Auto-calculation, auto-move, node-budget slider, cancel, API calls. |

Search flow:

```text
web client
  -> POST /api/v1/best-move {board, sideToMove, history, noProgress, maxNodes, threads?}
  -> server clamps maxNodes / threads, acquires one of 2 search permits
  -> spawn_blocking(makhos_engine::best_move)
  -> tablebase root probe (<=4 pieces) or iterative deepening
  -> sequential root search (threads=1) or root-parallel search (threads>1)
  -> SearchResult {status, best, score, depth, nodes, source, proven}
  -> JSON response -> client suggestion / auto-move
```

The engine is a fixed-node-budget search: **50,000,000 nodes by default**, no wall-clock limit. The result comes from the deepest fully completed iteration (or an exact tablebase root result).

---

## 2. Position and rules model

### Board and square mapping

- The game is 8×8 on the **32 dark squares**.
- Internal square index: `0..31`, row-major over dark squares: `sq = row * 4 + col / 2`; `row_of(sq) = sq / 4`; `col_of(sq)` recovers the file column.
- Row 0 is the top (rank 8), row 7 is the bottom (rank 1). Dark starts on rows 6–7; Light on rows 0–1. Dark moves first.
- The API uses a 64-cell array, row 0 at the top, with only dark squares `(row + col) % 2 == 1` playable. `Position::from_cells` validates length (64), piece codes, and light-square placement. `to_cells` reverses it.

### Piece codes

| Internal | API | Meaning |
|---|---|---|
| `L_MAN = 1` | `1` | Light man |
| `L_KING = 2` | `2` | Light king |
| `D_MAN = 3` | `-1` | Dark man |
| `D_KING = 4` | `-2` | Dark king |
| `EMPTY = 0` | `0` | Empty |

`Side::Light` / `Side::Dark`; `Side::parse` also accepts white/black.

### `Position`

```rust
pub struct Position {
    pub squares: [u8; 32],
    pub side: Side,
    pub no_progress: u16,
    pub piece_count: u8,
}
```

`apply(mv)` copies the position, removes captured pieces, clears the origin, places the mover (promoted to king when `mv.promotes`), flips the side, subtracts `caps_len` from `piece_count`, and updates `no_progress`:

- capture or promotion → `0`
- otherwise → `no_progress + 1` (saturating)

`piece_count` is maintained incrementally for the `<= 4` tablebase probe gate. `no_progress` is saturated at 1000 by the API.

### Rules encoded in the engine

- Men move and capture one square diagonally forward only.
- Kings fly any distance on the four diagonals.
- A king capture takes the **first enemy on the ray**, landing immediately behind it.
- Captures are compulsory and chained; no maximum-capture rule.
- A man finishing on the opponent’s last row promotes and the move ends immediately, even mid-chain.
- A side with no legal move loses; there is no stalemate draw.
- Draws: threefold repetition and 80 plies without a capture or man move (the practical engine profile). The official no-progress claim rule is not modeled separately.

---

## 3. Move generation

File: `engine/src/movegen.rs`; move representation: `engine/src/types.rs`.

### Entry point

```rust
pub fn legal_moves(position: &Position) -> MoveList {
    let mut captures = MoveList::new();
    generate_captures(position, &mut captures);
    if !captures.is_empty() { return captures; }
    generate_quiet(position)
}
```

Captures are generated first and are compulsory: if any capture chain exists, only capture chains are returned.

### Capture generation

For each piece of the side to move:

- **Men**: two forward diagonal directions. Jump an adjacent enemy into the empty square beyond; recurse while another capture exists from the landing square.
- **Kings**: scan each of the four rays. The first blocked square is the only possible victim; if it is an enemy not already captured and the square immediately beyond is free, jump and recurse.
- A square is free for a chain if it is empty, already captured in this chain, or the moving piece’s origin (vacated after the first jump). See `is_free`.
- Captured pieces are removed immediately (mask); there is no maximum-capture rule.
- Promotion ends the chain immediately: a man landing on its promotion row is emitted as a completed move and is not recursed further.
- A chain is emitted when no further capture is available and at least one jump was made.

The recursion state is `(origin, from, path, path_len, captured, caps_len, captured_mask)`; `MAX_PATH = 16` bounds path and capture arrays.

### Quiet moves

- Men: one square diagonally forward if empty; promotion flag set on the last row.
- Kings: slide any distance along the four rays until a piece blocks.

No check/legality filter is needed: draughts has no self-check rule, and capture compulsion is handled by the captures-first entry point.

### Perft

`perft(position, depth)` recursively counts leaves; draw rules are intentionally ignored, matching the standard perft definition. It is used by `engine/tests/perft.rs` against published counts.

### Move ordering helper

`search.rs` orders a `MoveList` before searching:

```text
key = (tt_best_match, caps_len, promotes, 255 - from, u64::MAX - move.key())
sort descending by key
```

So: TT best first, then more captures, then promotions, then lower from-square index, then a deterministic move-key tie-break. There is **no** killer, history, or SEE ordering yet.

### Limits and risks

| Constant | Value | Effect |
|---|---:|---|
| `MAX_MOVES` | 128 | `MoveList` capacity; generated moves beyond this would panic. |
| `MAX_PATH` | 16 | Maximum capture-chain landing/capture squares stored in a move. |
| `NSQ` | 32 | Internal dark-square count. |

A single move stores `from`, path and captured arrays (`[u8; 16]` each), lengths, and a promotion flag. `Move::key()` is a deterministic FNV-style hash over `from`, path, captured, lengths, and promotion, used for TT move ordering; it is not the position key.

---

## 4. Evaluation

File: `engine/src/eval.rs`.

The evaluation is deliberately simple and returns a score **from the side to move**:

```text
score = 0
for each piece:
    if king: value = KING_VALUE
    else:    value = MAN_VALUE + advancement * ADVANCEMENT_VALUE
             advancement = row for Light; 7 - row for Dark
    add value for Light, subtract value for Dark
if side_to_move == Dark: score = -score
```

| Constant | Default | Meaning |
|---|---:|---|
| `MAN_VALUE` | 100 | Base material value of a man. |
| `KING_VALUE` | 320 | Material value of a king. |
| `ADVANCEMENT_VALUE` | 4 | Bonus per row advanced by a man. |

Notes:

- No mobility, king safety, passed-men, structure, tempo, or tablebase-derived terms.
- Values are centipawn-like integers; `WIN` is 1,000,000, so proven scores dominate.
- Because negamax uses the side-to-move perspective, every leaf is returned in the current player’s frame.
- Tuning eval is the highest-leverage strength change after move ordering; benchmark on a varied suite, not only the start position.

---

## 5. Search

File: `engine/src/search.rs`.

### 5.1 Entry point and early exits

`best_move(position, previous_keys, limits, tablebase)`:

1. Generate legal moves. Empty → `GameOver` (`score = -WIN`).
2. `no_progress >= NO_PROGRESS_LIMIT` → `Draw(NoProgress)`.
3. Current position key appears in `previous_keys` at least twice (plus current = 3) → `Draw(Threefold)`.
4. If `piece_count <= 4` and a tablebase is available, try an exact root tablebase result.
5. Otherwise search: deterministic single-thread path when `threads <= 1` or there is one root move; root-parallel path otherwise.

`Limits`:

```rust
pub struct Limits {
    pub max_nodes: u64, // default 50_000_000
    pub max_depth: u32, // default 64
    pub threads: u32,   // default 1 in the library; server default auto
}
```

The node budget is a hard total across all threads. A partial iteration at budget exhaustion is discarded.

### 5.2 Iterative deepening

The root searches depths `1..=max_depth.max(1)`:

1. Search every root move with the current root alpha.
2. If the budget runs out before the depth completes, discard the depth and stop.
3. Otherwise commit the best move/score and reorder that move to the front.
4. Stop early when the committed score is proven (`abs(score) > WIN_THRESHOLD`).

The result reports the last fully completed depth.

### 5.3 Negamax alpha-beta / PVS

At each node (`negamax`):

1. Spend one node from the budget; stop if exhausted.
2. Return draw score 0 if `no_progress >= 80` or the repetition count for the key is at least 3.
3. If `piece_count <= 4`, probe the tablebase and return the exact score if covered.
4. Generate legal moves; empty → `-WIN + ply`.
5. At depth 0 → quiescence.
6. Probe the TT. A usable entry needs `entry.depth >= depth`, `abs(score) < WIN_THRESHOLD`, and a bound cutoff (exact, lower ≥ beta, upper ≤ alpha).
7. Order moves using the TT best move.
8. Search the first move with a full window; search later moves with a null window and re-search on a fail-high (PVS). Update alpha/beta, track best/best move.
9. Store the result in the TT with a bound (upper if best ≤ original alpha, lower if best ≥ beta, else exact).

Scores near mate/proven values (`abs(score) > WIN_THRESHOLD`) bypass TT cutoffs.

### 5.4 Quiescence

`quiescence(position, alpha, beta, ply, qdepth)`:

1. Spend a node; apply no-progress and threefold draws.
2. Probe the tablebase for `<= 4` pieces.
3. Generate legal moves; empty → `-WIN + ply`.
4. If there are no captures (the first ordered move has `caps_len == 0`) or `qdepth == 0`, return the static evaluation.
5. Otherwise search only capture moves, ordered by captures, with alpha-beta pruning, decrementing `qdepth`.

This resolves forced capture chains at the leaves. `MAX_QDEPTH = 24`.

### 5.5 Transposition table

| Property | Value |
|---|---|
| Size | `TT_SIZE = 1 << 18` = 262,144 entries |
| Indexing | direct-mapped: `(key as usize) & (TT_SIZE - 1)` |
| Entry | `key`, `best_key`, `score`, `depth (u8)`, `bound`, `valid` |
| Bounds | exact, lower, upper |
| Replacement | unconditional overwrite of the slot |
| Scope | private per `Searcher`; in parallel mode one TT per thread |
| Aging/generation | none |

Approximate memory: 24 bytes/entry × 262,144 ≈ **6 MiB per thread**; 8 search threads ≈ **48 MiB**. The TT stores a best-move key for ordering and a depth/score/bound for cutoffs. It does not store proven scores above `WIN_THRESHOLD`, and tablebase returns do not store TT entries.

### 5.6 Repetition and draw rules

- Per-search `repetition: HashMap<u64, u8>` counts position keys along the current path.
- The root path is seeded from the API `history` plus the current position.
- Before descending, the child key is pushed; after returning, popped.
- `>= 3` occurrences → draw score 0.
- `no_progress >= 80` → draw score 0 at any node.
- Tablebase probing adjusts a winning/losing DTM to a draw if the required plies exceed the remaining no-progress budget (`probe_with_progress`).

### 5.7 Tablebase root

`tablebase_root` runs before search for covered `<= 4` piece positions:

- Probe the current position; if missing, fall back to search.
- For each root move, probe the child (or synthesize an immediate loss if the child has no enemy pieces).
- Choose the **shortest proven win**, else any draw, else the **longest proven loss**.
- Return `source: Tablebase`, `proven: true`, `depth: 0`, `nodes: 0`.

### 5.8 Root-parallel search

Used when `threads > 1` and there is more than one root move.

- `thread_count = clamp(threads, 1, root_move_count)`. The start position has 7 root moves, so 8 threads means 7 active there.
- Each thread owns a persistent `Searcher` with its own TT and repetition map; TTs survive across depths.
- A single `NodeBudget` is shared by all threads: `AtomU64` reserved in chunks of `NODE_CHUNK = 1024` nodes. A thread requests a chunk when its local `chunk_left` hits zero; zero grant sets `out_of_nodes`. This keeps the hot path off a single atomic per node.
- Per depth:
  - Shared root alpha (`AtomicI32`, starts at `-INF`).
  - Shared `RootBest { score, index }` behind a `Mutex`.
  - Dynamic root-move assignment via an `AtomicUsize` index.
  - Each thread resets its repetition path for the assigned root move and searches the child with window `(-INF, -root_alpha)`.
  - If `score > RootBest.score`, update the best and raise alpha with `fetch_max`.
  - The depth is committed only if every root move completed (`completed == root_move_count`); otherwise the depth is discarded and the search stops.
- After a complete depth, the best move is swapped to the front for the next iteration.
- Reported `nodes` is the sum of actual per-thread nodes. The shared budget is never exceeded.
- Ties are nondeterministic: multiple threads can find equal scores; the first update wins.
- The tablebase is shared (`Arc<Tablebase>`); its lazy-load cache is `Mutex`-guarded, which can contend if many probes hit in endgames.

Parallel pseudocode:

```text
budget = NodeBudget(max_nodes)
searchers = [Searcher(private_tt) for each thread]
for depth in 1..=max_depth:
    if budget.exhausted(): break
    alpha = AtomicI32(-INF); best = Mutex(RootBest(-INF, 0))
    next = AtomicUsize(0); done = AtomicUsize(0)
    parallel for each searcher:
        loop:
            i = next.fetch_add(1); if i >= root_moves: break
            reset_repetition(path + root_move[i].child)
            score = -negamax(child, depth-1, -INF, -alpha.load())
            if searcher.out_of_nodes: break
            done.fetch_add(1)
            if score > best.lock().score:
                best = (score, i); alpha.fetch_max(score)
    if done != root_moves: break          # partial depth discarded
    commit best; reorder best first
    if abs(best.score) > WIN_THRESHOLD: break
report sum(searcher.nodes), last committed depth
```

### 5.9 Result semantics

| Field | Meaning |
|---|---|
| `status` | `ok`, `draw(threefold/no-progress)`, `game_over` |
| `best` | Chosen root move, or none for draw/game over |
| `score` | Side-to-move score; heuristic centipawns or `WIN - plies` / `-WIN + plies` |
| `depth` | Last fully completed iteration; `0` for tablebase |
| `nodes` | Actual nodes searched across all threads |
| `source` | `tablebase` or `search` |
| `proven` | Tablebase, or search score beyond `WIN_THRESHOLD`; rule draws are not proven |

API mapping (`server/src/api.rs`):

- `scoreType`: `draw` for a tablebase zero; `win` if `score > WIN - 100_000`; `loss` if below `-(WIN - 100_000)`; else `cp`.
- `mateIn`: `(WIN - score + 1) / 2` for wins, `(WIN + score + 1) / 2` for losses, minimum 1.
- Rule draws return `status: "draw"` with a `reason`; no-move positions return `status: "game_over"`.

### 5.10 Search constants

| Constant | Value | Location | Effect |
|---|---:|---|---|
| `WIN` | 1,000,000 | `search.rs` | Proven score scale. |
| `INF` | 1,000,100 | `search.rs` | Search window bound. |
| `WIN_THRESHOLD` | 900,000 | `search.rs` | `WIN - 100_000`; scores beyond are proven. |
| `MAX_QDEPTH` | 24 | `search.rs` | Quiet-capture recursion cap. |
| `NO_PROGRESS_LIMIT` | 80 | `search.rs` | No-progress draw in plies. |
| `TT_SIZE` | 262,144 | `search.rs` | Entries per thread. |
| `NODE_CHUNK` | 1024 | `search.rs` | Shared budget reservation unit. |
| `DEFAULT_MAX_NODES` | 50,000,000 | `search.rs` | Library/API default. |

---

## 6. Zobrist hashing

File: `engine/src/zobrist.rs`.

- Deterministic keys via a `LazyLock` SplitMix64 sequence seeded with `0x9E37_79B9_7F4A_7C15`.
- `piece_square[piece_code][square]` for codes 1..4 over 32 squares; one `side` key.
- `position_key`: XOR piece-square keys for every occupied square; XOR the side key when Dark is to move.
- No castling, en-passant, or other state exists in Makhos Thai, so the key is position + side to move.
- The key is used by the TT, repetition detection, and the API history.
- `Move::key()` is a separate deterministic FNV-style hash used only for TT move ordering.

---

## 7. Tablebases

File: `engine/src/tablebase.rs`.

### Coverage

- `MAX_TB_PIECES = 4`: 2–4 piece distance-to-win/draw tables, both colors present, men not on promotion rows.
- Files are named `tb-{lm}-{lk}-{dm}-{dk}.bin` under `data/tablebases/` (gitignored).
- `makhos-tablegen` generates them; the README’s quick start uses 4 pieces (~20 s and ~75 MB by its measurement).

### Generation algorithm

1. Enumerate all `Config` counts with total 2..4 and both sides non-empty.
2. Sort configs by `(total pieces, men)` so child configs are solved first: captures reduce total, promotions keep total but reduce men.
3. For each config:
   - Enumerate every placement of the configured piece types on the 32 dark squares, for both sides to move. Skip any man on its promotion row. Pack keys and check for duplicates.
   - Build internal edges for moves that stay in the same config; external moves look up already-solved child configs.
   - Initialize terminal positions (no legal moves) as `Loss(0)`; note immediate wins where a capture removes the last enemy piece; track remaining non-winning moves and the longest loss.
   - Build reverse edges (child → parents) in CSR form.
   - Retrograde by plies with buckets:
     - A child `Loss` → parent `Win(plies + 1)`.
     - A child `Win` → decrement the parent’s remaining count; when no moves remain, parent `Loss(longest)`.
     - A child `Draw` is ignored (not a decisive outcome).
   - Unresolved states become `Draw`.
4. Write the config table and keep it in the `solved` map for dependent configs.

This is backward induction over the game graph; DTM is the number of plies to the proven result from the side to move.

### File format

```text
offset 0     5 bytes   MAGIC "MKTB1"
offset 5     4 bytes   counts [lm, lk, dm, dk] as u8
offset 9     4 bytes   entry count, u32 little-endian
then         entries   sorted by key: u32 key LE, u16 value LE
```

Value packing (`TbValue::pack`):

- Bits 15..14: WDL = `1` draw, `2` win, `3` loss (0 unused).
- Bits 13..0: plies, mask `0x3FFF`.

Key packing (`pack_key`):

- Up to four pieces sorted by square.
- Bits 0–6, 7–13, 14–20, 21–27: for each piece, 5-bit square + 2-bit type.
- Bits 28–30: `piece_count - 1`.
- Bit 31: side (Dark = 1).
- Types: Light man 0, Light king 1, Dark man 2, Dark king 3.

### Probing

- `Config::of(position)` returns `None` outside 2–4 pieces, with a missing side, or with a man on a promotion row.
- `probe` packs the key, lazily loads the config table through a `Mutex<HashMap<Config, Option<Arc<ConfigTable>>>>`, and binary-searches the sorted entries.
- `probe_with_progress` converts a decisive value to a draw if its plies exceed `80 - no_progress`.
- `score_from_value`: `Win → WIN - (ply + plies)`, `Loss → -WIN + (ply + plies)`, `Draw → 0`.
- In-tree probes happen for `piece_count <= 4`; root probes happen before search.
- Tables ignore repetition; the search history handles it.

### Related constants

| Constant | Value | Effect |
|---|---:|---|
| `MAX_TB_PIECES` | 4 | Generate/probe up to 4 pieces. |
| `TB_NO_PROGRESS_LIMIT` | 80 | Probe-time no-progress conversion. |
| `DTM_MASK` | 0x3FFF | 14-bit ply field. |

---

## 8. Configuration reference

### Engine

| Config | Default | Location | Tuning effect |
|---|---:|---|---|
| `DEFAULT_MAX_NODES` | 50,000,000 | `engine/src/search.rs` | Hard total node budget; larger = deeper/slower. |
| `Limits.max_depth` | 64 | `engine/src/search.rs` / API `depth` | Safety cap; the node budget is the real stop. |
| `Limits.threads` | 1 (library default) | `engine/src/search.rs` | `<2` uses the deterministic single-thread path. |
| `TT_SIZE` | 1 << 18 | `engine/src/search.rs` | 262,144 entries/thread, ~6 MiB each; larger = better reuse, more memory. |
| `NODE_CHUNK` | 1024 | `engine/src/search.rs` | Atomic reservation granularity; larger = less contention, coarser stop. |
| `MAX_QDEPTH` | 24 | `engine/src/search.rs` | Quiet capture-chain depth. |
| `NO_PROGRESS_LIMIT` | 80 | `engine/src/search.rs` | Draw threshold in plies. |
| `WIN` / `WIN_THRESHOLD` | 1,000,000 / 900,000 | `engine/src/search.rs` | Proven score scale and cutoff. |
| `MAN_VALUE` | 100 | `engine/src/eval.rs` | Material weight. |
| `KING_VALUE` | 320 | `engine/src/eval.rs` | King material weight. |
| `ADVANCEMENT_VALUE` | 4 | `engine/src/eval.rs` | Per-row man bonus. |
| `MAX_MOVES` | 128 | `engine/src/movegen.rs` | Move-list capacity. |
| `MAX_PATH` | 16 | `engine/src/types.rs` | Capture-chain storage. |
| `MAX_TB_PIECES` | 4 | `engine/src/tablebase.rs` | Generation/probe coverage. |
| `TB_NO_PROGRESS_LIMIT` | 80 | `engine/src/tablebase.rs` | Probe-time draw conversion. |

### Server

| Config | Default | Location | Tuning effect |
|---|---:|---|---|
| `MIN_MAX_NODES` / `MAX_MAX_NODES` | 10,000 / 1,000,000,000 | `server/src/api.rs` | API `maxNodes` clamps. |
| `MAX_THREADS` | 32 | `server/src/api.rs` | API/CLI thread clamp. |
| `MAX_CONCURRENT_SEARCHES` | 2 | `server/src/api.rs` | Global semaphore; two searches can run at once. |
| default threads | `min(8, available_parallelism)` | `server/src/main.rs` | Overridable with `--threads`; request `threads` wins. |
| `--threads` | auto | `server/src/main.rs` | Startup default, clamped 1–32. |
| `--host` / `--port` | `127.0.0.1` / `8787` | `server/src/main.rs` | Bind address. |
| `--tablebase-dir` | `data/tablebases` | `server/src/main.rs` | Lazy tablebase directory. |

### Web client (engine-affecting)

| Config | Default | Location | Effect |
|---|---:|---|---|
| node slider min/max/step | 1M / 100M / 1M | `web/app.js`, `web/index.html` | UI `maxNodes` range. |
| node slider default | 50M | `web/app.js` | Sent as `maxNodes` on every request. |
| auto-calculation | on | `web/app.js` (`makhos.autoCalc`) | Schedules a search 400 ms after position sync when Dark is to move. |
| auto-move | on | `web/app.js` (`makhos.autoMove`) | Applies a successful Dark result after an 800 ms preview, only after a move/Calculate/initial load; waits during setup. |
| auto-calc delay | 400 ms | `web/app.js` | Debounce after legal-move sync. |
| auto-move delay | 800 ms | `web/app.js` | Preview before applying. |
| cancel | client abort | `web/app.js` | Stops waiting; the server search may finish in the background. |

### Build

| Config | Value | Location | Effect |
|---|---|---|---|
| native CPU | `-C target-cpu=native` | `.cargo/config.toml` | Tunes the release binary for the build machine; not portable. |
| release LTO | `thin` | `Cargo.toml` | Fat was slower here (median 3.89 s vs 3.01 s). |
| codegen units | 1 | `Cargo.toml` | Better optimization. |

---

## 9. Calculator integration

### HTTP API

`POST /api/v1/best-move`

```json
{
  "board": [0, 0, "... 64 cells ..."],
  "sideToMove": "dark",
  "history": [{ "board": ["..."], "sideToMove": "light" }],
  "noProgress": 0,
  "maxNodes": 50000000,
  "threads": 8
}
```

- `maxNodes` optional; default 50M; clamped 10,000–1,000,000,000.
- `threads` optional; default server value; clamped 1–32; effective threads are also capped by root move count.
- `history` feeds threefold repetition; `noProgress` feeds the 80-ply rule.
- The server acquires one of **2** search permits, performs the search in `spawn_blocking`, and holds the owned permit inside the blocking task.

Response fields: `status`, `bestMove`, `score`, `scoreType`, `mateIn`, `depth`, `nodes`, `source`, `proven`, `reason`. See §5.9.

`POST /api/v1/legal-moves` returns the legal move list and `status: "game_over"` when the side to move has none. It does not search.

### Client behavior that triggers searches

- Auto-calculation: after every position change, the client syncs legal moves, then if auto-calc is on and Dark is to move, schedules a best-move request 400 ms later. Stale requests are invalidated by request generation tokens.
- Light’s turn: auto-calculation is paused; **Calculate** returns a manual prediction, never auto-applied.
- Auto-move: when a successful Dark result arrives and auto-move is on, the move is applied after an 800 ms preview if the position came from a move, an explicit Calculate, or the initial load; setup edits, side toggles, reset, clear, and undo disarm it.
- Cancel aborts the client fetch and clears pending results; the server request itself may continue to completion in the background.
- The node slider sets the `maxNodes` field for both automatic and manual calculations.

UI-only features not covered here: numeric square labels, move trace, board palette, walkthroughs.

---

## 10. Tuning playbook

### Tune for speed

1. **Lower the node budget** in the UI (1M–100M). This is the main wall-clock lever; at 50M the 8-thread search is ~3 s on the reference machine.
2. **Increase threads** up to the root move count. The default is `min(8, cores)`; the start position caps at 7 active threads. More threads than root moves do nothing there.
3. **Increase `NODE_CHUNK`** if profiling shows atomic contention; it costs stop granularity.
4. **Reduce `MAX_QDEPTH`** for speed, at the cost of tactical sharpness.
5. **Check the build**: native CPU and thin LTO are already set; a portable rebuild loses the native tuning.
6. **Benchmark with the same position, budget, thread count, and machine state**; use the median of several runs.

### Tune for strength

1. **Raise the node budget** (100M at the top of the UI) or increase threads up to the root cap.
2. **Increase `TT_SIZE`** (memory per thread grows linearly); a larger TT should reach deeper at the same node budget.
3. **Improve move ordering** before changing eval: killer/history/SEE are not implemented and usually give the best search-speed payoff.
4. **Tune the eval guards**: `MAN_VALUE`, `KING_VALUE`, `ADVANCEMENT_VALUE`; verify on a varied position suite, not one opening.
5. **Add search extensions/reductions carefully** (check extension, LMR, aspiration windows); each needs a regression suite.
6. **Use tablebases** for ≤4 pieces; 5–6 piece tables would extend exact play at a large generation/storage cost.

### Change a rule profile

The engine currently encodes one practical profile: Dark first, 8 men, 80-ply no-progress draw, threefold. Rule-profile variants (first mover, 12-piece golden board, official claim-based no-progress) are not parameterized; changing them means touching `position.rs`, `movegen.rs`, `search.rs`, and the tablebase generator consistently.

### Repetition and no-progress

- `NO_PROGRESS_LIMIT` is a search rule, not an API field. The API only carries the current `noProgress` count.
- The tablebase probe uses the same 80-ply limit; changing one without the other makes tablebase and search disagree.

### Threading

- `threads` is per search; the server caps concurrent searches at 2.
- With 8 threads per search, two concurrent searches can use 16 threads. The semaphore prevents unbounded pile-up.
- The library default `threads = 1` is intentional for deterministic tests; the server sets a parallel default.

---

## 11. Improvement roadmap

Marked **not implemented**. Impact is expected strength/speed gain; effort is implementation and validation cost; risk is regression/complexity.

### High impact, low-to-medium effort

| Idea | Where | Why |
|---|---|---|
| Aspiration windows | `search.rs` root ID | Narrow the root window around the previous score; fewer nodes per depth. Low risk with re-search fallback. |
| Killer/history move ordering | `search.rs` `order_moves` | The current ordering is TT/captures/promotions only; quiet-move ordering is a common large gain. |
| SEE or capture-value ordering | `movegen.rs`/`search.rs` | Better capture ordering than raw count. |
| TT aging/replacement policy | `search.rs` | The TT is direct-mapped and always overwrites; generation/aging reduces thrashing. |
| Larger TT | `TT_SIZE` | More transposition reuse; memory grows per thread. |
| Eval terms: mobility, king safety, advancement curve | `eval.rs` | The current eval is material + linear advancement only. |
| Tablebase probe cache/preload | `tablebase.rs` | The lazy cache takes a `Mutex` per probe; a thread-local last-config or read-mostly cache helps endgames. |
| Server-side cancellation | `api.rs` + engine token | Cancel currently only aborts the client; the search keeps burning CPU. |

### Medium impact, medium-to-high effort

| Idea | Where | Why |
|---|---|---|
| Shared/lock-free TT | `search.rs` | Per-thread TTs lose cross-root transpositions; a shared atomic TT could improve depth at the same budget. |
| Lazy SMP / deeper parallel split | `search.rs` | Root parallelism caps at the root move count (7 at the start); lazy SMP or splitting at ply 2 uses more cores in low-branch positions. |
| 5–6 piece tablebases | `tablebase.rs` | Extends exact endgame coverage; generation time, storage, and probe bandwidth grow sharply. |
| WDL-only/compressed tables | `tablebase.rs` | Smaller files and better cache behavior; loses DTM precision. |
| Time management | `search.rs`/API | The current stop is a node budget only; wall-clock or tournament time controls would need a clock. |
| Rule profiles | rules + tablegen | First-mover, 12-piece golden board, and claim-based no-progress variants. |
| Opening book | new | Skip repetitive early searches; useful with a fixed player side. |

### High effort, high potential

| Idea | Where | Why |
|---|---|---|
| NNUE or learned evaluation | `eval.rs` + tooling | Material/advancement is the main strength ceiling; training and integration are substantial. |
| Full-game solve | tablebase tooling | 3–4 piece tables are solved; 5–6+ and a full solve are large research/engineering projects. |
| Search extensions/reductions suite | `search.rs` | LMR, check extensions, futility, etc.; needs a strong regression harness to avoid tactical regressions. |
| Progress streaming/WebSocket | server/web | Show depth/nodes/PV while searching instead of a blocking request. |

### Validation-first items

- Any eval or search change should be measured on a **fixed suite** (the start position plus tactical/endgame positions), with median wall time, nodes, depth, and result.
- Any rules change must update the perft counts and the independent JS differential test.
- Any tablebase change must rerun the 1,000-position self-consistency validation.

---

## 12. Measurement and validation

### Committed test commands

```bash
cargo test --workspace
cargo test --release -p makhos-engine --test perft -- --ignored   # perft 7–9
cargo run --release -p makhos-server --bin makhos-tablegen -- data/tablebases 4
node scripts/differential-js.mjs 500    # Rust movegen vs JS prototype, server running
```

### Start-position benchmark

Run the release server, then from Node (Node 18+):

```bash
cargo run --release -p makhos-server -- --port 8787
```

```js
// node --input-type=module
const board = new Array(64).fill(0);
for (let r = 6; r < 8; r++)
  for (let c = 0; c < 8; c++)
    if ((r + c) % 2 === 1) board[r * 8 + c] = -1;
for (let r = 0; r < 2; r++)
  for (let c = 0; c < 8; c++)
    if ((r + c) % 2 === 1) board[r * 8 + c] = 1;

const body = { board, sideToMove: 'dark', history: [], noProgress: 0 };
const t0 = performance.now();
const res = await fetch('http://127.0.0.1:8787/api/v1/best-move', {
  method: 'POST',
  headers: { 'Content-Type': 'application/json' },
  body: JSON.stringify(body)
});
const d = await res.json();
console.log({
  seconds: ((performance.now() - t0) / 1000).toFixed(2),
  nodes: d.nodes,
  depth: d.depth,
  score: d.score,
  best: d.bestMove
});
```

Add `maxNodes` and `threads` to the body to compare configurations. Run several times and use the median; the first run may include lazy tablebase/server warm-up.

### Reference measurements

Machine: Ryzen 9 9950X3D, 16 cores / 32 logical. Start position, 50M nodes, release build with `target-cpu=native`.

| Configuration | Median | Depth |
|---|---:|---:|
| 8 threads, thin LTO | **3.01 s** | 14 |
| 8 threads, fat LTO | 3.89 s | 14 |
| 1 thread, thin LTO | 15.54 s | 15 |

The start position has 7 root moves, so the 8-thread setting runs 7 active threads there. These numbers are machine- and build-specific; re-measure after changes.

### What to watch

- `nodes` should equal the requested budget when the budget is exhausted; a partial final depth is still counted in `nodes`.
- `depth` is the last fully completed iteration, not the depth of the aborted partial search.
- Parallel `best` can differ on ties; single-thread is deterministic.
- Tablebase roots return `depth = 0`, `nodes = 0`, `proven = true`.
- A rule draw returns `status: "draw"` with `proven: false`.

---

## 13. Known limitations

- **Evaluation** is material + linear advancement; no mobility, king safety, passed-men, or learned terms.
- **Move ordering** has no killer, history, or SEE; quiet moves are ordered only by TT/from/move-key.
- **Quiescence** searches captures only and is capped at 24 plies.
- **TT** is small (262K entries/thread), direct-mapped, always-replace, and has no aging. Per-thread TTs do not share cross-root transpositions.
- **Root parallelism** is capped by the root move count; positions with few root moves cannot use all available cores. Results are nondeterministic on ties.
- **Node budget only**: there is no wall-clock/time-control stop.
- **Tablebase probing** serializes through a `Mutex` cache; 3–4 pieces only.
- **Draw rules**: 80-ply practical profile, not the official claim procedure; rule profiles are not parameterized.
- **Cancel** is client-side: the HTTP request is aborted, but the blocking search may run to completion in the background.
- **Build**: `.cargo/config.toml` sets `target-cpu=native`; release binaries are tuned for the build machine. Thin LTO is used because fat LTO measured slower here.
- **Move-list limits** (`MAX_MOVES = 128`, `MAX_PATH = 16`) are assumed sufficient; exceeding them would panic.
- **No opening book**, no NNUE, and no full-game solve.
- Tablebase generation for 4 pieces takes roughly 20 s and ~75 MB on the reference machine (README measurement); 5–6 pieces are not generated.

---

## 14. Notation and glossary

| Term | Meaning |
|---|---|
| Dark / Light | The two sides; Dark is Black and is the human’s side in the calculator. |
| Cell index | 0–63 row-major API board index; only dark squares are legal. |
| Square number | 1–32 UI label on dark squares; not used by the engine. |
| Node | One `spend_node` call in `negamax`/`quiescence`; the budget counts nodes, not leaves. |
| Depth | Completed iterative-deepening ply depth. |
| PVS | Principal Variation Search: full window first, null-window probes plus re-search for later moves. |
| TT | Transposition table. |
| DTM | Distance to mate/win in plies for tablebase values. |
| WDL | Win/draw/loss tablebase category. |
| No-progress | Plies since the last capture or man move; draw at 80 here. |
| Proven | Tablebase result or search score beyond `WIN_THRESHOLD`; not a heuristic eval. |

See `GLOSSARY.md` for the game’s rule vocabulary and the calculator’s domain terms.
