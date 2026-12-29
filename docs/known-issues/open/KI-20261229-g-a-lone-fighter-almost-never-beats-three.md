# KI-20261229-g: a lone fighter does not beat three equals, moving or not

- **Severity:** major. M2's gate says moving well wins far more often than standing still.
- **Where:** `crates/sim/src/ai.rs`; test `moving_beats_standing_still` in `crates/sim/tests/balance.rs`, ignored.
- **What happens:** `one-v-three` and `still-v-three`, default tuning, seeds 1 to 4000: the lone fighter wins 0 of 4000 in both. Expected: the moving one wins at least 3 times as often. Median fight 3.3 seconds moving, 3.0 standing.
- **Why not fixed here:** the lone AI fights as in a duel and has no way of keeping three on one side. The plan gives it no such behaviour. Whether a person can do better by moving is for the playtest.
- **First seen:** 2026-12-29, building M2 part 2.
