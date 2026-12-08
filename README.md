# Makhos Thai — Best Next Move

A best-next-move calculator for **Makhos Thai** (Thai checkers, หมากฮอส).

- **Rust engine** (`engine/`): official 2018 Thai rules, legal move generation, heuristic alpha-beta search with iterative deepening, a transposition table, and quiescence over compulsory capture chains.
- **Local HTTP service** (`server/`): Axum JSON API plus the embedded web client.
- **Web client** (`web/`): vanilla HTML/CSS/JS, no build step. Drag or tap pieces; the server supplies legal moves and the best move.

## Quick start

```bash
cargo run --release -p makhos-server
```

Open <http://127.0.0.1:8787>.

Options:

```bash
cargo run --release -p makhos-server -- --host 0.0.0.0 --port 8787
```

`--host 0.0.0.0` exposes the calculator to phones and other devices on your LAN. There is no authentication in v1; keep it on a trusted network.

## How it works

1. The client mirrors the live position with the palette (always available), or by dragging legal moves.
2. After every position change the client calls `POST /api/v1/legal-moves`; the response drives drag/tap highlighting and move validation.
3. **Calculate best move** calls `POST /api/v1/best-move` with a 1 s default search time (adjustable to 3 s or 10 s in the UI).
4. The result shows the move path, score, depth, nodes, and time. **Next** applies the move to the tool board; **Undo** walks applied moves back.
5. You replicate the move on the real game platform by hand.

## Rules

The engine implements the standard Thai Sports Association 2018 rules:

- 8×8 board, 32 dark squares, 8 men per side; Dark moves first.
- Men move and capture diagonally forward only.
- Flying kings: any distance on the four diagonals; a capture takes the first enemy on the ray and lands on the square immediately behind it.
- Captures are compulsory and chained; no maximum-capture rule.
- Captured pieces are removed immediately; promotion ends the move immediately.
- A side with no legal move loses. Draws: threefold repetition and 80 plies without a capture or man move (practical engine profile).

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
  "noProgress": 0,
  "timeMs": 1000
}
```

`history` is the sequence of positions *before* the current one; it is used for threefold-repetition detection. `noProgress` is the number of plies since the last capture or man move. `timeMs` is clamped to 50–10000.

Response (normal move):

```json
{
  "status": "ok",
  "bestMove": { "from": 49, "path": [40], "captured": [], "promotes": false },
  "score": 42,
  "scoreType": "cp",
  "depth": 12,
  "nodes": 1234567,
  "timeMs": 980
}
```

`scoreType` is `cp`, `win`, or `loss`. Proven results also include `mateIn` (moves). Draws return `status: "draw"` with a `reason`; positions with no legal moves return `status: "game_over"`.

### `GET /api/v1/health`

Returns `{ "status": "ok", "version": "0.1.0" }`.

## Development

```bash
cargo test --workspace       # perft, rule fixtures, search tests
cargo build --release        # single server binary with embedded web assets
```

The web assets are embedded at compile time; rebuild the server after editing `web/`.

Engine layout:

- `engine/src/types.rs` — sides, piece codes, square mapping, move representation.
- `engine/src/position.rs` — position, API board conversion, make-move.
- `engine/src/movegen.rs` — compulsory captures, flying kings, promotion, perft.
- `engine/src/search.rs` — iterative deepening alpha-beta, TT, quiescence, draws.
- `engine/src/eval.rs` — material + advancement placeholder; tune here.
- `engine/src/zobrist.rs` — position hashing.

## Current scope

- Single-threaded search, handcrafted evaluation, no tablebases or NNUE yet.
- One rule profile (official standard); the engine is structured so a rule-profile object can be added.
- No persistence or accounts. Positions never leave the machine unless you bind the server to a public interface.

## Research

- `docs/research/makhos-thai-best-move-calculator.md` — rules, prior art, perft counts, engine path.
- `docs/research/next-move-calculator-ux.md` — UX survey of public next-move calculators.
- `GLOSSARY.md` — domain vocabulary.
