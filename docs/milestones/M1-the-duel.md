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

Settled by Mitchell when M1 was planned, 2026-12-29. In the first plan holding guard and waiting beat
attacking: a rough model gave the defender a free hit after every block, and the heavy lost to both
guards and quicks.

- **A heavy beats a guard.** Two break it, not three. Blocking one rocks the blocker for 24 steps
  (0.4 s), so blocking it earns no free hit. It does 50 health damage, not 35.
- **A heavy takes 42 steps (0.7 s), not 34.** Its tell shows at step 14, so someone who reacts in
  0.25 s has about 0.2 s left to dodge.
- **A clean hit knocks the target out of step for 12 steps (0.2 s)**, whatever they were doing. A hit
  worth under a fifth of the target's maximum does not, so no recruit's blow moves a champion. The
  line was a tenth; a recruit's stronger heavy would have crossed it.
- **You are told why you fell:** one line, such as "Felled by a quick, winding up a heavy". Health,
  guard and stamina bars are always shown under both fighters.
- **The camera is at 4x**, about 20 m across.
- **Mitchell plays after part 4** for about ten minutes. Part 5 is built meanwhile. Part 6 waits for
  what Mitchell says.

Added after the first sitting, 2026-12-29:

- **A log of each fight**, so a session can be replayed and reviewed.
- **Controller support**, ahead of the second sitting. Mitchell plays on an Xbox controller.
  Left stick moves, right stick aims, and with the right stick let go you face the nearest enemy.
  Right bumper is a quick attack and right trigger is a heavy, each its own button. Left bumper guards,
  the bottom face button (A) dodges, the Menu button fights again.

Told to Mitchell with those, with no objection:

- A press up to 10 steps (0.17 s) before a fighter can act is remembered, for players and AI alike.
- Attacking while guard is held attacks, and guard comes back up after. Only a new press of guard feints.
- The AI's 15 steps cover everything it sees, not only wind-ups. For a heavy they start at its tell.
- Turning takes time: half a turn in 0.25 s, for everyone.
- An attack or dodge refused for lack of stamina flashes the stamina bar.

How it should look and move: `docs/specs/assets/2026-12-29-duel-mockup.html`.

## Parts

One stack. Files, tests and numbers are in the plan.

| Part | Plan tasks | When it is done |
|---|---|---|
| 1 Bodies in a world | 2, 3 | Tests only |
| 2 Striking and guarding | 4, 5 | Tests only |
| 3 An opponent, and fights without graphics | 6, 7 | `batch` prints who wins and how long it takes. No single habit beats every other |
| 4 See it and control it | 8 | **First playable duel. Mitchell plays it before part 6 starts** |
| 5 Sandbox tools | 9 | Sliders, pause, step, overlays |
| 6 Hits that feel right | 10 | Flash, pause, shake, sound |
| 7 A log of each fight | 10A | A session can be replayed and read afterwards |
| 8 A controller | 10B | The duel is playable on a gamepad |

Task 11 is Mitchell's playtest, repeated until the last box can be ticked. Its sheet is
`docs/playtests/01-duel.md`.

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
