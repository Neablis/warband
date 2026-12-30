# M2 — The crowd

**Goal:** the rules that make the duel work are still fun at three against one, at one champion
against twenty, and in a battle of 500.

## Scope

In: Tasks 12 to 14 of the combat sandbox plan (deleted at close; in git history at
`docs/plans/2026-12-29-combat-sandbox-duel-and-crowd.md`). Surrounding, fear of a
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

Mitchell, 2026-12-29, closing the milestone:

- **The shove box leaves the gate: "Move it to next phase".** The box was "Recruits beat a champion more
  often with the shove than without it (the plan's test)". It is not met: `shoving_helps_recruits` is still
  ignored, and recruits win 395 of 400 with the shove, 397 without. It is now a requirement of the
  smarter-shoving idea in `docs/candidates.md`: recruits in front open the champion up for friends behind.
- **The 500-soldier boxes: "Count them".** Both were measured with Chrome and other apps open, not with
  nothing else running.
- **The sheet box: "Count it answered".** Questions 2 and 4 got no answer.

## Parts

One stack. Files, tests and numbers were in the plan.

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

- [x] Against three, Mitchell playing `one-v-three` finds that moving well matters: standing still loses, moving well can win
  - Mitchell, 2026-12-29, asked whether standing still lost and moving well could win: "Yes, moving mattered".
    The AI still wins 0 of 400 against three, moving or not (KI-20261229-g).
- [x] A level 9 champion beats five recruits reliably and is an even match for about twelve (the tests), and the champion's points value is corrected from 16 to match
  - CI: `champion_beats_a_few` (399 of 400) and `champion_is_an_even_match_for_twelve` (210 of 400, range 40 to 60 percent)
    in `crates/sim/tests/balance.rs`, on 7d49695, Actions run 52697023000. Mitchell chose "Record it only": the spec
    now writes the level 9 champion's worth as about 12, but the code still computes 16 points and fights are unchanged.
- [x] M1's opponent beats an ordinary soldier at least 70 times in 100 (the plan's test)
  - CI: `veteran_usually_beats_an_ordinary_soldier` (`crates/sim/tests/balance.rs`).
