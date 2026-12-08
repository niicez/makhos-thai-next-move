// Differential legal-move test: Rust engine (via the running server) vs the
// independent JavaScript prototype engine.
//
// Usage:
//   1. cargo run --release -p makhos-server
//   2. node scripts/differential-js.mjs [positions]
//
// The prototype's rules module is the independently validated JS reference.

import fs from 'node:fs';
import vm from 'node:vm';

const BASE = process.env.MAKHOS_BASE || 'http://127.0.0.1:8787';
const COUNT = Number(process.argv[2] || 500);
const PROTOTYPE = 'prototype/makhos-thai-calculator.html';

function extractModule(html) {
  const startMarker = 'LIFTABLE MODULE START';
  const endMarker = 'LIFTABLE MODULE END';
  const start = html.indexOf(startMarker);
  const end = html.indexOf(endMarker);
  if (start < 0 || end < 0) throw new Error('prototype module markers not found');
  const codeStart = html.indexOf('*/', start) + 2;
  const codeEnd = html.lastIndexOf('/*', end);
  return html.slice(codeStart, codeEnd);
}

function loadReference() {
  const html = fs.readFileSync(PROTOTYPE, 'utf8');
  const sandbox = { performance, console };
  vm.createContext(sandbox);
  vm.runInContext(extractModule(html) + '\nthis.__REFF = Makhos;', sandbox);
  return sandbox.__REFF;
}

function nextRand(state) {
  state.value = (state.value * 6364136223846793005n + 1442695040888963407n) & ((1n << 64n) - 1n);
  return Number(state.value >> 33n);
}

function randomPosition(state, pieces) {
  for (let attempt = 0; attempt < 2000; attempt++) {
    const chosen = [];
    while (chosen.length < pieces) {
      const cell = nextRand(state) % 64;
      const dark = (Math.floor(cell / 8) + (cell % 8)) % 2 === 1;
      if (dark && !chosen.includes(cell)) chosen.push(cell);
    }

    const lightCount = 1 + (nextRand(state) % (pieces - 1));
    const board = new Array(64).fill(0);
    let legal = true;
    for (let i = 0; i < chosen.length; i++) {
      const cell = chosen[i];
      const light = i < lightCount;
      const king = nextRand(state) % 2 === 1;
      const code = light ? (king ? 2 : 1) : (king ? -2 : -1);
      const row = Math.floor(cell / 8);
      if (code === 1 && row === 7) { legal = false; break; }
      if (code === -1 && row === 0) { legal = false; break; }
      board[cell] = code;
    }
    if (!legal) continue;

    const side = nextRand(state) % 2 === 0 ? 1 : -1;
    return { board, side };
  }
  return null;
}

function refMoves(reference, position) {
  const moves = reference.legalMoves({ board: position.board, side: position.side });
  return moves.map((move) => ({
    from: move.path[0].from,
    path: move.path.map((step) => step.to),
    captured: move.path.filter((step) => step.captured !== null && step.captured !== undefined).map((step) => step.captured),
    promotes: move.promotes,
  }));
}

async function serverMoves(position) {
  const response = await fetch(`${BASE}/api/v1/legal-moves`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({
      board: position.board,
      sideToMove: position.side === 1 ? 'light' : 'dark',
    }),
  });
  if (!response.ok) throw new Error(`server returned ${response.status}: ${await response.text()}`);
  const data = await response.json();
  return data.moves;
}

function normalize(moves) {
  return moves
    .map((move) => `${move.from}|${move.path.join(',')}|${move.captured.join(',')}|${move.promotes}`)
    .sort();
}

(async () => {
  let reference;
  try {
    reference = loadReference();
  } catch (error) {
    console.error(`could not load the JS reference: ${error.message}`);
    process.exit(1);
  }

  try {
    await fetch(`${BASE}/api/v1/health`);
  } catch (error) {
    console.error(`server not reachable at ${BASE}; start it first`);
    process.exit(1);
  }

  const state = { value: 0x123456789abcdef0n };
  let compared = 0;

  for (let i = 0; i < COUNT * 5 && compared < COUNT; i++) {
    const pieces = 2 + (nextRand(state) % 9);
    const position = randomPosition(state, pieces);
    if (!position) continue;

    const expected = normalize(refMoves(reference, position));
    const actual = normalize(await serverMoves(position));

    if (expected.join('\n') !== actual.join('\n')) {
      console.error('MISMATCH');
      console.error('board:', JSON.stringify(position));
      console.error('reference:', expected.join('\n'));
      console.error('server:', actual.join('\n'));
      process.exit(1);
    }
    compared++;
  }

  console.log(`differential legal-move check passed for ${compared} random positions`);
})().catch((error) => {
  console.error(error);
  process.exit(1);
});
