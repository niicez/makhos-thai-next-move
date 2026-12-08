# Makhos Thai Calculator

A best-next-move calculator for Makhos Thai (Thai checkers). This context covers the game's rule vocabulary and the calculator's core concepts.

## Language

**Makhos Thai**:
Thai checkers (Thai: หมากฮอส; also romanized *Mak-hot*; Thai draughts): an 8×8 draughts game played on the 32 dark squares, with 8 men per side.
_Avoid_: Mak-yek, Mak-khum, Makruk, Mak khom

**Man**:
An unpromoted piece (Thai: เบี้ย); it moves one square diagonally forward and captures forward only.
_Avoid_: Pawn, checker

**King**:
A promoted piece (Thai: ฮอส) that moves any distance along the four diagonals and captures the first enemy on a ray, landing on the square immediately behind it.
_Avoid_: Dame, crowned piece

**Promotion**:
The moment a man finishes a move on the opponent's last row and becomes a king; the move ends immediately.
_Avoid_: Coronation, upgrading

**Capture chain**:
The compulsory sequence of jumps made by one piece in a single move, continued while another capture is available.
_Avoid_: Multi-jump, combo

**Position**:
The placement of pieces on the board together with the side to move.
_Avoid_: Board state, setup

**Side to move**:
The side whose turn it is in the position being calculated.
_Avoid_: Active player, turn side

**Square number**:
The label 1–32 on the playable dark squares: the bottom row is numbered right-to-left, then each row upward, alternating the starting end.
_Avoid_: Coordinate, cell index

**Player**:
The human using the calculator; always assigned the Dark (black) side in the real game.
_Avoid_: User

**Player side**:
The Dark side — the side the Player controls. It moves first in a new game, but the mirrored position may have either side to move.
_Avoid_: My side, black side

**Opponent**:
The Light (white) side in the real game, whose moves the Player mirrors into the calculator.
_Avoid_: Enemy, AI

**Tool board**:
The board displayed by the calculator; it mirrors the real game and is the only board the calculator applies moves to.
_Avoid_: Calculator board

**Prediction**:
A best-move calculation made for the Opponent while it is their turn; it is shown but never applied automatically.
_Avoid_: Opponent suggestion, forecast

**Auto-move**:
The calculator option that applies a calculated best move to the Tool board without pressing Next.
_Avoid_: Auto-play, auto-next

**Move trace**:
The persistent highlight of the last Dark move, including its from-square, landing squares, and destination; it is cleared when Light moves or the position is edited.
_Avoid_: Last-move marker, arrow

**Best move**:
The move the calculator recommends from the deepest fully completed search iteration; it is not a claim of game-theoretic optimality unless the result is proven.
_Avoid_: Next move, optimal move

**Proven result**:
A win, draw, or loss established by a completed search to terminal positions or by an endgame tablebase probe.
_Avoid_: Solved, optimal
