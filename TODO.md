# Roadmap

**The unticked rows, top down, are the order.** The first is the current work and carries the marker.
A row marked PAUSED keeps its place but is skipped. To reorder, move the row. A row is ticked only by
`node scripts/milestone.mjs close`, when its gate passes, not when code merges.

Scope and gates are in each milestone's file. Unscheduled ideas are in `docs/candidates.md`.

## The sandbox: is fighting fun?

- [x] **M0 A window that opens** → `docs/milestones/M0-a-window-that-opens.md`
- [x] **M1 The duel** → `docs/milestones/M1-the-duel.md`
- [x] **M2 The crowd** → `docs/milestones/M2-the-crowd.md`
- [x] **M3 The instrument** → `docs/milestones/M3-the-instrument.md`
- [ ] **M4 The first three troops** → `docs/milestones/M4-first-three-troops.md` ← **current milestone**

M4 merged 2026-12-30 on Mitchell's word, accepting the measured numbers;
tuning is deferred. Gate boxes remaining are in the milestone file.

M3 is scenarios as data, fast batch, and the fun-evidence profile, chosen by Mitchell
2026-12-29 to run before the first three troops: instruments before the content they judge.
Design: `docs/specs/2026-12-29-fun-score-and-scenarios-design.md`.

**Stop rule 1 (met):** nothing after M2 starts until Mitchell finds both the duel and the crowd fun.

## Next, in the order approved 2026-12-30

Why this order, what each is for, and the cheap tests between them: `docs/specs/2026-12-30-roadmap-order-design.md`.
A milestone gets its file when it is planned.

- [ ] **M5 Ground rules:** guard and movement, class stats and nerve as data, then one tuning pass.
  → `docs/milestones/M5-ground-rules.md`
  Design: `docs/specs/2026-12-30-guard-and-movement-design.md`

M5 started 2026-12-30 on Mitchell's word ("Can you start on milestone 5
next?"): building is authorized, merging is not. M4's gate boxes above stay
open and Mitchell's; starting M5 does not close M4. The roadmap cheap test
(playing `mixed-40` as one warrior, giving orders) is recorded in the M5
file as a scripted proxy only; Mitchell's sitting is still owed.
- [ ] **M6 The company:** orders as the only language, squads as command groupings (no role
  slots), intent adoption, player verbs, aura as a generic source field (CHA/skill/banner/level),
  individual execution with macro AI stripped, command UI. Cut: veterans-as-command, army
  counterpick, influence maps, terrain, balance tuning.
  → `docs/milestones/M6-the-company.md`, plan `docs/plans/2026-12-30-m6-the-company.md`

M6 closed out and merged 2026-12-31 on Mitchell's word (controls verdict in
`docs/milestones/M6-the-company.md`); gate boxes still open there are carried
into M7 planning. M4's and M5's open gate boxes stay open and Mitchell's.
Next: M7 First command planning.
- [ ] **M7 First command:** three linked battles, a doubtful order, a report and a small muster after each,
  played as a commander and as a soldier (game design, section 9)
  → `docs/milestones/M7-first-command.md`, plan `docs/plans/2026-12-31-m7-first-command.md`

M7 was revised by Mitchell 2026-12-31 to three command levels proven by
chained battles at overwhelming odds (muster/report/persistence dropped),
built, and closed/merged 2026-12-31 on his verdict ("way more fun, and
enjoyable commanding armys now"). Open carried items are in the milestone
file. Next: M8 Terrain planning, subject to stop rule 2 below.

**Stop rule 2:** nothing below starts until Mitchell has played First command both ways and wants to take
the force into the next battle as a commander, and wants the next job as a soldier.

- [ ] **M8 Terrain:** ground that blocks, slows or gives height, and the ford
- [ ] **M9 Abilities as data:** the archer's skills moved over first, then live reload, one relic, the cleric
  and the mage. No new class skills in Rust before this
- [ ] **M10 The lines:** 40 v 40 with all five basic troops, support roles worth playing, role-swap checks
- [ ] **M11 Quick battles and the career table:** unwatched battles settled in moments and still fair

## Later, in this order, not yet scoped

No milestone numbers until each is planned, because playing the ones above will change them.

1. Ultimates: one per class, once every basic class is fun without one
   (`docs/specs/2026-12-29-class-roles-design.md`)
2. One war, both careers: one army, the full loop, to captain or as a soldier to the end
3. The world: factions, towns, distant armies, every start
4. Legends: near-gods, pacts, relics, continuing after death
