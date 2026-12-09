(function () {
  'use strict';

  const API_BASE = '/api/v1';
  const TOOL_PIECES = { lm: 1, lk: 2, dm: -1, dk: -2, erase: 0 };
  const PLAYER_SIDE = -1; // Dark (black)
  const AUTO_MOVE_KEY = 'makhos.autoMove';
  const AUTO_CALC_KEY = 'makhos.autoCalc';
  const MAX_NODES_KEY = 'makhos.maxNodes';
  const NODES_MIN = 1_000_000;
  const NODES_MAX = 100_000_000;
  const NODES_DEFAULT = 50_000_000;
  const NODES_STEP = 1_000_000;
  const AUTO_CALC_DELAY_MS = 400;
  const AUTO_APPLY_DELAY_MS = 800;

  function $(id) {
    return document.getElementById(id);
  }

  function startBoard() {
    const board = new Array(64).fill(0);
    for (let r = 6; r < 8; r++) {
      for (let c = 0; c < 8; c++) {
        if ((r + c) % 2 === 1) board[r * 8 + c] = -1;
      }
    }
    for (let r = 0; r < 2; r++) {
      for (let c = 0; c < 8; c++) {
        if ((r + c) % 2 === 1) board[r * 8 + c] = 1;
      }
    }
    return board;
  }

  function sideName(side) {
    return side === 1 ? 'Light' : 'Dark';
  }

  function sideLabel(side) {
    return side === PLAYER_SIDE ? 'Dark (you)' : 'Light (opponent)';
  }

  function loadStoredBoolean(key, fallback) {
    try {
      const stored = localStorage.getItem(key);
      return stored === null ? fallback : stored === 'true';
    } catch (err) {
      return fallback;
    }
  }

  function saveStoredBoolean(key, value) {
    try {
      localStorage.setItem(key, String(value));
    } catch (err) {
      /* storage unavailable */
    }
  }

  function clampNodes(value, min, max, step) {
    const number = Number(value);
    if (!Number.isFinite(number)) return min;
    const clamped = Math.min(max, Math.max(min, number));
    return Math.round(clamped / step) * step;
  }

  function loadStoredNumber(key, fallback, min, max, step) {
    try {
      const stored = localStorage.getItem(key);
      if (stored === null) return fallback;
      const number = Number(stored);
      return Number.isFinite(number) ? clampNodes(number, min, max, step) : fallback;
    } catch (err) {
      return fallback;
    }
  }

  function saveStoredNumber(key, value) {
    try {
      localStorage.setItem(key, String(value));
    } catch (err) {
      /* storage unavailable */
    }
  }

  function formatNodes(value) {
    return value / 1_000_000 + 'M';
  }

  const SQUARE_NUMBERS = (function () {
    const numbers = new Array(64).fill(0);
    for (let row = 0; row < 8; row++) {
      for (let col = 0; col < 8; col++) {
        if ((row + col) % 2 !== 1) continue;
        const base = (7 - row) * 4;
        const within = col % 2 === 0 ? 4 - col / 2 : 4 - (col - 1) / 2;
        numbers[row * 8 + col] = base + within;
      }
    }
    return numbers;
  })();

  function squareNumber(cell) {
    return SQUARE_NUMBERS[cell] || 0;
  }

  function squareName(cell) {
    const number = SQUARE_NUMBERS[cell];
    return number ? String(number) : 'cell ' + (cell + 1);
  }

  function isPlayableCell(cell) {
    const r = Math.floor(cell / 8);
    const c = cell % 8;
    return (r + c) % 2 === 1;
  }

  function escapeHtml(value) {
    return String(value).replace(/[&<>"']/g, function (ch) {
      return { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[ch];
    });
  }

  function moveText(move) {
    const names = [move.from].concat(move.path).map(squareName);
    const extras = [];
    if (move.captured.length > 0) {
      extras.push(move.captured.length + ' capture' + (move.captured.length === 1 ? '' : 's'));
    }
    if (move.promotes) extras.push('promotes');
    return names.join(' → ') + (extras.length ? ' (' + extras.join(', ') + ')' : '');
  }

  function moveDetailText(move) {
    const captures = move.captured.map(squareName);
    return moveText(move) + (captures.length ? ' — captures ' + captures.join(', ') : '');
  }

  function cloneMove(move) {
    return {
      from: move.from,
      path: move.path.slice(),
      captured: move.captured.slice(),
      promotes: move.promotes
    };
  }

  const ui = {
    board: startBoard(),
    side: PLAYER_SIDE,
    ply: 1,
    noProgress: 0,
    history: [],
    positionHistory: [],
    legalMoves: [],
    syncing: false,
    offline: false,
    suggestion: null,
    selection: null,
    chooser: null,
    tool: 'select',
    calculating: false,
    calcAuto: false,
    gameOver: null,
    autoCalc: loadStoredBoolean(AUTO_CALC_KEY, true),
    autoMove: loadStoredBoolean(AUTO_MOVE_KEY, true),
    maxNodes: loadStoredNumber(MAX_NODES_KEY, NODES_DEFAULT, NODES_MIN, NODES_MAX, NODES_STEP),
    autoApplyArmed: true, // a fresh page load counts as an auto-move trigger
    pendingAutoApply: false,
    moveHighlight: null,
    lastAction: 'Loaded the starting position'
  };

  let activeScenario = -1;
  let scenarioStep = 0;
  let syncToken = 0;
  let activeCalcController = null;
  let calcRequestId = 0;
  let autoCalcTimer = null;
  let autoApplyTimer = null;
  let autoApplySuggestion = null;
  let drag = null;

  /* ---------- API ---------- */

  function positionBody() {
    return {
      board: ui.board.slice(),
      sideToMove: ui.side === 1 ? 'light' : 'dark'
    };
  }

  function bestMoveBody() {
    return {
      board: ui.board.slice(),
      sideToMove: ui.side === 1 ? 'light' : 'dark',
      history: ui.positionHistory.map(function (entry) {
        return {
          board: entry.board.slice(),
          sideToMove: entry.side === 1 ? 'light' : 'dark'
        };
      }),
      noProgress: ui.noProgress,
      maxNodes: ui.maxNodes
    };
  }

  async function postJson(path, body, signal) {
    const response = await fetch(path, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(body),
      signal: signal
    });
    if (!response.ok) {
      let message = response.status + ' ' + response.statusText;
      try {
        const data = await response.json();
        if (data && data.error) message = data.error;
      } catch (err) {
        /* keep the status text */
      }
      throw new Error(message);
    }
    return response.json();
  }

  function canAutoCalculate() {
    return ui.autoCalc && !ui.offline && !ui.syncing && !ui.gameOver && ui.side === PLAYER_SIDE;
  }

  function cancelAutoCalc() {
    if (autoCalcTimer !== null) {
      clearTimeout(autoCalcTimer);
      autoCalcTimer = null;
    }
  }

  function scheduleAutoCalculate() {
    cancelAutoCalc();
    if (!canAutoCalculate()) return;
    autoCalcTimer = setTimeout(function () {
      autoCalcTimer = null;
      if (canAutoCalculate()) calculate({ auto: true });
    }, AUTO_CALC_DELAY_MS);
  }

  function cancelPendingAutoApply() {
    if (autoApplyTimer !== null) {
      clearTimeout(autoApplyTimer);
      autoApplyTimer = null;
    }
    autoApplySuggestion = null;
    ui.pendingAutoApply = false;
  }

  function scheduleAutoApply(data) {
    if (!ui.autoMove || !ui.autoApplyArmed) return;
    if (ui.side !== PLAYER_SIDE) return;
    if (!data || data.status !== 'ok' || !data.bestMove) return;
    if (drag !== null) return;

    cancelPendingAutoApply();
    autoApplySuggestion = data;
    ui.pendingAutoApply = true;
    autoApplyTimer = setTimeout(function () {
      autoApplyTimer = null;
      const suggestion = autoApplySuggestion;
      autoApplySuggestion = null;
      ui.pendingAutoApply = false;
      if (drag !== null || ui.suggestion !== suggestion || ui.side !== PLAYER_SIDE) {
        render();
        return;
      }
      applyMove(suggestion.bestMove, 'Auto-applied');
    }, AUTO_APPLY_DELAY_MS);
    render();
  }

  async function syncLegalMoves() {
    const token = ++syncToken;
    calcRequestId += 1; // invalidate calculations for the previous position
    if (activeCalcController) {
      activeCalcController.abort();
      activeCalcController = null;
    }
    ui.calculating = false;
    ui.calcAuto = false;
    cancelAutoCalc();
    cancelPendingAutoApply();
    ui.syncing = true;
    ui.legalMoves = [];
    ui.selection = null;
    render();

    try {
      const data = await postJson(API_BASE + '/legal-moves', positionBody());
      if (token !== syncToken) return;
      ui.syncing = false;
      ui.offline = false;
      ui.legalMoves = data.moves || [];
      ui.gameOver = data.status === 'game_over'
        ? sideLabel(ui.side) + ' has no legal moves — ' + sideLabel(-ui.side) + ' wins.'
        : null;
      render();
      scheduleAutoCalculate();
    } catch (error) {
      if (token !== syncToken) return;
      ui.syncing = false;
      ui.offline = true;
      ui.legalMoves = [];
      ui.lastAction = 'Engine offline — ' + error.message;
      render();
    }
  }

  function targetsFor(from) {
    const targets = new Map();
    for (const move of ui.legalMoves) {
      if (move.from !== from) continue;
      const dest = move.path[move.path.length - 1];
      if (!targets.has(dest)) targets.set(dest, []);
      targets.get(dest).push(move);
    }
    return targets;
  }

  /* ---------- state mutations ---------- */

  function snapshot() {
    return {
      board: ui.board.slice(),
      side: ui.side,
      ply: ui.ply,
      noProgress: ui.noProgress,
      positionHistory: ui.positionHistory.map(function (entry) {
        return { board: entry.board.slice(), side: entry.side };
      })
    };
  }

  function paint(idx, piece) {
    ui.board[idx] = piece;
    ui.autoApplyArmed = false;
    ui.moveHighlight = null;
    cancelPendingAutoApply();
    ui.suggestion = null;
    ui.selection = null;
    ui.chooser = null;
    ui.gameOver = null;
    ui.history = [];
    ui.positionHistory = [];
    ui.noProgress = 0;
    ui.ply = 1;
    ui.lastAction = 'Edited ' + squareName(idx);
    render();
    syncLegalMoves();
  }

  function setSide(side) {
    ui.side = side;
    ui.autoApplyArmed = false;
    ui.moveHighlight = null;
    cancelPendingAutoApply();
    ui.suggestion = null;
    ui.selection = null;
    ui.chooser = null;
    ui.gameOver = null;
    ui.history = [];
    ui.positionHistory = [];
    ui.noProgress = 0;
    ui.lastAction = 'Side to move set to ' + sideLabel(side);
    render();
    syncLegalMoves();
  }

  function loadPosition(placements, side, note) {
    const board = new Array(64).fill(0);
    for (const placement of placements) {
      board[placement[0] * 8 + placement[1]] = placement[2];
    }
    ui.board = board;
    ui.side = side;
    ui.ply = 1;
    ui.noProgress = 0;
    ui.history = [];
    ui.positionHistory = [];
    ui.suggestion = null;
    ui.selection = null;
    ui.chooser = null;
    ui.gameOver = null;
    ui.calculating = false;
    ui.autoApplyArmed = false;
    ui.moveHighlight = null;
    cancelPendingAutoApply();
    ui.lastAction = note;
    render();
    syncLegalMoves();
  }

  function resetStart() {
    ui.board = startBoard();
    ui.side = PLAYER_SIDE;
    ui.ply = 1;
    ui.noProgress = 0;
    ui.history = [];
    ui.positionHistory = [];
    ui.suggestion = null;
    ui.selection = null;
    ui.chooser = null;
    ui.gameOver = null;
    ui.calculating = false;
    ui.autoApplyArmed = false;
    ui.moveHighlight = null;
    cancelPendingAutoApply();
    ui.lastAction = 'Reset to the starting position';
    render();
    syncLegalMoves();
  }

  function clearBoard() {
    ui.board = new Array(64).fill(0);
    ui.ply = 1;
    ui.noProgress = 0;
    ui.history = [];
    ui.positionHistory = [];
    ui.suggestion = null;
    ui.selection = null;
    ui.chooser = null;
    ui.gameOver = null;
    ui.calculating = false;
    ui.autoApplyArmed = false;
    ui.moveHighlight = null;
    cancelPendingAutoApply();
    ui.lastAction = 'Cleared the board';
    render();
    syncLegalMoves();
  }

  function undo() {
    if (ui.history.length === 0) return;
    const previous = ui.history.pop();
    ui.board = previous.board;
    ui.side = previous.side;
    ui.ply = previous.ply;
    ui.noProgress = previous.noProgress;
    ui.positionHistory = previous.positionHistory;
    ui.suggestion = null;
    ui.selection = null;
    ui.chooser = null;
    ui.gameOver = null;
    ui.autoApplyArmed = false;
    ui.moveHighlight = null;
    cancelPendingAutoApply();
    ui.lastAction = 'Undid the last applied move';
    render();
    syncLegalMoves();
  }

  function applyMove(move, verb) {
    const mover = ui.side;
    cancelPendingAutoApply();
    ui.autoApplyArmed = true;
    ui.history.push(snapshot());
    ui.positionHistory.push({ board: ui.board.slice(), side: ui.side });

    const board = ui.board.slice();
    const piece = board[move.from];
    for (const captured of move.captured) board[captured] = 0;
    board[move.from] = 0;
    const dest = move.path[move.path.length - 1];
    board[dest] = move.promotes ? (piece > 0 ? 2 : -2) : piece;

    ui.board = board;
    ui.side = -ui.side;
    ui.ply += 1;
    ui.noProgress = (move.captured.length > 0 || move.promotes) ? 0 : ui.noProgress + 1;
    ui.suggestion = null;
    ui.selection = null;
    ui.chooser = null;
    ui.gameOver = null;
    ui.moveHighlight = mover === PLAYER_SIDE ? { mover: mover, move: cloneMove(move) } : null;
    ui.lastAction = (verb || 'Played') + ' ' + moveText(move);
    render();
    syncLegalMoves();
  }

  function nextMove() {
    if (!ui.suggestion || ui.calculating) return;
    applyMove(ui.suggestion.bestMove, 'Applied');
  }

  function mirrorSampleOpponentMove() {
    if (ui.legalMoves.length === 0) {
      ui.lastAction = 'No legal move available to mirror.';
      render();
      return;
    }
    applyMove(ui.legalMoves[0], 'Mirrored');
  }

  function noteAutoMoveResume() {
    ui.lastAction = 'Dark to move — auto-calculation resumes.';
    render();
  }

  async function calculate(options) {
    const opts = options || {};
    if (ui.syncing || ui.offline) return;
    if (ui.calculating && !opts.auto) return;

    cancelAutoCalc();
    cancelPendingAutoApply();
    if (activeCalcController) {
      activeCalcController.abort();
      activeCalcController = null;
    }

    if (!opts.auto) ui.autoApplyArmed = ui.side === PLAYER_SIDE;

    const requestId = ++calcRequestId;
    const controller = new AbortController();
    activeCalcController = controller;
    ui.calculating = true;
    ui.calcAuto = !!opts.auto;
    ui.suggestion = null;
    if (!opts.auto) {
      ui.selection = null;
      ui.chooser = null;
    }
    ui.gameOver = null;
    ui.lastAction = opts.auto ? 'Auto-calculating for Dark…' : 'Calculating…';
    render();

    try {
      const data = await postJson(API_BASE + '/best-move', bestMoveBody(), controller.signal);
      if (activeCalcController === controller) activeCalcController = null;
      if (requestId !== calcRequestId) return; // superseded by a newer position or request
      ui.calculating = false;
      ui.offline = false;

      if (data.status === 'ok' && data.bestMove) {
        ui.suggestion = data;
        ui.lastAction = (opts.auto ? 'Auto-calculated' : 'Calculated') + ' best move at depth ' + data.depth;
      } else if (data.status === 'draw') {
        ui.suggestion = null;
        ui.gameOver = 'Draw — ' + (data.reason || 'draw rule');
        ui.lastAction = 'Calculate: draw';
      } else if (data.status === 'game_over') {
        ui.suggestion = null;
        ui.gameOver = sideLabel(ui.side) + ' has no legal moves — ' + sideLabel(-ui.side) + ' wins.';
        ui.lastAction = 'Calculate: game over';
      } else {
        ui.suggestion = null;
        ui.gameOver = 'Unexpected engine response.';
        ui.lastAction = 'Calculate: unexpected response';
      }

      scheduleAutoApply(data);
    } catch (error) {
      if (activeCalcController === controller) activeCalcController = null;
      if (requestId !== calcRequestId) return;
      if (error && error.name === 'AbortError') return;
      ui.calculating = false;
      ui.offline = true;
      ui.suggestion = null;
      ui.gameOver = 'Engine request failed: ' + error.message;
      ui.lastAction = 'Calculate: failed';
    }

    render();
  }

  function cancelCalculate() {
    const wasCalculating = ui.calculating;
    if (!wasCalculating && !ui.pendingAutoApply) return;

    calcRequestId += 1;
    if (activeCalcController) {
      activeCalcController.abort();
      activeCalcController = null;
    }
    cancelAutoCalc();
    cancelPendingAutoApply();
    ui.calculating = false;
    ui.calcAuto = false;
    ui.autoApplyArmed = false;
    ui.suggestion = null;
    ui.lastAction = wasCalculating ? 'Calculation cancelled.' : 'Auto-move cancelled.';
    render();
  }

  /* ---------- selection and tap input ---------- */

  function selectPiece(from) {
    if (ui.offline) {
      ui.lastAction = 'Engine offline — legal moves unavailable.';
      render();
      return;
    }
    if (ui.syncing) {
      ui.lastAction = 'Syncing legal moves…';
      render();
      return;
    }

    const targets = targetsFor(from);
    if (targets.size === 0) {
      ui.selection = null;
      ui.chooser = null;
      ui.lastAction = ui.legalMoves.some(function (move) { return move.captured.length > 0; })
        ? 'A capture is compulsory — select a capturing piece.'
        : 'No legal moves for that piece.';
      render();
      return;
    }

    ui.selection = { from: from, targets: targets };
    ui.suggestion = null;
    ui.chooser = null;
    ui.gameOver = null;
    ui.lastAction = 'Selected ' + squareName(from);
    render();
  }

  function clearSelection() {
    if (!ui.selection && !ui.chooser) return;
    ui.selection = null;
    ui.chooser = null;
    render();
  }

  function chooseAndPlay(moves) {
    if (!moves || moves.length === 0) return;
    if (moves.length === 1) {
      applyMove(moves[0], 'Played');
      return;
    }
    ui.chooser = {
      dest: moves[0].path[moves[0].path.length - 1],
      moves: moves
    };
    ui.suggestion = null;
    ui.lastAction = 'Choose a capture chain';
    render();
  }

  function handleTap(idx) {
    if (ui.calculating) return;
    ui.autoApplyArmed = false;
    cancelPendingAutoApply();

    if (ui.syncing) {
      ui.lastAction = 'Syncing legal moves…';
      render();
      return;
    }

    if (ui.chooser) {
      ui.chooser = null;
      ui.selection = null;
      ui.lastAction = 'Capture choice cancelled';
      render();
      return;
    }

    const piece = ui.board[idx];

    if (ui.tool !== 'select') {
      const toolPiece = TOOL_PIECES[ui.tool];
      if (toolPiece !== 0 && !isPlayableCell(idx)) return;
      paint(idx, toolPiece);
      return;
    }

    if (ui.selection) {
      if (ui.selection.targets.has(idx)) {
        chooseAndPlay(ui.selection.targets.get(idx));
        return;
      }
      if (ui.selection.from === idx) {
        clearSelection();
        return;
      }
      if (piece !== 0 && (piece > 0 ? 1 : -1) === ui.side) {
        selectPiece(idx);
        return;
      }
      clearSelection();
      return;
    }

    if (piece !== 0 && (piece > 0 ? 1 : -1) === ui.side) {
      selectPiece(idx);
    }
  }

  /* ---------- drag input ---------- */

  function cellFromPoint(x, y) {
    const element = document.elementFromPoint(x, y);
    if (!element) return null;
    const cell = element.closest('[data-idx]');
    return cell ? Number(cell.dataset.idx) : null;
  }

  function beginDrag(e) {
    if (ui.calculating) return;
    if (e.button !== undefined && e.button !== 0) return;
    const cell = e.target.closest('[data-idx]');
    if (!cell) return;

    ui.autoApplyArmed = false;
    cancelPendingAutoApply();
    const idx = Number(cell.dataset.idx);
    const piece = ui.board[idx];
    const hasPiece = piece !== 0;
    const own = hasPiece && (piece > 0 ? 1 : -1) === ui.side;
    const canMove = own && !ui.syncing && !ui.offline;

    drag = {
      pointerId: e.pointerId,
      from: idx,
      own: own,
      hasPiece: hasPiece,
      canMove: canMove,
      startX: e.clientX,
      startY: e.clientY,
      moved: false,
      active: false,
      targets: canMove ? targetsFor(idx) : new Map()
    };

    const boardElement = $('board');
    if (boardElement.setPointerCapture) {
      try {
        boardElement.setPointerCapture(e.pointerId);
      } catch (err) {
        /* ignore */
      }
    }
  }

  function moveDrag(e) {
    if (!drag || e.pointerId !== drag.pointerId) return;

    const dx = e.clientX - drag.startX;
    const dy = e.clientY - drag.startY;
    if (!drag.moved && (dx * dx + dy * dy) > 36) drag.moved = true;

    if (!drag.active && drag.moved && drag.hasPiece) {
      drag.active = true;
      ui.suggestion = null;
      ui.chooser = null;
      if (drag.canMove) {
        ui.selection = { from: drag.from, targets: drag.targets };
      }
      ui.lastAction = drag.canMove
        ? 'Dragging ' + squareName(drag.from)
        : (ui.syncing
          ? 'Syncing legal moves…'
          : (ui.offline ? 'Engine offline — legal moves unavailable.' : 'Only the side to move can move.'));
      render();
    }
  }

  function endDrag(e) {
    if (!drag || e.pointerId !== drag.pointerId) return;
    const current = drag;
    drag = null;

    if (!current.active) {
      if (current.moved) {
        ui.lastAction = 'Drag cancelled';
        render();
        return;
      }
      handleTap(current.from);
      return;
    }

    const idx = cellFromPoint(e.clientX, e.clientY);

    if (idx === current.from) {
      ui.selection = null;
      ui.lastAction = 'Move cancelled';
      render();
      return;
    }

    if (current.canMove && idx !== null && current.targets.has(idx)) {
      chooseAndPlay(current.targets.get(idx));
      return;
    }

    ui.selection = null;
    let reason = 'Not a legal move — snapped back.';
    if (!current.own) {
      reason = 'Only the side to move can move.';
    } else if (!current.canMove) {
      reason = ui.syncing
        ? 'Syncing legal moves…'
        : (ui.offline ? 'Engine offline — legal moves unavailable.' : 'Only the side to move can move.');
    } else if (current.targets.size === 0) {
      reason = ui.legalMoves.some(function (move) { return move.captured.length > 0; })
        ? 'A capture is compulsory — select a capturing piece.'
        : 'No legal moves for that piece.';
    }
    ui.lastAction = reason;
    render();
  }

  /* ---------- rendering ---------- */

  function cellCenter(cell) {
    const row = Math.floor(cell / 8);
    const col = cell % 8;
    return { x: col * 100 + 50, y: row * 100 + 50 };
  }

  function renderMoveTrace() {
    if (!ui.moveHighlight) return '';
    const move = ui.moveHighlight.move;
    const points = [move.from].concat(move.path).map(function (cell) {
      const center = cellCenter(cell);
      return center.x + ',' + center.y;
    }).join(' ');
    return '<svg class="move-trace" viewBox="0 0 800 800" preserveAspectRatio="none" aria-hidden="true">' +
      '<defs><marker id="move-trace-arrow" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="4" markerHeight="4" orient="auto">' +
      '<path d="M 0 0 L 10 5 L 0 10 z"></path></marker></defs>' +
      '<polyline points="' + points + '" marker-end="url(#move-trace-arrow)"></polyline>' +
      '</svg>';
  }

  function renderBoard() {
    const out = [];
    for (let row = 0; row < 8; row++) {
      for (let col = 0; col < 8; col++) {
        const idx = row * 8 + col;
        const piece = ui.board[idx];

        let cls = 'cell ' + (((row + col) % 2 === 0) ? 'light' : 'dark');
        if (!isPlayableCell(idx)) cls += ' unplayable';

        let badge = '';
        if (ui.suggestion) {
          const move = ui.suggestion.bestMove;
          if (move.from === idx) cls += ' suggest-from';
          for (let k = 0; k < move.path.length; k++) {
            if (move.path[k] === idx) {
              cls += ' suggest-land';
              badge = String(k + 1);
            }
          }
          if (move.captured.indexOf(idx) !== -1) cls += ' suggest-captured';
        }

        if (ui.moveHighlight) {
          const last = ui.moveHighlight.move;
          if (last.from === idx) cls += ' last-from';
          for (let k = 0; k < last.path.length; k++) {
            if (last.path[k] === idx) {
              cls += ' last-path';
              if (k === last.path.length - 1) cls += ' last-to';
            }
          }
          if (last.captured.indexOf(idx) !== -1) cls += ' last-captured';
        }

        if (ui.selection) {
          if (ui.selection.from === idx) cls += ' move-source';
          if (ui.selection.targets.has(idx)) cls += ' move-dest';
        }

        const number = squareNumber(idx);
        let inner = '';
        if (number) inner += '<span class="coord number">' + number + '</span>';
        if (piece) {
          inner += '<span class="piece ' + (piece > 0 ? 'light-piece' : 'dark-piece') +
                   (Math.abs(piece) === 2 ? ' king' : '') + '"></span>';
        }
        if (badge) inner += '<span class="badge">' + badge + '</span>';

        out.push('<button type="button" class="' + cls + '" data-idx="' + idx +
                 '" aria-label="' + squareName(idx) + '">' + inner + '</button>');
      }
    }
    $('board').innerHTML = out.join('') + renderMoveTrace();
  }

  function renderResult() {
    const el = $('result');

    if (ui.offline) {
      el.className = 'result over';
      el.innerHTML = '<strong>Engine offline.</strong> Start the server with <code>cargo run --release -p makhos-server</code> and reload.';
      return;
    }
    if (ui.syncing) {
      el.className = 'result busy';
      el.textContent = 'Syncing legal moves…';
      return;
    }
    if (ui.calculating) {
      el.className = 'result busy';
      el.textContent = 'Calculating…';
      return;
    }
    if (ui.gameOver) {
      el.className = 'result over';
      el.innerHTML = '<strong>Game over.</strong> ' + escapeHtml(ui.gameOver);
      return;
    }
    if (!ui.suggestion) {
      el.className = 'result idle';
      if (ui.side !== PLAYER_SIDE) {
        el.textContent = 'Opponent to move — mirror their move on the tool board. Auto-calculation is paused; Calculate gives a prediction.';
      } else if (!ui.autoCalc) {
        el.textContent = 'Auto-calculation is off. Set up the position and press Calculate.';
      } else {
        el.textContent = 'No suggestion yet. Auto-calculation runs after each change; press Calculate to re-run.';
      }
      return;
    }

    const r = ui.suggestion;
    let scoreText;
    if (r.scoreType === 'win') {
      scoreText = 'proven win' + (r.mateIn ? ' in about ' + r.mateIn + ' move' + (r.mateIn === 1 ? '' : 's') : '');
    } else if (r.scoreType === 'loss') {
      scoreText = 'proven loss' + (r.mateIn ? ' in about ' + r.mateIn + ' move' + (r.mateIn === 1 ? '' : 's') : '');
    } else if (r.scoreType === 'draw') {
      scoreText = 'proven draw';
    } else {
      scoreText = 'heuristic score ' + (r.score / 100).toFixed(2) + ' for ' + sideLabel(ui.side);
    }

    const provenance = r.source === 'tablebase'
      ? 'tablebase (proven)'
      : (r.proven ? 'search (proven)' : 'heuristic best (not solved)');
    const depthText = r.source === 'tablebase' ? 'tablebase' : 'depth ' + r.depth;

    const tagText = ui.side === PLAYER_SIDE ? 'Best move for you (Dark)' : 'Opponent prediction (Light)';
    const pendingText = ui.pendingAutoApply ? ' · auto-applying…' : '';
    el.className = 'result has';
    el.innerHTML =
      '<div class="best-move"><span class="tag">' + tagText + '</span>' +
      '<strong>' + escapeHtml(moveText(r.bestMove)) + '</strong></div>' +
      '<div class="stats">' + escapeHtml(depthText) + ' · ' + Number(r.nodes).toLocaleString() + ' nodes · ' +
      escapeHtml(provenance) + ' · ' + escapeHtml(scoreText) + escapeHtml(pendingText) + '</div>';
  }

  function renderLastMove() {
    const el = $('lastMove');
    if (!ui.moveHighlight) {
      el.hidden = true;
      el.textContent = '';
      return;
    }
    el.hidden = false;
    el.textContent = 'Move ' + moveText(ui.moveHighlight.move);
  }

  function positionWarning(board) {
    const issues = [];
    const light = board.filter(function (piece) { return piece > 0; }).length;
    const dark = board.filter(function (piece) { return piece < 0; }).length;
    if (light > 8) issues.push('Light has ' + light + ' pieces (max 8).');
    if (dark > 8) issues.push('Dark has ' + dark + ' pieces (max 8).');

    for (let cell = 0; cell < 64; cell++) {
      const piece = board[cell];
      if (!piece) continue;
      const row = Math.floor(cell / 8);
      const col = cell % 8;
      if ((row + col) % 2 !== 1) {
        issues.push('A piece on ' + squareName(cell) + ' sits on a light square.');
      }
      if (Math.abs(piece) === 1) {
        const side = piece > 0 ? 1 : -1;
        const promotionRow = side === 1 ? 7 : 0;
        if (row === promotionRow) {
          issues.push('An unpromoted ' + sideName(side) + ' man on ' + squareName(cell) + ' is on its promotion row.');
        }
      }
    }
    return issues;
  }

  function renderWarning() {
    const el = $('warning');
    const issues = positionWarning(ui.board);
    if (issues.length === 0) {
      el.hidden = true;
      el.textContent = '';
      return;
    }
    el.hidden = false;
    el.innerHTML = '<strong>Position warning (calculation still allowed):</strong> ' + issues.map(escapeHtml).join(' ');
  }

  function renderChooser() {
    const el = $('chooser');
    if (!ui.chooser) {
      el.hidden = true;
      el.innerHTML = '';
      return;
    }
    el.hidden = false;
    const buttons = ui.chooser.moves.map(function (move, k) {
      return '<button type="button" data-choice="' + k + '">' + escapeHtml(moveDetailText(move)) + '</button>';
    }).join('');
    el.innerHTML =
      '<h3>Which capture chain?</h3>' +
      '<p class="hint">Two or more legal chains end on ' + escapeHtml(squareName(ui.chooser.dest)) + '. Pick one.</p>' +
      buttons +
      '<button type="button" class="cancel" data-choice="cancel">Cancel</button>';
  }

  function renderState() {
    const light = ui.board.filter(function (piece) { return piece > 0; }).length;
    const dark = ui.board.filter(function (piece) { return piece < 0; }).length;
    const lightKings = ui.board.filter(function (piece) { return piece === 2; }).length;
    const darkKings = ui.board.filter(function (piece) { return piece === -2; }).length;
    const engine = ui.offline ? 'offline' : (ui.syncing ? 'syncing' : 'online');
    const rows = [
      ['Side to move', sideLabel(ui.side)],
      ['Light pieces', light + ' (' + lightKings + ' king' + (lightKings === 1 ? '' : 's') + ')'],
      ['Dark pieces', dark + ' (' + darkKings + ' king' + (darkKings === 1 ? '' : 's') + ')'],
      ['Move number', String(ui.ply)],
      ['Applied moves on tool', String(ui.history.length)],
      ['Auto-calculate', ui.autoCalc ? 'on' : 'off'],
      ['Auto-move', ui.autoMove ? 'on — best move, your turn' : 'off'],
      ['Search nodes', formatNodes(ui.maxNodes)],
      ['Engine', engine],
      ['Last action', ui.lastAction]
    ];
    $('statePanel').innerHTML = rows.map(function (row) {
      return '<div><span>' + escapeHtml(row[0]) + '</span><strong>' + escapeHtml(row[1]) + '</strong></div>';
    }).join('');
  }

  function renderControls() {
    $('turnLight').classList.toggle('active', ui.side === 1);
    $('turnDark').classList.toggle('active', ui.side === PLAYER_SIDE);

    const tools = document.querySelectorAll('#palette [data-tool]');
    for (const button of tools) {
      button.classList.toggle('active', button.dataset.tool === ui.tool);
    }

    $('nextBtn').disabled = !ui.suggestion || ui.calculating;
    $('undoBtn').disabled = ui.history.length === 0;
    $('autoCalcToggle').checked = ui.autoCalc;
    $('autoMoveToggle').checked = ui.autoMove;
    $('nodesRange').value = String(ui.maxNodes);
    $('nodesValue').textContent = formatNodes(ui.maxNodes);
    $('cancelBtn').disabled = !(ui.calculating || ui.pendingAutoApply);

    const calculateButton = $('calculateBtn');
    calculateButton.disabled = ui.calculating || ui.syncing || ui.offline;
    calculateButton.textContent = ui.calculating
      ? 'Calculating…'
      : (ui.side === PLAYER_SIDE ? 'Calculate best move' : 'Calculate prediction');
  }

  function render() {
    renderBoard();
    renderResult();
    renderLastMove();
    renderWarning();
    renderChooser();
    renderState();
    renderControls();
    renderWalkthrough();
  }

  /* ---------- guided walkthroughs ---------- */

  const scenarios = [
    {
      name: 'Your move',
      desc: 'A quiet mid-game with Dark (you) to move. Auto-calculation runs for your side; auto-move applies the suggestion, or use Next if auto-move is off.',
      setup: function () {
        loadPosition([
          [1, 0, 1], [1, 2, 1], [1, 4, 1],
          [6, 1, -1], [6, 3, -1], [6, 5, -1]
        ], PLAYER_SIDE, 'Sample mid-game loaded — Dark (you) to move');
      },
      steps: [
        { label: 'Calculate the best move for Dark (auto-calc also runs)', run: calculate },
        { label: 'Apply it with Next if auto-move is off', run: nextMove },
        { label: 'Undo the applied move', run: undo }
      ]
    },
    {
      name: 'Mirror the opponent',
      desc: 'It is Light’s (the opponent’s) turn. Auto-calculation is paused; mirror the opponent’s real move onto the tool board, then Dark’s turn resumes and auto-move replies.',
      setup: function () {
        loadPosition([
          [1, 0, 1], [1, 2, 1], [1, 4, 1],
          [6, 1, -1], [6, 3, -1], [6, 5, -1]
        ], 1, 'Light (opponent) to move — auto-calculation paused');
      },
      steps: [
        { label: 'Calculate — this is a prediction for Light', run: calculate },
        { label: 'Mirror a sample Light move onto the tool board', run: mirrorSampleOpponentMove },
        { label: 'Watch Dark’s auto-calculation and auto-move reply', run: noteAutoMoveResume }
      ]
    },
    {
      name: 'Forced multi-jump',
      desc: 'Dark (you) has a compulsory triple capture ending in promotion. If auto-move is on, the best move applies automatically; otherwise press Next.',
      setup: function () {
        loadPosition([
          [6, 7, -1],
          [5, 6, 1], [3, 4, 1], [1, 2, 1]
        ], PLAYER_SIDE, 'Forced-capture position loaded — Dark (you) to move');
      },
      steps: [
        { label: 'Calculate — a capture is compulsory', run: calculate },
        { label: 'Apply the triple jump (Next, or auto-applied)', run: nextMove }
      ]
    },
    {
      name: 'Game over',
      desc: 'Light (the opponent) has no pieces left. The calculator should declare the game over instead of inventing a move.',
      setup: function () {
        loadPosition([
          [7, 6, -2], [1, 0, -1]
        ], 1, 'No-pieces position loaded — Light (opponent) to move');
      },
      steps: [
        { label: 'Calculate — expect “game over”, not a move', run: calculate }
      ]
    }
  ];

  function renderWalkthrough() {
    const tabs = $('scenarioTabs');
    tabs.innerHTML = scenarios.map(function (scenario, i) {
      return '<button type="button" class="tab' + (i === activeScenario ? ' active' : '') +
             '" data-tab="' + i + '">' + escapeHtml(scenario.name) + '</button>';
    }).join('');

    const body = $('scenarioBody');
    if (activeScenario < 0) {
      body.innerHTML = '<p class="scenario-desc">Pick a scenario to begin. The board resets to a known position each time.</p>';
      return;
    }

    const scenario = scenarios[activeScenario];
    const stepsHtml = scenario.steps.map(function (step, k) {
      const state = k < scenarioStep ? 'done' : (k === scenarioStep ? 'current' : 'locked');
      return '<button type="button" class="step ' + state + '" data-step="' + k + '"' +
             (state === 'current' ? '' : ' disabled') + '>' +
             (k + 1) + '. ' + escapeHtml(step.label) + '</button>';
    }).join('');

    body.innerHTML =
      '<p class="scenario-desc">' + escapeHtml(scenario.desc) + '</p>' +
      '<div class="steps">' + stepsHtml + '</div>' +
      '<button type="button" class="btn ghost" id="restartScenario">Restart this scenario</button>';
  }

  /* ---------- wiring ---------- */

  $('board').addEventListener('click', function (e) {
    if (e.detail !== 0) return; // pointer interactions are handled by pointer events
    const button = e.target.closest('[data-idx]');
    if (!button) return;
    handleTap(Number(button.dataset.idx));
  });

  $('board').addEventListener('contextmenu', function (e) {
    e.preventDefault();
    if (e.button !== 2) return;
    const button = e.target.closest('[data-idx]');
    if (!button) return;
    paint(Number(button.dataset.idx), 0);
  });

  $('board').addEventListener('pointerdown', beginDrag);
  window.addEventListener('pointermove', moveDrag);
  window.addEventListener('pointerup', endDrag);
  window.addEventListener('pointercancel', function (e) {
    if (!drag || e.pointerId !== drag.pointerId) return;
    drag = null;
    ui.selection = null;
    ui.chooser = null;
    ui.lastAction = 'Move cancelled';
    render();
  });

  $('palette').addEventListener('click', function (e) {
    const button = e.target.closest('[data-tool]');
    if (!button) return;
    ui.autoApplyArmed = false;
    cancelPendingAutoApply();
    ui.tool = button.dataset.tool;
    ui.selection = null;
    ui.chooser = null;
    render();
  });

  $('chooser').addEventListener('click', function (e) {
    const button = e.target.closest('[data-choice]');
    if (!button) return;
    if (button.dataset.choice === 'cancel') {
      ui.chooser = null;
      ui.selection = null;
      ui.lastAction = 'Capture choice cancelled';
      render();
      return;
    }
    if (!ui.chooser) return;
    const move = ui.chooser.moves[Number(button.dataset.choice)];
    if (move) applyMove(move, 'Played');
  });

  $('turnLight').addEventListener('click', function () { setSide(1); });
  $('turnDark').addEventListener('click', function () { setSide(PLAYER_SIDE); });
  $('calculateBtn').addEventListener('click', function () { calculate(); });
  $('cancelBtn').addEventListener('click', cancelCalculate);
  $('nextBtn').addEventListener('click', nextMove);
  $('undoBtn').addEventListener('click', undo);
  $('resetBtn').addEventListener('click', resetStart);
  $('clearBtn').addEventListener('click', clearBoard);
  $('autoCalcToggle').addEventListener('change', function (event) {
    ui.autoCalc = event.target.checked;
    saveStoredBoolean(AUTO_CALC_KEY, ui.autoCalc);
    if (!ui.autoCalc) {
      cancelAutoCalc();
      if (ui.calculating && ui.calcAuto) cancelCalculate();
    } else if (!ui.calculating && !ui.suggestion) {
      scheduleAutoCalculate();
    }
    ui.lastAction = ui.autoCalc ? 'Auto-calculation enabled.' : 'Auto-calculation disabled.';
    render();
  });
  $('autoMoveToggle').addEventListener('change', function (event) {
    ui.autoMove = event.target.checked;
    saveStoredBoolean(AUTO_MOVE_KEY, ui.autoMove);
    if (!ui.autoMove) cancelPendingAutoApply();
    ui.lastAction = ui.autoMove
      ? 'Auto-move enabled — plays the calculated best move for Dark.'
      : 'Auto-move disabled.';
    render();
  });
  $('nodesRange').addEventListener('input', function (event) {
    ui.maxNodes = clampNodes(Number(event.target.value), NODES_MIN, NODES_MAX, NODES_STEP);
    $('nodesValue').textContent = formatNodes(ui.maxNodes);
  });
  $('nodesRange').addEventListener('change', function () {
    saveStoredNumber(MAX_NODES_KEY, ui.maxNodes);
    ui.lastAction = 'Search budget set to ' + formatNodes(ui.maxNodes) + ' nodes.';
    render();
  });

  $('scenarioTabs').addEventListener('click', function (e) {
    const button = e.target.closest('[data-tab]');
    if (!button) return;
    activeScenario = Number(button.dataset.tab);
    scenarioStep = 0;
    scenarios[activeScenario].setup();
    render();
  });

  $('scenarioBody').addEventListener('click', function (e) {
    if (e.target.id === 'restartScenario') {
      if (activeScenario < 0) return;
      scenarioStep = 0;
      scenarios[activeScenario].setup();
      render();
      return;
    }
    const button = e.target.closest('[data-step]');
    if (!button || button.disabled) return;
    const k = Number(button.dataset.step);
    if (k !== scenarioStep) return;
    scenarios[activeScenario].steps[k].run();
    scenarioStep++;
    render();
  });

  render();
  syncLegalMoves();
})();
