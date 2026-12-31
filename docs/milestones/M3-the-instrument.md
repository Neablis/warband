# M3 — The instrument

**Goal:** inventing a scenario and getting a verdict is fast: scenarios as data run
identically in the sandbox ("me playing") and headless hyper-fast N times, and a
fun-evidence profile detects broken minutes (waiting, decoration, caddy, watching role,
random death) before playtest time is spent.

Design: `docs/specs/2026-12-29-fun-score-and-scenarios-design.md`. Background:
`docs/specs/2026-12-29-fun-research-and-pressure-test.md`,
`docs/specs/2026-12-29-core-loop-review.md`,
`docs/specs/2026-12-29-milestone-risk-audit.md`.

## Scope

In: scenarios as RON data with formations and player policy; fast parallel batch with
intervals and early exits; trace capture and policy panel; fun-evidence profile v1
(engagement, agency, openings, fairness subscores); anchor calibration on the M1 duel;
sandbox spawn palette and run-N panel; CI floors and committed baselines.

Out: new classes, nerve, terrain, support roles, balance conclusions about content that
does not exist yet. The profile is evidence about the minute, never a fun oracle:
Mitchell owns the word "fun" (invariant 6), and the profile can block, never approve.

## Decisions

- 2026-12-29: Mitchell chose this as the work after M2: scenarios and fast batch first
  (they were candidates to fold into M2; M2's gate passed the same day), fun-evidence
  profile immediately after, before the first three troops. Instruments before the
  content they judge.
- 2026-12-29: gear power 8 = +1 equivalent level, kit cap +3/+3; role-priced items may
  declare points below 1.0 alone and are judged by substitution in line battles
  (`docs/specs/2026-12-29-equipment-and-pricing.md`).
- 2026-12-30: Mitchell approved the plan's parts ("Approved all the existing tools", "Go ahead and build")
  and added a whole-battle report: how even it was, what each side got for what it put in, and anything odd.
- 2026-12-30: cloud and Mac speeds are never compared. Gate numbers come from the M1 Max.
- 2026-12-30: Mitchell amended the gate: "Drop the ranking". The scorer anchor box is replaced. The duel was
  only a yardstick, and the combined score was fragile.

## Parts


Ten: process tools; faster fights; scenarios as data; fast
batch; trace and stand-in players; the whole-battle report; the four scores; pictures and the editor; run
many; alarms and baselines.

## Exit gate

- [x] A scenario invented in the sandbox palette saves to RON, reloads, and runs headlessly by name with no code change
  - `apps/sandbox/src/editor.rs:547` and `apps/sandbox/src/main.rs:2190` (saved from the editor, reloaded, the same fight); `apps/batch/src/main.rs:1148` (a new file found by name).
  - At close, 2026-12-31: a three-group scenario saved through the editor's `Draft::save` ran `batch --scenario tmp-close-palette --fights 400 --seed 1` with no code change. The file and the throwaway test that saved it were not committed.
- [x] Same file + seed: sandbox fight and headless fight (recorded commands) produce identical `state_hash`; migrated duels match pre-migration hashes
  - `apps/sandbox/src/log.rs:1379` (recorded commands replayed with no window, same `state_hash`); `apps/sandbox/src/main.rs:2439` (a fight played in the sandbox app leaves a log that replays exactly); `apps/sandbox/src/main.rs:1800` (a watched sandbox fight ends in the headless run's hash).
  - `crates/sim/tests/golden.rs:56`: the hashes recorded in `e53be90`, before scenarios moved to files in `d117e84`, still match.
- [x] Parallel batch output bit-identical to `--jobs 1` on the baseline suite
  - At close, on a cloud x86 machine: `batch --format json`, with and without `--fun`, 400 fights from seed 1, was identical at `--jobs 1` and `--jobs 4` for all seven scenarios in `content/fun-baselines.ron` (throughput figure removed before comparing). `--alarms` printed the same at `--jobs 1` and at all cores.
  - The test in CI covers `duel` only: `crates/sim/tests/fight.rs:20`, and `crates/sim/tests/fun.rs:274` for the player kinds.
- [x] Perf measured alone in `--release` on M1 Max: 4,000 duels, 400×10v10, 400×40v40 inside the design targets, or measured numbers recorded and targets amended by Mitchell
  - Mitchell, 2026-12-31, asked whether the three runs on the M1 Max (4,000 duels under 30 s, 400 of 10 v 10 under 60 s, 400 of 40 v 40 under 5 min) were inside targets: "All inside targets". No times were given, so none are recorded.
- [x] `batch --fun` reports the raw measures for each player kind, with ranges and no combined score or ranking; the alarms read those measures
  - At close: `batch --scenario duel --fights 400 --seed 1 --fun` printed each player kind with 95% ranges on its rates and means (the tallies and `longest_lull_seconds` are plain totals), and no score or rank. The alarms read the same measures: `crates/sim/src/alarm.rs`, `Alarm::measure`.
- [x] CI floors live (dead time >40%, agency indistinguishable from zero, unseen-death majority, draws >5%, dominant verb >70%); no baseline scenario crosses a floor without a written reason
  - `.github/workflows/ci.yml:82` runs `batch --alarms content/fun-baselines.ron` in the `sim` job. Lines: `crates/sim/tests/alarm.rs:54-90`. A crossing with no reason fails: `apps/batch/src/main.rs:1344`.
  - At close it exited 0: "no line is crossed without a reason". `crowd-500` and `still-v-three` are left out, each with its reason in the file.
- [x] Run-400 from the sandbox panel completes without freezing the UI and can be cancelled
  - `apps/sandbox/src/main.rs:1757`: the fight goes on during a run started by the panel's action, and Cancel ends it (20,000 seeds).
  - At close, a throwaway test (not committed) ran 400 seeds through the same action to the end: 684 frames during the run, none stalled, the longest 5 ms, not cancelled. This was the app with no window.
- [x] CI is green on the top part's head
  - [CI run on 2322085](https://github.com/Neablis/warband/actions/runs/52826113075), PR #41's head: `changes`, `scripts`, `sim`, `workspace`, `deny` and `ci-ok` all passed.
- [x] **Mitchell says inventing a scenario and getting a verdict feels fast enough that he'll actually do it.** The fun gate for a tool is whether it gets used
  - Mitchell, 2026-12-31, asked "did you invent a scenario in the sandbox editor, save it, run it many times, and is that fast enough that you'll actually use it?": "Yes, I'll use it". And: "All good confirmed, let's finish out m3".

## Retro

Closed 2026-12-31. M3 promised that inventing a scenario and getting a verdict is fast, with alarms for a
broken minute in CI. Mitchell says he'll use it and the Mac runs are inside the targets; the combined score
and its ranking were dropped, and only raw measures with ranges remain.

**Using it taught us**

- No playtest sheet was written and no times were recorded: the record is Mitchell's two answers above.
- The combined score was fragile and the duel only a yardstick, so the ranking went ("Drop the ranking").
- The alarms found that a lone fighter's unseen deaths against many come from outside the guard's one arc.
  The guard and movement design (PR #39) was drawn up while M3 was being built.

**What went wrong, and what changes**

| What went wrong | Cause | What changes, and how we would know |
|---|---|---|
| The build took about 12 hours; in its last session about 55% of helper time was fixing and merging up, 33% reviews, 13% new parts | Every push got its own review | PR #43: one full review per part, another only after a serious finding. M4's Spend should show a lower `part-reviewer` share than 27.7% |
| The fun score was fixed again and again | It missed a gate box only Mitchell could change | PR #43: a part that needs Mitchell is parked with the question written down. Known if M4 has no repeat fix rounds on such a box |
| A helper waited 80 minutes overnight on a permission prompt | The git-history hook asked a person | PR #43: the hook refuses subagents instead. No unattended prompt in M4 |
| `scripts/mutants.mjs` used about 170 agent-minutes and nearly never finished | Each edit rebuilds and retests, and part 6 alone had 480 | Not changed. Candidate: run a sample. Known if it finishes inside a builder's run |
| 62 full cache re-writes in subagents, 6.61M of 19.09M units (M2: 3) | 61 came after more than 5 minutes waiting on a command, 16 of them on `mutants` | Not changed. The mutants sample is the first candidate. M4's Spend counts them |
| Two gate boxes had only part of a test: `--jobs` equality on `duel` alone, and no run of 400 from the panel | The boxes were not turned into tests when the parts were planned | Checked by hand at close. Prose candidate for `plan-a-milestone`: each box names its proof. Not made |
| STATUS said M4 was held while PR #42 said it had started | Two sessions, and only one wrote STATUS | Not changed |

**Compared with M2:** M2 took 50 agents and 22.33M units for six parts. The one M3 session still on this
machine took 25 agents and 19.09M, and it is not the whole build. Its orchestrator took 20.1% of the units
(M2: 27 to 34%), still over the 15% target.

**To remove:** nothing removed. Whether builders keep running `mutants.mjs` on every part is the candidate.

## Spend
<!-- session-metrics:milestone v1 -->

**This is not the whole of M3.** The build ran in several sessions and only one transcript is on this
machine: from 13:09 on 2026-12-30, after the first builds of parts 1 to 8. It includes fixes, parts 9 and 10,
their reviews, and the start of this close. So no per-part or per-line figure is given.

25 agents, 634 API calls, 19.14M units. One call is one assistant `message.id`; units = input + 1.25 × cache write + 0.1 × cache read (output excluded, transcripts understate it).

**By agent type**

| Who | Agents | Calls | Avg context | Peak context | Units | Share |
|---|---|---|---|---|---|---|
| `phase-implementer` | 12 | 286 | 92k | 169k | 9.51M | 49.7% |
| `part-reviewer` | 11 | 206 | 89k | 159k | 5.28M | 27.6% |
| `orchestrator` | 1 | 129 | 235k | 351k | 3.83M | 20.0% |
| `claude` | 1 | 13 | 126k | 171k | 525k | 2.7% |

**Costliest agents**

| Agent (description) | Type | Calls | Avg context | Peak context | Units |
|---|---|---|---|---|---|
| Review part 6 fix | `part-reviewer` | 55 | 109k | 159k | 1.61M |
| Clean up part 6 and 7 findings | `phase-implementer` | 32 | 125k | 169k | 1.58M |
| Build M3 part 9: run many | `phase-implementer` | 29 | 114k | 154k | 1.32M |
| Fix part 7 and part 5 minors | `phase-implementer` | 29 | 104k | 151k | 1.11M |
| Fix M3 part 8 findings | `phase-implementer` | 19 | 95k | 119k | 815k |
| Fix M3 part 7 scores | `phase-implementer` | 20 | 106k | 141k | 799k |
| Review M3 part 9 | `part-reviewer` | 25 | 103k | 130k | 772k |
| Remove combined score from part 7 | `phase-implementer` | 21 | 99k | 128k | 727k |
| Fix M3 part 6 findings | `phase-implementer` | 16 | 83k | 105k | 659k |
| Widen part 10 alarms | `phase-implementer` | 24 | 74k | 99k | 647k |

**Orchestrator turns, by what started them**

| What started the turn | Turns | Units | Share of orchestrator | Idle |
|---|---|---|---|---|
| GitHub / trigger notification | 0 | 0 | 0.0% | 0 of 0 (0 units) |
| Subagent report | 22 | 1.40M | 36.4% | – |
| Subagent finished | 17 | 1.40M | 36.6% | – |
| Side session event | 0 | 0 | 0.0% | – |
| Shell command typed in | 0 | 0 | 0.0% | – |
| Harness | 4 | 0 | 0.0% | – |
| Human | 5 | 1.03M | 26.9% | – |
| Other (unrecognised frame) | 0 | 0 | 0.0% | – |

**Follow-ups and cache re-writes**

| Measure | Count | Tokens |
|---|---|---|
| `SendMessage` calls by the orchestrator | 1 | – |
| Coordinator messages received mid-life, by 0 subagent(s) | 0 | – |
| Full cache re-writes in subagents | 62 | 6.61M |
| — directly after a coordinator message | 0 | 0 |

**Guard hooks**

| Hook | deny | note |
|---|---|---|
| `closed-agent-guard` | 1 | 0 |
| `implementer-brief-check` | 1 | 0 |
| `orchestrator-context-limit` | 0 | 12 |

**Targets**

| Target | Result | Measured |
|---|---|---|
| Orchestrator share of units < 15% | missed | 20.0% |
| No phase-implementer averaging > 250k context | met | worst 125k |
| GitHub wakes per merged part < 5 | not measurable | needs --parts |
| Dollars per 1k lines added < 20 | not measurable | needs --cost-usd and --lines-added |
| Coordinator-message re-writes <= 2 | met | 0 |
