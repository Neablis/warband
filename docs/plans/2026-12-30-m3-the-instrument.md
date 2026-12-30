# Plan: M3, the instrument

Milestone: `docs/milestones/M3-the-instrument.md`. Design: `docs/specs/2026-12-29-fun-score-and-scenarios-design.md`.

**Status: approved to build**, Mitchell, 2026-12-30: "Approved all the existing tools", then "Go ahead and
build". Mitchell asked for M3 to be the big tooling milestone, with any other tooling improvements worth making:
"Having strong tooling allows all future milestones to go even quicker".

## What was measured first

On a cloud machine (4 cores, x86 Linux), 2026-12-30, at 2722846. The M1 Max was not measured. These say
where the time goes on that machine. They do not predict the Mac's times.

| What | Result |
|---|---|
| 4,000 `duel` | 3.5 s, one core |
| 400 of 10 v 10, level 1 | about 7.6 s, one core (from 60 fights) |
| 400 of 40 v 40, level 1 | about 59 s, one core (from 12 fights) |
| 400 `champion-v-twenty` | 10.4 s on one core; 2.7 s split over four processes |
| Instructions spent in ordered maps (`BTreeMap`) and memory allocation | 58% in `duel`, 52% in `champion-v-twenty` |
| `view` and `sandbox` tests after a change to `sim` | builds in 3 s, runs in 1 s |
| `sim` tests from nothing | 24 s |
| CI on M2's top part | under 3 minutes, against a 15 minute budget |

From M1's and M2's retros: orchestrators took 27 to 34% of the cost against a 15% target, about 40% of
that reading subagents' reports. Five builder briefs were refused for missing fields in M2. Reviewers
found tests that passed with their rule broken by editing the code by hand.

**So the slow things are fights and process, not builds or CI.**

## Cloud and Mac times are never compared

Mitchell, 2026-12-30: "we will have a hard time performance benchmarking a cloud VM instance from a local
one". They differ in processor and compiler output, and the cloud machine is shared. So:

- **Gate numbers come from the M1 Max only**, one copy running and nothing else of ours.
- **Anywhere else, only before against after counts:** both builds, same machine, same session. Never a
  time or a count from one machine against another.
- **In the cloud, `scripts/perf.mjs` counts instructions**, not seconds, so a busy machine does not move
  it. A count misses memory and thread effects: it finds a slowdown, it does not prove a speed. Valgrind
  has no support for Apple Silicon, so on the Mac the same command times the two builds in turn, several
  times each, and prints the spread.
- Every recorded number names its machine.

## The parts

One stack. Parts 1 and 2 come first because every later part uses them.

| Part | Theme | At the end |
|---|---|---|
| 1 | Process tools | Briefs write themselves; weak tests are found by a command |
| 2 | Faster fights, same fights | Every old fight has the same final state, sooner |
| 3 | Scenarios as data | A hand-written 10 v 10 file plays and batches with no Rust change |
| 4 | Fast batch | All cores, ranges on every rate, early stops |
| 5 | Trace and stand-in players | A fight can be recorded and played by a scripted player |
| 6 | The whole-battle report | How even, what each side got for its points, and anything odd |
| 7 | The four scores | The duel ranks above the slog and the ignored recruit, or we know why not |
| 8 | Pictures and the scenario editor | Build a scenario in the sandbox; one command takes its picture |
| 9 | Run many | Slider change to verdict without leaving the sandbox |
| 10 | Alarms and baselines | CI stops a broken minute |

Riskiest: part 2, which changes how a step runs. It gets the extra review.

### Part 1: process tools (`scripts/`, `.claude/`, docs)

- `scripts/brief.mjs <M> <part> [--fix <findings file>]`: prints a brief from this plan and git, with every
  field `implementer-brief-check` asks for. The hook stays as the check. Test: its output passes the hook.
- `scripts/mutants.mjs <base>`: runs `cargo-mutants` on the lines of `sim` that the branch changes and
  lists the edits no test caught. Builders run it before pushing; reviewers read it. One mutant took
  7 s to build and 11 s to test, and `sim` holds 877, so it is always limited to the diff. A tool to
  install, not a dependency: `setup.sh --check` mentions it, and never fails without it.
- `scripts/hooks/cargo-check-on-commit.mjs`: use `--profile ci`. Today it builds Bevy a second time, in
  the `dev` profile, 2 minutes on a fresh machine. `build-a-part` names the same profile.
- `scripts/hooks/implementer-report-check.mjs`: refuse a report over 3,000 characters.
- `scripts/session-metrics.mjs`: name the turns it now files under "unrecognised".
- Red first: a brief with no plan entry is an error; a 3,001-character report is refused.

### Part 2: faster fights, same fights (`crates/sim/`)

