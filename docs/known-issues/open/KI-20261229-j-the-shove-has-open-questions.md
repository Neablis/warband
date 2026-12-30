# KI-20261229-j: parts of the shove do not do what a player would expect

- **Severity:** minor. Each is a design choice not yet made.
- **Where:** `crates/sim/src/ai.rs` (`think`), `crates/sim/src/combat.rs` (`apply_commands`), `crates/sim/src/tuning.rs` (`FIELDS`).
- **What happens:**
  - A recruit in front of a feared enemy hangs back unless it already has an opening, so it does not pin for the ally at the enemy's back.
  - The shover cannot use its own pin: it is free 23 steps after the shove lands, 7 before the pin ends, and a quick takes 14 to land.
  - A dodge pressed in the last steps of a pin is lost, while the same press at the end of a recovery or stagger is remembered.
  - The sliders `shove.health_damage`, `shove.guard_damage`, `shove.block_recoil` and `shove.block_stagger` change nothing.
- **Why not fixed here:** the first three change how the shove plays, and the numbers are Mitchell's. The fourth needs a choice between hiding the sliders and giving a shove those effects.
- **First seen:** 2026-12-29, reviewing M2 part 3.
