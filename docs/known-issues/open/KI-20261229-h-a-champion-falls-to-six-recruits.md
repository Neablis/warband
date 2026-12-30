# KI-20261229-h: a level 9 champion almost never beats twenty recruits, and twenty often cannot finish it

- **Severity:** major. M2's gate says a champion beats five reliably and can lose to twenty.
- **Where:** `crates/sim/src/ai.rs` (`PLACES`, `HangBack`, the champion's own play); test `champion_can_lose_to_twenty_but_need_not` in `crates/sim/tests/balance.rs`, ignored.
- **What happens:** `scenario::champion_against`, default tuning, seeds 1 to 400. Champion wins: 398 against 5 (the gate's half, now met and tested), 398 against 6, 98 against 16, 8 against 20. Expected: 20% to 80% against 20; it is 2%, 18 points short. Against 20 it loses 344 and the other 48 are still going at two minutes; median 82 seconds.
- **The shove (M2 part 3) does not help the recruits:** with `pin_steps` 0 in place of 30, same seeds, the champion wins 398 against 5, 398 against 6, 73 against 16 and 6 against 20. The recruits win 300 of 400 with the shove and 324 without against 16, and 344 and 347 against 20. So `shoving_helps_recruits` is ignored.
- **The limit of two:** Mitchell's stopgap of 2026-12-29, until a group-tactics design replaces it: at most two go at a feared target and the rest hang back. Letting a broken, recovering, tired or turned-away target draw in more than two was measured before the shove and not shipped: 395 against 5, 362 against 6, 0 against 16 and against 20.
- **What had been wrong against 5:** 300 of 400. The champion waited behind its guard while blows landed on its back, and gave no thought to anyone but the nearest. It now strikes when flanked and keeps the others on one side, which with no limit measured 393.
- **Not established:** why 20 stays low. A review's trial, in which those not attacking waited 3.5 m off and the champion played as before, measured 66% against 20 with two at a time. Here they hang back 2.55 to 3.15 m off, as planned, and step round.
- **Why not fixed here:** the hanging distance, the points formula and the targets are Mitchell's.
- **First seen:** 2026-12-29, building M2 part 2.