- First commit, before any other: `crates/sim/tests/golden.rs`. Shipped tuning, seed 1, at most 3,600 steps:

| Scenario | Steps | `state_hash` |
|---|---|---|
| `duel` | 325 | `4620c41af62f402a` |
| `duel-veteran` | 793 | `80b13147cf764f06` |
| `duel-master` | 443 | `599601850f773e17` |
| `champions` | 493 | `002d010ea84d8656` |
| `one-v-three` | 256 | `fb1701a31ff8449f` |
| `champion-v-twenty` | 1626 | `ecaec15dedc4dd64` |
| `still-v-three` | 175 | `9ac63c32d025284c` |
| `crowd-500` | 3600 | `57c03dc3d88b0770` |

- These came from x86 Linux. `powf`, `atan2`, `sin` and `cos` come from the system's maths library and may
  differ in the last digit on the M1 Max, which cannot be checked while Mitchell is away. So take them from
  the `libm` crate on every machine (glam has a `libm` feature; one small module in `sim` for the rest) **if
  the hashes above do not change**. If they do, leave the maths alone and report it.
- `state_hash` uses the standard library's `DefaultHasher`, which may change with Rust. The compiler is
  pinned, so record in the test that a compiler change may need new values.
- Then: commands in a `Vec` by fighter, the grid in one sorted list, buffers kept between steps.
  `World::step` and `Driver::step` take the event buffer they fill. Files: `world.rs`, `driver.rs`,
  `bodies.rs`, `combat.rs`, `fight.rs` and their tests.
- Done: every hash above is unchanged, and instructions counted by `valgrind --tool=callgrind` for 40
  duels fall against the base built on the same machine. `scripts/perf.mjs <base>` does that comparison, by
  the rules above. The part also records before and after on the M1 Max.

### Part 3: scenarios as data (`crates/sim/`, `content/scenarios/`, both apps)

- `ScenarioFile` in `crates/sim/src/scenario_file.rs`: `from_ron(&str)`, `to_ron()`, `expand(seed)`. Skill
  ranges are drawn from the seed, so **a scenario is expanded per fight**, not once per batch.
- Shapes: Line, Column, Wedge, Ring, Scatter. Fields for what does not exist yet are errors, "not yet".
- All eight scenarios move to files; `by_name` reads copies compiled in, for tests. Programs read the
  folder, so a new file needs no Rust. A test loads every file in the folder.
- **The fight log must hold the whole scenario.** It holds only the name now, so editing a file would
  break every old log's replay. Old logs still read. Fixes KI-20261229-f on the way.
- Red first: the golden hashes, through files; an unknown field, `terrain: Hill`, overlapping bodies and a
  player slot past the end are each refused by name; an edited file does not change an old log's replay.

### Part 4: fast batch (`fight.rs`, `apps/batch/`)

- `run_many` on scoped threads, results put back in seed order. `--jobs`, `--swap-sides`, `--format json`,
  `--list-scenarios`, `--step-budget`. Every rate has a 95% range.
- A fight with no blow landed for 20 s ends as a draw, with that reason. A file can turn it off.
- `fight::run_many` takes a cancel flag and a progress count: part 9 needs both.
- Red first: 200 duels give equal output with 1 and 4 jobs; 50 wins in 100 prints 40 to 60.

### Part 5: trace and stand-in players (`trace.rs`, `policy.rs`)

- `run` takes an optional observer. A traced and an untraced fight have the same hash.
- The trace holds every fighter, not only the player: part 6 reads all of them.
- Players: Ai(skill), Passive (guards and turns), Absent (the slot is empty), Reckless (only attacks),
  Cautious (blocks first). They give ordinary commands through the possessed slot (invariant 3).
- Red first: same hash with and without an observer; Passive never attacks in 400 duels.

### Part 6: the whole-battle report (`crates/sim/src/battle.rs`, `batch --battle`)

Mitchell, 2026-12-30: "measures the whole battle, not just the main character, how even was the battle, what
was the input vs output, was there any notable anomolies like 1 character dominating?"

It needs no player and gives no verdict on fun. Reported for one fight and over many:

- **How even.** Wins with their range; what the winner has left, as a share of what it brought; how often
  the lead changed hands; and when it was decided, the point after which the winner's lead stayed over 5%.
  The lead is each side's standing points times health.
- **Input and output.** Input is the points a side, group or fighter brings (`power::points`). Output is the
  points of enemy it took down, counting damage as a share of the victim's points. Return is output over
  input. Damage to its own side is counted apart. Skill has no price in points, so the report prints each
  side's mean skill beside its points.
- **Anything odd,** each naming the fighter and a seed to watch:
  - one starting place that does best far more often than chance, over many fights;
  - a fight whose top fighter is beyond the 99th percentile for that scenario;
  - a level that returns well under or over its points;
  - fighters never in contact; one side winning more after `--swap-sides`; draws by running out of time.

