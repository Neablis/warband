# M2 — The crowd

**Goal:** the rules that make the duel work are still fun at three against one, at one champion
against twenty, and in a battle of 500.

## Scope

In: Tasks 12 to 14 of `docs/plans/2026-12-29-combat-sandbox-duel-and-crowd.md`. Surrounding, fear of a
much stronger fighter, the shove, waking as an ally when you fall, the 500-soldier scenario and its
measurements.

Out: squads, orders, full nerve, terrain, support roles. Different rules for distant soldiers are not
allowed as a way to reach the speed target.

## Decisions

- 2026-12-29: everyone can shove. It does no damage and pins the target for a moment, so a recruit can
  make an opening for others against someone they cannot hurt alone.
- 2026-12-29: when the player's soldier falls, they wake as the nearest standing ally. There are no
  squads yet, so "squadmate" means nearest ally until there are. It is a sandbox control, like Tab.

## Carried from M1

To settle when M2 is planned. Nothing here is decided.

- Mitchell finds the `duel` opponent too sharp and quick to react to be an ordinary soldier: "good for a
  even fight", but too much for a newcomer. A crowd of ordinary soldiers needs a weaker one.
- Stamina did not feel like a limit when circling one enemy; Mitchell guessed it will matter even less
  with more around.
- In a crowd, fighters can be drawn in the wrong order (KI-20261229-a).
- From M1's reviews: with two attackers on one guard, the AI may never counter from a block
  (`crates/sim/src/ai.rs`, Task 12), and `nearest_enemy` is quadratic (0.96 ms a step at 500, Task 13).

## Proposed parts

Confirmed when M2 is planned.

| Part | Plan tasks | When it is done |
|---|---|---|
| 1 Outnumbered | 12 | 1 v 3 and champion v 20 are playable |
| 2 The shove | 12A | A recruit can pin a champion for others to strike |
| 3 Waking as an ally | 12B | Falling in a crowd puts you in the next soldier |
| 4 Five hundred soldiers | 13 | The big battle runs and is measured |

Task 14 is Mitchell's playtest and the stop rule.

## Exit gate

- [ ] Standing still against three loses; moving well wins far more often (the plan's tests)
- [ ] A level 9 champion beats five recruits reliably and can lose to twenty (the plan's tests), or the measured break-even is recorded and the points formula corrected with Mitchell
- [ ] Recruits beat a champion more often with the shove than without it (the plan's test)
- [ ] Falling with allies standing wakes the player as the nearest one, with no input carried over (the plan's tests)
- [ ] 500 soldiers: 99% of simulation steps take 8.3 ms or less on an M1 Max, measured in `--release` with nothing else running
- [ ] 500 soldiers draw at a steady 60 frames per second on the same machine
- [ ] CI is green on the top part's head
- [ ] Mitchell answered the sheet in `docs/playtests/02-crowd.md`
- [ ] **Mitchell says both the duel and the crowd are fun.** This is the stop rule: nothing after M2 starts without it
