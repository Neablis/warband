# M8 — Terrain and the generated battlefield (planned 2026-12-31)

**One goal:** where a battle happens matters, and looks like it matters.
A battlefield generated from overworld-style attributes (river with a
bridge, mountain, town, forest) plays differently from flat grass in
ways a commander can read at a glance and plan around — and the troops
and AI cope with it without breaking M1–M7.

Plan: `docs/plans/2026-12-31-m8-terrain.md` (decomposition map there).
**Status: built on PR #69 (draft, `sunny/roadmap-m9-m11`), parts
1–7 plus Mitchell's deforming-ground addition; awaiting his
both-seats playtest and screenshot verdict. Merging stays his
call; no gate box below is ticked by the builder.**

Mitchell's expansion 2026-12-31: not just terrain rules — sprites and
textures to improve looks, movement speed through tiles (mud, grass,
water), and battlefield generation with logic from a future overworld:
attributes in, a good battlefield out.

## Solving

1. **Terrain as sim data.** A tile grid under the battle (tile size a
   tuning number, starting guess 2m). Kinds: grass, mud, shallow
   water, deep water, forest, rock/mountain, road, bridge, town
   ground, building, low wall, high wall, cavern floor, cavern wall.
   Each kind is data: movement multiplier, blocks movement, blocks
   sight, blocks projectiles, cover value, height. No terrain kind
   has private code; new kinds are rows. Obstacles are kinds, not a
   second system: a low wall blocks movement and gives cover but
   does not block projectiles (arrows arc/flat over it, reduced
   effect); a high wall and building block movement, sight and
   projectiles. Inside terrain is a biome, not a mode: cavern floor
   with cavern-wall blocking, chokepoint mouths, no sky/height
   bonus, same movement/cover rules.
2. **Movement through tiles.** Speed multiplier by tile underfoot
   (mud and shallow water slow, road speeds, deep water and buildings
   block). Applies to player and AI identically; formation slots and
   orders keep working, troops route around blocking ground instead
   of piling into it (flow-field or equivalent per order anchor).
3. **Cover and height, simple and legible.** Forest and buildings
   reduce archer effectiveness against troops in/behind them; height
   extends archer range and sight. One number each, in tuning, shown
   in the examine panel. No facing/arc simulation beyond what exists.
4. **Battlefield generation from attributes.** Input is a
   `BattlefieldSpec`: seed, size, biome, and feature attributes —
   river (with bridge and/or ford), mountain ridge, forest density,
   town, road, walls, interior (cavern) — of the shape a future overworld tile will one day
   supply. Output is deterministic from seed+spec. Generation is
   constraint-checked, not just noise: both deployment zones and the
   objective reachable, crossings exist and have sane width, no
   spawn in water/buildings, cover and chokepoints present when the
   attributes ask for them. Roads are cohesive: a road enters at one map edge, winds through
   (smoothed path, not noise), connects crossing/town/objective
   when present, and exits or terminates at a feature; validity
   checks road connectivity edge-to-feature, wall lines have gaps/
   gates (no sealed deployment/objective), buildings do not seal
   streets, cavern mouths connect chambers. Bad rolls are rejected
   and re-rolled inside the generator, with the rejection reasons
   countable.
5. **Looks.** Tile textures per kind with transitions (shoreline,
   road edges, forest floor), props that read at battle zoom (trees,
   houses, bridge, rocks), and a sprite pass so troops stay readable
   against every ground type (team colour, silhouette, shadow).
   Procedural/palette textures first; no external asset pipeline.
   The sprite system must leave room for race variants later (M9)
   without implementing races here.
6. **AI that copes.** Squad movement pathing around blocking terrain;
   AI commander prefers crossings, cover for archers, and not
   charging through deep water/mud when a road exists. Same
   `SquadOrder` language; terrain awareness lives in execution and
   commander choice, not new order verbs.
