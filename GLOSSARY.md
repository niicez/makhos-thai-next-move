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
The player whose turn it is in the position being calculated.
_Avoid_: Active player, turn side

**Best move**:
The move the calculator recommends from the deepest fully completed search iteration; it is not a claim of game-theoretic optimality unless the result is proven.
_Avoid_: Next move, optimal move

**Proven result**:
A win, draw, or loss established by a completed search to terminal positions or by an endgame tablebase probe.
_Avoid_: Solved, optimal
