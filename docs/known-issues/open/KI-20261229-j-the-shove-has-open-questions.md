# KI-20261229-j: parts of the shove do not do what a player would expect

- **Severity:** minor. Each is a design choice not yet made.
- **Where:** `crates/sim/src/ai.rs` (`think`), `crates/sim/src/combat.rs` (`apply_commands`), `crates/sim/src/tuning.rs` (`FIELDS`).
- **What happens:**
  - A recruit in front of a feared enemy hangs back unless it already has an opening, so it does not pin for the ally at the enemy's back.
  - It does not reliably help recruits against a champion (figures below).
  - A dodge pressed in the last steps of a pin is lost, while the same press at the end of a recovery or stagger is remembered.
  - The sliders `shove.health_damage`, `shove.guard_damage`, `shove.block_recoil` and `shove.block_stagger` change nothing.
- **Recruits against a champion**, default tuning, seeds 1 to 400, recruit wins with no shove (`pin_steps` 0) / the first shove (30 steps, no knock) / the shove as it is (60 steps, 1.5 m knock): 5 recruits 1 / 1 / 1; 8, 31 / 36 / 42; 10, 92 / 88 / 88; 12, 183 / 174 / 190; 20, 397 / 390 / 395.
- **What holds it back:** the limit of two (`PLACES`) decides these fights far more than the shove does. A trial with it at 3 gave, with no shove and with the shove, 128 and 136 against 8 recruits' 31 and 42 at 2; at 4, 213 and 217. The shove added little at any limit. Its pin and knock were tried from 30 to 90 steps and 0 to 2.5 m: recruits against 20 stayed between 391 and 395.
- **Why not fixed here:** the others change how the shove plays or how the champion fights go, and the limit, fear and numbers are Mitchell's. The last needs a choice between hiding the sliders and giving a shove those effects.
- **First seen:** 2026-12-29, reviewing M2 part 3.
