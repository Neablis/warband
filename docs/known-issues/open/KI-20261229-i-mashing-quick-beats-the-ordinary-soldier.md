# KI-20261229-i: mashing quick beats the ordinary soldier in `duel`

- **Severity:** minor. Accepted by Mitchell on 2026-12-29: mashing quick may beat the ordinary soldier.
- **Where:** `crates/sim/src/ai.rs` (`HABIT_AT_NO_SKILL`, `weigh_habits`).
- **What happens:** a fighter who only throws quicks, again and again, wins 367 of 400 fights against the ordinary soldier of `duel`. No habit strength from 0.5 to 1.0 both stopped that and left the veteran winning 70 in 100 against the ordinary soldier.
- **Why not fixed here:** Mitchell decided to leave the behaviour as it is.
- **First seen:** 2026-12-29, M2 part 1.
