# M2 — The crowd

**Goal:** the rules that make the duel work are still fun at three against one, at one champion
against twenty, and in a battle of 500.

## Scope

In: Tasks 12 to 14 of `docs/plans/2026-12-29-combat-sandbox-duel-and-crowd.md`. Surrounding, fear of a
much stronger fighter, the 500-soldier scenario and its measurements.

Out: squads, orders, full nerve, terrain, support roles. Different rules for distant soldiers are not
allowed as a way to reach the speed target.

## Proposed parts

Confirmed when M2 is planned.

| Part | Plan tasks | When it is done |
|---|---|---|
| 1 Outnumbered | 12 | 1 v 3 and champion v 20 are playable |
| 2 Five hundred soldiers | 13 | The big battle runs and is measured |

Task 14 is Mitchell's playtest and the stop rule.

## Exit gate

- [ ] Standing still against three loses; moving well wins far more often (the plan's tests)
- [ ] A level 9 champion beats five recruits reliably and can lose to twenty (the plan's tests), or the measured break-even is recorded and the points formula corrected with Mitchell
- [ ] 500 soldiers: 99% of simulation steps take 8.3 ms or less on an M1 Max, measured in `--release` with nothing else running
- [ ] 500 soldiers draw at a steady 60 frames per second on the same machine
- [ ] CI is green on the top part's head
- [ ] Mitchell answered the sheet in `docs/playtests/02-crowd.md`
- [ ] **Mitchell says both the duel and the crowd are fun.** This is the stop rule: nothing after M2 starts without it
