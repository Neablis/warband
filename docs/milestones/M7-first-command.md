# M7 — First command (revised 2026-12-31)

**One goal:** all three command levels work well end to end, proven by
chained battles at overwhelming odds. If the chain is survived with
casualties minimized, it shows orders were followed well as an
individual, a squad was led well from inside it, or an army was
commanded well without possessing a soldier. Mitchell's revision
2026-12-31 supersedes the loop/muster framing below where they conflict:
keep the chained-battles outcome, drop muster/report/persistence beyond
the chain.

Solving: (1) individual receives orders — follow and get buffs, ignore
and do great things, or fail and be punished, judged visibly;
(2) squad member commands one squad around objectives; (3) army
commander commands full battle, never a soldier; (4) AI army commander
adapts like a person (flank, losses/nerve, exposed archers, objective,
reserve) speaking only M6 SquadOrder, with a readable decision log;
(5) battle legibility to react: squad health/nerve/compliance/objective
aggregates, health bars still default-off except self; (6) measurement
tools/scenarios: commanded vs naive, adaptation latency, chain
casualties, decision counts.

Not solving: terrain (M8), abilities/relic/cleric/mage (M9), lines
(M10), career/quick battles (M11), muster economy, report engine,
persistence beyond the chain, trust/reputation, balance/tuning changes,
UI polish beyond legibility. Regression frozen: golden hashes, win
matrix, fun alarms, existing scenarios/tuning unchanged; additive
opt-in commander/chain only. Decomposition: sim commander+chain ∥
scenarios/measurement ∥ UI legibility, coordinator integrates, fast
feedback per part, draft stack, no merge without Mitchell.

---

**One goal:** the loop around the battles is worth repeating, in both
seats. Three linked battles, a doubtful order, a report and a small
muster after each, played once as a commander and once as a soldier
(game design section 9, `docs/specs/2026-12-29-warband-game-design.md`;
roadmap `docs/specs/2026-12-30-roadmap-order-design.md`). The command
seat stops being a sandbox mode and becomes a real role: a force you
built, losses that stay lost, and a next battle you want to take that
force into. The soldier seat gets the same loop from inside the ranks:
orders you may doubt, a report that names what you did, and a next job
you want.

Plan: `docs/plans/2026-12-31-m7-first-command.md`, which carries the
subagent decomposition map. This file is part 0: prose, the gate,
merges last.

**Status: plan drafted 2026-12-31 for Mitchell's review. Nothing here
is approved to build yet.** Mitchell's instruction for this milestone
(2026-12-31): clear guidelines for what we are and are not solving,
very vigilant about breaking previous milestones, no solutioning
future milestones, each milestone polishes one aspect of the game to
good before moving to the next. The scope guard and regression guard
below are that instruction made checkable. Decisions listed at the end
are Mitchell's to settle before part 1; building starts on his word,
merging stays his call batch by batch.

## Scope guard: what M7 solves

M7 solves exactly one problem: **does the loop around a battle make
you want the next battle, as a commander and as a soldier?** Every
part, fix and QoL round is judged against that sentence. Work that
does not serve it is named as drift, recorded deferred, and left for
its own milestone, however good it is.

In scope, and only this:

1. **A person who outlives one battle.** Roster entries for the
   handful of troops in the loop: name, type, level, gear tier, alive
   or dead, and the small history the report needs. Built to last:
   later milestones read this. Whoever dies stays dead, in both seats.
2. **A battle's result as something the next battle reads.** Winner,
   survivors, losses, and the few facts the report and muster consume,
   produced from the battle that actually happened, not scripted.
   Built to last for the same reason.
3. **Three linked battles, both seats.** The same three-battle arc
   played as commander (ordering squads with the M6 language, nothing
   new added to it) and as a soldier (possessing one troop, orders
   arriving from above). Enemy orders stay scripted, as in M6.
4. **One doubtful order.** At least one order in the arc that can be
   obeyed, exceeded or refused, with a consequence that lands in the
   next battle and is visible in the report. Scripted from above; it
   is a decision for the player, not a new command layer.
5. **A report after each battle.** What you did, who saw it, what it
   changed. Short, factual, generated from battle facts. Built to be
   thrown away if needed (roadmap): no report engine, no prose system.
6. **A small muster after each report.** Commander: hire, outfit and
   upgrade shields, warriors and archers on a tight budget. Soldier:
   spend on your own gear, choose between offers. Choices must bite:
   the budget cannot buy everything. Built to be thrown away if
   needed: no economy system, no market simulation.
7. **The regression guard below**, run as part of the gate, not as an
   afterthought.

## Scope guard: what M7 does not solve

Out, explicitly, and not to be re-added mid-build without Mitchell
amending this file:

