# M1 — The duel

**Goal:** one fight, one against one, that Mitchell wants to play again. When the player loses, they
know why.

## Scope

In: Tasks 2 to 11 of `docs/plans/2026-12-29-combat-sandbox-duel-and-crowd.md`. Movement, attacks,
guard, dodge, stamina, an opponent with intent, fights without graphics, the player's controls, live
tuning, hit reactions and sound.

Out: more than one opponent, classes, magic, relics, orders, nerve, terrain.

## Decisions

- 2026-12-29: no AI reacts in under 15 steps (250 ms), whatever its skill. Better opponents choose
  better, so a loss is never down to reflexes a person cannot have.
- 2026-12-29: a quick attack does 25 health damage, not 20, so a level 9 champion fells an unguarded
  recruit in one. Between equals that is four hits instead of five.

## Proposed parts

Confirmed when M1 is planned.

| Part | Plan tasks | When it is done |
|---|---|---|
| 1 Bodies in a world | 2, 3 | Tests only |
| 2 Striking and guarding | 4, 5 | Tests only |
| 3 An opponent, and fights without graphics | 6, 7 | `batch` prints who wins and how long it takes |
| 4 See it and control it | 8 | **First playable duel** |
| 5 Sandbox tools | 9 | Sliders, pause, step, overlays |
| 6 Hits that feel right | 10 | Flash, pause, shake, sound |

Task 11 is Mitchell's playtest, repeated until the last box can be ticked. An early try after part 4
is worth more than a polished one after part 6.

## Exit gate

- [ ] A better fighter beats a worse one, and equals split about evenly, in the ranges the plan's tests name
- [ ] The best AI never answers a wind-up sooner than 15 steps (250 ms), checked by a test
- [ ] A level 9 champion's quick attack fells an unguarded recruit, checked by a test
- [ ] The same seed gives the same fight, checked by a test
- [ ] Two level 9 champions last several exchanges, not one blow and not a slog
- [ ] A bad `tuning.ron` shows a readable error and keeps the old numbers
- [ ] No input is lost or stuck: a quick click still attacks, and guard is released when the window loses focus
- [ ] CI is green on the top part's head
- [ ] Mitchell answered the sheet in `docs/playtests/01-duel.md`, and the tuned numbers are committed
- [ ] **Mitchell says the duel is fun**
