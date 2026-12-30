# KI-20261229-a: in a crowd, a fighter higher up can be drawn over one lower down

- **Severity:** minor. Invisible with two fighters. Matters from M2, where bodies and bars can stack the wrong way round.
- **Where:** `crates/view/src/draw.rs:50` (`layer`), and the bars that use it.
- **What happens:** the tie-break `id * 2e-5` has no upper limit: 50 ids are worth one art pixel of height. At 500 soldiers, fighter 499 is drawn over fighter 0 even when 0 stands up to 9 px lower. Expected: lower is always in front. `level_fighters_have_their_own_depth` uses ids 0 and 1 only, so it cannot see this.
- **Why not fixed here:** found by the review of PR 11 and held for the pass after the playtest. A code push would have restarted the full CI at the close.
- **First seen:** 2026-12-29, review of PR 11 at `1ee8a0e`, from the code.
- **Resolved:** 2026-12-29, M2 part 6. Depth is now each fighter's rank from the back of the screen to the front (`layers` in `crates/view/src/draw.rs`), so ids only break ties between fighters exactly level. Bars and the arrow follow it. Proven by `lower_is_in_front_for_any_ids`, seen failing on the old `layer`.
