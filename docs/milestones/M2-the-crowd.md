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

Settled by Mitchell when M2 was planned, 2026-12-29:

- **An ordinary soldier has worse habits, not only a lower number.** M1's opponent was "a bit too smart"
  for an ordinary soldier. Turning its skill down barely helps: over 4000 AI duels, skill 0.5 beat skill
  0.0 only 61 times in 100, and slowing skill 0.0 to 0.6 s reactions did not
  widen it. So below skill 0.5 a fighter guards quicks less often and often misses the chance to
  hit a wind-up. Skill 0.5 and up fights as it did. `duel` is now the ordinary soldier; M1's opponent
  is `duel-veteran`. Recruits in the crowd are ordinary.
- **Shove is X on the controller, F on the keyboard.**
- **A shove that lands shows a yellow ring at the target's feet while pinned.** One tried on a fighter
  who cannot be pinned again yet shows a grey puff and does nothing.
- **A gold arrow is over your soldier in every fight.** When you fall with allies standing, the view
  slides to the new body.

Settled by Mitchell during the build, 2026-12-29:

- **The 70-in-100 gate box stays** ("keep the 70-in-100 box").
- **Mashing quick may beat an ordinary soldier.** With the planned habits it wins 367 fights of 400.
  No strength of the two habits both stopped that and kept the veteran winning 70 in 100. M1's rule
  that no single habit wins is not applied to the ordinary soldier; it still holds for `duel-veteran`.
- **At most two recruits attack a feared champion at once, for now.** With everyone piling in, the
  champion never beat twenty. This amends the plan's "fear, not turn-taking" as a stopgap until a
  group-tactics design replaces it.
- **Soldiers stick to their target.** Added to M2 during the build: an AI soldier keeps its enemy until
  that enemy falls or another is clearly closer, and one waiting on a full champion goes for a free one.
  How sticky is one value in the tuning file with a live slider, 0 meaning as before. Switching is
  counted before and after.

Told to Mitchell with those, as defaults:

- Zoom is the mouse wheel and the controller's d-pad up and down.
- Stamina is not changed before the crowd has been played.

Gate amendments, Mitchell, 2026-12-30, after the balance tests failed:

- **One against three is judged by playing.** The AI won 0 of 400 whether it moved or not
  (KI-20261229-g). He chose "Judge by playing".
- **Twelve, not twenty, is the champion's even match.** Champion wins measured: 98 in 100 against six,
  about 50 against twelve, about 1 against twenty (KI-20261229-h). He chose "Accept 12".
- **The shove box stands.** Recruits are to shove more cleverly: those in front open the champion up for
  friends behind. New AI work, added to part 3. He chose "Smarter shoving". On 2026-12-29 he chose
  "Freeze holds" (see below): that AI is not built and moves to the next phase.

Mitchell, 2026-12-29, after a first trial sitting (his words are in `docs/playtests/02-crowd.md`):

- **Health bars: "Only the hurt and you".** He later put health bar rules on hold for a redesign that
  belongs to a later phase.
- **The shove: "Make it hit harder".** Knockback 1.5 m, pin 1 s, a burst and dust.
- **Smarter shoving: "Freeze holds".** The smarter shove AI moves to the next phase. The shove gate box stays unmet.
- **Twelve is recorded, not coded: "Record it only".** The spec writes the champion's worth as about 12; the code
  still computes 16 points.
- **M2 is frozen:** "Yes, freeze it". No new changes after the lag fix. The smarter shoving above is not
  in the playtest build, 7d49695 (the same game as f5b9abd).
- **Performance is measured with one copy of the game and nothing else of ours running.**

## Parts

One stack. Files, tests and numbers are in the plan.

| Part | Plan tasks | When it is done |
|---|---|---|
| 1 An ordinary soldier | 11B | `duel` is beatable; `duel-veteran` is M1's opponent |
| 2 Outnumbered | 12 | 1 v 3 and champion v 20 are playable. **Mitchell can play here** |
| 3 The shove, rules | 12A | Tests only: a shove pins, and helps recruits |
| 4 The shove, played | 12A | X or F shoves, and it can be seen and heard |
| 5 Waking as an ally | 12B | Falling in a crowd puts you in the next soldier, with an arrow over you |
| 6 Five hundred soldiers | 13 | The big battle runs, draws in the right order, zooms and is measured |