- **Terrain (M8).** No ground that blocks, slows or gives height, no
  ford. Battles happen on M6's flat ground. If a battle design seems
  to need a chokepoint, the design changes, not the scope.
- **Abilities as data (M9).** No skill format, no live reload, no
  relic, no cleric, no mage, no new class skills in Rust. Muster
  "upgrades" are existing levers only: level, gear tier, type. If an
  upgrade wants a new ability, it waits for M9.
- **The lines (M10).** No five-troop line, no support roles, no
  40 v 40 line fight, no role-swap checks. Three troop types, a
  handful of troops, as section 9 says.
- **Quick battles and the career table (M11).** Every battle in M7 is
  fought or watched in full. No unwatched resolution, no career
  earnings/safety/speed balancing. The muster budget is tight enough
  to force a choice; it is not a career economy and is not tuned as
  one.
- **Later stages.** No ultimates, no world, factions, towns, diplomacy
  or generated war, no legends, no continuing after death. The arc is
  three battles and ends.
- **New command machinery.** No veteran-as-commander layer, no army
  counter-picking AI, no influence maps, no new order verbs. M6
  polished ordering squads; M7 uses that language as-is. The doubtful
  order arrives scripted from above; it does not build the layer
  above.
- **Trust and reputation systems.** The report names who saw what and
  the doubtful order has a stated consequence. That is the whole
  mechanism. No trust score, no reputation currency, no promotion
  ladder in M7; if the loop proves itself, those earn their own
  design later.
- **Balance and troop tuning.** Class numbers, tuning rows and
  scenario compositions from previous milestones do not change to make
  M7's battles come out right. M7 battle compositions are new content
  and may be set so the arc is playable; existing content is frozen
  by the regression guard.
- **UI/UX polish beyond loop legibility.** Report and muster screens
  are throwaway-grade: readable, clickable, honest about costs and
  consequences. Anything prettier waits until the loop is proven.
  The bow sprite stays deferred.
- **Closing previous milestones.** M4, M5 and M6 open gate boxes stay
  open and Mitchell's. M7 neither ticks them nor quietly fixes them;
  the regression guard only proves M7 did not make them worse.

## Regression guard: do not break previous milestones

M7 is additive. The battle rules M1–M6 polished are not M7's to
improve. Concretely:

- **Baseline first.** Before any behavior part lands, part 1 records
  the pre-M7 baseline in this file: the eight golden fights
  (`crates/sim/tests/golden.rs`, steps and hash), the win-matrix
  baseline (`content/win-matrix.json`), the fun-alarm state
  (`content/fun-baselines.ron`), the company scenario arms from M6
  close (hold / naive / commanded per scenario), and the 500 perf
  numbers as last measured (mixed-500 p99 over budget,
  KI-20261230-d, recorded honestly, not hidden).
- **Golden hashes do not move.** M7 adds roster, result, report and
  muster around battles; it does not change how a battle steps. Any
  golden step or hash change during M7 is a stop-and-explain event:
  the part halts, the cause is named, and rebaking happens only if
  Mitchell amends this guard. "The new values look fine" is not a
  reason.
- **Matrix and alarms do not move.** No tuning row, class number or
  existing scenario composition changes in M7, so the win matrix and
  fun alarms should read identical at the gate. A moved cell or a new
  alarm crossing is treated as a regression until proven otherwise,
  with the same stop-and-explain rule. New M7 battles are new content
  files; they join the alarm list or are left out with a reason, per
  `docs/guidelines/testing.md`.
- **Company scenarios still separate.** At the gate, the four company
  scenarios re-measure their commanded arms within the recorded M6
  ranges (same seed count), proving the ordering language Mitchell
  approved still does what it did.
- **Tiered verification, as agreed 2026-12-31.** Per part: targeted
  tests for what it touched, plus the win-matrix CI subset if it
  touched `sim`. Full suite, full matrix and alarms at the gate and
  merge only. Fast feedback is part of not breaking things: a part
  that waits on everything verifies nothing in time to matter.
- **Previous gates are read, not edited.** Reviewers check each part
  against the M4/M5/M6 open boxes and the open known issues: a part
  that would worsen one, or silently depend on one being fixed, is
  flagged before it lands.

## Exit gate

Every box is ticked with evidence beside it or stays open. Only
Mitchell amends a gate. Proxy metrics never tick a Mitchell box.
Stop rule 2 lives here: nothing after M7 starts until Mitchell has
played First command both ways and wants the next battle as a
commander and the next job as a soldier.

- [ ] **Mitchell plays the arc as commander and wants the next
      battle:** three linked battles, muster choices he can explain,
      losses that stayed lost, and his words recorded here on whether
      he wants to take the force he built into a fourth battle.
