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

All CI evidence is run [52630544689](https://github.com/Neablis/warband/actions/runs/52630544689) on `c0ed003`, the head of PR 15. It ran `sim`'s tests and the rest of the workspace.

- [x] A better fighter beats a worse one, and equals split about evenly, in the ranges the plan's tests name
  - `crates/sim/tests/balance.rs:33` (each side 43% to 57% of 4000 fights) and `:47` (skill 0.9 wins at least 75% against 0.3), green in the run
- [x] The best AI never answers a wind-up sooner than 15 steps (250 ms), checked by a test
  - `crates/sim/tests/ai.rs:129` and `:134`; `:242` covers a blow on its own guard
- [x] A level 9 champion's quick attack fells an unguarded recruit, checked by a test
  - `crates/sim/tests/combat.rs:299`
- [x] The same seed gives the same fight, checked by a test
  - `crates/sim/tests/ai.rs:480` (20 whole duels) and `crates/sim/tests/world.rs:455`
- [x] Two level 9 champions last several exchanges, not one blow and not a slog
  - `crates/sim/tests/balance.rs:55`: the median `champions` fight is between 6 and 40 seconds (7.6 measured)
- [x] A bad `tuning.ron` shows a readable error and keeps the old numbers
  - `apps/sandbox/src/session.rs` `bad_tuning_keeps_old_values_and_explains`; errors name the field (`crates/sim/src/tuning.rs:325`); the message is drawn in red on the Controls panel. Nobody has looked at it on screen
- [x] No input is lost or stuck: a quick click still attacks, and guard is released when the window loses focus
  - `crates/view/src/input.rs` `click_between_steps_is_kept` and `losing_focus_releases_everything`
- [x] CI is green on the top part's head
  - the run above, success
- [x] Mitchell answered the sheet in `docs/playtests/01-duel.md`, and the tuned numbers are committed
  - both sittings are recorded there. No number was changed with the sliders, so `content/tuning.ron` stands as committed
- [x] **Mitchell says the duel is fun**
  - 2026-12-29, asked whether it is fun enough to close M1: "Yes, it's fun"

## Retro

Closed 2026-12-29. M1 promised one fight, one against one, that Mitchell wants to play again, where the
player knows why they lost. Mitchell says it is fun, knew why in both sittings, and wants another round.

**Playing it taught us**

- No number moved: `content/tuning.ron` stands as built.
- The `duel` opponent is too good for an ordinary soldier: "a bit too smart", "a bit too quick to
  re-act". It suits an even fight. Carried to M2.
- Heavies read well and can be answered. Blocking felt odd with mouse and keys.
- A controller matters: the second sitting's answer on controls was "No, controller felt much better".
- Stamina did not feel like a limit in the first sitting. In the second, the fight logs show it running
  out under repeated quicks. Guard was never pressed; Mitchell thinks they forgot it.

**Compared with M0:** 40 agents and 13.37M units against 9 and 3.57M, for eight parts against one. The
orchestrator's share fell from 44.5% to 27.6%, still over the 15% target. CI's `workspace` job took
5 min 31 s (7 minutes for the run) with a cache restored from `main`, against 5 min 26 s uncached for
M0's much smaller code.

**What went wrong, and what changes**

| What went wrong | Cause | What changes, and how we would know |
|---|---|---|
| The AI answered a blocked quick after 67 ms, breaking the 250 ms rule | The tests covered wind-ups only; the rule covers everything the AI sees | Fixed in part 3 with a test (`ai.rs:242`). Caught by review. No new rule |
| Tests passed with the rule they named broken, in several parts; the mirrored duel test passed only by its seeds | Seeing a test fail once did not show it pins the rule | Nothing new: review found them by mutating the code. M2's retro counts them again |
| Input reached the fight when it should not, or lost its meaning: before ready, from a panel click, a trigger heavy downgraded | Each new input source met the old ones, and tests drove one at a time | Fixed, each with a test. The gaps left are KI-20261229-b and -e. No new rule |
| "Did a quick turn into a heavy?" could not be answered after the first sitting | Nothing recorded a session | Part 7, the fight log. Not reproduced, and not reported in the second sitting |
| The orchestrator took 27.6% of the cost | 67% of its cost was answering subagents' reports, at 244k average context | No change made. Shorter hand-offs between parts is the candidate for M2 |
| The close found the `log` command's raw error | Its empty case was only handled for an empty folder, not a missing one | KI-20261229-f |

**To remove:** nothing removed. `orchestrator-context-limit` noted 53 times and the share target was
still missed; if M2 is the same, that note is not doing its job.

**Still unproven:** nobody has reported hearing the sounds, or using the sliders, pause or the on-screen
Controls panel. A real cloud session. `session-metrics.mjs` still does not classify `<bash-input>` turns.

## Spend
<!-- session-metrics:milestone v1 -->

40 agents, 651 API calls, 13.37M units. One call is one assistant `message.id`; units = input + 1.25 × cache write + 0.1 × cache read (output excluded, transcripts understate it).

**By agent type**

| Who | Agents | Calls | Avg context | Peak context | Units | Share |
|---|---|---|---|---|---|---|
| `phase-implementer` | 17 | 332 | 106k | 223k | 6.10M | 45.6% |
| `orchestrator` | 1 | 129 | 244k | 366k | 3.69M | 27.6% |
| `part-reviewer` | 21 | 180 | 69k | 140k | 3.30M | 24.7% |
| `general-purpose` | 1 | 10 | 119k | 137k | 277k | 2.1% |

**Costliest agents**

| Agent (description) | Type | Calls | Avg context | Peak context | Units |
|---|---|---|---|---|---|
| Build M1 part 4, playable duel | `phase-implementer` | 37 | 154k | 223k | 819k |
| Build M1 part 8, controller | `phase-implementer` | 21 | 131k | 175k | 467k |
| Build M1 part 2, combat | `phase-implementer` | 19 | 126k | 166k | 422k |
| Build M1 part 5, tools | `phase-implementer` | 20 | 114k | 165k | 417k |
| Fix part 8 review findings | `phase-implementer` | 19 | 120k | 163k | 407k |
| Build M1 part 3, opponent | `phase-implementer` | 22 | 107k | 143k | 393k |
| Fix part 4 review findings | `phase-implementer` | 22 | 100k | 141k | 373k |
| Build M1 part 6, feel | `phase-implementer` | 18 | 107k | 143k | 356k |
| Fix part 6 findings, merge up | `phase-implementer` | 28 | 82k | 104k | 342k |
| Fix part 5 review findings | `phase-implementer` | 21 | 87k | 120k | 314k |

**Orchestrator turns, by what started them**

| What started the turn | Turns | Units | Share of orchestrator | Idle |
|---|---|---|---|---|
| GitHub / trigger notification | 0 | 0 | 0.0% | 0 of 0 (0 units) |
| Subagent report | 55 | 2.47M | 66.9% | – |
| Subagent finished | 11 | 123k | 3.3% | – |
| Harness | 4 | 0 | 0.0% | – |
| Human | 22 | 914k | 24.7% | – |
| Other (unrecognised frame) | 4 | 187k | 5.1% | – |

Unrecognised frames, by opening tag: `<bash-input>` × 4. Add a row to `TURN_CLASSES`.

**Follow-ups and cache re-writes**

| Measure | Count | Tokens |
|---|---|---|
| `SendMessage` calls by the orchestrator | 8 | – |
| Coordinator messages received mid-life, by 0 subagent(s) | 0 | – |
| Full cache re-writes in subagents | 0 | 0 |
| — directly after a coordinator message | 0 | 0 |

**Guard hooks**

| Hook | deny | note |
|---|---|---|
| `check-test-lane` | 2 | 0 |
| `closed-agent-guard` | 2 | 0 |
| `implementer-brief-check` | 2 | 0 |
| `orchestrator-context-limit` | 0 | 53 |
| `reviewer-report-check` | 1 | 0 |

**Targets**

| Target | Result | Measured |
|---|---|---|
| Orchestrator share of units < 15% | missed | 27.6% |
| No phase-implementer averaging > 250k context | met | worst 154k |
| GitHub wakes per merged part < 5 | met | 0 / 8 = 0.0 |
| Dollars per 1k lines added < 20 | not measurable | needs --cost-usd and --lines-added |
| Coordinator-message re-writes <= 2 | met | 0 |

The spend covers the build session and its agents, not the planning session or this close.
