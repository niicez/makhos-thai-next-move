# Makhos Thai (Thai Checkers): Rules and a Best-Move Calculator

**Research report — 2026-12-09**

**Scope.** Everything needed to build a "best next move" calculator for the game the user calls *Makhos Thai*: the game's identity and official rules, prior art, the standard adversarial-search engineering path, performance/language trade-offs, and a validation strategy. Product, UI, networking, and monetization are out of scope; a minimal interface note is included at the end.

**Method and evidence grades.** Claims are traced to the source that owns them. I use these grades throughout:

| Grade | Meaning |
|---|---|
| **A** | Primary rulebook or first-party document (e.g., the Thai national association's 2018 competition rulebook, an engine's own source/README) |
| **B** | Specialist rules description that cites or closely follows a primary source (e.g., MindSports, VOG) |
| **C** | Community or commercial secondary description (wikis, app listings, web portals) |
| **D** | Inference or engineering judgement by this report, explicitly labelled |

Thai quotations are transcribed from the rendered pages of the official PDF (its Thai text layer is not cleanly Unicode-extractable). Translations are mine; the Thai original is authoritative.

---

## 0. TL;DR for the implementer

1. **The game is Thai checkers**, Thai **หมากฮอส** (*makhos*; English draughts literature says *Mak-hot*; Thai draughts). It is **not** Mak-yek (หมากแยก), **not** Mak-khom / Mak-khum (หมากขุม, a mancala game), and **not** Makruk (หมากรุก, Thai chess). See §1.
2. **Use the 2018 Thai Sports Association rulebook as the rules authority**: 8×8 board, 32 dark squares, **8 men per side** on the two nearest rows; men move and capture diagonally forward only; **flying kings** move any distance on the four diagonals but **must land on the square immediately behind the piece they capture**; captures are compulsory and chained, with **no maximum-capture rule**; a man that reaches the far row is promoted and **the move ends immediately**; a side with no legal move **loses** (no stalemate draw); draws are by agreement, threefold repetition, and a **16-own-move no-progress claim**. See §2.
3. **The most complete documented open-source prior art is very recent and self-reported**: `makhosfish` (C++20, 32-bit bitboards, PVS, TT, pattern eval, perft(9) = 114,530,830) and `Freed` (C alpha-beta/PVS/TT/null-move/LMR/quiescence, NNUE, 3–6-piece tablebases). Several AlphaZero/MCTS clones also exist. No peer-reviewed Thai-checkers AI paper and no full-game solution were found. See §4.
4. **The standard engineering path is the right one**: a 32-bit bitboard rules engine, negamax alpha-beta with iterative deepening, PVS, aspiration windows, a Zobrist transposition table, move ordering, and **quiescence search over forced capture chains**; then material/positional/pattern evaluation, optionally NNUE, and retrograde tablebases for endgames. See §5.
5. **"Rules-only" pure minimax is only viable in the endgame.** A terminal-only search cannot compare non-terminal positions; at a depth cutoff it must return "unknown/draw", which produces blind play and horizon effects. The practical rules-only alternatives are proof-number search in tactical endgames, endgame tablebases, or AlphaZero-style self-play with a learned value/policy. See §5.6.
6. **Language choice**: C++ or Rust for the search core, compiled native and to WebAssembly for a web UI. WASM averages about 1.45–1.55× slower than native on SPEC workloads (peak ~2.5×), which is acceptable for a browser calculator. Python is for prototyping/training, not deep search. See §6.
7. **Validate with perft and differential testing**, then with self-play/SPRT and matches against prior art. There are no official perft counts for this game, so cross-checking against an independent move generator is essential. See §7.

---

## 1. What game is "Makhos Thai"?

### 1.1 Confirmed identity

