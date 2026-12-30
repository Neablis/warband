# KI-20261229-g: a lone fighter does not beat three equals, moving or not

- **Severity:** major. M2's gate says moving well wins far more often than standing still.
- **Where:** `crates/sim/src/ai.rs`; test `moving_beats_standing_still` in `crates/sim/tests/balance.rs`, ignored.
- **What happens:** `one-v-three` and `still-v-three`, default tuning, seeds 1 to 400: the lone fighter wins 0 in both. Expected: the moving one wins at least 3 times as often. Median fight 3.5 seconds moving, 3.1 standing.
- **The numbers allow it:** a review's lookahead search over the ordinary commands won 75 of 80 seeing the three with no delay, 35 of 60 at 8 steps late and 20 of 150 at 15, the AI's best reaction.
- **Why not fixed here:** the lone AI now steps round its target away from the other two and keeps apart from them (tests `gets_two_foes_onto_one_side`, `does_not_wait_behind_its_guard_when_flanked`), without giving ground while it means to attack, and still wins none. It cannot walk while it swings, and nothing it does picks when not to. A better way is a design choice for Mitchell, as is judging the gate by a person playing.
- **Also for Mitchell:** standing still never wins, so "3 times as often" is met by a single win. What "far more often" is to mean needs saying.
- **First seen:** 2026-12-29, building M2 part 2.
