# M0 — A window that opens

**Goal:** the Rust workspace, its checks and this repo's process all work, while there is almost
nothing in them to go wrong.

## Scope

In: Task 1 of `docs/plans/2026-12-29-combat-sandbox-duel-and-crowd.md`. The four packages (`sim`,
`view`, `sandbox`, `batch`), the level-to-power curve, and a sandbox window that opens. One part.

Out: anything that moves or fights.

## Decisions

- 2026-12-29: Rust and Bevy, versions pinned exactly (ADR-001).
- 2026-12-29: M0 goes through the whole process for one small part, to test the process itself.
- 2026-12-29: Mitchell approved building it as planned: one part, two draft PRs.

## Exit gate

- [x] `cargo run -p sandbox` opens the window on Mitchell's Mac with no errors in the terminal
  Mitchell, 2026-12-29: "Yes, i see a black window, with a dropdown with one option, ready. No errors in
  terminal but one warning". Run on PR 2's code; PR 4 changed no source in `apps/` or `crates/`, only lint
  settings.
- [x] The power curve matches the design: 4x points at level 5, 16x at 9, about 724x at 20 (tests, each seen failing first)
  `points_double_every_two_levels` in `crates/sim/src/power.rs` asserts all three values; it and the two
  other tests were seen failing first (PR 2 body).
- [x] `sim` pulls in no Bevy: the wall script and CI's `cargo tree` step pass, and each was seen failing on a deliberate breach
  Both passed in CI run 52576384398. With Bevy added on purpose the wall script exited 1 and `cargo tree`
  listed it, run on the Mac (PR 2 body).
- [x] CI is green on the part's PR, with the time each job took written here
  Run 52576384398, green on `9bfd21c`; times below.
- [x] The commit hook was seen blocking a real compile error
  An E0308 type error: the commit was refused and HEAD did not move (PR 2 body).
- [x] The builder and the reviewer each finished a real run, and whatever was wrong with their instructions is fixed
  Two builder runs and two reviews of PR 2. Fixes in `.claude/agents/part-reviewer.md` and
  `.claude/skills/build-a-part/SKILL.md` (commit `b9be1ad`).

## Evidence gathered before the close

For the session that ticks the boxes. All of it is for part 1 (PR 2); its head is `9bfd21c`.

- **Window:** Mitchell ran `cargo run -p sandbox` on 2026-12-29: "Yes, i see a black window, with a
  dropdown with one option, ready. No errors in terminal but one warning". The warning is bevy_egui
  turning off bindless textures, which it does not support on Metal.
- **Power curve:** three tests, each seen failing first. The edits and failure texts are in the PR body.
- **No Bevy in `sim`:** with Bevy added on purpose, the wall script failed and `cargo tree` listed it.
  Both were run on the Mac. In CI, the `sim` job passed on `9bfd21c`.
- **CI:** run 52576384398. green on `9bfd21c`. `changes` took 8 s, `scripts` 20 s, `sim` 8 s,
  `workspace` 34 min 5 s (lint 5 min 53 s, tests 27 min 6 s, saving the cache 51 s) and `ci-ok` 5 s.
  That was with no cache. The job's limit is 40 minutes.
- **Commit hook:** blocked a real `git commit` of a type error (E0308), and HEAD did not move.
- **Builder and reviewer:** two builder runs and two reviews finished. The second review had no
  findings. The instruction fixes are on this branch.

## Retro

Closed 2026-12-29. M0 promised that the workspace, its checks and the process work while there is almost
nothing to go wrong. They do: four packages and the power curve are on `main`, Mitchell has seen the
window open, and one part went through build, review, CI and merge.

**Playing it taught us** nothing about the design: nothing moves or fights, and no number changed. There
is no earlier milestone to compare with.

**What went wrong, and what changes**