- [ ] **Mitchell plays the arc as soldier and wants the next job:**
      same arc from the ranks, the doubtful order faced from inside,
      report naming what he did, and his words recorded here.
- [ ] **The doubtful order bites both ways:** obey, exceed and refuse
      each produce a different, visible consequence in the next battle
      and report, shown in scripted runs of all three branches, same
      seeds. A branch that changes nothing fails this box.
- [ ] **The muster forces a choice:** in scripted runs, the budget
      cannot cover hire + outfit + upgrade all at once in either seat,
      and at least two different muster choices lead to measurably
      different next-battle forces (composition or levels recorded).
- [ ] **Death is permanent and the report is true:** scripted arc run
      where a named troop dies in battle 1 and is absent from battles
      2–3, the muster and the report's survivor list; report facts
      (winner, losses, who saw the doubtful-order decision) match the
      battle result record field for field.
- [ ] **The loop completes without the sandbox:** a fresh start reaches
      battle 1, report, muster, battle 2, report, muster, battle 3,
      final report in both seats, with no editor, scenario picker or
      debug toggle required. Scripted completion plus Mitchell's
      sittings above.
- [ ] **Regression guard holds:** golden steps and hashes identical to
      the part 1 baseline; win matrix and fun alarms identical or
      every difference explained and accepted by Mitchell; company
      commanded arms within M6 ranges; 500 perf no worse than the
      recorded baseline on the named machine.
- [ ] **No scope creep:** stack diff checked in review against the
      not-solving list: no terrain, abilities format, relic, cleric,
      mage, five-troop line, quick resolution, career table, trust
      system, new order verb, or tuning change.
- [ ] CI green on the top part's head, one full run.

## Decisions for Mitchell before part 1

Planning settles these with Mitchell; builders do not improvise them.
Recommendations are in the plan.

1. The doubtful order: what it asks, and what obey / exceed / refuse
   each cost and gain.
2. Muster budget shape: one currency, starting amount, hire / outfit /
   upgrade prices, soldier offers.
3. The three battles: compositions, sizes, and how much the arc
   escalates; same arc both seats or mirrored.
4. Player death: soldier seat dies in battle 2 — arc ends, wake as an
   ally, or restart the battle? Commander seat: can the commander
   troop die, and what then?
5. Persistence: in-memory run only, or save the arc to a file between
   sittings?
6. Report voice: terse facts only, or one line of character per
   witness?

## Close-out 2026-12-31

Mitchell's verdict, after the UI simplification and orders-menu rounds:
"this has gotten really good, its way more fun, and enjoyable
commanding armys now" — and, once the H shield-wall toggle was fixed,
"we can finish up". M7 closes and merges on that word. The revised
goal above (three command levels end to end, chained battles at
overwhelming odds) is what was built and judged; the original
loop/muster gate boxes below stay as written and unticked where the
revision superseded them — muster, report engine and persistence
beyond the chain were explicitly dropped, not silently claimed.

What landed: AI army commander with readable decision log; chain of
three overwhelming-odds battles (individual / squad member / army
seats, survivors carry, judgement buffs/punishes); armor types and
anchored shield lines so counters and protecting archers work;
formations line/wedge/column with drag-width spacing; bottom squad
cards (health, morale square), orders buttons showing current vs
landing order, clean play view with debug helpers behind O; PC never
routs; end-of-battle rout/cheer and army stats; exact-preserving
batch speedups and battle lock during run-many; scenario win-rate
audit retuning impossible scenarios into contestable ones
(`docs/plans/2026-12-31-scenario-win-rate-audit.md`).

Open, carried honestly into next planning:

- **Cliff counters:** a few bodies flip scenarios 100% to near 0%;
  nerve cascade / local superiority and saturated counters
  (warrior>shield, shield>archer at 10v10) need graded softening so
  rates slope. Clearest foundational tuning target from the audit.
- Archer mirror stalemate (98% draws); deadeye dominates skirmisher.
- Commanded-vs-naive chain numbers and adaptation latency not yet
  measured at gate scale; between-battles chain flow is picker-sequenced,
  no dedicated UI.
- Controller command controls still untested by Mitchell; 500-fighter
  perf still over budget (pre-existing); M4/M5/M6 open boxes unchanged.
- Regression guard as originally written did not hold literally:
  armor, warrior speed and scenario retunes were Mitchell-approved
  mid-milestone scope amendments, so golden hashes/matrix moved with
  reasons recorded in commits and the audit, not silently.

Next: M8 Terrain planning, subject to stop rule 2 — Mitchell's
commanding-armies verdict above is the evidence on the commander
side; soldier-seat next-job wording is his to give.