7. **Deforming ground (Mitchell, 2026-12-31).** The ground changes
   under the fight: a sparse dynamic overlay on the tile grid —
   blood where men are hurt and fall (centre tile full, neighbours
   half/quarter, saturating), churned earth where blows land
   (slows the tile, scaled by strength), and placed bridge decks
   that make deep water passable and can be moved (never lifted
   from under a standing soldier). Overlay kinds are data rows
   (pace factor/override, makes-passable, cover, affects-routing);
   entries are sorted `(tile, kind)`, binary-searched, hashed into
   state only when non-empty. Routing revision bumps only when
   pace/passability actually moves (churned strength buckets,
   deck placed/lifted) — blood never reroutes anyone, and flow
   fields check the revision they were built against. Blood is
   sim state only where terrain stands: a flat battle has no
   terrain, so no blood, and flat fights stay bit-identical.
   Bridge placement is a sim door (`World::place_bridge` /
   `move_bridge` / `remove_bridge`, same rules whoever calls);
   no sandbox verb for it yet — that is a controls decision for
   Mitchell, recorded here rather than invented.
8. **Measurement.** Generated-battlefield validity rate, attacker/
   defender win rates per archetype (river-bridge, ford, forest,
   town, mountain pass, cavern, walled field), crossing times, pathing failure count,
   500-soldier perf with terrain on. A battlefield that is
   unwinnable for one side by construction is a generator bug, same
   standard as the scenario audit: not 50/50, never impossible.

## Not solving

- **The overworld itself (M11).** No map, travel, towns as places,
  factions. M8 only defines the attribute shape the overworld will
  later feed, and proves generation from it. Hand-picked specs in
  the sandbox stand in for overworld tiles.
- **Races (M9/M10/M11).** No elf/dwarf/demon troops, stat
  progression, or race sprites. M8's sprite work only avoids painting
  itself into a corner.
- **Abilities, stats, leveling (M9); gear (M10); career (M11).**
- **Weather, seasons, day/night, destructible terrain, sieges,
  siege engines, naval.** Walls/buildings are static obstacles
  (low/high above), not destructible or garrisonable; town is
  ground+buildings as cover/blocking, not a siege system.
- **Balance retuning of troops.** Terrain multipliers are new tuning;
  existing class numbers and flat-ground scenarios stay frozen
  (regression guard). If mud makes warriors useless, mud's number
  moves, not the warrior's.
- **New order verbs.** "Hold the bridge" is Hold on the bridge with
  existing orders; if that cannot express it, that is evidence for a
  later milestone, recorded, not solved here.
- **Closing M4–M7 open boxes** (cliff counters, archer-mirror draws,
  controller, 500 perf). Terrain must not make them worse; the
  500 perf number is re-measured with terrain, not fixed by stealth.

## Regression guard

- **Flat is the default.** A scenario with no terrain spec is exactly
  today's battle: golden hashes, win matrix and fun alarms must not
  move. Any movement is stop-and-explain, rebake only on Mitchell's
  amendment. This is the M7 guard carried forward unchanged.
- **Existing scenarios untouched.** Terrain scenarios are new content
  (river-bridge, ford, forest ambush, town, pass, cavern, walled
  field), grouped in the
  picker; chain/company scenarios keep their compositions and rates.
- **Determinism.** Same seed+spec = same battlefield, same fight;
  generation uses the sim's dice discipline, no clock, no hash-order
  iteration.
- **Tiered verification.** Targeted tests per part, matrix subset
  when movement numbers change, full suite/matrix at gate only.
  Fast-feedback batch rules apply (2–3 related fixes, status per
  part, 15-minute quiet interrupt).

## Exit gate

- [ ] Mitchell plays at least river-bridge and one other archetype in
  both seats and terrain changes his plan (where he puts shields,
  whether archers cross, when he commits) — his verdict, not a proxy.
- [ ] Generated battlefields: ≥99% of sampled specs pass validity
  (reachable, crossings, legal spawns) after internal re-rolls;
  rejection reasons reported.
- [ ] Archetype win rates measured, none impossible for either side
  under scripted reasonable command; commanded beats naive on at
  least the river archetype (terrain rewards command).
- [ ] Troops visibly slow in mud/water, speed on road, refuse deep
  water; AI squads cross at bridge/ford without player babysitting.
- [ ] Battlefield reads at a glance in screenshots Mitchell approves:
  ground kind, crossings, cover, selected squad still legible.
- [ ] Flat-ground regression guard holds; CI green; no scope creep.

## Decisions for Mitchell before building

1. Tile size and battlefield sizes (starting guess: 2m tiles,
   80×80m standard, 120m for army battles).
2. Height: full heightmap with slopes, or discrete levels
   (low/ground/high) — recommendation: discrete levels, legible and
   cheap.