A prototype on 2026-12-30, shipped tuning, seeds from 1, set the shape of this:

| Fight | Points | Blue wins | Winner has left | Decided at | Best fighter's return over its side's mean, median and most |
|---|---|---|---|---|---|
| 10 v 10 | 10 v 10 | 173 of 300 | 20% | 35% of the fight | 2.5, 4.1 |
| 10 v 10, one Blue is level 5 | 13 v 10 | 248 of 300 | 31% | 0% | 2.6, 5.0 |
| 40 v 40 | 40 v 40 | 19 of 40 | 9% | 33% | 3.1, 4.9 |
| `champion-v-twelve` | 16 v 12 | 104 of 200 | 25% | 63% | 3.0, 6.0 |
| `crowd-500` | 382 v 382 | 2 of 3 | 1% | 42% | 4.5, 5.2 |

- **"Dominating" cannot be a fixed number.** In an ordinary 10 v 10 someone always does 2.5 times their
  share, and more in a bigger fight. So it is judged against the same scenario's other fights.
- Strong fighters returned less than their points: the level 5 gave 0.64 for each point, the champion 0.74
  against twelve. It fits KI-20261229-h. The report should show it without being told.

Red first: two mirrored sides give equal input; a fighter given ten times the damage is named; a mirror
match names nobody over 400 seeds; output summed over one side equals the damage the other side took.

### Part 7: the four scores (`fun.rs`, `batch --fun`)

- Waiting, what you do matters, openings, and fairness. Raw numbers beside every score. Reported per
  player kind and never averaged together. The other six scores in the design wait until one is needed.
- Anchors: `duel` is the fun one. The bad ones are ten times the health, instant kills, and one recruit in
  a 40 v 40. **If the duel does not rank first, stop and tell Mitchell. Do not adjust until it does.**
- **Superseded 2026-12-30** (Mitchell: "Drop the ranking"): no combined score and no ranking. The raw
  measures, their ranges and the report per player kind stay.

### Part 8: pictures and the scenario editor (`apps/sandbox/`)

- `sandbox --shot <png> --at-step N [--panel <name>]` and `make shot SCENARIO=...`, in the cloud too. It
  replaces the script in `docs/guidelines/cloud.md`. Reviews of anything drawn include its picture.
- The left window gets three tabs: Controls, Editor, Run many. The fight stays in view.
- Editor: groups with count, level, skill range and shape, and which fighter is you. "Play it" uses it
  unsaved. Saving writes `content/scenarios/<name>.ron` and refuses what would not load again.
- A file changed on disk reloads. A bad one shows a red message and the fight goes on.

### Part 9: run many (`apps/sandbox/`)

- Runs on background threads with the sliders as they are, saved or not. Progress and Cancel.
- Below the wins, "The whole battle" shows part 6's numbers and anything odd, each with its seed to play.
- "Play one" loads that seed with you in it: closest, shortest, longest, biggest upset.
- Red first: the frame loop goes on during a run; Cancel returns; the seed played gives the batch's fight
  when the same stand-in plays it.

### Part 10: alarms and baselines (`ci.yml`, `content/fun-baselines.ron`, docs)

- The five alarms in the gate, on 400 paired seeds, in the `sim` job. A range that crosses a line is
  "cannot tell" and does not fail.
- "One action over 70%" counts every action started, guards and dodges too. By damage alone quicks are 80
  to 93% in every scenario measured, so that count would always alarm.
- Known crossings need a written reason in the baseline file. `one-v-three` will need one from the start:
  the AI wins 0 of 400 whether it moves or not (KI-20261229-g).
- **2026-12-30** (Mitchell: "Do both alarm changes"): the alarms read the AI at 0.3, 0.5 and 0.8, not the
  reckless or cautious players; and standing still beating acting fails.

## Looked at and left out

- **Faster builds, faster CI, `cargo-nextest`:** 3 seconds and under 3 minutes. Nothing worth winning.
- **Making 500 soldiers faster to draw:** a game change, already within its target. Part 2 helps the
  simulation half.
- **Health without bars, smarter shoving, the career table:** not tools, or their own design.

## Mockup

![The Editor and Run many tabs, with made-up numbers](assets/m3-panels-mockup.png)

## Answers

Mitchell, 2026-12-30: "Approved all the existing tools" and "Go ahead and build". Read as yes to the parts
and to both tabs. The speed targets stay as they are in the gate until the M1 Max is measured; then Mitchell
sets them. Part 6 was added at Mitchell's request.

Mitchell also asked for the next milestone, the first troops, to be built after this one without waiting. Its
parts stack on this milestone's top. Merges, playtests and the "feels" boxes wait for Mitchell.
