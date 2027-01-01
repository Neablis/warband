# Plan: M7 First command

Milestone: `docs/milestones/M7-first-command.md`. Spec: game design
section 9 (`docs/specs/2026-12-29-warband-game-design.md`), roadmap
order (`docs/specs/2026-12-30-roadmap-order-design.md`). Drafted
2026-12-31 for Mitchell's review; **no building is authorized by this
plan.** Part 0 is this plan plus the milestone file, prose only,
merges last. Decisions in the milestone file are settled with
Mitchell before part 1; the recommendations below are the starting
offer, not settled design.

Mitchell's guardrails for M7 (2026-12-31), restated as plan rules:

- **One aspect polished to good:** the loop around the battles.
  Anything else is drift, named and deferred in the milestone file.
- **Vigilant about previous milestones:** M7 is additive around
  battles. Golden hashes, win matrix and fun alarms do not move; a
  moved number stops the part (regression guard in the milestone
  file).
- **No solutioning future milestones:** terrain (M8), abilities as
  data / relic / cleric / mage (M9), five-troop lines (M10), quick
  battles / career table (M11) get no hooks, stubs or "while we're
  here" groundwork. If a part seems to need one, the part is wrong.

## Recommended decisions (Mitchell settles)

1. **Doubtful order:** in battle 2, the order from above is to hold a
   position past the point of sense (or abandon a flank mate) while a
   named ally squad is cut off. Obey: ally squad is mauled, command
   is pleased, muster budget up. Exceed (go further than ordered,
   rescue and push): ally survives, your losses up, budget neutral,
   report names it. Refuse (fall back / stay with the ally against
   orders): force intact, budget down, battle 3 starts with a colder
   welcome (fewer starting troops or a harder script). Exact numbers
   are content, set in part 5, recorded, not tuned to bands.
2. **Budget:** one currency, tight by construction: starting purse
   covers roughly two of {hire a replacement, outfit the squad,
   upgrade a veteran}, never all three. Soldier seat: purse covers
   one of {better gear, training (level), a consumable-free comfort
   that is pure choice} plus offers that trade pay against risk.
   Prices are data rows, not an economy.
3. **Three battles:** same arc both seats. Battle 1 small and
   winnable, teaches the seat. Battle 2 carries the doubtful order.
   Battle 3 is the bill coming due: composition reads survivors,
   muster choices and the doubtful-order branch. Enemy scripted,
   flat ground, three troop types, a handful of troops a side.
4. **Player death:** soldier seat death ends the arc with a final
   report (whoever dies stays dead includes you; stop rule 2 is
   judged on wanting the next job, and a death that ends the run is
   part of that judgement). Commander troop can be downed but the
   seat continues from above; if Mitchell wants commander death to
   end the arc too, that is his call before part 2.
5. **Persistence:** in-memory run for M7, restart arc from the start
   screen. A save file is a future-milestone concern; adding one now
   solutioneers the career. Revisit only if Mitchell's sittings are
   interrupted by it.
6. **Report voice:** terse facts plus one witness line. Facts are
   generated from the result record; the witness line is chosen from
   a small data table by what happened, never free prose generation.

## Subagent decomposition map