| What went wrong | Cause | What changes, and how we would know |
|---|---|---|
| The first CI run took 34 of its 40 minutes | Bevy compiled with full optimisation, and its cache was readable by one PR only | PR 4: a `ci` profile, a cache saved on `main`, a 15 minute warning. Uncached it took 5 min 26 s. M1's retro records the cached time |
| The plan named glam 0.34; Bevy 0.20.1 uses 0.33 | The version was not checked against Bevy's | Plan corrected; review caught it before any code used glam. Nothing else changes |
| CI's guards would have passed with no workspace at all | Steps were skipped when `Cargo.toml` was missing, left from before there was one | Guards removed (`9bfd21c`). Caught by review |
| The orchestrator had 44.5% of the cost, target under 15% | One long session carried M0, PR 4 and many short turns with Mitchell; 65% of its cost was answering those turns | No new rule. M1 is planned in a fresh session; its retro compares the share |
| The installer command first given to Mitchell could not work | It needed typed input where none was possible | `scripts/setup.sh` (PR 4). Its installer path has not run on a fresh machine |
| PR 4 could not use `phase-implementer` | Its briefs are refused for any branch that is not a milestone part | Nothing: a general-purpose agent did it. If this recurs, decide whether the hook should allow it |

**To remove:** nothing. `check-test-lane` refused twice and `orchestrator-context-limit` noted nine
times; no rule or hook is known to have fired wrongly twice.

**Still unproven:** CI time with a warm cache, and a real cloud session.

## Spend
<!-- session-metrics:milestone v1 -->

9 agents, 161 API calls, 3.57M units. One call is one assistant `message.id`; units = input + 1.25 × cache write + 0.1 × cache read (output excluded, transcripts understate it).

**By agent type**

| Who | Agents | Calls | Avg context | Peak context | Units | Share |
|---|---|---|---|---|---|---|
| `orchestrator` | 1 | 59 | 223k | 289k | 1.59M | 44.5% |
| `general-purpose` | 2 | 39 | 165k | 212k | 1.07M | 30.0% |
| `part-reviewer` | 4 | 37 | 64k | 109k | 611k | 17.1% |
| `phase-implementer` | 2 | 26 | 60k | 83k | 301k | 8.4% |

**Costliest agents**

| Agent (description) | Type | Calls | Avg context | Peak context | Units |
|---|---|---|---|---|---|
| Build CI, cloud, Rust safeguards PR | `general-purpose` | 26 | 176k | 212k | 702k |
| Fix PR 4 review findings | `general-purpose` | 13 | 141k | 160k | 368k |
| Build M0 part 1 | `phase-implementer` | 20 | 66k | 83k | 227k |
| Review follow-up PR 4 | `part-reviewer` | 8 | 84k | 109k | 192k |
| Review M0 part 1 | `part-reviewer` | 13 | 59k | 81k | 171k |
| Re-review follow-up PR 4 | `part-reviewer` | 10 | 68k | 87k | 168k |
| Re-review M0 part 1 | `part-reviewer` | 6 | 42k | 53k | 80k |
| Fix M0 part 1 findings | `phase-implementer` | 6 | 42k | 50k | 74k |

**Orchestrator turns, by what started them**

| What started the turn | Turns | Units | Share of orchestrator | Idle |
|---|---|---|---|---|
| GitHub / trigger notification | 0 | 0 | 0.0% | 0 of 0 (0 units) |
| Subagent report | 9 | 533k | 33.6% | – |
| Subagent finished | 0 | 0 | 0.0% | – |
| Harness | 2 | 0 | 0.0% | – |
| Human | 13 | 1.04M | 65.4% | – |
| Other (unrecognised frame) | 1 | 16k | 1.0% | – |

Unrecognised frames, by opening tag: `<bash-input>` × 1. Add a row to `TURN_CLASSES`.

**Follow-ups and cache re-writes**

| Measure | Count | Tokens |
|---|---|---|
| `SendMessage` calls by the orchestrator | 0 | – |
| Coordinator messages received mid-life, by 0 subagent(s) | 0 | – |
| Full cache re-writes in subagents | 0 | 0 |
| — directly after a coordinator message | 0 | 0 |

**Guard hooks**

| Hook | deny | note |
|---|---|---|
| `check-test-lane` | 2 | 0 |
| `orchestrator-context-limit` | 0 | 9 |

**Targets**

| Target | Result | Measured |
|---|---|---|
| Orchestrator share of units < 15% | missed | 44.5% |
| No phase-implementer averaging > 250k context | met | worst 66k |
| GitHub wakes per merged part < 5 | met | 0 / 1 = 0.0 |
| Dollars per 1k lines added < 20 | not measurable | needs --cost-usd and --lines-added |
| Coordinator-message re-writes <= 2 | met | 0 |

These figures cover two pieces of work: M0's part, and the CI, cloud and Rust safeguards PR (PR 4),
which was the two `general-purpose` agents and two of the four reviews.
