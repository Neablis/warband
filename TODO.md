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
A milestone gets its file when it is planned. None is approved to build.

- [ ] **M5 Ground rules:** guard and movement, class stats and nerve as data, then one tuning pass.
  Design: `docs/specs/2026-12-30-guard-and-movement-design.md`
- [ ] **M6 The company:** groups with leaders, places in a line, retreat, veterans who call two tactics.
  Before planning: a design session on morale and retreat, and the paper test of First command.
  Start from `docs/specs/2026-12-30-ai-iteration-strategy.md` (not approved) and
  `docs/specs/2026-12-29-group-tactics-design.md`
- [ ] **M7 First command:** three linked battles, a doubtful order, a report and a small muster after each,
  played as a commander and as a soldier (game design, section 9)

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