Task 14 is Mitchell's playtest and the stop rule. Its sheet is `docs/playtests/02-crowd.md`.

## Measurements

As the builders reported them on 2026-12-29. They were not re-run when written down here.

Target stickiness (`target_stickiness`, metres), voluntary target switches per 1000 soldier-steps,
measured on part 2:

| Fight | Seeds | At 0 | At 1.0 (the default) |
|---|---|---|---|
| champion against twenty | 30 | 15.0 | 1.58 |
| `crowd-500` | 3 | 170 | 7.8 |

At 0 the state hash matches the code before the change. A champion still beat five recruits 399 times
in 400.

Step time on `crowd-500`, Apple M1 Max, `--release`, seed 1, three runs each, part 6 before the
shove was made stronger:

| Conditions | mean | 99th percentile | worst |
|---|---|---|---|
| nothing compiling, no sandbox, load average 26 to 34 after a build, Chrome open | 1.08 to 1.09 ms | 4.08 to 4.16 ms | 4.25 to 5.70 ms |
| a debug sandbox also playing, load average about 8 | 1.80 to 1.82 ms | 6.68 to 6.73 ms | 6.93 to 6.96 ms |

Neither run had nothing else running, so neither ticks the gate box.

The playtest build, Apple M1 Max, `--release`, `crowd-500`, one 45 s run each, no other sandbox, cargo or
rustc, load average 3.1 to 3.4, Chrome and other apps open:

| Run | frame, 99th percentile | frames over 16.7 ms |
|---|---|---|
| default window, vsync, before the sprite fix | 11.57 ms | 0.17% |
| maximized, zoom 2, no vsync, after the sprite fix | 8.25 ms | 0.01% |

The two rows differ in window, zoom and vsync as well as the fix. Simulation step, 99th percentile:
2.5 to 2.7 ms. The lag Mitchell reported was not reproduced.

## Exit gate

- [ ] Against three, Mitchell playing `one-v-three` finds that moving well matters: standing still loses, moving well can win
  - Unticked: judged by Mitchell playing. The AI wins 0 of 400 against three (KI-20261229-g).
- [x] A level 9 champion beats five recruits reliably and is an even match for about twelve (the tests), and the champion's points value is corrected from 16 to match
  - CI: `champion_beats_a_few` (399 of 400) and `champion_is_an_even_match_for_twelve` (210 of 400, range 40 to 60 percent)
    in `crates/sim/tests/balance.rs`, on 7d49695, Actions run 52697023000. Mitchell chose "Record it only": the spec
    now writes the level 9 champion's worth as about 12, but the code still computes 16 points and fights are unchanged.
- [x] M1's opponent beats an ordinary soldier at least 70 times in 100 (the plan's test)
  - CI: `veteran_usually_beats_an_ordinary_soldier` (`crates/sim/tests/balance.rs`).
- [ ] Recruits beat a champion more often with the shove than without it (the plan's test)
  - Unticked: `shoving_helps_recruits` is ignored; recruits win 395 of 400 with the shove, 397 without.
- [x] Falling with allies standing wakes the player as the nearest one, with no input carried over (the plan's tests)
  - CI: `falling_wakes_the_nearest_ally`, `an_ally_who_falls_while_waiting_is_skipped`,
    `falling_alone_still_watches` (`apps/sandbox/src/session.rs`), `held_buttons_do_not_carry_to_the_new_body`
    (`apps/sandbox/src/main.rs`).
- [ ] 500 soldiers: 99% of simulation steps take 8.3 ms or less on an M1 Max, measured in `--release` with nothing else running
  - Unticked: met above (2.5 to 2.7 ms), but other apps were open; Mitchell decides.
- [ ] 500 soldiers draw at a steady 60 frames per second on the same machine
  - Unticked: met above (99th percentile 8.25 ms), but other apps were open; Mitchell decides.
- [x] CI is green on the top part's head
  - 7d49695, PR #24, Actions run 52697023000.
- [ ] Mitchell answered the sheet in `docs/playtests/02-crowd.md`
  - Unticked: only a first trial sitting so far.
- [ ] **Mitchell says both the duel and the crowd are fun.** This is the stop rule: nothing after M2 starts without it
  - Unticked: not asked yet.
