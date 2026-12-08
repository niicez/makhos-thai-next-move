# Next-Move Calculator UX Survey

**Date:** 2026-12-09
**Scope:** Public chess "best next move" calculators and analysis boards. This is an interface/UX survey only; it does not propose a product design.

**Evidence key**

- **Observed** — page loaded in headless Chrome at 1440x1200 (desktop) and 390x844 (mobile emulation), and the rendered board, controls, and visible text were inspected.
- **Documented** — the site blocked automated access, so its own help pages or a detailed public guide were used instead.
- **Not verified** — behaviour that could not be confirmed from either source.

## At a glance

| Tool | Position entry | Analysis trigger | Best-move display | Apply-move control | Refresh persistence | Mobile |
|---|---|---|---|---|---|---|
| [Next Chess Move](https://nextchessmove.com/) | Drag pieces, palette, side-to-move radio, castling, FEN | Explicit "Calculate Next Move" | Text only: SAN + score | None observed | None in URL; account "Saved Boards" | Not responsive (clipped at 390 px) |
| [Lichess analysis](https://lichess.org/analysis) | Board editor, palette, FEN via URL, PGN import, side to move | Engine toggle, live search | Eval bar, arrows, 0-5 engine lines | Space plays best move | FEN in URL; browser cache restore | Responsive web + native app |
| [Chess.com analysis](https://www.chess.com/analysis) | Analysis board, separate setup editor, FEN/PGN | Live browser engine; settings for depth/lines | Eval bar, green suggestion arrows, engine lines | Play on board; back/forward | Account Library; FEN/PGN export | Native app; some iOS-only settings |
| [Chessvision.ai](https://chessvision.ai/) | Scan image/PDF/video/web diagram | Engine toggled on after scan | Arrows, continuations, eval/depth in panel | Play moves on board | Account Library; saved scans | Mobile-first |
| [Chessvia](https://www.chessvia.ai/tools/next-move) | Play moves, FEN/PGN, piece palette setup, side to move | Auto per move + "Find best move" | Best-move card, 3 arrows, top 3 lines | "Play it" | None in URL; Copy FEN | Responsive; result above board |
| [Chessonomy](https://www.chessonomy.com/tools/next-move) | Legal moves, FEN, keyboard entry | Auto quick search + "Search deeper" | Arrow, suggestion, depth, PV only | "Play suggestion" | `?fen=` share link | Responsive; modal overlaps |
| [ChessAlgo](https://chessalgo.com/chess-move-calculator/) | FEN, editable board, depth slider | Explicit "Find Best Move" | Arrow, SAN + from/to, eval/depth, top 3 lines | None | None in URL; Copy FEN | Mostly fits; some clipping |

## nextchessmove.com

**Observed.** The page's own instruction is: "Drag pieces to configure the board and press Calculate next move."

- **Setup:** pieces can be dragged on the board, with a spare-piece palette above and below it. "Active Color" is a White/Black radio pair. Castling is four checkboxes ("White/kingside", "White/queenside", "Black/kingside", "Black/queenside"). Links read "Reset", "Capture All", "Flip". A "PGN" row has a settings gear and back/forward arrows. The FEN is displayed in an editable field. "Capture All" was tested: it removes every non-king piece, leaving the two kings, which is a useful way to start a composed position.
- **Trigger:** an explicit "Calculate Next Move" button. The engine panel offers Stockfish dev builds, Stockfish 19, LcZero, and GNU Chess, plus hardware choices. The 16-core Ryzen option is marked as requiring NCM Pro; the free default is a single 2.0 GHz core. No depth, time, or line-count control is visible. A forum announcement describes free access as "Five second calculations" and says Pro adds "Stoppable Calculations" and real-time depth output.
- **Display:** after roughly nine seconds the entire result was two small lines under the button: `e4` in green, `+0.27`, then `Stockfish 19`. There was no arrow on the board, no principal variation, no depth, and no ranked alternatives in the free view. Evaluation perspective is not labelled.
- **Play/undo:** no play, next, or undo control was observed. "Reset" and the PGN step arrows are the only navigation. Whether the `e4` text itself is clickable was not established.
- **Flip/persistence/mobile:** "Flip" is a separate manual control from "Active Color". The URL did not change after setup or calculation; a "Saved Boards" panel showed "No Active Board", implying account-based saving rather than URL state. At 390 px the fixed-width layout clipped the header, banner, and right side of the board; there was no responsive rearrangement.
- **UX read:** extremely low friction to start, and the single explicit action is easy to understand. But the answer is visually easy to miss, gives no board-level guidance, and the Pro/engine/hardware sidebar dominates the page.

## Lichess analysis board

**Documented only.** Direct access was blocked: WebFetch returned HTTP 403 and headless Chrome stopped at Cloudflare's "Performing security verification" page. Details below come from a detailed public guide and Lichess forum threads, not from a live session.

- **Setup:** the board editor is opened with `B` and lives at `lichess.org/editor`. Public guides and forum posts describe placing pieces from a palette, clearing the board, and choosing the side to move, then "Continue from here" to hand the position to analysis or a game. PGN can be pasted at the import page or into the board; the guide reviewed did not document a FEN paste field, but the analysis URL itself can carry a FEN.
- **Trigger:** a local Stockfish toggle (switch or `L`) evaluates the displayed position and restarts after navigation. Engine settings include search time, thread count, memory, and "Multiple lines" (0-5). Depth is displayed and rises while thinking. Cloud evaluation can return common positions immediately. There is no single stated response time.
- **Display:** an evaluation bar, a best-move arrow (`A` toggles it), and per-line moves/continuations when multiple lines are enabled. Scores are shown from White's perspective (`+0.66`, `#3`). The first-choice arrow is visually distinguished from secondary arrows. A common support issue is that setting multiple lines to 0 hides both the lines and the arrows.
- **Play/undo:** `Space` plays the engine's best move; arrow keys/`J`/`K` navigate, `Home`/`End` jump; `F` flips; `X` shows the opponent's threat. "Clear moves" resets the current line.
- **Flip/persistence/mobile:** flip is manual and view-only. FEN-in-URL gives shareable state; Lichess also restores the last analysis from browser cache, with a known conflict where a FEN URL can show the cached position instead (workaround: "Clear moves"). A native mobile app and responsive web UI exist, but mobile interaction was not verified.
- **UX read:** the strongest analysis surface of the group, but also the most complex. Multi-line arrows and PVs are exactly what a serious user wants; the 0-5 line setting being buried in a gear menu is a recurring source of confusion.

## Chess.com analysis board

**Documented only.** The logged-out page rendered only the site header in both WebFetch and headless Chrome (Cloudflare verification); no board or engine panel was visible. Details below come from Chess.com's help centre and a third-party guide.

- **Setup:** the standalone Analysis board opens at the starting position. A separate "position setup editor" places pieces manually and sets castling rights and side to move. FEN and PGN can be imported and exported. Finished games enter analysis through the magnifying-glass "Self Analysis" control, or "Go to Self Analysis" from Game Review.
- **Trigger:** the browser engine evaluates live as moves are made. The gear's "Engine" tab controls review/analysis depth, engine choice, maximum depth, and number of lines. "Run Cloud Analysis" is Diamond-only, as are "Deep and Maximum engine strength". No fixed response time is stated; browser performance depends on hardware.
- **Display:** an evaluation bar, "suggestion arrows", and "engine lines" above the board. Arrows are toggled in the three-dot "Analysis" menu or under Interface settings. On mobile, "Engine Lines" and "Move Feedback" are mutually exclusive. "Threat Arrows" are a separate red overlay. No separate best-move card is named in the documentation.
- **Play/undo:** moves are played directly on the board with variation branching; back/forward arrows navigate. The mobile "Options" menu offers reset analysis, flip board, share, and continue against a bot. No explicit Undo is documented; "Undo" is not a named control.
- **Flip/persistence/mobile:** flip is manual. Comments and variations can be saved to a Library collection with an account; FEN/PGN export is the portable fallback. The native app has an iOS-only "Engine Max Time" setting. Refresh persistence of the standalone board was not verified.
- **UX read:** feature-complete but settings-heavy. Depth and number of lines are paywalled in part, and the free board's output is less explicitly described than its paid configuration.

## Chessvision.ai

**Observed homepage; product pages documented.**

- **Setup:** no manual palette or FEN-first workflow on the landing page. The browser extension scans a diagram on a webpage or paused video ("Scan", or "Select Area" when several boards are visible); the eBook Reader handles PDFs by double-clicking a diagram; the mobile app uses "Take a picture", "Open a saved image", or "Share a screenshot". The browser extension opens the recognized position on the Lichess analysis board.
- **Trigger:** analysis is not the first step. The mobile app explicitly encourages "Try your move" with the engine off, then "Ask the engine" or toggling it on; the extension says "Turn on the engine to explore continuations". Analysis therefore inherits Lichess's engine controls and timing.
- **Display:** the extension panel screenshot shows a mini board, a Stockfish evaluation, a depth readout of 22, and an engine line/continuation; the app page says turning the engine on lets you "see its best move and suggested continuation", with move arrows. No ranked alternatives list is documented.
- **Play/undo:** the recognized position opens on an interactive board where moves can be played; the app workflow is to compare your move with the engine's continuation. There is no dedicated "next"/apply button in the documented flow.
- **Flip/persistence/mobile:** this is a mobile-first scanning tool. Free access has limited scans; an account/Library is needed for saved positions, Studies, and Flashcards. A diagram image does not encode side to move or castling, and the product pages do not document a confirmation/correction step; a third-party guide warns users to verify orientation and side to move after scanning.
- **UX read:** removes the tedious part of position entry, but adds recognition errors and, more importantly, ambiguity about whose turn it is. It is a complement to an analysis board, not a self-contained calculator.

## Chessvia

**Observed.** This was the closest match to a minimal, single-purpose next-move calculator.

- **Setup:** three top-level entry modes: "Play moves", a "Paste a FEN or PGN" field with "Load", and "Set up". Setup mode shows a white and black piece tray, the instruction "Pick a piece, then tap squares. Drag pieces off the board to remove them", a "Remove" button, a White/Black "to move" segmented control, and "Done", "Clear", "Start position". FEN can be copied.
- **Trigger:** "Every move is analyzed straight away"; a "Find best move" button also exists, including for the starting position. Stockfish 16.1 runs in-browser with a stated cap of depth 20 or 8 seconds and up to three candidates; there are no depth/time/line controls.
- **Display:** a "BEST MOVE" card shows the move in SAN, the evaluation, the depth, and a "Play it: e4" button. The board shows three arrows in different shades plus an evaluation bar. "TOP 3 LINES - scores from White's side" lists three SAN continuations with scores. A short "COMMENTARY" explains the choice, and played moves get labels such as "book".
- **Play/undo:** "Play it" applies the suggested move and immediately analyzes the reply. Observed: playing `e4` produced a new best move `c5` with "Play it: c5". An undo icon, back/forward arrows, a move list, and a flip icon sit under the board.
- **Flip/persistence/mobile:** side to move is a separate toggle; the board did not auto-flip when Black became to move, and flip is a manual icon. The URL did not change after moves or analysis; "Copy FEN" is the only state export. At 390 px the layout reflowed cleanly and, notably, the best-move card moved above the board.
- **UX read:** the best overall pattern set: setup tray, explicit side to move, arrow + SAN + eval + depth together, ranked alternatives, and a one-click apply-and-continue loop. The account upsell ("One free explanation", "Ask Chessy", "Review a whole game") is visually noisy, and the side-to-move toggle remains visible during normal play where it can be mistaken for a board control.

## Chessonomy

**Observed.**

- **Setup:** positions can be built by playing legal moves or by editing the "Current position" FEN textarea and pressing "Load FEN". There is a "Keyboard board" mode (arrow keys, Enter/Space to select and place), coordinate entry with "Play move", "Show legal moves", and a "Try a mate in one" shortcut. Turn comes from the FEN. Controls: "Undo", "Flip", "Reset".
- **Trigger:** a short Stockfish 18 search runs automatically after each position change; "Search deeper" requests about four seconds more. Depth is displayed; there is no depth, time, or multi-line control.
- **Display:** above the board, "WHITE TO MOVE", `+0.36`, "White's perspective". The engine panel shows "SUGGESTION" (`e4`, `e2 -> e4`), "DEPTH 22", and "PRINCIPAL VARIATION" (`1. e4`). A green arrow marks the move on the board. Alternatives are not listed: only the principal variation, which can be replayed for up to ten half-moves.
- **Play/undo:** "Play suggestion" and "Replay engine line"; "Search deeper" sits in the same action stack. "Undo", "Flip", and "Reset" are always visible.
- **Flip/persistence/mobile:** the page explicitly states that "Flip" changes only the viewing direction, not whose turn it is. "Copy current FEN" and "Copy position link" (a `/tools/next-move?fen=` URL) preserve the exact position. At 390 px the layout reflowed, but a privacy-settings modal covered the board and result panel on first load.
- **UX read:** the lowest-friction loop (move, see updated suggestion, search deeper, play suggestion) and the best lightweight sharing story. Showing only the PV undersells alternatives, and the privacy modal obscures the core UI on mobile.

## ChessAlgo

**Observed.**

- **Setup:** FEN is shown in an input with a "Copy" button; the board is editable. No piece palette or side-to-move selector is visible; the side to move comes from the FEN. The page also claims "set up pieces manually", but the mechanism was not established.
- **Trigger:** explicit "Find Best Move". Stockfish 16 runs in-browser via WebAssembly. A "Depth" slider covers 10-25 with a default of 18; the page states 2-5 seconds at depth 18, longer on mobile. Status text changes from "Engine ready - set up a position and analyze" to "Analyzing... depth 17" to "Analysis complete".
- **Display:** a "BEST MOVE" panel shows `e4` and `e2 -> e4`; an arrow is drawn on the board. Tiles show "EVAL +1.0", "DEPTH 18", "KNPS 246K", with an eval bar beside the board. "TOP 3 ENGINE LINES" lists three ranked continuations, but in coordinate notation (`e2e4 e7e6 d2d4...`), not SAN. Before analysis, placeholders read "Press Find Best Move to analyze" and "Analyze to see lines".
- **Play/undo:** no "play suggestion" control; the user is expected to make the move and analyze again. "Undo", "Reset", "Flip", FEN copy, and a move-history panel are present.
- **Flip/persistence/mobile:** flip is manual; the URL does not carry the position, and only FEN copy provides persistence. At 390 px the board fits and the controls wrap, but the depth label and FEN field clip slightly at the right edge.
- **UX read:** the explicit button plus live depth status is very transparent, and the depth slider is the right amount of control for a small tool. The missing apply-move action and coordinate-only lines make it less friendly than Chessvia for casual use.

## Cross-tool observations

- **Three setup families.** Palette-and-tap (Chessvia, Next Chess Move, Lichess), FEN-first (ChessAlgo, Chessonomy), and image recognition (Chessvision). Palette-and-tap is the most self-explanatory; FEN is the fastest for users who already have a position; image scanning is convenient but cannot encode side to move.
- **Auto vs explicit is not binary.** Chessvia and Chessonomy analyze automatically but still offer a "find/deeper" action; Next Chess Move and ChessAlgo are purely button-driven; Lichess and Chess.com re-evaluate on navigation. Auto suits iterative exploration; a button makes cost and timing predictable.
- **Stated waits cluster at 2-8 seconds** for in-browser engines: Chessvia caps at 8 s/depth 20, Chessonomy's deeper pass is about 4 s, ChessAlgo claims 2-5 s at depth 18, and Next Chess Move's free tier runs five-second calculations. None of the good examples rely on a featureless spinner; they show depth, an engine status, or both.
- **Strong outputs always combine board and text.** Arrow or highlight, SAN/from-to, evaluation, and depth appear together in Chessvia, Chessonomy, ChessAlgo, and Lichess. Next Chess Move is the outlier with text only.
- **Alternatives are usually three lines**, either fixed (Chessvia, ChessAlgo) or configurable (Lichess 0-5, Chess.com configurable via settings). Chessonomy shows only the PV and feels thinner for it.
- **Apply-and-continue is rare.** Only Chessvia exposes a one-click "Play it" that applies the engine move and re-analyzes the reply; Lichess maps the same idea to `Space`. Most tools leave the user to drag the move.
- **Cheap persistence is URL/FEN state.** Chessonomy's `?fen=` link and Lichess's FEN URL cover refresh and sharing without accounts. Next Chess Move, Chessvia, and ChessAlgo lose the position on refresh unless the user copied the FEN.
- **Flip is consistently manual and separate from turn.** In the directly observed tools the board did not auto-flip when the side to move changed; Chessonomy states this explicitly. No tool conflated "whose turn" with "which way the board faces".
- **Side-to-move mistakes are a known failure mode.** FEN-only tools hide the turn inside a string; image tools cannot infer it at all. Palette tools that expose an explicit White/Black toggle (Chessvia, Next Chess Move, Lichess) make the assumption visible.

## Sources and evidence

- Next Chess Move: <https://nextchessmove.com/> (observed); release/feature details: <https://forums.nextchessmove.com/t/major-updates-to-ncm/907>
- Lichess: <https://lichess.org/analysis> (blocked); <https://lichess.org/editor>; guide: <https://thechesscoach.app/guides/lichess-analysis-board-explained.md>; board-editor/continue workflow: <https://lichess.org/forum/lichess-feedback/combination-of-board-edit-and-analysis-board>; URL/cache behaviour: <https://lichess.org/forum/lichess-feedback/temporary-move-storage> and <https://lichess.org/forum/lichess-feedback/lichess-analysis-url-stability>
- Chess.com: <https://www.chess.com/analysis> (blocked); <https://support.chess.com/en/articles/8583757-how-do-i-use-game-analysis>; <https://support.chess.com/en/articles/10473022-how-do-i-use-game-analysis-on-the-app>; free/paid and setup editor: <https://chessdna.app/learn/chess-com-analysis-board.html>
- Chessvision.ai: <https://chessvision.ai/> (observed); <https://chessvision.ai/chess-extension/>; <https://chessvision.ai/next-chess-move/>; orientation warning: <https://learnchess.ai/blog/screenshot-to-analysis-board>
- Chessvia: <https://www.chessvia.ai/tools/next-move> (observed)
- Chessonomy: <https://www.chessonomy.com/tools/next-move> (observed)
- ChessAlgo: <https://chessalgo.com/chess-move-calculator/> (observed)

**Not verified:** interactive behaviour on Lichess and Chess.com (Cloudflare blocked both), exact Chess.com depth/line defaults, whether Next Chess Move's result text is clickable, refresh behaviour on Chess.com's standalone board, and any Thai-specific notation or board-numbering conventions.

## Patterns worth copying

1. **One screen, board plus result card.** Keep the answer adjacent to the board on desktop and move the result card above the board on narrow screens (Chessvia).
2. **A real setup mode.** Piece tray, tap to place, drag off to remove, explicit White/Black to move, "Clear", "Start position", and "Done"; offer FEN paste as the advanced shortcut (Chessvia; same ingredients in Lichess/Next Chess Move).
3. **A clear primary action with visible progress.** Either "Find best move" with "Analyzing... depth 17" / "Analysis complete" states (`ChessAlgo`) or automatic analysis with a visible depth counter (`Chessonomy`). State the cap ("depth 20 or 8 seconds") so the wait is predictable.
4. **Best move as a multi-channel answer.** Board arrow, SAN, from-to squares, evaluation, and depth in one card. Never text alone (Next Chess Move is the counter-example).
5. **Three ranked alternatives with scores**, not just the principal variation. Chessvia and ChessAlgo show exactly three; Lichess/Chess.com make the count configurable.
6. **"Play it" plus undo/back.** Apply the suggested move, re-analyze the reply, and let the user step back. This turns a one-shot answer into a study loop (Chessvia).
7. **Label the evaluation's perspective** ("scores from White's side", "White's perspective") and show mate scores in a familiar form.
8. **Shareable/persistent state without an account.** Encode the position in a URL (`?fen=`) or provide Copy FEN and Copy link (Chessonomy, Lichess).
9. **Keep flip separate from turn.** A manual flip control that never changes whose move it is; make the side to move a first-class input (Chessonomy's explicit note is a good model).
10. **Support both touch and keyboard.** Tap-to-place, drag-off-to-remove, typed moves with Enter (Chessvia), and keyboard board navigation (Chessonomy).

## Patterns to avoid

1. **Text-only answers.** A small `e4 +0.27` under a button is easy to miss and gives no spatial guidance; the board should show the move (Next Chess Move).
2. **Fixed-width layouts.** Next Chess Move clipped the board and header at 390 px instead of reflowing.
3. **Results far from the board on mobile.** ChessAlgo puts status and best-move panels below the board and controls, forcing scrolling between the position and its answer; Chessonomy's first-load privacy modal covers both.
4. **Engine/hardware overload in the primary flow.** Next Chess Move presents Stockfish builds, LcZero networks, GPU options, and a Pro upsell next to a one-move question; the actual settings that matter to the answer (depth/time) are hidden.
5. **Account or upsell gates inside the result.** "One free explanation" and repeated sign-up panels compete with the best move (Chessvia); keep monetisation out of the answer card.
6. **Losing state on refresh.** Next Chess Move, Chessvia, and ChessAlgo do not put the position in the URL; without a copied FEN the user starts over.
7. **Coordinate-only line notation** when the audience reads SAN. ChessAlgo's `e2e4 e7e6` lines are correct but slower to parse than Chessvia's `e4 e5 Nf3`. For a Thai game, use whatever notation the game's own players use, and keep it consistent across the arrow, card, and lines.
8. **Image recognition without a turn/orientation confirmation.** A scanned diagram carries no side-to-move information; Chessvision's documented flow does not show a correction step, and its own ecosystem warns users to check orientation and turn.