The game the user calls **Makhos Thai** is **Thai checkers / Thai draughts**, Thai name **หมากฮอส** (also written **หมากฮอสไทย**, "Thai makhos"). English sources romanize it as **Mak-hot**, **Makhos**, or **Thai draughts**. The 2018 national rulebook is titled *กติกาการแข่งขันหมากฮอส* ("Competition Rules of Thai Checkers") and uses หมากฮอส throughout ([Thai Sports Association, 2018 rulebook, cover and §1](https://thaisports.org/makrosh-rules/)). A widely used Thai app is marketed as *Makhos หมากฮอส* ([Google Play listing](https://play.google.com/store/apps/details?id=com.gameindy.makhosonline)); a detailed English-language specialist description is MindSports' *Thai Checkers* ([MindSports](https://www.mindsports.nl/index.php/arena/draughts/500-thai-checkers)).

The name is a transliteration, not a distinct game: searches for "Makhos" returned only Thai-checkers apps and rules, not a separate board game. The only game actually marketed as "Makhos" in the sources found is Thai checkers ([Google Play, Makhos Online](https://play.google.com/store/apps/details?id=com.gameindy.makhosonline); [Apple App Store listing](https://apps.apple.com/th/app/makhos-online-%E0%B8%AB%E0%B8%A1%E0%B8%B2%E0%B8%81%E0%B8%AE%E0%B8%AD%E0%B8%AA-%E0%B8%82-%E0%B8%99%E0%B9%80%E0%B8%97%E0%B8%9E/id1130890981)).

### 1.2 Disambiguation table

| Candidate | Thai | What it actually is | Why it is not the target |
|---|---|---|---|
| **Makhos / Mak-hot** | **หมากฮอส** | Thai checkers: 8×8, 8 men/side, diagonal jumps, flying kings | **The confirmed target.** See §2. |
| **Mak-yek** | **หมากแยก** | 8×8, 16 pieces per player on the first and third ranks; pieces **slide orthogonally**; capture is **custodial** (flank an enemy on both sides) and "intervene" capture; goal is to capture all enemy pieces ([Ludii, *Maak Yék*, DLP.Games.168](https://ludii.games/details.php?keyword=Maak%20Yek)). | Uses orthogonal sliding and two-sided flank capture; no diagonal jumping or promotion. It is a different game, sometimes confused in English. |
| **Mak-khom / Mak-khum** | **หมากขุม** (English renderings vary: Mak Khom, Mak Khum) | A **two-row mancala** game: 2×7 board, seven counters per hole, counter-clockwise sowing; players may sow all or part of a hole; the winner is agreed by a target number of captured counters ([Ludii, *Mak Khom*, DLP.Games.833](https://ludii.games/details.php?keyword=Mak%20Khom)). | Sowing/capture of seeds, not draughts. Some English pages label "Mak khom" as Thai draughts; that is a mislabel — the draughts game is *Mak-hot/Makhos*. |
| **Makruk** | **หมากรุก** | Thai chess: 8×8, 16 pieces per side (king, met, rook, elephant/khon, knight, pawn), chess-style moves, pawns promote to met ([GNU XBoard, *Makruk*](https://www.gnu.org/savannah-checkouts/gnu/xboard/whats_new/rules/Makruk.html)). | A chess variant, not a draughts game. |

The underlying board-game literature is H. J. R. Murray, *A History of Board-Games Other Than Chess* (Clarendon Press, 1952); Ludii cites Murray for both Mak Khom and Maak Yék ([Ludii Mak Khom](https://ludii.games/details.php?keyword=Mak%20Khom); [Ludii Maak Yék](https://ludii.games/details.php?keyword=Maak%20Yek)). Murray is not freely available online; the Ludii catalogue entries are the accessible pointers.

---

## 2. The official rules

### 2.1 Source provenance

The primary source is the **Thai Sports Association of Thailand under Royal Patronage** (*สมาคมกีฬากีฬาไทยแห่งประเทศไทย ในพระบรมราชูปถัมภ์*), *กติกาการแข่งขันหมากฮอส*, **B.E. 2561 (2018)**, a 20-page competition rulebook. The association's rules-documents page links the PDF ([Thai Sports Association, rules documents](https://thaisports.org/makrosh-rules/)); the file is named `กติกาการแข่งขันหมากฮอสไทย61-1.pdf`. At the time of research, the direct file URL required a session cookie from the page, so cite and open it from the rules-documents page rather than linking the raw upload. The association also publishes a one-page competition poster with the basic movement and scoring rules ([poster image](https://thaisports.org/wp-content/uploads/2026/09/%E0%B8%81%E0%B8%95%E0%B8%B4%E0%B8%81%E0%B8%B2-%E0%B8%AB%E0%B8%A1%E0%B8%B2%E0%B8%81%E0%B8%AE%E0%B8%AD%E0%B8%AA%E0%B9%84%E0%B8%97%E0%B8%A2-1.png)).

The rulebook's Part A is the game itself (board, setup, movement, capture, promotion, win/draw); Part B is competition conduct; Part C is tournament format. Section numbers below are the rulebook's own (ข้อ).

### 2.2 Board, pieces, and setup

| Item | Rule | Source |
|---|---|---|
| Board | 8×8, 64 squares, 32 dark and 32 light; play on the dark squares | Rulebook §1.2 |
| Pieces per side | **8 men (เบี้ย)** in the Thai standard; 16 pieces total on the board | Rulebook §1.3 |
| Setup | Each side's 8 men on the dark squares of the two rows nearest that player, **4 per row**; four empty rows between the armies | Rulebook §2.1 |
| First move | **Dark moves first**; dark is at the bottom of the diagram | Rulebook §2.1 |
| Orientation | The rulebook's diagrams number the 32 dark squares 1–32 from the viewer's side; for an engine, define one fixed absolute numbering and state it | Rulebook §2.1 diagrams; inference from the two mirrored diagrams |

Thai original, §1.3:

> "ตัวหมากฮอสบนกระดานมีทั้งหมด 16 ตัว แบ่งเป็นหมากสีเข้ม 8 ตัว และหมากสีอ่อน 8 ตัว"

("There are 16 makhos pieces on the board: 8 dark pieces and 8 light pieces.")

Thai original, §2.1:

> "โดยหมากสีเข้มจะได้เดินก่อน และ อยู่ฝั่งล่าง"

("The dark pieces move first and are on the lower side.")

This 8-piece, two-row setup is confirmed by independent descriptions: MindSports' initial-position diagram, VOG's rules ("eight men on dark squares in the two rows nearest that player"), and the Miroslav Kisly app's description ([MindSports](https://www.mindsports.nl/index.php/arena/draughts/500-thai-checkers); [VOG](https://vogclub.ru/en/s/checkers/rules/11); [Soft112, *Makhos*](https://makhos.soft112.com/)). The 12-piece version is a separate competition variant, not the standard game (§3.7).

### 2.3 Movement

**Men (เบี้ย).** A man moves one square diagonally forward. It may not move backward, and therefore may not capture backward.

Thai original, §3.1:

> "ตัวหมากที่เป็น 'เบี้ย' เดินตามทแยงได้ข้างหน้าได้ครั้งละ 1 ตา ห้ามเดินถอยหลัง"

("A 'man' moves diagonally forward one square at a time; it is forbidden to move backward.")

**Kings (ฮอส).** A promoted man becomes a **flying king**: it moves any distance along any of the four diagonals, forward or backward, over empty squares. It may not jump over a piece when making a quiet move.

Thai original, §3.1:

> "ตัวหมากที่เป็น 'ฮอส' สามารถเดินหน้า หรือถอยหลังได้ตามทแยงทั้ง 4 ด้านโดยไม่จำกัดจำนวนครั้งที่เดิน และ 'ฮอส' สามารถกินได้หลายต่อ ได้หลายแบบ เลือกกินแบบใดก็ได้"

("A 'king' can move forward or backward along all four diagonals without limit; a king can capture several in a row in several patterns, and may choose any pattern.")

The flying-king rule is confirmed by MindSports ("A king moves any distance of free squares along an open diagonal"), VOG, and the app description ([MindSports](https://www.mindsports.nl/index.php/arena/draughts/500-thai-checkers); [VOG](https://vogclub.ru/en/s/checkers/rules/11); [Soft112, *Makhos*](https://makhos.soft112.com/)).

### 2.4 Capture and multi-jump

The defining Thai capture rules are:

1. **A capture is a jump** over an enemy piece into the empty square immediately beyond it, with the captured piece removed. For a man the enemy is adjacent; for a king it may be at range.
2. **Men capture forward only.** Kings capture at range along any diagonal, forward or backward; they take the **first enemy piece** on the chosen ray and **must land on the empty square immediately behind that piece** — not any farther square. This is the rule that distinguishes Thai draughts from international draughts, where a flying king may choose any empty landing square beyond the victim.
3. **Capture is compulsory.** If any capture exists, a quiet move is illegal, and the capture chain must be completed.
4. **Multi-jump.** The same piece must continue capturing while another capture is available from its landing square. The player may choose any legal capture chain among the alternatives; there is **no maximum-capture (majority) rule**.
5. **Captured pieces are removed immediately** after each jump, so a square vacated by a captured piece can be crossed later in the same chain.
6. **Promotion ends the move.** If a man lands on the opponent's last row during a capture, it is promoted and the move stops there; it does not continue as a king in the same turn.

The rulebook's capture article is §3.2. Its king-capture paragraph is explicit about the landing square:

> "การกินด้วยฮอสนั้น หากมีเบี้ยมาขวางทางที่ฮอสสามารถเดินไปได้ ฮอสจะต้องกินโดยกินตกที่ช่องว่างหลังเบี้ยตัวที่ขวางอยู่ และหากมีตัวที่ขวางทางเดินของฮอสอีก ฮอสนั้นก็สามารถกินต่อเนื่องได้เช่นกัน เรียกว่าการกิน 2 ตัว"

("For a king capture, if a man blocks the path the king can move along, the king must capture by landing on the empty square behind the blocking man; and if another piece blocks the king's path, the king can continue capturing — this is called capturing two pieces.")

The promotion-stops-the-chain rule is also in §3.2:

> "เราสามารถกินได้หลายต่อ แต่หากเบี้ยสามารถกินเข้าฮอสได้จะต้องเป็นตาของคู่ต่อสู้ ยังไม่สามารถกินต่อได้"

("We can capture several in a row, but if a man can capture into kinghood, it becomes the opponent's turn; it cannot continue capturing.")

The rulebook does not spell out "capture is compulsory" in one standalone sentence; §3.2 describes captures as things that happen ("will be captured", "must capture" for kings). The compulsion is stated explicitly by the detailed secondary rule sets we checked: MindSports ("Capture is compulsory. Capture has precedence over a non-capturing move"), VOG ("Capturing is mandatory"), the Thai portal ThaiToolbox ("มีตากินต้องกิน" — if there is a capture, you must capture), and MakeGame ("หากมีหมากตัวใดกินได้ห้ามเดินธรรมดาทั้งฝ่าย" — if any piece can capture, the whole side is barred from ordinary moves) ([MindSports](https://www.mindsports.nl/index.php/arena/draughts/500-thai-checkers); [VOG](https://vogclub.ru/en/s/checkers/rules/11); [ThaiToolbox](https://thaitoolbox.com/makhos/); [MakeGame](https://makegame.store/th/games/thai-draughts/)). Treat compulsory capture as confirmed, but flag the rulebook's wording gap in your test notes (§3.2).

The no-maximum-capture rule is likewise explicit in MindSports ("There are no priorities of capture... no precedence of majority capture") and MakeGame ("ไม่ต้องกินมากที่สุด" — no requirement to capture the most), and is implemented by the two rules-exact open engines ([MindSports](https://www.mindsports.nl/index.php/arena/draughts/500-thai-checkers); [MakeGame](https://makegame.store/th/games/thai-draughts/); [makhosfish](https://github.com/siravidthongsook/makhosfish); [Freed](https://github.com/1112eee2/Freed)).

### 2.5 Promotion

A man is promoted when it **finishes a move on the opponent's last row** (by a quiet move or a capture). The promoted piece is marked by stacking a second piece of the same colour on it. The move ends immediately; the new king cannot continue a capture chain in the same turn. On the owner's next turn, it is an ordinary flying king.

Thai original, §3.1:

> "ตัวหมากที่ถือเป็น 'ฮอส' ได้แก่หมากที่เดินไปถึงตาที่อยู่แถวหลังสุดของฝ่ายตรงข้าม ให้คู่แข่งขันใช้หมากสีเดียวกันอีกตัวหนึ่งวางซ้อนไว้เป็นสัญลักษณ์ของการเป็น 'ฮอส'"

("A piece that moves to a square in the opponent's last row is a 'king'; the players stack another piece of the same colour on it as the symbol of kinghood.")

This is confirmed by MindSports ("If a man thus reaches the back rank, it promotes to king. If this occurs during a capture, the move ends there") and VOG ([MindSports](https://www.mindsports.nl/index.php/arena/draughts/500-thai-checkers); [VOG](https://vogclub.ru/en/s/checkers/rules/11)).

### 2.6 Win, loss, draw

**Loss.** The rulebook lists four loss cases: the player has no pieces left ("หมดตัวเดิน"), has no legal move ("หมดตาเดิน"), resigns, or is forfeited ([rulebook §4.1](https://thaisports.org/makrosh-rules/)). "No legal move" includes being completely blocked; there is **no stalemate-as-draw**.

**Draw.** Three mechanisms exist:

1. **Agreement** — both players agree (§4.2).
2. **Threefold repetition** — the same position occurs three times (§4.3).
3. **No-progress claim** — the side that wants a draw stops the clock and asks the referee to count **16 of that side's own moves**; the count restarts if any man move or capture occurs (§5.1). This is not a 50-move rule and not 16 moves each: it is 16 moves by the claimant (equivalent to 32 plies if the opponent also moves only kings), and only claimable when the position has been non-progressing.

Thai original, §5.1:

> "กรรมการจะนับ 16 ก้าว นับเฉพาะตาที่ฝ่ายขอเสมอเดิน โดยหากมีการเดินเบี้ยหรือการกินเกิดขึ้นจะต้องนับใหม่"

("The referee counts 16 moves, counting only the moves made by the side requesting the draw; if a man move or a capture occurs, the count restarts.")

The rulebook also has a broader §4.4 describing drawn-out shuffling of kings or men, but §5.1 is the operative counting procedure. The threefold rule is confirmed by MindSports and VOG; the no-progress threshold is **not** standardized across implementations (see §3.6).

### 2.7 Competition format and the "golden board"

The association's competition poster specifies 3 points for a win, 1 for a draw, 0 for a loss; time-out requests of 2×5 minutes or 1×10 minutes; and knockout matches of 6 boards, then further 4-board blocks if still tied ([Thai Sports Association poster](https://thaisports.org/wp-content/uploads/2026/09/%E0%B8%81%E0%B8%95%E0%B8%B4%E0%B8%81%E0%B8%B2-%E0%B8%AB%E0%B8%A1%E0%B8%B2%E0%B8%81%E0%B8%AE%E0%B8%AD%E0%B8%AA%E0%B9%84%E0%B8%97%E0%B8%A2-1.png); [scoring page](https://thaisports.org/makhos-rules/)).

Thai tournaments also use a **"golden board" (กระดานทองคำ)** tie-break to avoid endless draws: the piece count rises from 8 to 12, and the first player to promote a man to a king wins; at the national championship, the toss winner chooses either 18 minutes with the requirement to capture every piece, or 5 minutes where a draw counts as a win ([Thai PBS, 2019-08-14](https://www.thaipbs.or.th/news/content/282875)). This is a competition variant, not the standard 8-piece game, but it is recognized and should be a configuration option if the calculator is used for tournament preparation.

### 2.8 Rule summary table

| Rule | Standard Thai rule | Evidence |
|---|---|---|
| Board | 8×8, 32 dark squares | A (§1.2) |
| Pieces | 8 men per side, two nearest rows, 4 per row | A (§1.3, §2.1) |
| First move | Dark (bottom) first | A (§2.1); B/C variants differ (§3.1) |
| Man move | 1 diagonal forward; no backward | A (§3.1) |
| Man capture | Forward jump to the square immediately beyond; no backward capture | A (§3.1–3.2) |
| King move | Any distance on 4 diagonals, forward/backward | A (§3.1) |
| King capture | First enemy on the ray; land immediately behind it; continue if possible | A (§3.2); B/C implementations agree |
| Compulsory capture | Yes; quiet moves illegal if a capture exists | A (implicit, §3.2); B/C explicit |
| Multi-jump | Same piece continues; any legal chain; no maximum | A (§3.1–3.2); B/C explicit |
| Removal | Captured piece removed (immediately, per B/C and implementations) | A (§3.2); B/C explicit |
| Promotion | Land on opponent's last row; move ends; stack a piece | A (§3.1–3.2) |
| Loss | No pieces, no legal move, resignation, forfeit | A (§1.1, §4.1) |
| Draw | Agreement, threefold repetition, 16-own-move no-progress claim | A (§4.2, §4.3, §5.1) |

---

## 3. Variants, conflicts, and unresolved details

This is the part that will bite an implementer. Several "Thai checkers" sources disagree, and some are demonstrably wrong for the standard game. This section separates the official position from the variants you should expose as configuration.

### 3.1 First move / colour convention

- **Official rulebook:** dark pieces move first, dark at the bottom (§2.1).
- **MindSports and VOG:** White begins ([MindSports](https://www.mindsports.nl/index.php/arena/draughts/500-thai-checkers); [VOG](https://vogclub.ru/en/s/checkers/rules/11)).
- **Miroslav Kisly's app:** "Black always moves first" ([Soft112](https://makhos.soft112.com/)).
- **Thai portal ThaiToolbox:** the lower side starts the first board; the starting side alternates on later boards ([ThaiToolbox](https://thaitoolbox.com/makhos/)).

These are colour-naming conventions, not a deep rules dispute; the position is symmetric under colour swap. **Recommendation:** make "first player" a configuration flag; default to the official "dark/black first" for a Thai audience, and document the mapping.

### 3.2 Mandatory capture: rulebook wording gap

The detailed rule sets we checked all say capture is compulsory, but the 2018 rulebook does not contain a single explicit "if any capture exists, a non-capturing move is illegal" sentence in its fundamentals chapter. It describes captures with "will be captured"/"must capture" wording (§3.2). This is a documentation gap, not evidence that capture is optional. **Recommendation:** default mandatory capture ON; add a test that asserts a quiet move is rejected when a capture exists, and cite the secondary sources in the test comment.

### 3.3 King capture landing: immediate-behind vs any-square-beyond

This is the most important rule conflict:

- **Official Thai rulebook:** the king must land on the empty square **immediately behind** the captured piece (§3.2).
- **MindSports:** a king "must land on the vacant square directly beyond a captured piece" and "may proceed the capture only from there" ([MindSports](https://www.mindsports.nl/index.php/arena/draughts/500-thai-checkers)).
- **VOG:** same immediate-behind rule ([VOG](https://vogclub.ru/en/s/checkers/rules/11)).
- **Freed / makhosfish:** same immediate-behind rule, with explicit ruleset entries ([Freed RULESET.json](https://github.com/1112eee2/Freed/blob/main/RULESET.json); [makhosfish README](https://github.com/siravidthongsook/makhosfish)).
- **GamesOfCountries:** says the king may land on **any** vacant square beyond the victim — this is the international-draughts rule, and the page itself is marked low-confidence ([GamesOfCountries spec](https://gamesofcountries.com/games/th-thailand/mak-hos/spec)).
- **MatTew-png's AlphaZero repo:** explicitly implements "choosing any open landing square beyond the captured piece" — a rules bug for Thai checkers ([repo README](https://github.com/MatTew-png/Thai-Checkers-AlphaZero)).

**Recommendation:** implement immediate-behind as the default and only standard rule. If you support a "variant" flag for international-style landing, label it clearly as non-Thai. Do not use GamesOfCountries as your rules authority.

### 3.4 Direction changes and 180° reversals during a king's capture chain

- **Official rulebook:** silent; it only says the king can continue if another piece blocks its path (§3.2).
- **MindSports:** continuation "in the same or the perpendicular direction"; during a multiple capture it "may visit a square more than once" ([MindSports](https://www.mindsports.nl/index.php/arena/draughts/500-thai-checkers)).
- **VOG:** further captures must continue in the same direction or turn 90°; reversing along the line just used is forbidden ([VOG](https://vogclub.ru/en/s/checkers/rules/11)).
- **Freed:** direction after capture is "any diagonal including reversal" ([RULESET.json](https://github.com/1112eee2/Freed/blob/main/RULESET.json)).
- **MakeGame:** the captured piece is removed immediately, allowing the king to "pass through the vacated square and reverse direction to continue capturing" ([MakeGame](https://makegame.store/th/games/thai-draughts/)).

**Recommendation:** default to allowing any diagonal direction (including reversal), because the official rulebook is silent and the Thai portal/Freed allow it; expose a `king_can_reverse` flag for VOG-style play. Capture chains terminate anyway because captured pieces are removed, so allowing reversal does not create infinite loops.

### 3.5 Promotion during a capture chain

All sources agree: promotion ends the move; the man does not continue as a king in the same turn ([rulebook §3.2](https://thaisports.org/makrosh-rules/); [MindSports](https://www.mindsports.nl/index.php/arena/draughts/500-thai-checkers); [VOG](https://vogclub.ru/en/s/checkers/rules/11); [ThaiToolbox](https://thaitoolbox.com/makhos/)). This is not ambiguous.

A related but different claim — that a freshly promoted king must "wait a turn" before moving — is **not** an extra rule in the official rulebook. ThaiToolbox's phrasing ("must wait until the next turn to use the king's powers") is just the normal consequence of the move ending: the opponent moves next, then the new king is available on its owner's next turn ([ThaiToolbox](https://thaitoolbox.com/makhos/)). Do not implement an extra skipped turn.

### 3.6 Draw rules: the biggest practical divergence

| Rule set | No-progress draw | Repetition | Notes |
|---|---|---|---|
| **Official 2018 rulebook** | 16 moves by the **claimant**, reset on any man move or capture; referee counts on request (§5.1) | Threefold (§4.3) | Claim-based, not automatic |
| **VOG** | 20 moves per player with only kings and no capture; special king-vs-king case | Threefold | VOG adds these beyond MindSports ([VOG](https://vogclub.ru/en/s/checkers/rules/11)) |
| **Freed** | 80 plies without progress; tablebases assume the 80-ply rule and ignore repetition | Threefold | [Freed RULESET.json](https://github.com/1112eee2/Freed/blob/main/RULESET.json) |
| **MakeGame** | 100 full moves without a capture | Automatic threefold | [MakeGame](https://makegame.store/th/games/thai-draughts/) |
| **MatTew-png AlphaZero** | 50-move / 100-ply | Threefold | [repo README](https://github.com/MatTew-png/Thai-Checkers-AlphaZero) |
| **ThaiToolbox** | Piece-count/ศักดิ์หมาก conventions (material-based counting) | — | [ThaiToolbox](https://thaitoolbox.com/makhos/) |

**Recommendation:** expose a `draw_rule` profile. For "official Thai competition" use the 16-own-move claim; for engine-vs-engine testing, a simpler no-progress threshold (e.g., 80 or 100 plies) is acceptable but must be documented. Never silently mix profiles when comparing engines.

### 3.7 Piece count: 8 vs 12

The standard game is 8 men per side (official §1.3). The "golden board" competition tie-break raises this to 12 and makes first promotion the win condition ([Thai PBS](https://www.thaipbs.or.th/news/content/282875)). **Recommendation:** default 8; expose a 12-piece "golden board" preset for tournament tie-breaks, but do not treat it as the standard game.

### 3.8 Board numbering and move notation

The official diagrams number the 32 dark squares 1–32 **from the viewer's side**, and the two diagrams are mirrored, so the numbers are not a fixed board coordinate system. Open implementations use a fixed row-major numbering on the 32 dark squares: Freed's `RULESET.json` uses `row-major-1-to-32-on-dark-squares`, with black men on 25–32 and red men on 1–8, black to move ([Freed RULESET.json](https://github.com/1112eee2/Freed/blob/main/RULESET.json)); makhosfish uses a FEN-like `W:W25-32:B1-8` start string ([makhosfish perft fixtures](https://github.com/siravidthongsook/makhosfish/blob/main/tests/perft_fixtures.txt)). **Recommendation:** adopt a fixed absolute 1–32 numbering and document orientation; do not reuse the rulebook's viewer-relative numbers as engine coordinates.

### 3.9 Move identity for multi-jumps

A capture chain is one move, but it can be described by its full path. Two different chains can start and end on the same squares while capturing different pieces, or capture the same pieces in a different order. For perft and for a move list, you must decide whether these are distinct moves. Freed's ruleset says the complete chain is one move ([RULESET.json](https://github.com/1112eee2/Freed/blob/main/RULESET.json)); perft, by definition, counts legal move sequences, so a generator that does not deduplicate will count each chain separately ([CPW Perft](https://www.chessprogramming.org/Perft)). **Recommendation:** define a move by `(from, ordered path of landing squares, ordered captured squares)`; count distinct chains separately in perft; deduplicate only for UI display if desired.

---

## 4. Prior art

### 4.1 Open-source engines and research code

The open-source ecosystem is small, recent, and dominated by student/research projects and AlphaZero experiments. The two open engines with the most explicit Thai-rules documentation are `makhosfish` and `Freed`; both are recent projects with self-reported benchmarks. Treat their numbers as claims to reproduce, not as peer-reviewed results.

| Project | Language / stack | Techniques | Rules fidelity | Source |
|---|---|---|---|---|
| **makhosfish** | C++20, CMake, doctest | 32-bit dense bitboards; pseudo-legal = legal; copy-make make/unmake; PVS; transposition table; staged eval E0 (material + PST), E1 (mobility, captures, defended men, first-king, pre-crown), E2 (self-play-learned pattern windows); TCI v1 protocol; FEN/PDN; perft suite; ~2.7–3.6 Mnodes/s/core | Implements compulsory capture, no maximum, immediate-behind king landing, immediate removal, promotion ends move, no-move loss. README explicitly targets Thai rules and uses other variants only as perft cross-checks. | [README](https://github.com/siravidthongsook/makhosfish) |
| **Freed** | C native search + Python CLI/GUI; GPLv3 | C alpha-beta with PVS, TT, null move, LMR, quiescence on forced captures; multi-threaded root; NNUE with AVX2 incremental inference; 3–6-piece endgame tablebases (6-piece = 4.85 billion positions, 4.85 GB compact); web GUI | Rules-exact: forced captures, multi-jumps, immediate-behind king landing, immediate removal, promotion ends move, threefold/80-ply draws; `RULESET.json` is a machine-readable ruleset. | [README](https://github.com/1112eee2/Freed); [RULESET.json](https://github.com/1112eee2/Freed/blob/main/RULESET.json) |
| **witchu/alphazero** | Python, Keras/TensorFlow | AlphaZero-style policy/value network + MCTS; pretrained `model-45k.h5`; 1000 simulations per move in the example; self-play/training scripts; also Othello, Connect Four, tic-tac-toe | Makhos rules module; jump-first move generation (mandatory capture); king recursion. Rules details are less documented than the two engines above. | [GitHub](https://github.com/witchu/alphazero) |
| **51616/CU_Makhos** | Python, PyTorch | Based on `alpha-zero-general`; warm-started from depth-7 minimax gameplay, then self-play; 200-simulation MCTS; 200-game match vs depth-7 minimax; pretrained model | Thai-checkers game logic in `ThaiCheckers/`; describes itself as a deep-RL AI, not a rules reference. | [GitHub](https://github.com/51616/CU_Makhos); [alpha-zero-general](https://github.com/suragnair/alpha-zero-general) |
| **chayasin/nongsoon-makhos** | Python/PyTorch, FastAPI, Vite | AlphaZero; 1D tensor `(1024,)` action space for forced jumps; custom C-compiled environment; MCTS; self-play pipeline | Focused on forced-jump rules; architecture docs in repo. | [GitHub](https://github.com/chayasin/nongsoon-makhos) |
| **MatTew-png/Thai-Checkers-AlphaZero** | Python/PyTorch (Apple MPS), web UI | AlphaZero + MCTS (PUCT, Dirichlet noise); 1024-dim action space; dual-head ResNet; sub-turn value backpropagation for multi-jumps; alpha-beta baseline | **Rules bug:** king "choosing any open landing square beyond the captured piece" (international rule) and a 100-ply draw; use with caution as a rules reference. | [GitHub](https://github.com/MatTew-png/Thai-Checkers-AlphaZero) |
| **ShamenKenjin/ThaiCheckers** | Vanilla JavaScript, single file | Minimax + alpha-beta, 3 difficulty levels; Canvas UI | Small browser game; useful as a simple reference, not a strong engine. | [GitHub](https://github.com/ShamenKenjin/ThaiCheckers) |
| **omzlette/Auto-Checkers** | Python | "Using Searching Algorithms to solve Thai Checkers" + automatic magnetic board; final thesis project | README is empty; repository metadata only. | [GitHub](https://github.com/omzlette/Auto-Checkers) |

**Other implementations worth knowing.** The R package `ppdf` includes Thai-checkers setups for piecepack ([ppdf reference](https://trevorldavis.com/R/ppdf/dev/reference/checker_games_variant.html)), and BrainKing runs a server-side Thai Checkers implementation with its own rules page ([BrainKing](https://brainking.com/en/GameRules?tp=119)). These are useful as independent rule/setup cross-checks, not as engines.

### 4.2 Closed-source apps and servers

- **Miroslav Kisly, *Makhos* (Android):** a mature consumer app. Store listings advertise **15 AI difficulty levels**, single-player and two-player modes, draw detection, custom positions, saved-game analysis, undo, statistics, and multiple board themes ([APKPure](https://apkpure.net/thai-checkers/mkisly.checkers.makhos); [Soft112](https://makhos.soft112.com/)). The same listing states "Black always moves first", "Capturing is mandatory", and that a king lands "directly beyond the removed piece" — consistent with the official Thai rule ([Soft112](https://makhos.soft112.com/)). No engine internals are public.
- **Makhos Online (GAMEINDY/Debuz):** a widely used Thai online app, with random-player games and friend rooms ([Google Play](https://play.google.com/store/apps/details?id=com.gameindy.makhosonline); [App Store](https://apps.apple.com/th/app/makhos-online-%E0%B8%AB%E0%B8%A1%E0%B8%B2%E0%B8%81%E0%B8%AE%E0%B8%AD%E0%B8%AA-%E0%B8%82-%E0%B8%99%E0%B9%80%E0%B8%97%E0%B8%9E/id1130890981)). Closed source; no algorithm details.
- **MakHos Thai (`com.duckprog.makhos`):** offline app with **3 AI difficulty levels**; the listing states capture is compulsory and kings move any distance diagonally ([Gameloop](https://www.gameloop.com/game/puzzle/com.duckprog.makhos)). Closed source.
- **BrainKing:** long-running turn-based server with a Thai Checkers variant; its rules page explicitly notes the queen/king must land "just on the next square after the captured piece" and that it has no quantity (maximum-capture) rule ([BrainKing](https://brainking.com/en/GameRules?tp=119)). Closed source, but a useful independent behavioural reference.

### 4.3 Academic work

- **Checkers is solved.** Schaeffer et al., "Checkers Is Solved", *Science* 317(5844):1518–1522 (2007), DOI [10.1126/science.1144079](https://www.science.org/doi/10.1126/science.1144079). English draughts has roughly 5×10²⁰ positions; perfect play is a draw. This is the canonical proof that an 8×8 draughts game can be weakly solved, and it is the benchmark for what a Thai-checkers solve would require.
- **AlphaZero.** Silver et al., "Mastering Chess and Shogi by Self-Play with a General Reinforcement Learning Algorithm", arXiv:[1712.01815](https://arxiv.org/abs/1712.01815) (2017); journal version *Science* 362(6419):1140–1144 (2018), DOI [10.1126/science.aar6404](https://www.science.org/doi/10.1126/science.aar6404). Learns from self-play knowing only the rules, with no handcrafted evaluation — the strongest template for a "rules-only, no hand-tuned heuristics" approach.
- **MCTS survey.** Browne et al., "A Survey of Monte Carlo Tree Search Methods", *IEEE Transactions on Computational Intelligence and AI in Games* 4(1):1–43 (2012), DOI [10.1109/TCIAIG.2012.2186810](https://doi.org/10.1109/TCIAIG.2012.2186810).
- **Checkers-engine background.** The Chess Programming Wiki's checkers page lists Chinook, KingsRow, the Schaeffer solving papers, 7- and 10-piece endgame databases, and the classical machine-learning work by Samuel and others ([CPW Checkers](https://www.chessprogramming.org/Checkers)). It is a useful entry point for techniques that transfer to Thai checkers.
- **Thai-specific academic work.** A Naresuan University thesis, *เกมหมากฮอส 3 มิติ ด้วยหลักการปัญญาประดิษฐ์* ("3D Thai checkers using artificial intelligence"), is listed in the university repository ([repository record](https://nuir.lib.nu.ac.th/dspace/handle/123456789/1331); [PDF](https://nuir.lib.nu.ac.th/dspace/bitstream/123456789/1331/1/Yongkiat%20Angprapornchai.pdf)). Search-indexed metadata describes game-tree search, minimax, alpha-beta, negamax, and depth levels 2/4/8, but the PDF was not retrievable during this research, so treat those algorithm/depth details as unverified until you obtain the thesis.
- **No peer-reviewed Thai-checkers AI paper was found.** Searches of Crossref, OpenAlex, Semantic Scholar (rate-limited), Papers With Code (which now redirects to Hugging Face's paper feed), and general web search on 2026-12-09 returned no paper specifically on Thai-checkers search/evaluation. The Naresuan thesis is the closest academic work. This is a negative search result, not proof of absence.

### 4.4 What is missing from prior art

1. **No full-game solution.** No paper or open project claims to have solved Thai checkers. Freed's 3–6-piece tablebases are endgame databases, not a full-game proof.
2. **No official perft counts.** The only published Thai perft suite found is makhosfish's; it is self-reported and internally cross-checked, not federation-published.
3. **No standard position/move format.** makhosfish uses FEN/PDN and a TCI protocol; Freed uses a `RULESET.json` and its own JSON; other repos use ad-hoc arrays. A new project should define a small, documented format and provide converters.
4. **No public strength benchmark.** The commercial apps claim 3–15 levels but publish no engine details or match results; the open engines have no public tournament results. Any strength claim should be measured, not assumed.
5. **Rule fidelity varies.** At least one AlphaZero repo implements the international-draughts king landing rule, and draw rules differ widely. If you compare engines, align the rule profiles first.

---

## 5. The standard engineering path

### 5.1 Rules engine and state representation

**Board representation.** Thai checkers uses only the 32 dark squares of an 8×8 board, which fits a **32-bit word**. The natural representation is a set of bitboards:

- `men[2]`, `kings[2]` — four 32-bit masks (or `pieces[2]`, `kings[2]`).
- `side_to_move` — 1 bit.
- `halfmove_clock` / no-progress counter — small integer.
- Repetition history — a stack of Zobrist keys.

This is exactly what makhosfish does: "32-bit dense bitboards", pseudo-legal == legal move generation, copy-make make/unmake ([makhosfish README](https://github.com/siravidthongsook/makhosfish)). Bitboards let you compute mobility, captures, and pattern indices with bitwise operations; the trade-off is that direct "what piece is on square x" queries are weaker, so engines often keep a redundant mailbox array ([CPW Bitboards](https://www.chessprogramming.org/Bitboards)).

**Move encoding.** A move needs:

- `from` square (0–31),
- the ordered path of landing squares (for a multi-jump),
- the ordered list of captured squares (or a bitmask plus order, if the UI needs the animation),
- a promotion flag.

Freed's ruleset treats the complete capture chain as **one move** ([Freed RULESET.json](https://github.com/1112eee2/Freed/blob/main/RULESET.json)). This is the right choice for search: the opponent only gets a turn after the chain is complete.

**Position format.** Use a FEN-like string with a fixed 32-square numbering, side to move, king masks, and the no-progress clock. makhosfish's fixtures use `W:W25-32:B1-8` for the start position ([perft fixtures](https://github.com/siravidthongsook/makhosfish/blob/main/tests/perft_fixtures.txt)); Freed uses a JSON ruleset with explicit arrays ([RULESET.json](https://github.com/1112eee2/Freed/blob/main/RULESET.json)). Define one format and document the orientation; do not use the rulebook's viewer-relative numbers.

### 5.2 Legal move generation

Because draughts has no checks, pins, or castling, **pseudo-legal move generation is legal move generation** — makhosfish explicitly relies on this ([README](https://github.com/siravidthongsook/makhosfish)). The algorithm:

1. **Generate all capture chains first.**
   - For each man: try the two forward diagonal jumps; after each jump, remove the captured piece and recurse from the landing square. A man may change direction by 90° as long as each jump is forward. Stop when no further forward jump exists. If the landing square is the opponent's last row, promote and **stop the chain**.
   - For each king: scan the four diagonal rays. The first enemy piece on a ray is the only capturable piece from the current square on that ray; the landing square is the square immediately behind it, and it must be empty. Remove the captured piece and recurse from the landing square. Continue while any capture exists. If you allow reversal, the king may go back along the ray it just used; if you follow VOG, forbid reversing along the line just used. Captured pieces are removed immediately, so a previously blocked ray can open.
2. **If any capture chain exists, return only capture chains.** This implements compulsory capture. There is no maximum-capture filter; every complete chain is legal.
3. **Otherwise, generate quiet moves.** Men: one square forward-left/forward-right if empty. Kings: slide any distance along each of the four diagonals until blocked.
4. **Terminal detection.** If the side to move has no legal move, it loses. Do not treat this as a draw.

Two implementation details that cause perft mismatches:

- **Move identity.** Two capture chains can reach the same final position with different captured-piece orders. Count them as distinct moves for perft; deduplicate only for display if needed.
- **Promotion during a chain.** If you forget to stop the chain at promotion, perft will overcount and the engine will allow illegal continuations. This is the single most important Thai-specific test (§7).

### 5.3 Search

The standard architecture for a strong draughts engine is a **negamax alpha-beta** search with the usual enhancements ([Russell & Norvig, *AIMA*, 4th ed., ch. 5](https://aima.cs.berkeley.edu/)). The Chess Programming Wiki is the canonical reference for each:

- **Alpha-beta** prunes branches without changing the minimax result; with perfect move ordering its best-case leaf count is `b^ceil(n/2) + b^floor(n/2) - 1` instead of `b^n` ([CPW Alpha-Beta](https://www.chessprogramming.org/Alpha-Beta); original analysis: Knuth & Moore, "An analysis of alpha-beta pruning", *Artificial Intelligence* 6(4):293–326, 1975, DOI [10.1016/0004-3702(75)90019-3](https://doi.org/10.1016/0004-3702(75)90019-3)). In practice, move ordering determines the size of the gain.
- **Iterative deepening.** Search depth 1, then 2, then 3… until time runs out. Re-searching is cheap because the previous iteration's PV and hash moves improve ordering; CPW calls it "faster than searching for the given depth immediately" ([CPW Iterative Deepening](https://www.chessprogramming.org/Iterative_Deepening)).
- **Principal variation search (PVS/NegaScout).** Search the first move with a full window; search later moves with a null window; re-search on a fail-high. With good ordering, modern engines find fail-highs on the first move about 90% of the time ([CPW PVS](https://www.chessprogramming.org/Principal_Variation_Search)).
- **Aspiration windows.** Around the previous iteration's score, search a narrow window; widen only the bound that fails and re-search ([CPW Aspiration Windows](https://www.chessprogramming.org/Aspiration_Windows)). This is a chess convention; in draughts use score units appropriate to your evaluation.
- **Transposition table + Zobrist hashing.** Store `(key, depth, score, bound, best_move)`; probe before searching, store after. Zobrist keys are XORed per piece-square and side to move and updated incrementally; 64-bit keys are standard ([CPW Transposition Table](https://www.chessprogramming.org/Transposition_Table); [CPW Zobrist Hashing](https://www.chessprogramming.org/Zobrist_Hashing)). **Caveat:** scores can depend on repetition history, so do not use a TT cutoff blindly in a position whose repetition status matters; Freed's tablebases explicitly disable repetition history and assume the 80-ply rule ([Freed RULESET.json](https://github.com/1112eee2/Freed/blob/main/RULESET.json)).
- **Move ordering.** Try the TT/PV move first, then capture chains ordered by material gain/length, promotions, killer moves, and history-ordered quiet moves ([CPW Move Ordering](https://www.chessprogramming.org/Move_Ordering)). In Thai checkers, captures are forced, so most of the branching is in choosing among capture chains and in quiet king moves; order capture chains by net material and by whether they promote.
- **Quiescence search.** At the nominal depth limit, do not evaluate a position with a pending capture. Continue searching capture chains until the position is quiet, then evaluate. CPW: quiescence search exists "to avoid the horizon effect" ([CPW Quiescence Search](https://www.chessprogramming.org/Quiescence_Search); [CPW Horizon Effect](https://www.chessprogramming.org/Horizon_Effect)). In Thai checkers this is especially natural: if a capture exists, the side to move **must** capture, so the quiescence search is a forced sequence, not a heuristic.
- **Optional pruning.** Null-move pruning, late move reductions (LMR), futility pruning, and history pruning are standard in strong engines. Freed uses null move and LMR ([Freed README](https://github.com/1112eee2/Freed)); makhosfish uses PVS + TT and a staged eval ([makhosfish README](https://github.com/siravidthongsook/makhosfish)). In draughts, zugzwang is rare but not impossible in king endgames, so validate null-move pruning on endgame positions before enabling it by default.
- **Endgame tablebase probing.** At ≤6 pieces, probe a WDL tablebase and return the exact result instead of searching (§5.5).

**A practical search skeleton:**

```text
search(pos, depth, alpha, beta):
    if pos.repetition_is_draw() or pos.no_progress_draw(): return DRAW
    if pos.no_legal_moves(): return LOSS
    if depth == 0: return quiescence(pos, alpha, beta)
    tt = probe(pos.key)
    if tt.depth >= depth and tt.bound_allows_cutoff: return tt.score
    moves = generate_moves(pos)          # captures only if any capture exists
    order_moves(moves, tt.best_move)
    best = -INF
    for move in moves:
        child = make(pos, move)
        score = -search(child, depth-1, -beta, -alpha)
        unmake(pos, move)
        if score > best: best = score
        if score > alpha: alpha = score
        if alpha >= beta: break
    store_tt(pos.key, depth, best, bound, best_move)
    return best
```

The `repetition_is_draw` and `no_progress_draw` checks belong at the top of the search, before the TT probe, because the same board can have different repetition/no-progress status.

### 5.4 Evaluation

If you use a heuristic evaluation (the normal path), it should include:

- **Material.** The dominant term ([CPW Evaluation](https://www.chessprogramming.org/Evaluation)). There is no official man/king value; a common starting point is man = 1 with the king value tuned by self-play (design convention, grade D). Thai flying kings are stronger than international kings, so calibrate the king value empirically rather than importing a value from another variant.
- **Positional terms.** Advancement (men closer to promotion), back-row defense (keeping the last row guarded against promotion), mobility, connectivity, central control, king activity, tempo, and piece count. CPW lists material, placement, pawn formations, piece quality, mobility, central control, connectivity, stranded material, king protection, space, and tempo as the standard vocabulary ([CPW Evaluation](https://www.chessprogramming.org/Evaluation)).
- **Pattern evaluation.** Divide the dark squares into overlapping windows (e.g., 4×4 windows), encode the white/empty/black contents of each window as a base-3 index, and sum learned weights from a table. Scan, the strong international-draughts engine, uses this approach with overlapping rectangles ([Scan README](https://github.com/rhalbersma/scan)); KingsRow and Cake adapted it ([TalkChess pattern thread](https://talkchess.com/forum3/viewtopic.php?t=76918)). makhosfish's E2 evaluation uses "six overlapping 4×4 dark-square windows" and self-play-tuned weights ([makhosfish README](https://github.com/siravidthongsook/makhosfish)).
- **NNUE / neural evaluation.** Freed uses an incrementally updated NNUE with AVX2 inference ([Freed README](https://github.com/1112eee2/Freed); [NNUE design note](https://github.com/1112eee2/Freed/blob/main/docs/NNUE.md)). This is the modern alternative to handcrafted evaluation and is compatible with alpha-beta search.
- **Tapered evaluation.** If you have distinct midgame/endgame terms, interpolate by phase; CPW describes tapered evaluation as interpolating between opening and endgame scores ([CPW Evaluation](https://www.chessprogramming.org/Evaluation)).

**Tuning.** Use self-play with logistic regression or SPRT-gated matches; do not hand-tune many weights against a single opponent. Scan's pattern weights are learned from self-play data rather than hand-set; the TalkChess thread traces the pattern-evaluation lineage from Scan to KingsRow and Cake ([TalkChess pattern thread](https://talkchess.com/forum3/viewtopic.php?t=76918)). For a small project, start with material + advancement + back-row + mobility, measure with a fixed test suite, then add patterns.

### 5.5 Endgame tablebases and solving

**Retrograde analysis.** A tablebase is built by backward induction from terminal positions: label positions with no legal move as losses, generate predecessors, mark a predecessor as a win if it has a move to a known loss, mark it as a loss only when **all** its successors are known wins, and iterate to a fixpoint. Unresolved positions are draws ([CPW Retrograde Analysis](https://www.chessprogramming.org/Retrograde_Analysis); [CPW Endgame Tablebases](https://www.chessprogramming.org/Endgame_Tablebases)).

**What it takes for Thai checkers.** Freed has built 3–6-piece tablebases: 4.85 billion positions for 6 pieces, stored in 4.85 GB compact form, with the 80-ply no-progress rule baked in and repetition ignored ([Freed README](https://github.com/1112eee2/Freed); [tablebase provenance](https://github.com/1112eee2/Freed/blob/main/TABLEBASE_PROVENANCE.json)). In my judgement, that is a realistic target for a well-engineered project on a workstation with parallel retrograde generation (grade D). A 7–8-piece tablebase would be substantially larger; a full-game tablebase (up to 16 pieces) is a research-scale effort.

**Full-game solve.** English draughts was weakly solved as a draw after roughly 18 years of computation over about 5×10²⁰ positions ([Schaeffer et al. 2007](https://www.science.org/doi/10.1126/science.1144079)). Thai checkers has only 8 men per side (16 pieces total vs 24), which suggests a smaller state space, but flying kings increase the branching factor and the repetition/no-progress rules complicate the fixpoint. No published full-game solution exists. A weak solve (win/draw/loss from the start) might be feasible with modern hardware and a large retrograde/forward-search effort; a strong solve (optimal move from every position) is harder. This is an inference (grade D), not a published result.

**Repetition and cycles.** A pure WDL retrograde analysis must handle cycles: positions that can repeat are draws unless one side can force progress. The standard approach is a fixpoint with "unknown = draw" and careful handling of predecessors; CPW notes that remaining zero bits can mean draw, loss for the side to move, win, or illegal, so the encoding must distinguish them ([CPW Retrograde Analysis](https://www.chessprogramming.org/Retrograde_Analysis)). Freed's tablebases simplify by assuming the 80-ply rule and ignoring repetition — acceptable for engine play, not for a mathematical full-game proof.

### 5.6 "Rules-only": what pure minimax can and cannot do

The user may mean "use only the official rules, no hand-tuned heuristics or opening book." That is a meaningful constraint, and it changes the architecture:

**Pure terminal-outcome negamax.** Assign +1 for a win, -1 for a loss, 0 for a draw, and search to terminal positions. This is exact **if you can reach terminal positions**. From the opening, you cannot: the state space is far too large. At a depth cutoff you must assign a value to a non-terminal position. If you assign 0 ("unknown/draw") to every leaf, the engine cannot distinguish a position where it is a king up from a position where it is a king down; it will happily walk into a lost position that is one ply beyond the horizon. This is the horizon effect ([CPW Horizon Effect](https://www.chessprogramming.org/Horizon_Effect)), and it is why every practical engine uses an evaluation or a learned value.

**Proof-number search (PNS).** PNS is a best-first AND/OR search that tries to **prove** the true win/loss value of the root, using proof and disproof numbers; it is suited to binary win/loss goals, deep forcing lines, and endgames, but classic PNS struggles with transpositions and repetitions ([CPW Proof-Number Search](https://www.chessprogramming.org/Proof-Number_Search)). It is a good rules-only tool for tactical endgames and "can I force a win?" queries, not a complete opening/midgame solution.

**Endgame tablebases.** For ≤6 pieces, a tablebase gives perfect play with no heuristic at all. This is the purest "rules-only" strength you can add ([Freed](https://github.com/1112eee2/Freed); [CPW Endgame Tablebases](https://www.chessprogramming.org/Endgame_Tablebases)).

**AlphaZero-style self-play.** AlphaZero learns a policy and value network from self-play knowing only the rules, with no handcrafted evaluation, and reached superhuman play in chess, shogi, and Go ([arXiv:1712.01815](https://arxiv.org/abs/1712.01815); [Science 2018](https://www.science.org/doi/10.1126/science.aar6404)). This satisfies "no hand-tuned heuristics" while still using search (MCTS). It requires training compute and a good self-play pipeline; the existing Thai-checkers AlphaZero repos are small-scale experiments, not proven strong engines ([witchu/alphazero](https://github.com/witchu/alphazero); [CU_Makhos](https://github.com/51616/CU_Makhos); [nongsoon-makhos](https://github.com/chayasin/nongsoon-makhos)).

**Drawishness and "best move" ambiguity.** Checkers is solved as a draw with perfect play ([Schaeffer et al. 2007](https://www.science.org/doi/10.1126/science.1144079)), and Thai competition rules include draw claims and a golden-board tie-break precisely because draws are common ([Thai PBS](https://www.thaipbs.or.th/news/content/282875)). If every legal move in a position draws, "best" is not unique. A rules-only calculator should return a set of drawing moves, or a tie-break (e.g., shortest draw, most practical chances, or a user-selected style). Do not pretend there is a unique best move when the game-theoretic value is 0 for all moves.

**Recommendation.** For a usable calculator, implement alpha-beta with a **small, transparent evaluation** (material + advancement + back-row + mobility), plus quiescence over forced captures and optional 6-piece tablebases. If the "no heuristics" constraint is strict, provide two modes: (a) **proof mode** for endgames/tactics using PNS/tablebases, and (b) **learned mode** using an AlphaZero/NNUE value network. Pure terminal-only minimax from the opening is not a viable product.

### 5.7 Perft and move-generation testing

**Perft** walks the legal move tree and counts leaf nodes at a given depth. It ignores draws by repetition, the no-progress rule, and insufficient material, so it tests move generation, make/unmake, and promotion — not game adjudication ([CPW Perft](https://www.chessprogramming.org/Perft)). The standard workflow:

1. Write a slow, obviously correct **reference move generator** in a different style (e.g., mailbox/array-based) from the fast bitboard generator.
2. Compare legal move lists and perft counts on many positions.
3. Use **divide** (per-root-move counts) to isolate a mismatch to a single branch.
4. Add rule-specific fixtures: forced capture, king landing immediately behind, promotion mid-chain, no-move loss, multi-jump direction changes.

makhosfish publishes a Thai perft suite for the start position and several rule-specific positions ([perft fixtures](https://github.com/siravidthongsook/makhosfish/blob/main/tests/perft_fixtures.txt)). The start-position counts are:

| Depth | Nodes |
|---:|---:|
| 1 | 7 |
| 2 | 49 |
| 3 | 392 |
| 4 | 3,136 |
| 5 | 26,592 |
| 6 | 218,695 |
| 7 | 1,820,189 |
| 8 | 14,533,014 |
| 9 | 114,530,830 |

These are **third-party, self-reported** counts, internally cross-checked against an independent reference generator in that repository ([makhosfish README](https://github.com/siravidthongsook/makhosfish)). There are no federation-published perft counts for Thai checkers. Reproduce them with your own reference generator before treating them as ground truth. The depth-1 count of 7 is a good sanity check: the start position has 7 legal man moves (the edge man has only one forward diagonal), not 8.

---

## 6. Performance and implementation-language choices

### 6.1 What the numbers look like

- **Branching factor.** From the perft counts above, the average branching factor from the start is roughly 7–8.5 in the early plies. Midgame branching is higher because kings have long moves and capture chains branch.
- **Alpha-beta effective depth.** With perfect ordering, alpha-beta examines about the square root of the minimax tree ([CPW Alpha-Beta](https://www.chessprogramming.org/Alpha-Beta)). A depth-20 search with branching 8 is about 8²⁰ ≈ 1.15×10¹⁸ minimax leaves; the square-root approximation is about 8¹⁰ ≈ 1.07×10⁹ nodes, before TT/PVS/LMR. At 3 Mnodes/s, that is minutes; with good pruning, much less. This is an order-of-magnitude estimate (grade D), not a benchmark.
- **Published engine throughput.** makhosfish reports **~2.7–3.6 Mnodes/s/core** in C++20 with 32-bit bitboards and copy-make ([README](https://github.com/siravidthongsook/makhosfish)). Its specification targets 10M–100M+ nodes/s/core as an aspiration ([spec.md](https://github.com/siravidthongsook/makhosfish/blob/main/spec.md)). Freed is a C native alpha-beta/NNUE engine; it does not publish a node rate in the README ([Freed](https://github.com/1112eee2/Freed)).
- **Realistic depths.** A native engine with bitboards, PVS, TT, LMR, and quiescence can search depth ~12 instantly and depth ~18–24 in seconds-to-minutes on a modern CPU (grade D, extrapolated from the node counts and makhosfish's `go startpos 12` example). A browser/WASM build should target depth ~8–14 depending on time budget. A pure JavaScript engine will be slower; a Python engine will be much slower still.

### 6.2 Language comparison

| Option | Strengths | Weaknesses | Best use |
|---|---|---|---|
| **C++** | Maximum control, bitboards, mature engine literature, easy native + WASM via [Emscripten](https://emscripten.org/) | Memory safety/boilerplate; build complexity | Strong native engine; reference implementation |
| **Rust** | Native speed, memory safety, good WASM toolchain ([Rust and WebAssembly](https://rustwasm.github.io/docs/book/)) | Smaller draughts-engine ecosystem; compile-time learning curve | Strong native + WASM core; good long-term choice |
| **Python** | Fast prototyping, PyTorch for AlphaZero/NNUE training, readable reference code | Slow search; GIL; packaging native extensions | Reference move generator, training pipeline, UI backend |
| **TypeScript/JS** | Browser-native, easy UI integration, huge ecosystem | JIT performance below native; no 64-bit integers in JS (use `BigInt` or 32-bit pairs) | UI, position editor, shallow search; call WASM for deep search |
| **WASM (from C++/Rust)** | Near-native in the browser; same core code as native | ~1.45–1.55× slower than native on SPEC, peak ~2.5× ([Jangda et al., USENIX ATC 2019](https://arxiv.org/abs/1901.09056)); toolchain/boundary overhead | Web calculator with a real engine under the hood |

The WASM slowdown figure is from a large SPEC CPU study: Wasm averaged 1.45× slower in Firefox and 1.55× slower in Chrome, with peak slowdowns of 2.5×, due to extra load/store instructions, stack-overflow checks, and weaker optimization ([Jangda et al.](https://arxiv.org/abs/1901.09056)). For a compute-bound engine, that is acceptable: at branching factor 8, a 1.5× slowdown costs only `log_8(1.5) ≈ 0.2` plies at the same time budget, so a native depth-18 search is roughly depth-17.8 in the browser (grade D). The constant-factor loss matters much less than the exponential depth scale.

**Python bitboard trick.** A 32-square board fits comfortably in a Python `int`, and Python's arbitrary-precision integers support `&`, `|`, `^`, `<<`, and `>>`, so a bitboard prototype in Python is practical and readable. It is an excellent way to write the slow reference generator and to debug bitboard logic. It does not make Python competitive for the hot search loop: per-node interpreter overhead dominates, so keep the production search in C++/Rust and use Python for the reference implementation, data generation, and training ([Python documentation, integers](https://docs.python.org/3/library/stdtypes.html#numeric-types-int-float-complex)).

**Recommended architecture.** A Rust or C++ **core library** (rules + search + eval + tablebase probing), compiled twice: native for CLI/desktop and WASM for the browser. A TypeScript UI talks to the core through a small JSON or UCI-like protocol. makhosfish's TCI v1 protocol is a useful precedent for a clean engine/GUI split ([makhosfish README](https://github.com/siravidthongsook/makhosfish)). Python is best kept for the reference generator, data generation, and training, not for the hot search loop.

### 6.3 Could the game be fully solved?

- **Weak solve (win/draw/loss from the start).** No published result. Thai checkers has 16 pieces total vs English draughts' 24, which suggests a smaller state space, but flying kings and capture chains increase branching, and the repetition/no-progress rules complicate retrograde analysis. A well-funded project could attempt it; it is not a realistic first milestone. (Grade D.)
- **Strong solve (optimal move from every position).** Much harder; would require a full retrograde tablebase or a proof tree. English draughts' **weak** solve took roughly two decades of work ([Schaeffer et al. 2007](https://www.science.org/doi/10.1126/science.1144079)); a strong solve would be harder still. (Grade D.)
- **Practical endgame perfection.** 3–6-piece tablebases are already available in Freed; building your own 4–6-piece tables is a reasonable stretch goal ([Freed](https://github.com/1112eee2/Freed)).

---

## 7. Validation and testing strategy

### 7.1 Rules correctness

Build a test suite with one test per rule, each using a hand-checked position:

| Test | Position / action | Expected |
|---|---|---|
| Start position | Official 8-piece setup | 7 legal moves (perft 1) |
| Man forward only | A man with backward diagonal empty | Backward move rejected |
| Man backward capture | A man with an enemy behind it | Capture rejected |
| Compulsory capture | A side with a capture and a quiet move | Quiet move rejected; capture only |
| No maximum capture | Two capture chains, one longer | Both legal; longer not required |
| King landing | King, enemy, empty square immediately behind, farther empty square | Only immediate-behind landing legal |
| King first enemy | Two enemies on a ray with empty squares between | The first is captured first; the second can only be taken after the first is removed |
| King chain | King captures, then another enemy on the new ray | Chain continues; captured pieces removed |
| Promotion ends chain | Man captures onto the last row with another capture available | Move stops; piece is a king |
| Promotion by quiet move | Man moves to last row | Promoted; turn ends |
| No-move loss | Side to move has pieces but no legal move | Loss, not draw |
| Threefold | Same position + side to move three times | Draw |
| 16-move claim | 16 claimant moves with no man move/capture | Draw claim available |
| Captured removal | A capture opens a ray for the same chain | The opened ray is usable |

The official rulebook's sections (§1.2, §2.1, §3.1, §3.2, §4.1–4.4, §5.1) map directly to these tests ([rulebook](https://thaisports.org/makrosh-rules/)). For the ambiguous rules, add a test for each **profile** (first player, reversal, draw rule) and document which profile is active.

### 7.2 Move-generation validation

1. **Reference generator.** Write a slow mailbox-based generator independently of the fast bitboard generator; compare legal move lists on thousands of random positions, including positions with many kings and long capture chains. makhosfish does exactly this with an "independent reference generator" in its test suite ([README](https://github.com/siravidthongsook/makhosfish)).
2. **Perft.** Compare against the published makhosfish counts (start position, depths 1–9) and rule-specific fixtures ([perft fixtures](https://github.com/siravidthongsook/makhosfish/blob/main/tests/perft_fixtures.txt)). Use divide to isolate mismatches.
3. **Differential testing against Freed.** Generate random legal positions, feed them to Freed and your engine, and compare the set of legal moves and perft counts. Align the rule profiles first (Freed uses the 80-ply rule and allows reversal; if your profile differs, expect differences). Freed's `RULESET.json` makes the profile explicit ([RULESET.json](https://github.com/1112eee2/Freed/blob/main/RULESET.json)).
4. **Property tests.** Piece count conservation (men + kings on board = 16 − captures), no piece on a light square, no two pieces on one square, no capture of an empty square, no promotion before the last row.
5. **Fuzz make/unmake.** Random playouts with assertions that `unmake(make(pos, move)) == pos`; this catches copy-make bugs and Zobrist update bugs.

### 7.3 Move-quality validation

- **Tactical suite.** Hand-pick positions with a forced win, a forced draw, or a unique best capture chain. Verify the engine finds the tactic at the expected depth. Include Thai-specific tactics: promotion-ends-chain, king immediate-landing, and capture-chain choices.
- **Self-play.** Run games at fast time controls between engine versions; check for crashes, illegal moves, repetition handling, and tablebase consistency. AlphaZero-style projects use self-play for training ([AlphaZero](https://arxiv.org/abs/1712.01815)); for a conventional engine, self-play is mainly a regression and bug-finding tool, and Fishtest-style paired games are the standard way to measure changes ([Fishtest Mathematics](https://official-stockfish.github.io/docs/fishtest-wiki/Fishtest-Mathematics.html)).
- **SPRT.** Use the Sequential Probability Ratio Test to decide whether a change is an improvement with fewer games than a fixed-length match. Fishtest's documentation explains the hypotheses (equal vs stronger), the log-likelihood ratio bounds, and the four parameters (`elo0`, `elo1`, `alpha`, `beta`) ([Fishtest Mathematics](https://official-stockfish.github.io/docs/fishtest-wiki/Fishtest-Mathematics.html)). For a small project, a fixed number of games plus a confidence interval is acceptable; SPRT is better once you iterate often.
- **Matches against prior art.** Play matches against Freed and makhosfish (if their protocols can be adapted) and against the commercial apps' AI levels via their UIs (manual or scripted). Use both colours and a mix of openings. Do not claim strength from a single game or a single opponent.
- **Human review.** Have a strong Thai player review a sample of games and tactical positions; rule intuitions (especially king landing and promotion) are easy to get wrong, and a human can spot "legal but stupid" play that self-play against a weak baseline will not.
- **Regression suite.** Freeze a set of positions with expected best moves/scores and run them on every change. Track nodes/depth/time so performance regressions are visible.

### 7.4 What "correct" means when the rules are ambiguous

Because the rulebook leaves some details open (§3), define a **rules profile** object and make it explicit in every test and every game record:

```json
{
  "name": "thai-official-2018",
  "first_player": "dark",
  "mandatory_capture": true,
  "max_capture": false,
  "king_landing": "immediate_behind",
  "king_can_reverse": true,
  "promotion_ends_move": true,
  "draw_rule": "threefold_or_16_own_moves",
  "pieces_per_side": 8
}
```

Then test each profile separately. Never compare two engines with different profiles and call the difference a strength difference.

---

## 8. Minimal interface note

A calculator only needs a small surface:

**Input**

```json
{
  "fen": "W:W25-32:B1-8",
  "rule_profile": "thai-official-2018",
  "limits": { "depth": 12, "movetime_ms": 1000 }
}
```

**Output**

```json
{
  "best_move": { "from": 28, "path": ["..."], "captures": ["..."], "promotion": false },
  "score": { "type": "cp", "value": 42 },
  "depth": 12,
  "nodes": 1234567,
  "time_ms": 980,
  "pv": [ ... ],
  "rule_profile": "thai-official-2018"
}
```

Use a FEN-like string with a fixed 32-square numbering (makhosfish's `W:W25-32:B1-8` is a reasonable precedent), and return the full capture path so the UI can animate it ([makhosfish fixtures](https://github.com/siravidthongsook/makhosfish/blob/main/tests/perft_fixtures.txt)). A CLI (`makhos bestmove --fen ... --depth 12`) and a JSON HTTP endpoint are enough; a UCI-like protocol such as makhosfish's TCI v1 is optional but useful if you want to plug into existing GUIs ([makhosfish README](https://github.com/siravidthongsook/makhosfish)). Do not build a bespoke networking layer for the calculator itself.

---

## 9. What could not be verified

1. **The official rulebook's mandatory-capture wording.** The rulebook implies capture, and every secondary source says it is compulsory, but the 2018 fundamentals chapter does not contain a single explicit "if any capture exists, a quiet move is illegal" sentence. Treat it as confirmed by consensus, with a documentation caveat.
2. **The first-move colour.** Official dark, MindSports/VOG white, Kisly black, Thai portal lower side/alternating. This is a convention, not a deep rule; expose it as configuration.
3. **King 180° reversal.** The official rulebook is silent; MindSports allows revisiting, VOG forbids reversing along the just-used line, Freed allows. Expose it as configuration.
4. **The exact no-progress draw rule.** Official 16 own moves; VOG 20 moves per player; Freed 80 plies; MakeGame 100 full moves; MatTew 50-move/100-ply. The official rule is claim-based, not automatic. Expose a draw-rule profile.
5. **The 12-piece "golden board" details.** Thai PBS describes the 8→12 piece change and first-promotion win; other regional 12-piece rules were not found in a primary federation document. Treat the 12-piece game as a tie-break variant, not the standard.
6. **Whether multiple capture paths to the same final position are distinct moves.** The rulebook requires the player to show each capture clearly, but does not define move identity for notation/perft. Freed treats the complete chain as one move; perft normally counts each un-deduplicated chain as a separate sequence. Define your own convention and document it.
7. **Whether a king may pass over a square it visited earlier in the same chain.** MindSports says it may visit a square more than once; VOG forbids reversing along the line just used; the official rulebook is silent. Default to allowing it, but test both profiles.
8. **A full-game solution.** No published solution; no evidence that Thai checkers has been weakly or strongly solved. The 3–6-piece tablebases are endgame databases only.
9. **Official perft counts.** None found. The makhosfish counts are third-party and self-reported; reproduce them independently.
10. **A peer-reviewed Thai-checkers AI paper.** None found in Crossref, OpenAlex, Semantic Scholar, or general web search on 2026-12-09. The Naresuan University thesis is the closest academic work, and its full PDF was not retrievable during this research.

---

## 10. Sources

### Rules and game identity

1. Thai Sports Association of Thailand under Royal Patronage, *กติกาการแข่งขันหมากฮอส* [Competition Rules of Thai Checkers], B.E. 2561 (2018), file `กติกาการแข่งขันหมากฮอสไทย61-1.pdf`, linked from the rules-documents page: <https://thaisports.org/makrosh-rules/>. Accessed 2026-12-09.
2. Thai Sports Association, *กติกาหมากฮอส* (scoring regulations): <https://thaisports.org/makhos-rules/>. Accessed 2026-12-09.
3. Thai Sports Association, competition poster *กติกาการแข่งขัน หมากฮอสไทย*: <https://thaisports.org/wp-content/uploads/2026/09/%E0%B8%81%E0%B8%95%E0%B8%B4%E0%B8%81%E0%B8%B2-%E0%B8%AB%E0%B8%A1%E0%B8%B2%E0%B8%81%E0%B8%AE%E0%B8%AD%E0%B8%AA%E0%B9%84%E0%B8%97%E0%B8%A2-1.png>. Accessed 2026-12-09.
4. MindSports, "Thai Checkers": <https://www.mindsports.nl/index.php/arena/draughts/500-thai-checkers>. Accessed 2026-12-09.
5. VOG, "Checkers/Draughts: Thai draughts (Mak-hot) — rules": <https://vogclub.ru/en/s/checkers/rules/11>. Accessed 2026-12-09.
6. Thai PBS, "กฎกระดานทองคำ หมากฮอสไทย" [The golden-board rule for Thai checkers], 2019-08-14: <https://www.thaipbs.or.th/news/content/282875>. Accessed 2026-12-09.
7. ThaiToolbox, "หมากฮอสไทยออนไลน์ (Thai Checkers)": <https://thaitoolbox.com/makhos/>. Accessed 2026-12-09.
8. MakeGame, "หมากฮอสไทย": <https://makegame.store/th/games/thai-draughts/>. Accessed 2026-12-09.
9. BrainKing, "Thai Checkers" game rules: <https://brainking.com/en/GameRules?tp=119>. Accessed 2026-12-09.
10. GamesOfCountries, "Thai Checkers (Thailand): formal rules spec" (low-confidence secondary source; king-landing rule conflicts with the Thai primary source): <https://gamesofcountries.com/games/th-thailand/mak-hos/spec>. Accessed 2026-12-09.
11. Checkers Wiki (Fandom), "Mak-hot" (community wiki; useful as a pointer, not an authority): <https://checkers.fandom.com/wiki/Mak-hot>. Accessed 2026-12-09.
12. Draughts.io, "Play Thai Draughts Online — Rules, Strategy & History" (no cited sources; treat as tertiary): <https://draughts.io/thai-draughts/>. Accessed 2026-12-09.

### Disambiguation

13. Ludii Portal, *Mak Khom* (DLP.Games.833), a 2×7 mancala game: <https://ludii.games/details.php?keyword=Mak%20Khom>. Accessed 2026-12-09.
14. Ludii Portal, *Maak Yék* (DLP.Games.168), an 8×8 custodial-capture game: <https://ludii.games/details.php?keyword=Maak%20Yek>. Accessed 2026-12-09.
15. GNU XBoard, "Makruk (Thai Chess)": <https://www.gnu.org/savannah-checkouts/gnu/xboard/whats_new/rules/Makruk.html>. Accessed 2026-12-09.
16. H. J. R. Murray, *A History of Board-Games Other Than Chess* (Clarendon Press, 1952). Google Books record: <https://www.google.com/books/edition/_/P2UNAQAAMAAJ>. Cited by the Ludii catalogue entries for Mak Khom and Maak Yék; not freely available online.

### Prior art

17. `makhosfish` — C++20 Thai-checkers engine: <https://github.com/siravidthongsook/makhosfish>. README, `spec.md`, and `tests/perft_fixtures.txt`. Accessed 2026-12-09.
18. `Freed` — C/Python Thai-checkers engine with NNUE and 3–6-piece tablebases: <https://github.com/1112eee2/Freed>. README, `RULESET.json`, `TABLEBASE_PROVENANCE.json`, `docs/NNUE.md`. Accessed 2026-12-09.
19. `witchu/alphazero` — AlphaZero for Makhos, Othello, Connect Four, tic-tac-toe: <https://github.com/witchu/alphazero>. Accessed 2026-12-09.
20. `51616/CU_Makhos` — Thai Checkers deep reinforcement learning AI: <https://github.com/51616/CU_Makhos>. Accessed 2026-12-09.
21. `chayasin/nongsoon-makhos` — Makhos AlphaZero engine: <https://github.com/chayasin/nongsoon-makhos>. Accessed 2026-12-09.
22. `MatTew-png/Thai-Checkers-AlphaZero` — AlphaZero/MCTS Thai-checkers project (contains a non-Thai king-landing rule; see §3.3): <https://github.com/MatTew-png/Thai-Checkers-AlphaZero>. Accessed 2026-12-09.
23. `ShamenKenjin/ThaiCheckers` — browser minimax/alpha-beta game: <https://github.com/ShamenKenjin/ThaiCheckers>. Accessed 2026-12-09.
24. `omzlette/Auto-Checkers` — Thai-checkers search-algorithms thesis project: <https://github.com/omzlette/Auto-Checkers>. Accessed 2026-12-09.
25. Naresuan University, *เกมหมากฮอส 3 มิติ ด้วยหลักการปัญญาประดิษฐ์* [3D Thai checkers using AI], thesis: <https://nuir.lib.nu.ac.th/dspace/handle/123456789/1331>. Accessed 2026-12-09.
26. Miroslav Kisly, *Makhos* (Android), APKPure listing: <https://apkpure.net/thai-checkers/mkisly.checkers.makhos>; Soft112 listing: <https://makhos.soft112.com/>. Accessed 2026-12-09.
27. GAMEINDY, *Makhos Online หมากฮอส ขั้นเทพ*, Google Play: <https://play.google.com/store/apps/details?id=com.gameindy.makhosonline>; Apple App Store: <https://apps.apple.com/th/app/makhos-online-%E0%B8%AB%E0%B8%A1%E0%B8%B2%E0%B8%81%E0%B8%AE%E0%B8%AD%E0%B8%AA-%E0%B8%82-%E0%B8%99%E0%B9%80%E0%B8%97%E0%B8%9E/id1130890981>. Accessed 2026-12-09.
28. *MakHos Thai* (`com.duckprog.makhos`), Gameloop listing: <https://www.gameloop.com/game/puzzle/com.duckprog.makhos>. Accessed 2026-12-09.
29. Scan — international-draughts engine by Fabien Letouzey: <https://github.com/rhalbersma/scan>. Accessed 2026-12-09.
30. `alpha-zero-general` framework (used by CU_Makhos): <https://github.com/suragnair/alpha-zero-general>. Accessed 2026-12-09.

### Technical references

31. Chess Programming Wiki, "Alpha-Beta": <https://www.chessprogramming.org/Alpha-Beta>.
32. Chess Programming Wiki, "Quiescence Search": <https://www.chessprogramming.org/Quiescence_Search>.
33. Chess Programming Wiki, "Horizon Effect": <https://www.chessprogramming.org/Horizon_Effect>.
34. Chess Programming Wiki, "Transposition Table": <https://www.chessprogramming.org/Transposition_Table>.
35. Chess Programming Wiki, "Zobrist Hashing": <https://www.chessprogramming.org/Zobrist_Hashing>.
36. Chess Programming Wiki, "Principal Variation Search": <https://www.chessprogramming.org/Principal_Variation_Search>.
37. Chess Programming Wiki, "Iterative Deepening": <https://www.chessprogramming.org/Iterative_Deepening>.
38. Chess Programming Wiki, "Aspiration Windows": <https://www.chessprogramming.org/Aspiration_Windows>.
39. Chess Programming Wiki, "Move Ordering": <https://www.chessprogramming.org/Move_Ordering>.
40. Chess Programming Wiki, "Evaluation": <https://www.chessprogramming.org/Evaluation>.
41. Chess Programming Wiki, "Bitboards": <https://www.chessprogramming.org/Bitboards>.
42. Chess Programming Wiki, "Perft": <https://www.chessprogramming.org/Perft>.
43. Chess Programming Wiki, "Retrograde Analysis": <https://www.chessprogramming.org/Retrograde_Analysis>.
44. Chess Programming Wiki, "Endgame Tablebases": <https://www.chessprogramming.org/Endgame_Tablebases>.
45. Chess Programming Wiki, "Proof-Number Search": <https://www.chessprogramming.org/Proof-Number_Search>.
46. Chess Programming Wiki, "Checkers": <https://www.chessprogramming.org/Checkers>.
47. D. E. Knuth and R. W. Moore, "An analysis of alpha-beta pruning", *Artificial Intelligence* 6(4):293–326, 1975. DOI: <https://doi.org/10.1016/0004-3702(75)90019-3>.
48. S. Russell and P. Norvig, *Artificial Intelligence: A Modern Approach*, 4th ed., Pearson, 2020; book site: <https://aima.cs.berkeley.edu/>.
49. J. Schaeffer et al., "Checkers Is Solved", *Science* 317(5844):1518–1522, 2007. DOI: <https://www.science.org/doi/10.1126/science.1144079>.
50. D. Silver et al., "Mastering Chess and Shogi by Self-Play with a General Reinforcement Learning Algorithm", arXiv:1712.01815, 2017: <https://arxiv.org/abs/1712.01815>; journal version, *Science* 362(6419):1140–1144, 2018, DOI: <https://www.science.org/doi/10.1126/science.aar6404>.
51. C. B. Browne et al., "A Survey of Monte Carlo Tree Search Methods", *IEEE Transactions on Computational Intelligence and AI in Games* 4(1):1–43, 2012. DOI: <https://doi.org/10.1109/TCIAIG.2012.2186810>.
52. A. Jangda, B. Powers, E. Berger, and A. Guha, "Not So Fast: Analyzing the Performance of WebAssembly vs. Native Code", USENIX ATC 2019: <https://arxiv.org/abs/1901.09056>.
53. Emscripten documentation: <https://emscripten.org/>.
54. Rust and WebAssembly book: <https://rustwasm.github.io/docs/book/>.
55. Stockfish Fishtest, "Statistical Methods and Algorithms in Fishtest": <https://official-stockfish.github.io/docs/fishtest-wiki/Fishtest-Mathematics.html>.
56. TalkChess.com, "Computer Checkers / Pattern based evaluations" (forum discussion with Ed Gilbert and Martin Fierz on pattern evaluation and KingsRow): <https://talkchess.com/forum3/viewtopic.php?t=76918>. Accessed 2026-12-09.
57. Python Software Foundation, "Built-in Types — Numeric Types — int": <https://docs.python.org/3/library/stdtypes.html#numeric-types-int-float-complex>. Accessed 2026-12-09.

---

*Report prepared 2026-12-09. Thai quotations were transcribed from the rendered official PDF and translated for this report. Where the rulebook is silent, the report says so rather than filling the gap.*
