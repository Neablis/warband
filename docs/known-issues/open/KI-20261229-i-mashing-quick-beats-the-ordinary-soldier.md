# KI-20261229-i: mashing quick beats the ordinary soldier in `duel`

- **Severity:** minor. Accepted by Mitchell on 2026-12-29: mashing quick may beat the ordinary soldier.
- **Where:** `crates/sim/src/ai.rs` (`HABIT_AT_NO_SKILL`, `weigh_habits`).
- **What happens:** scenario `duel`, default tuning, seeds 1 to 400: a script that only throws quicks wins 362 of 400 against the ordinary soldier. The script sees the foe 15 steps late, faces and walks at it until within quick reach (`reach + body_radius - 0.1`), and presses quick whenever it is free, in reach and has the stamina; no committed test runs it. Raising the share of attacks an ordinary soldier has the habits for (a half at `HABIT_AT_NO_SKILL` 1/6) to anything from 0.5 to 1.0 did not both stop that and leave the veteran winning 70 in 100 against the ordinary soldier.
- **Why not fixed here:** Mitchell decided to leave the behaviour as it is.
- **First seen:** 2026-12-29, M2 part 1.