3. Deep water: hard block for all, or warriors/archers can swim
   slowly and shields cannot — recommendation: hard block first,
   ford/bridge are the decision.
4. Town density and building size; whether troops can enter
   buildings (recommendation: no, buildings are blocking cover).
5. Texture direction: procedural palette tiles vs hand-drawn sprite
   sheet — recommendation: procedural first, judge screenshots,
   hand-draw only what reads badly.
6. Which archetypes ship in M8 (recommendation: river+bridge,
   river+ford, forest, town, mountain pass, cavern, walled field;
   combinations after).
7. Low-wall cover strength and whether troops can vault low walls
   slowly vs must route around gaps (recommendation: vault slow,
   shields slowest; measured, not assumed).

## Builder evidence (PR #69, 2026-12-31)

Parts integrated in order: 1 contracts, 2 movement/flow-field,
3 generation/validity, 4 cover/height/archery, 6 view
textures/props, dynamic overlay (deforming ground), 5 AI
commander terrain, 7 scenarios/measurement. Terrain scenarios
ship grouped in the picker (Terrain, starts open): one per
archetype on its seed-7 field, symmetric companies, HoldGround
on the generated feature, red under its AI commander; plus
terrain-mixed-500. The commander crosses at bridge/ford, moves
archers into cover or onto height, and routes around slow
ground by road when the detour pays; the decision log names
`TerrainCrossing` / `TerrainCover` / `TerrainAvoidSlow` with
the ground in the detail. Blood/churned/deck render as sparse
overlay sprites keyed by (tile, kind): an overlay revision
spawns, despawns or repaints only the tiles that changed. The
examine panel names the ground under the held soldier — kind,
pace, cover and height level.

Measurement (`node scripts/terrain-measure.mjs --fights 20
--seed 1`, release, run alone on the shared 1.5-CPU VM — step
times are this machine's, not a laptop's; orientation
alternates by seed parity, KI-20261231-b):

```
validity: 1000/1000 sampled specs valid, 2 re-rolls (max 1 a spec)
  refused rolls: sealed_deployment x2

archetype      commanded blue/red/draw   naive blue   median  stuck/fight  terrain orders (cross/cover/avoid)
river_bridge    40% /  60% /   0%          0%           63s    3.15       154/70/19
river_ford      50% /  50% /   0%          0%           67s    3.00       173/138/37
forest          25% /  70% /   5%          0%           64s    2.50       0/108/5
town            45% /  50% /   5%          0%           51s    1.95       80/18/0
mountain_pass   40% /  50% /  10%          0%           57s    3.20       188/127/13
cavern          15% /  80% /   5%          0%           54s    2.00       0/0/0
walled_field    45% /  55% /   0%          0%           54s    2.85       80/68/6

perf 500 (600 steps, commanders both sides): flat mean 30.493ms
p50 27.672 p99 56.321 max 62.928; river_bridge terrain mean
39.674ms p50 40.405 p99 77.084 max 95.452 (1.30x flat);
overlay entries at end 34
```

No side under 15% commanded; commanded beats naive 40–50%
to 0% on both river archetypes. Red still leads on forest
and cavern at this sample size — the mirror asymmetry of
KI-20261231-b is averaged, not eliminated, and cavern blue
sits exactly on the 15% line. Stuck counts (2–3.2 a fight)
are crossing queues and cover-slot crowding, reported as
measured.

Screenshots of the seven generated archetypes, whole field
(`terrain_sheet` archetype mode, seed 7) plus an in-game
sandbox `--shot` under lavapipe, in
`~/workspace/warband-m8-screenshots/`: `river_bridge.png`,
`river_ford.png`, `forest.png`, `town.png`,
`mountain_pass.png`, `cavern.png`, `walled_field.png`,
`sandbox-river-bridge.png`. All inspected: ground kind,
crossings and cover read at a glance, companies legible.
Mitchell's approval is the gate, not this note.

Known limits, stated plainly: bridge placement has no sandbox
verb yet (sim door + proof tests only); blood exists only in
terrain battles, by design, so flat golden hashes cannot move;
500-soldier step cost remains the carried open gate, re-measured
with terrain above, not fixed here; stuck-soldier counts in the
measurement are crossing/cover-slot crowding, reported not
hidden. Mitchell's gate boxes — both-seats verdict, screenshot
approval, CI green, merge — stay open.