| Part | Owner | Files owned | Interface contracts | Depends on | Worktree / branch | Acceptance | Context |
|---|---|---|---|---|---|---|---|
| 1 | one fresh phase-implementer | `crates/sim/src/first_command.rs`, `crates/sim/src/first_command_tests.rs`, `crates/sim/tests/first_command.rs` | Defines all: `Person`, `Roster`, `BattleResult`, `Report`, `MusterOffer`, `MusterChoice`, `DoubtfulOrder`, `Branch`, `ArcState`, `Seat` | none | wt-a / `sunny/m7-part1-interfaces` | red-first contract tests; scoped sim tests; golden hashes unchanged; baseline recorded in milestone file | ~8 files |
| 2 | one fresh phase-implementer | `crates/sim/src/arc.rs`, `crates/sim/src/arc_tests.rs`, `content/first-command/battle-1.ron`, `content/first-command/battle-2.ron`, `content/first-command/battle-3.ron` | Uses part 1 contracts; arc sequencing and battle setup from roster + result; adds no battle rule | 1; parallel with 3 | wt-a / `sunny/m7-part2-linked-battles` | red-first sequencing tests (dead stay dead, survivors carry); scoped sim tests; hashes unchanged | ~10 files |
| 3 | one fresh phase-implementer | `crates/sim/src/report_facts.rs`, `crates/sim/src/report_facts_tests.rs`, `content/first-command/witness-lines.ron` | Uses `BattleResult`, `Report` from part 1; report facts derived, never invented | 1; parallel with 2 | wt-b / `sunny/m7-part3-report` | red-first fact-fidelity tests (report fields match result record); scoped sim tests; hashes unchanged | ~8 files |
| 4 | one fresh phase-implementer | `crates/sim/src/muster.rs`, `crates/sim/src/muster_tests.rs`, `content/first-command/muster.ron` | Uses `Roster`, `MusterOffer`, `MusterChoice` from part 1; prices are data; budget cannot cover everything, asserted in test | 1; parallel with 5 after 2 | wt-b / `sunny/m7-part4-muster` | red-first budget/choice tests both seats; scoped sim tests; hashes unchanged | ~9 files |
| 5 | one fresh phase-implementer | `crates/sim/src/doubtful.rs`, `crates/sim/src/doubtful_tests.rs`, `content/first-command/doubtful-order.ron` | Uses `DoubtfulOrder`, `Branch`, `ArcState` from part 1; branch consequences are data read by part 2's battle-3 setup | 1, 2; parallel with 4 | wt-a / `sunny/m7-part5-doubtful-order` | red-first three-branch tests (each branch changes battle 3 and report); scoped sim tests; hashes unchanged | ~9 files |
| 6 | one fresh phase-implementer | `apps/sandbox/src/first_command_ui.rs`, `apps/sandbox/src/first_command_tests.rs`, `crates/view/src/loop_screens.rs` | Uses part 1 contracts and parts 2–5 state; view/sandbox hold no rules (invariant 2), screens render state and return choices | 2, 3, 4, 5; parallel with none | wt-b / `sunny/m7-part6-screens` | red-first screen-state tests; scoped view and sandbox tests; picture of report and muster screens in the PR | ~12 files |
| 7 | one fresh phase-implementer | `apps/batch/src/arc_runner.rs`, `apps/batch/src/arc_runner_tests.rs`, `content/fun-baselines.ron` | Uses `ArcState` and scripted choices; measurement only, no rule | 5, 6; parallel with none; timing runs alone | wt-a / `sunny/m7-part7-gate` | red-first arc-runner tests; scoped batch tests; scripted arc completions all branches both seats; golden hashes and matrix regression evidence for every gate box | ~10 files |

- **Interface-first:** part 1 lands every contract before parallel
  parts start, and records the regression baseline (golden steps and
  hashes, win-matrix state, alarm state, company commanded arms, 500
  perf) in the milestone file. A contract change after part 1 is a
  new sequenced part, never two builders editing toward each other.
- **Critical path:** 1, then 2, then 5, then 6, then 7.
- **Integration order:** 1, 2, 3, 4, 5, 6, 7.
- **Shared files (coordinator-sequenced):** `crates/sim/src/lib.rs`,
  `crates/view/src/lib.rs`, `apps/sandbox/src/main.rs`,
  `apps/batch/src/main.rs`, `content/tuning.ron` (expected: no M7
  change at all; a part asking for one stops and explains),
  `docs/milestones/M7-first-command.md`, `docs/STATUS.md`, `TODO.md`.
  No row owns one; the coordinator dispatches one owner to edit one
  at integration time.
- **Coordinator:** interfaces, integration, CI, merge order, gate
  evidence bookkeeping, drift calls against the scope guard. Never
  implementation. Dispatch waves bounded by the two slots: part 1
  alone; then 2 (wt-a) with 3 (wt-b); then 5 (wt-a) with 4 (wt-b);
  then 6 (wt-b); then 7 (wt-a), timing alone.
- **Reviewer:** one fresh `part-reviewer` per part as it lands,
  attacking: scope drift against the not-solving list, any battle-rule
  change hiding in loop code, golden/matrix/alarm movement, view or
  sandbox holding a rule, report facts not traceable to the result
  record, and future-milestone hooks (terrain, abilities, career).
  The riskiest part is 2 (arc state touching battle setup); it gets
  the extra review.
- **Measurement:** one measurement subagent from part 1 onward,
  running the regression guard (golden, matrix subset, alarms,
  company arms) per part that touches `sim`, so a moved number is
  caught while its owner is still the obvious fixer. Full suite and
  full matrix at part 7 and merge only, per tiered verification.

## Parts

### Part 1: interfaces and the regression baseline

Theme: contracts only, plus the baseline the whole milestone is
judged against. `Person` (name, type, level, gear tier, alive,
history the report needs), `Roster`, `BattleResult` (winner,
survivors, losses, witnesses, branch taken), `Report`, `MusterOffer`
/ `MusterChoice`, `DoubtfulOrder` / `Branch`, `ArcState`, `Seat`.
All plain data in `sim`, no Bevy, no battle rule touched. Red first:
contract tests for roster death permanence and result-to-report field
coverage, seen failing. Acceptance: scoped sim tests green, golden
hashes byte-identical, baseline table written into the milestone
file. Playable at the end: nothing new, by design.

