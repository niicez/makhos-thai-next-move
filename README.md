# Makhos Thai — Best Next Move

A best-next-move calculator for **Makhos Thai** (Thai checkers, หมากฮอส).

- **Rust engine** (`engine/`): official 2018 Thai rules, legal move generation, negamax alpha-beta search with iterative deepening, PVS, a Zobrist transposition table, quiescence over compulsory capture chains, and 3–4 piece DTM tablebases.
- **Local HTTP service** (`server/`): Axum JSON API plus the embedded web client.
- **Web client** (`web/`): vanilla HTML/CSS/JS, no build step. Drag or tap pieces; the server supplies legal moves and the best move.

## Quick start

Generate the endgame tablebases once (3–4 pieces; about 20 seconds and ~75 MB):

```bash
cargo run --release -p makhos-server --bin makhos-tablegen -- data/tablebases 4
```

Run the calculator:

```bash
cargo run --release -p makhos-server
```

Open <http://127.0.0.1:8787>.

Options:

```bash
cargo run --release -p makhos-server -- --host 0.0.0.0 --port 8787 --tablebase-dir data/tablebases
```

`--host 0.0.0.0` exposes the calculator to phones and other devices on your LAN. There is no authentication in v1; keep it on a trusted network.

## How it works

1. The client mirrors the live position with the palette (always available), or by dragging legal moves.
2. After every position change the client calls `POST /api/v1/legal-moves`; the response drives drag/tap highlighting and move validation.
3. **Calculate best move** calls `POST /api/v1/best-move`. The search uses a fixed **3,500,000-node budget** (about one second single-threaded on a typical desktop) with no wall-clock limit and returns the move from the deepest fully completed iteration.
4. If the position has at most four pieces and the generated tablebase covers it, the answer is exact: shortest proven win, proven draw, or longest resistance in a proven loss.
5. **Next** applies the move to the tool board; **Undo** walks applied moves back.
6. You replicate the move on the real game platform by hand.

### Result labels

- **tablebase (proven)** — exact endgame result from the DTM tables.
- **search (proven)** — a proven win or loss found by search.
- **heuristic best (not solved)** — the deepest completed-iteration choice under the evaluation; never presented as game-theoretically optimal.
- **draw** — a rule draw (threefold repetition or 80 plies without progress); not a proof.

## Rules

The engine implements the standard Thai Sports Association 2018 rules:

- 8×8 board, 32 dark squares, 8 men per side; Dark moves first.
- Men move and capture diagonally forward only.
- Flying kings: any distance on the four diagonals; a capture takes the first enemy on the ray and lands on the square immediately behind it.
- Captures are compulsory and chained; no maximum-capture rule.
- Captured pieces are removed immediately; promotion ends the move immediately.
- A side with no legal move loses. Draws: threefold repetition and 80 plies without a capture or man move (practical engine profile).

## Search and tablebases

- **Search**: negamax alpha-beta with PVS, iterative deepening, move ordering, a Zobrist transposition table, and quiescence over forced capture chains. Proven wins/losses take precedence over heuristic scores; shorter wins and longer losses are preferred.
- **Budget**: 3.5M nodes (about one second single-threaded). A partial iteration at budget exhaustion is discarded; the result comes from the deepest completed depth. A proven result stops the search early.
- **Tablebases**: 3–4 piece distance-to-win tables generated locally by `makhos-tablegen`, loaded lazily by the server, and probed at the root and inside the search. Tables ignore repetition; the search history handles it. The 80-ply no-progress rule is applied at probe time (a win requiring more plies than remain becomes a draw).
- The tablebase files live under `data/tablebases/` and are gitignored; regenerate or delete them freely.

## API

All requests and responses are JSON.

### `POST /api/v1/legal-moves`

```json
{
  "board": [0, 0, 0, "... 64 cells ..."],
  "sideToMove": "dark"
}
```

Board codes: `0` empty, `1` light man, `2` light king, `-1` dark man, `-2` dark king. Row 0 is the top of the board (rank 8); only dark squares `(row + col) % 2 === 1` may hold pieces.

Response:

```json
{
  "status": "ok",
  "moves": [
    { "from": 49, "path": [40], "captured": [], "promotes": false }
  ]
}
```

`path` lists landing squares (64-cell indices); `captured` lists removed squares.

### `POST /api/v1/best-move`

```json
{
  "board": [0, 0, 0, "... 64 cells ..."],
  "sideToMove": "dark",
  "history": [
    { "board": [0, 0, 0, "... 64 cells ..."], "sideToMove": "light" }
  ],
  "noProgress": 0
}
```

`history` is the sequence of positions *before* the current one; it is used for threefold-repetition detection. `noProgress` is the number of plies since the last capture or man move. An optional `maxNodes` overrides the 3.5M default for testing or advanced use (clamped to 10,000–1,000,000,000).

Response (search result):

```json
{
  "status": "ok",
  "bestMove": { "from": 49, "path": [40], "captured": [], "promotes": false },
  "score": 42,
  "scoreType": "cp",
  "depth": 12,
  "nodes": 1234567,
  "source": "search",
  "proven": false
}
```

`scoreType` is `cp`, `win`, `loss`, or `draw`. Proven results include `mateIn` (moves) where applicable. `source` is `tablebase` or `search`; `proven` is true only for tablebase results and proven search wins/losses. Rule draws return `status: "draw"` with a `reason`; positions with no legal moves return `status: "game_over"`.

### `GET /api/v1/health`

Returns `{ "status": "ok", "version": "0.1.0" }`.

## Development

```bash
cargo test --workspace                 # perft 1–6, rules, search, tablebase tests
cargo test --release -p makhos-engine --test perft -- --ignored   # perft 7–9
cargo run --release -p makhos-server --bin makhos-tablegen -- data/tablebases 4
cargo build --release                  # server binary with embedded web assets

# With the server running:
node scripts/differential-js.mjs 500    # Rust legal moves vs the JS prototype reference
```

The expanded campaign covers perft 1–9 against published counts, 1,000 random tablebase self-consistency checks, 500 random differential legal-move checks against the independent JS prototype, API integration checks, and headless-browser drag/tap tests.

The web assets are embedded at compile time; rebuild the server after editing `web/`.

Engine layout:

- `engine/src/types.rs` — sides, piece codes, square mapping, move representation.
- `engine/src/position.rs` — position, API board conversion, make-move.
- `engine/src/movegen.rs` — compulsory captures, flying kings, promotion, perft.
- `engine/src/search.rs` — iterative deepening, alpha-beta/PVS, TT, quiescence, draws.
- `engine/src/tablebase.rs` — 3–4 piece DTM generation and probing.
- `engine/src/eval.rs` — material + advancement placeholder; tune here.
- `engine/src/zobrist.rs` — position hashing.

## Current scope

- Single-threaded search, handcrafted evaluation, no NNUE yet.
- Tablebases cover 3–4 pieces; 5–6 piece tables are not generated.
- One rule profile (official standard); the engine is structured so a rule-profile object can be added.
- No persistence or accounts. Positions never leave the machine unless you bind the server to a public interface.

## Research

- `docs/research/makhos-thai-best-move-calculator.md` — rules, prior art, perft counts, engine path.
- `docs/research/next-move-calculator-ux.md` — UX survey of public next-move calculators.
- `GLOSSARY.md` — domain vocabulary.