- [x] Falling with allies standing wakes the player as the nearest one, with no input carried over (the plan's tests)
  - CI: `falling_wakes_the_nearest_ally`, `an_ally_who_falls_while_waiting_is_skipped`,
    `falling_alone_still_watches` (`apps/sandbox/src/session.rs`), `held_buttons_do_not_carry_to_the_new_body`
    (`apps/sandbox/src/main.rs`).
- [x] 500 soldiers: 99% of simulation steps take 8.3 ms or less on an M1 Max, measured in `--release` with nothing else running
  - Simulation step, 99th percentile 2.5 to 2.7 ms (Measurements, above). Chrome and other apps were open.
    Mitchell: "Count them".
- [x] 500 soldiers draw at a steady 60 frames per second on the same machine
  - Frame, 99th percentile 8.25 ms, 0.01% of frames over 16.7 ms, maximized, zoom 2, no vsync (Measurements,
    above). Chrome and other apps were open. Mitchell: "Count them".
- [x] CI is green on the top part's head
  - 7d49695, PR #24, Actions run 52697023000.
- [x] Mitchell answered the sheet in `docs/playtests/02-crowd.md`
  - Two sittings, in the sheet. Questions 2 and 4 got no answer. Mitchell: "Count it answered".
- [x] **Mitchell says both the duel and the crowd are fun.** This is the stop rule: nothing after M2 starts without it
  - Mitchell, 2026-12-29, asked "Are the duel and the crowd both fun?": "Yes, both".

## Retro

Closed 2026-12-29. M2 promised that the duel's rules are still fun outnumbered and at 500 soldiers.
Mitchell says both the duel and the crowd are fun, so stop rule 1 is met; the shove's help to recruits
moved to later work, and the 500-soldier figures were taken with other apps open.

**Playing it taught us**

- The shove "doesnt really seem to do anything, and isnt really fun". It went from a 30-step pin and no knock
  to a 1 s pin and 1.5 m knock. That did not make it help recruits (KI-20261229-j): the gap is in what the AI
  does with it.
- Health bars made 500 soldiers unreadable. Their rules wait for a redesign.
- The champion's even match is about twelve, not twenty. The spec says so; `points(9)` still computes 16.
- Mitchell saw some lag at 500 while builders were compiling. It was not reproduced afterwards.

**Compared with M1:** 50 agents and 22.33M units over two build sessions, against 40 and 13.37M, for six
parts against eight. The two orchestrators took 30% of the units against 27.6%, still over the 15% target.
M1's retro asked for a count of tests that passed with their rule broken: it was not counted.

**What went wrong, and what changes**

Nothing below changed a rule or a hook in this close.

| What went wrong | Cause | What changes, and how we would know |
|---|---|---|
| Builders opened game windows while Mitchell was playing | The briefs and the running playtest were not coordinated | Prose candidate for `docs/guidelines/playtesting.md`: no builder opens a window during a sitting. Not made |
| Builders compiled while Mitchell judged lag, so the first report could not be trusted | Same | Measuring is now "one copy of the game and nothing else of ours running" (above) |
| A cloud session worked the same stack in parallel | No one owner for the stack | No change made. The candidate is one writer per branch, said in the hand-off |
| GitHub's native stack had to be unstacked to merge with a merge commit | Its web merge refuses a merge commit without a rebase | No change made. The build skills should not assume the native stack merges as it is |
| The hook twice rejected `phase-implementer` briefs for missing fields | The briefs were written without all the fields | `implementer-brief-check` caught it. No change |

**To remove:** nothing removed. `orchestrator-context-limit` still notes and the share target is still missed,
as M1's retro warned; whether that note goes is Mitchell's call.

## Spend
<!-- session-metrics:milestone v1 -->

Two sessions did the work. The guard-hook counts are the same in both because the log is shared by the whole
repo, so they are not per session or per milestone.

### The build session


28 agents, 583 API calls, 12.55M units. One call is one assistant `message.id`; units = input + 1.25 × cache write + 0.1 × cache read (output excluded, transcripts understate it).

**By agent type**

| Who | Agents | Calls | Avg context | Peak context | Units | Share |
|---|---|---|---|---|---|---|
| `phase-implementer` | 13 | 296 | 123k | 273k | 5.92M | 47.2% |
| `orchestrator` | 1 | 121 | 240k | 352k | 3.44M | 27.4% |
| `part-reviewer` | 12 | 152 | 78k | 147k | 2.76M | 21.9% |
| `general-purpose` | 1 | 8 | 119k | 131k | 246k | 2.0% |
| `Explore` | 1 | 6 | 97k | 116k | 192k | 1.5% |

**Costliest agents**

| Agent (description) | Type | Calls | Avg context | Peak context | Units |
|---|---|---|---|---|---|
| Fix parts 3-5 and merge up | `phase-implementer` | 65 | 177k | 273k | 1.45M |
| Build M2 part 6 again | `phase-implementer` | 29 | 165k | 212k | 938k |
| Build M2 part 2, outnumbered | `phase-implementer` | 29 | 122k | 161k | 531k |
| Fix M2 part 2 findings | `phase-implementer` | 31 | 106k | 151k | 496k |
| Extra Opus pass on part 2 | `part-reviewer` | 15 | 108k | 147k | 468k |
| Build M2 part 4, shove played | `phase-implementer` | 22 | 127k | 164k | 459k |
| Build M2 part 3, shove rules | `phase-implementer` | 22 | 111k | 143k | 400k |
| Build M2 part 1, ordinary soldier | `phase-implementer` | 25 | 94k | 125k | 379k |
| Build M2 part 5, waking as ally | `phase-implementer` | 14 | 112k | 148k | 319k |
| Fix M2 part 1 findings | `phase-implementer` | 16 | 93k | 125k | 284k |

**Orchestrator turns, by what started them**

| What started the turn | Turns | Units | Share of orchestrator | Idle |
|---|---|---|---|---|
| GitHub / trigger notification | 0 | 0 | 0.0% | 0 of 0 (0 units) |
| Subagent report | 35 | 1.37M | 39.8% | – |
| Subagent finished | 18 | 271k | 7.9% | – |
| Harness | 5 | 0 | 0.0% | – |
| Human | 20 | 1.10M | 32.0% | – |
| Other (unrecognised frame) | 30 | 697k | 20.3% | – |

Unrecognised frames, by opening tag: `<ci-monitor-event>` × 4, `<side-sessions-event>` × 25, `<bash-input>` × 1. Add a row to `TURN_CLASSES`.

**Follow-ups and cache re-writes**

| Measure | Count | Tokens |
|---|---|---|
| `SendMessage` calls by the orchestrator | 8 | – |
| Coordinator messages received mid-life, by 0 subagent(s) | 0 | – |
| Full cache re-writes in subagents | 2 | 316k |
| — directly after a coordinator message | 0 | 0 |

**Guard hooks**

| Hook | deny | note |
|---|---|---|
| `check-test-lane` | 2 | 0 |
| `closed-agent-guard` | 5 | 0 |
| `implementer-brief-check` | 5 | 0 |
| `orchestrator-context-limit` | 0 | 106 |
| `reviewer-report-check` | 4 | 0 |

**Targets**

| Target | Result | Measured |
|---|---|---|
| Orchestrator share of units < 15% | missed | 27.4% |
| No phase-implementer averaging > 250k context | met | worst 177k |
| GitHub wakes per merged part < 5 | met | 0 / 6 = 0.0 |
| Dollars per 1k lines added < 20 | not measurable | needs --cost-usd and --lines-added |
| Coordinator-message re-writes <= 2 | met | 0 |

### The playtest-fix session


22 agents, 509 API calls, 9.84M units. One call is one assistant `message.id`; units = input + 1.25 × cache write + 0.1 × cache read (output excluded, transcripts understate it).

**By agent type**

| Who | Agents | Calls | Avg context | Peak context | Units | Share |
|---|---|---|---|---|---|---|
| `phase-implementer` | 9 | 241 | 102k | 186k | 3.75M | 38.1% |
| `orchestrator` | 1 | 116 | 253k | 336k | 3.31M | 33.7% |
| `part-reviewer` | 8 | 122 | 82k | 140k | 1.95M | 19.8% |
| `general-purpose` | 3 | 25 | 119k | 154k | 778k | 7.9% |
| `web-fetch` | 1 | 5 | 19k | 35k | 49k | 0.5% |

**Costliest agents**

| Agent (description) | Type | Calls | Avg context | Peak context | Units |
|---|---|---|---|---|---|
| Add target stickiness to M2 | `phase-implementer` | 39 | 135k | 175k | 727k |
| Make the shove hit harder | `phase-implementer` | 37 | 139k | 186k | 718k |
| Measure and fix large-battle lag | `phase-implementer` | 38 | 111k | 151k | 595k |
| Fix shove and bar review findings | `phase-implementer` | 36 | 100k | 136k | 518k |
| Fix leftover corpses, add make command | `phase-implementer` | 23 | 73k | 92k | 360k |
| Review target stickiness changes | `part-reviewer` | 20 | 99k | 126k | 344k |
| Review the harder shove | `part-reviewer` | 15 | 105k | 136k | 307k |
| Review lag fix and newest merges | `part-reviewer` | 23 | 77k | 101k | 293k |
| Write M2 playtest records on part 0 | `general-purpose` | 10 | 126k | 142k | 289k |
| Review M2 part 6 | `part-reviewer` | 10 | 95k | 140k | 255k |

**Orchestrator turns, by what started them**

| What started the turn | Turns | Units | Share of orchestrator | Idle |
|---|---|---|---|---|
| GitHub / trigger notification | 0 | 0 | 0.0% | 0 of 0 (0 units) |
| Subagent report | 19 | 1.29M | 39.1% | – |
| Subagent finished | 8 | 129k | 3.9% | – |
| Harness | 2 | 0 | 0.0% | – |
| Human | 19 | 1.87M | 56.4% | – |
| Other (unrecognised frame) | 1 | 20k | 0.6% | – |

Unrecognised frames, by opening tag: `<bash-input>` × 1. Add a row to `TURN_CLASSES`.

**Follow-ups and cache re-writes**

| Measure | Count | Tokens |
|---|---|---|
| `SendMessage` calls by the orchestrator | 6 | – |
| Coordinator messages received mid-life, by 1 subagent(s) | 1 | – |
| Full cache re-writes in subagents | 1 | 85k |
| — directly after a coordinator message | 0 | 0 |

Most messaged: Review lag fix and newest merges (1).

**Guard hooks**

| Hook | deny | note |
|---|---|---|
| `check-test-lane` | 2 | 0 |
| `closed-agent-guard` | 5 | 0 |
| `implementer-brief-check` | 5 | 0 |
| `orchestrator-context-limit` | 0 | 106 |
| `reviewer-report-check` | 4 | 0 |

**Targets**

| Target | Result | Measured |
|---|---|---|
| Orchestrator share of units < 15% | missed | 33.7% |
| No phase-implementer averaging > 250k context | met | worst 139k |
| GitHub wakes per merged part < 5 | met | 0 / 6 = 0.0 |
| Dollars per 1k lines added < 20 | not measurable | needs --cost-usd and --lines-added |
| Coordinator-message re-writes <= 2 | met | 0 |
