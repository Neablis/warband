# KI-20261229-h: a level 9 champion almost never beats twenty recruits

- **Severity:** major. M2's gate says a champion beats five reliably and can lose to twenty.
- **Where:** `crates/sim/src/ai.rs` (`PLACES`, `HangBack`, the champion's own play); test `champion_can_lose_to_twenty_but_need_not` in `crates/sim/tests/balance.rs`, ignored.
- **What happens:** `scenario::champion_against`, default tuning, seeds 1 to 400. Champion wins: 399 against 5 (the gate's half, met and tested), 395 against 6, 38 against 16 (and 1 unfinished), 3 against 20. Expected: 20% to 80% against 20; it is 0.75%, 19.25 points short. Against 20 it loses the other 397; median 22 seconds.
- **Soldiers keeping their target:** with `target_stickiness` 0 in place of 1.0, same seeds, it was 399, 383, 5 and 1, and 18 seconds. The champion is the only one with many to choose from here, so this is mostly its own keeping.
- **The limit of two:** Mitchell's stopgap of 2026-12-29, until a group-tactics design replaces it: at most two go at a feared target and the rest hang back. Letting a broken, recovering, tired or turned-away target draw in more than two was measured and not shipped: 395 against 5, 362 against 6, 0 against 16 and against 20. Those were measured while keeping apart could still walk a fighter away from the group it was attacking, and have not been measured since, nor with `target_stickiness`.
- **What had been wrong against 5:** 300 of 400. The champion waited behind its guard while blows landed on its back, and gave no thought to anyone but the nearest. It now strikes when flanked and keeps the others on one side.
- **Earlier figures that were wrong:** 6 wins and 47 unfinished against 20, and 73 against 16, came of a fault: keeping apart from several enemies outweighed the step toward the target, so the champion fled. It now only bends that step (tests `reaches_and_strikes_a_group_standing_ahead`, `never_steps_back_from_the_one_it_means_to_attack`).
- **Not established:** why 20 stays low. A review's trial, in which those not attacking waited 3.5 m off and the champion played as before, measured 66% against 20 with two at a time. Here they hang back 2.55 to 3.15 m off, as planned, and step round.
- **Why not fixed here:** the hanging distance, the points formula and the targets are Mitchell's.
- **First seen:** 2026-12-29, building M2 part 2.
