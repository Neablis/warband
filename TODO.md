# Roadmap

**The unticked rows, top down, are the order.** The first is the current work and carries the marker.
A row marked PAUSED keeps its place but is skipped. To reorder, move the row. A row is ticked only by
`node scripts/milestone.mjs close`, when its gate passes, not when code merges.

Scope and gates are in each milestone's file. Unscheduled ideas are in `docs/candidates.md`.

## The sandbox: is fighting fun?

- [x] **M0 A window that opens** → `docs/milestones/M0-a-window-that-opens.md`
- [x] **M1 The duel** → `docs/milestones/M1-the-duel.md`
- [x] **M2 The crowd** → `docs/milestones/M2-the-crowd.md`
- [ ] **M3 The instrument** → `docs/milestones/M3-the-instrument.md` ← **current milestone**
- [ ] **M4 The first three troops** → `docs/milestones/M4-first-three-troops.md`

M4 started early on Mitchell's word 2026-12-30, stacked on M3's top; M3 landed
2026-12-30 and this branch now sits on `main`. Tuning is next. Nothing merges
without Mitchell.

M3 is scenarios as data, fast batch, and the fun-evidence profile, chosen by Mitchell
2026-12-29 to run before the first three troops: instruments before the content they judge.
Design: `docs/specs/2026-12-29-fun-score-and-scenarios-design.md`.

- [ ] **M4 The first troops** → `docs/milestones/M4-the-first-troops.md`

**Stop rule 1:** nothing below starts until Mitchell finds both the duel and the crowd fun.

## Later, in this order, not yet scoped

No milestone numbers until each is planned, because playing M1 and M2 will change them.

1. The first group tactics: `docs/specs/2026-12-29-group-tactics-design.md`, section 7. The three troops that
   came before it here are now M4
2. First command: three linked battles, a doubtful order, a report and a small muster after each, played
   as a commander and as a soldier (spec section 9)

   Veterans and recruits at the muster: the group tactics design, section 7

   **Stop rule 2:** nothing below starts until Mitchell has played it both ways and wants to take the
   force into the next battle as a commander, and wants the next job as a soldier.
3. Ability primitives: content files, live reload, and one relic, the cleric and the mage as proof
   Before planning: the same guide
4. The ford: squads, orders, nerve, terrain
   Tactic orders and fear: the group tactics design, section 7
5. The lines: 40 v 40 with all five basic troops, and support roles that are worth playing
6. Balance tools: batch comparisons, role swaps, replays
7. Ultimates: one per class, once every basic class is fun without one
   (`docs/specs/2026-12-29-class-roles-design.md`)
8. One war, both careers: one army, the full loop, to captain or as a soldier to the end
9. The world: factions, towns, distant armies, every start
10. Legends: near-gods, pacts, relics, continuing after death
