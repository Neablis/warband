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
file. Next: M8 Terrain (built on PR #69, draft; playtest gate open). Stop rule 2 passed 2026-12-31 (below).

**Stop rule 2 (passed 2026-12-31):** Mitchell played First command, called commanding armies
"way more fun", and said keep going. The force is worth taking into the next battle; milestones
below may start in order. (Original rule: nothing below starts until he wants the next battle as
commander and the next job as soldier.)

Roadmap revised by Mitchell 2026-12-31: M9 deepens stats and leveling, a new gear milestone
lands before the mage and cleric arrive, and career becomes the overworld. The lines and quick
battles renumber after career. Each milestone still polishes one aspect to good before the next;
nothing below is approved to build until it is planned.

- [ ] **M8 Terrain and the generated battlefield:** terrain tiles that slow/block/give cover and
  height (mud, grass, water, forest, road), sprites/textures so ground reads at a glance, and
  battlefield generation from overworld-style attributes (river with bridge/ford, mountain,
  town, forest) with validity checks. The overworld itself is M11; M8 defines the attribute
  shape it will feed. Built 2026-12-31 on PR #69 (draft): parts 1–7 plus
  deforming ground (blood, churned earth, movable bridge decks as a sparse
  overlay); awaiting Mitchell's both-seats playtest, screenshot verdict
  and merge call — gate boxes open in the milestone file
  → `docs/milestones/M8-terrain.md`, plan `docs/plans/2026-12-31-m8-terrain.md`
- [ ] **M9 Abilities, stats and leveling:** abilities as data (the archer's skills moved over
  first, then live reload, one relic; no new class skills in Rust before this), plus a deeper
  stat system and leveling: how troops earn XP and level up, hired troops given an archetype
  that auto-levels them, or manual level-up choices for troops the player wants to shape.
  The mage and cleric do not arrive here; they wait until after gear (M10) so their kit is
  built on the gear system, not retrofitted to it
- [ ] **M10 Gear:** the gear system end to end: gear as data, equipping troops, and auto-upgrading
  a troop's gear from a pool (after-battle loot, or an inventory shaped by the troop's
  archetype), with manual equipping for troops the player wants to shape; race gear fit/preferences ride on the
  same system. Deep dive before
  mages and clerics so every class, including the support classes, equips the same way
- [ ] **M11 Career and the overworld:** traveling the world, hiring troops (race hiring pools by region), and setting troops
  into squads; overworld tiles supply the battlefield attributes M8 generation consumes; the loop around battles (hire, equip, level, travel, fight) worth repeating
- [ ] **M12 The lines:** 40 v 40 with all five basic troops (mage and cleric arrive here, on
  M9 abilities/leveling and M10 gear), support roles worth playing, role-swap checks
- [ ] **M13 Quick battles and the career table:** unwatched battles settled in moments and still fair

## Later, in this order, not yet scoped

No milestone numbers until each is planned, because playing the ones above will change them.

Not yet placed in the order below (Mitchell, 2027-01-01; note only, do not implement):
**Dynamic lighting, time of day and weather.** Battles at dawn, dusk and night; weather over the
field; fire arrows and spells lighting the ground around them; light from houses and lanterns;
houses burning on the battlefield. Earliest sensible home is after the pieces it lights exist:
spells arrive with the mage in M12, and time of day needs M11's overworld clock to mean anything,
so this is not M8 scope (M8 excludes weather and day/night) and gets its number when planned.
Open questions for that planning: visual only, or rules too (night and fog cutting sight range,
rain making mud and dousing fire, wind pushing arrows, fire spreading between houses)? Anything
that changes who wins is `sim` state and must stay deterministic; light itself is `view`. Burning
houses touch destructible terrain, also excluded from M8. Cost it at 500 troops before committing,
the way canopy transparency was costed: many small lights and weather particles are exactly the
kind of per-frame cost that only shows up in a big battle.

1. Ultimates (after M13): one per class, once every basic class is fun without one
   (`docs/specs/2026-12-29-class-roles-design.md`)
2. One war, both careers: one army, the full loop, to captain or as a soldier to the end
3. The world: factions, towns, distant armies, every start
4. Legends: near-gods, pacts, relics, continuing after death