### Part 2: three linked battles

Theme: arc sequencing. Battle setup reads roster and previous result;
survivors, levels and gear carry; the dead do not return; battle 3
composition reads the doubtful-order branch (data from part 5,
default branch until it lands). Battle content is new RON under
`content/first-command/`, flat ground, three types, scripted enemy.
No existing scenario or tuning file changes. Red first: a troop
killed in battle 1 is absent from battle 2 setup. Acceptance: scoped
sim tests, hashes unchanged, scripted arc reaches battle 3 setup in
both seats.

### Part 3: the report

Theme: facts, then one witness line. Report generation is a pure
function of `BattleResult` plus the witness table. Red first: report
fields match the result record field for field on a fixture battle,
including a death and a branch. Acceptance: scoped sim tests, hashes
unchanged, sample reports for all three battles in the PR.

### Part 4: the muster

Theme: a budget that bites. Commander offers (hire / outfit /
upgrade) and soldier offers (gear / training / job choice) as data
rows with prices; applying a choice mutates roster and purse only.
Red first: purse cannot cover all three commander options; two
different choices produce different rosters. Acceptance: scoped sim
tests, hashes unchanged, offer table printed in the PR for Mitchell
to judge tightness before screens exist.

### Part 5: the doubtful order

Theme: one decision, three real branches. Order presentation data,
branch capture during battle 2 (obey / exceed / refuse detected from
what the player does, not a menu where avoidable; if detection proves
unreliable in the soldier seat, a plain choice at the moment of the
order is the fallback and Mitchell is told), consequences as data
read by battle 3 setup, muster purse and report. Red first: each
branch changes battle 3 setup and the report, same seeds. Acceptance:
scoped sim tests, hashes unchanged, three-branch table in the PR.

### Part 6: screens and the loop flow

Theme: throwaway-grade legibility. Start screen (seat choice), battle
handoff using existing sandbox battle view, report screen, muster
screen, arc end. Screens render `ArcState` and return choices; every
rule stays in `sim`. No editor or scenario picker in the loop path.
Red first: screen-state transitions for a full arc both seats.
Acceptance: scoped view/sandbox tests, pictures of report and muster
screens in the PR, Mitchell can play the arc end to end.

### Part 7: gate measurement and regression evidence

Theme: prove the gate boxes that are provable without Mitchell, and
prove nothing previous moved. Batch arc runner with scripted choices:
all three doubtful branches, both seats, death permanence, muster
choice separation, loop completion. Regression guard in full: golden
identical, win matrix and alarms identical or explained, company
commanded arms within M6 ranges, 500 perf alone on the named machine.
Acceptance: evidence table in the milestone file, CI green on the
top head, then Mitchell plays both seats (stop rule 2).

## Risks

- **The loop is fine but the battles carry it, or vice versa.** M7
  cannot fully separate loop fun from battle fun; the report/muster
  choices biting in scripted runs, and Mitchell naming what he wants
  more of, are the separation available. If he wants the next battle
  but cannot name a muster choice he cared about, the loop has not
  proven itself and the gate says so.
- **Muster becomes a spreadsheet.** Mitigation: handful of troops,
  three option kinds, prices visible, no optimization surface. If a
  choice needs a calculator, it is cut.
- **Report becomes homework.** Mitigation: short, factual, one
  witness line, skippable in seconds. Length is a review criterion.
- **Doubtful order reads as a quiz with a right answer.** Mitigation:
  every branch gains something real and loses something real; part 5
  table reviewed against that before screens.
- **Scope creep from adjacent polish.** The M6 QoL tail is the
  cautionary tale: fixes that block playing the arc are in; bow
  sprite, troop tuning, UI beauty are named drift and deferred.
  Fix batches follow the fast-feedback guidelines: 2–3 related
  items, parallel where files do not overlap, status every part,
  15-minute quiet interrupt, new feedback queues as the next batch.
- **Breaking previous milestones quietly.** Mitigation is the
  regression guard: baseline first, hashes/matrix/alarms frozen,
  stop-and-explain on movement, reviewer attacking exactly this.
- **Solutioning M8–M11.** No terrain hooks, ability format, career
  economy or quick-resolution stub, even "cheap" ones. Reviewer
  checks the diff against the not-solving list per part.

## Exit

Gate in the milestone file. Stop rule 2: M8 does not start until
Mitchell has played First command both ways and wants the next battle
as a commander and the next job as a soldier. If he does not, the
loop is redesigned before terrain, abilities or lines are built on
top of it.
