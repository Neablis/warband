# KI-20261229-h: a level 9 champion breaks even against about six recruits, not twenty

- **Severity:** major. M2's gate says a champion beats five reliably and can lose to twenty.
- **Where:** `content/tuning.ron` and `crates/sim/src/power.rs` (the points formula); `crates/sim/src/ai.rs` (surrounding); test `champion_beats_a_few_but_can_lose` in `crates/sim/tests/balance.rs`, ignored.
- **What happens:** `scenario::champion_against`, default tuning, seeds 1 to 400. Champion wins: 400 against 2, 398 against 3, 389 against 4, 307 (77%) against 5, 137 (34%) against 6, 28 against 7, none against 8, 10 or 20. Expected: at least 90% against 5 and 20% to 80% against 20. Against 20 it falls in a median 3.4 seconds.
- **Also measured:** against 5 it wins 394 (98%) when the recruits do not step round it, and then they do not surround. Against 20 it wins none with stepping round, fear, the allies' nerve or the counter from a block each switched off.
- **Why not fixed here:** the plan says to record the break-even and take the points formula to Mitchell.
- **First seen:** 2026-12-29, building M2 part 2.
