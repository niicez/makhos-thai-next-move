(function () {
  'use strict';

  const API_BASE = '/api/v1';
  const TOOL_PIECES = { lm: 1, lk: 2, dm: -1, dk: -2, erase: 0 };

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

  function squareName(cell) {
    const file = 'abcdefgh'[cell % 8];
    const rank = 8 - Math.floor(cell / 8);
    return file + rank;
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

  const ui = {
    board: startBoard(),
    side: -1,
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
    flipped: false,
    calculating: false,
    gameOver: null,
    lastAction: 'Loaded the starting position'
  };

  let activeScenario = -1;
  let scenarioStep = 0;
  let syncToken = 0;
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
      noProgress: ui.noProgress
    };
  }

  async function postJson(path, body) {
    const response = await fetch(path, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(body)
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

  async function syncLegalMoves() {
    const token = ++syncToken;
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
        ? sideName(ui.side) + ' has no legal moves — ' + sideName(-ui.side) + ' wins.'
        : null;
      render();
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
    ui.suggestion = null;
    ui.selection = null;
    ui.chooser = null;
    ui.gameOver = null;
    ui.history = [];
    ui.positionHistory = [];
    ui.noProgress = 0;
    ui.lastAction = 'Side to move set to ' + sideName(side);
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
    ui.lastAction = note;
    render();
    syncLegalMoves();
  }

  function resetStart() {
    ui.board = startBoard();
    ui.side = -1;
    ui.ply = 1;
    ui.noProgress = 0;
    ui.history = [];
    ui.positionHistory = [];
    ui.suggestion = null;
    ui.selection = null;
    ui.chooser = null;
    ui.gameOver = null;
    ui.calculating = false;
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
    ui.lastAction = 'Undid the last applied move';
    render();
    syncLegalMoves();
  }

  function applyMove(move, verb) {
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
    ui.lastAction = (verb || 'Played') + ' ' + moveText(move);
    render();
    syncLegalMoves();
  }

  function nextMove() {
    if (!ui.suggestion || ui.calculating) return;
    applyMove(ui.suggestion.bestMove, 'Applied');
  }

  async function calculate() {
    if (ui.calculating || ui.syncing || ui.offline) return;

    ui.calculating = true;
    ui.suggestion = null;
    ui.selection = null;
    ui.chooser = null;
    ui.gameOver = null;
    ui.lastAction = 'Calculating…';
    render();

    try {
      const data = await postJson(API_BASE + '/best-move', bestMoveBody());
      ui.calculating = false;
      ui.offline = false;

      if (data.status === 'ok' && data.bestMove) {
        ui.suggestion = data;
        ui.lastAction = 'Calculated best move at depth ' + data.depth;
      } else if (data.status === 'draw') {
        ui.suggestion = null;
        ui.gameOver = 'Draw — ' + (data.reason || 'draw rule');
        ui.lastAction = 'Calculate: draw';
      } else if (data.status === 'game_over') {
        ui.suggestion = null;
        ui.gameOver = sideName(ui.side) + ' has no legal moves — ' + sideName(-ui.side) + ' wins.';
        ui.lastAction = 'Calculate: game over';
      } else {
        ui.suggestion = null;
        ui.gameOver = 'Unexpected engine response.';
        ui.lastAction = 'Calculate: unexpected response';
      }
    } catch (error) {
      ui.calculating = false;
      ui.offline = true;
      ui.suggestion = null;
      ui.gameOver = 'Engine request failed: ' + error.message;
      ui.lastAction = 'Calculate: failed';
    }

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

  function renderBoard() {
    const out = [];
    for (let displayRow = 0; displayRow < 8; displayRow++) {
      for (let displayCol = 0; displayCol < 8; displayCol++) {
        const row = ui.flipped ? 7 - displayRow : displayRow;
        const col = ui.flipped ? 7 - displayCol : displayCol;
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

        if (ui.selection) {
          if (ui.selection.from === idx) cls += ' move-source';
          if (ui.selection.targets.has(idx)) cls += ' move-dest';
        }

        let inner = '';
        if (piece) {
          inner += '<span class="piece ' + (piece > 0 ? 'light-piece' : 'dark-piece') +
                   (Math.abs(piece) === 2 ? ' king' : '') + '"></span>';
        }
        if (displayRow === 7) inner += '<span class="coord file">' + 'abcdefgh'[col] + '</span>';
        if (displayCol === 0) inner += '<span class="coord rank">' + (8 - row) + '</span>';
        if (badge) inner += '<span class="badge">' + badge + '</span>';

        out.push('<button type="button" class="' + cls + '" data-idx="' + idx +
                 '" aria-label="' + squareName(idx) + '">' + inner + '</button>');
      }
    }
    $('board').innerHTML = out.join('');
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
      el.textContent = 'No suggestion yet. Set up the position, pick the side to move, then press “Calculate best move”.';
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
      scoreText = 'heuristic score ' + (r.score / 100).toFixed(2) + ' for ' + sideName(ui.side);
    }

    const provenance = r.source === 'tablebase'
      ? 'tablebase (proven)'
      : (r.proven ? 'search (proven)' : 'heuristic best (not solved)');
    const depthText = r.source === 'tablebase' ? 'tablebase' : 'depth ' + r.depth;

    el.className = 'result has';
    el.innerHTML =
      '<div class="best-move"><span class="tag">Best move for ' + sideName(ui.side) + '</span>' +
      '<strong>' + escapeHtml(moveText(r.bestMove)) + '</strong></div>' +
      '<div class="stats">' + escapeHtml(depthText) + ' · ' + Number(r.nodes).toLocaleString() + ' nodes · ' +
      escapeHtml(provenance) + ' · ' + escapeHtml(scoreText) + '</div>';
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
      ['Side to move', sideName(ui.side)],
      ['Light pieces', light + ' (' + lightKings + ' king' + (lightKings === 1 ? '' : 's') + ')'],
      ['Dark pieces', dark + ' (' + darkKings + ' king' + (darkKings === 1 ? '' : 's') + ')'],
      ['Move number', String(ui.ply)],
      ['Applied moves on tool', String(ui.history.length)],
      ['Engine', engine],
      ['Last action', ui.lastAction]
    ];
    $('statePanel').innerHTML = rows.map(function (row) {
      return '<div><span>' + escapeHtml(row[0]) + '</span><strong>' + escapeHtml(row[1]) + '</strong></div>';
    }).join('');
  }

  function renderControls() {
    $('turnLight').classList.toggle('active', ui.side === 1);
    $('turnDark').classList.toggle('active', ui.side === -1);

    const tools = document.querySelectorAll('#palette [data-tool]');
    for (const button of tools) {
      button.classList.toggle('active', button.dataset.tool === ui.tool);
    }

    $('nextBtn').disabled = !ui.suggestion || ui.calculating;
    $('undoBtn').disabled = ui.history.length === 0;

    const calculateButton = $('calculateBtn');
    calculateButton.disabled = ui.calculating || ui.syncing || ui.offline;
    calculateButton.textContent = ui.calculating ? 'Calculating…' : 'Calculate best move';
  }

  function render() {
    renderBoard();
    renderResult();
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
      desc: 'A quiet mid-game with Light to move. Watch the full loop: calculate, apply with Next, then undo.',
      setup: function () {
        loadPosition([
          [1, 0, 1], [1, 2, 1], [1, 4, 1],
          [6, 1, -1], [6, 3, -1], [6, 5, -1]
        ], 1, 'Sample mid-game loaded — Light to move');
      },
      steps: [
        { label: 'Calculate the best move for Light', run: calculate },
        { label: 'Apply it with Next (updates the tool board)', run: nextMove },
        { label: 'Undo the applied move', run: undo }
      ]
    },
    {
      name: 'Forced multi-jump',
      desc: 'Light has a compulsory triple capture available, ending in promotion. Captures are forced, so Calculate must return that sequence.',
      setup: function () {
        loadPosition([
          [1, 0, 1],
          [2, 1, -1], [4, 3, -1], [6, 5, -1]
        ], 1, 'Forced-capture position loaded — Light to move');
      },
      steps: [
        { label: 'Calculate — a capture is compulsory', run: calculate },
        { label: 'Apply the triple jump and promotion with Next', run: nextMove }
      ]
    },
    {
      name: 'Opponent’s turn',
      desc: 'The same position, but now you want the opponent’s best move. Switch the side to move, then calculate.',
      setup: function () {
        loadPosition([
          [1, 0, 1], [1, 2, 1], [1, 4, 1],
          [6, 1, -1], [6, 3, -1], [6, 5, -1]
        ], 1, 'Sample mid-game loaded — currently Light to move');
      },
      steps: [
        { label: 'Select Dark as the side to move', run: function () { setSide(-1); } },
        { label: 'Calculate the best move for Dark', run: calculate }
      ]
    },
    {
      name: 'Game over',
      desc: 'Light has no pieces left. The calculator should declare the game over instead of inventing a move.',
      setup: function () {
        loadPosition([
          [7, 6, -2], [1, 0, -1]
        ], 1, 'No-pieces position loaded — Light to move');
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
  $('turnDark').addEventListener('click', function () { setSide(-1); });
  $('calculateBtn').addEventListener('click', calculate);
  $('nextBtn').addEventListener('click', nextMove);
  $('undoBtn').addEventListener('click', undo);
  $('resetBtn').addEventListener('click', resetStart);
  $('clearBtn').addEventListener('click', clearBoard);
  $('flipBtn').addEventListener('click', function () {
    ui.flipped = !ui.flipped;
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
