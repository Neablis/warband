# KI-20261230-a: a champion's fights can go 20 seconds with no blow landed

- **Severity:** major for batch numbers. The sandbox plays these fights to the end.
- **Where:** `crates/sim/src/fight.rs` (the stalemate draw), met by the fights `scenario::champion_against` makes.
- **What happens:** `run_many` ends a fight as a draw after 20 s with no `Hurt` or `Fell`. Over seeds 1 to 400 under the default tuning that happens in 52 fights of champion v 5, 34 of champion v 12 and 1 of champion-v-twenty; none of the eight shipped scenarios' seed-1 fights. Champion v 5 reads 347 wins and 52 draws with the draw on, against 399 wins measured with it off. Counting blocked blows too would still leave 43 and 28. It also happens one against one: a level 9 champion (skill 0.8) against an ordinary soldier wins 40 of 40 with the draw off and draws 8 of them with it on. In the one of those traced (seed 2), the soldier backs away with the champion following, guard up, for over 30 m before the champion wins.
- **Why not fixed here:** whether the 20 s, what counts as a blow, or the AI that stands off should change is a design decision. `crates/sim/tests/balance.rs` turns the draw off so that its numbers mean what they did.
- **First seen:** 2026-12-30, M3 part 4.
