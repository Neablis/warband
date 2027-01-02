# Terrain asymmetry — breaking the mirror habit

Mitchell, 2027-01-02: generated maps are habitually symmetrical.
Rivers should be able to start toward the left or the right, a
bridge (or two bridges) should be able to stand at the top and
the bottom, a river should be able to run parallel with its
crossings, and a biome should be able to change across the field
— a forest going up against a mountain.

## Diagnosis

Symmetry was not a rule; it was centre defaults in `anchors()`:
river and ridge both ruled the middle column with small wander,
the one bridge and the pass sat in the middle band, deployments
mirrored at mid-height, the town and objective sat near the
centre, coast/ledge/canyon used fixed shares, and forest spread
evenly. Every seed painted the same arrangement with different
noise.

## What changes

The seed places features asymmetrically, in one fixed dice order
in `anchors()`; painters interpret the anchors as before.

- **River**: mean column off centre (west or east by seed, bank
  room permitting), drifting across the field as it runs, so it
  enters on one side and leaves on the other.
- **Crossings**: one bridge anywhere along the river, or two —
  one toward the top, one toward the bottom. `RiverSpec.bridges`
  pins the count (0 = the seed decides, 1–3 exact); placement is
  always the seed's. The ford stands clear of every bridge. The
  objective stands on one bridge; the road makes for that one.
- **Parallel river and ridge**: when both are asked for, the
  ridge stands offset beside the river with ground between,
  instead of the river cutting through the ridge's column. The
  pass is placed independently.
- **Deployments** stand at independently rolled heights; the
  town, objective, wall line and gaps, lava channels, coast
  shoreline, ledge shelf and passes, and canyon wall depths are
  all seed-placed rather than fixed shares.
- **Biome transition**: cover gathers toward one flank and thins
  across the field (against a ridge, that flank is the
  mountain's, so forest runs up against it). The new spec input
  `transition_biome` names the neighbouring biome at the field's
  edge: its ground fades in from one flank, and a forest,
  mountain or town neighbour raises that floor. The generate
  panel exposes both new inputs — they are overworld-shaped
  inputs, not sandbox-only knobs.

## Fairness

Asymmetry is not unfairness by itself, and mirrored anchors
never proved fairness either. The guards stay the same:
validity (reachable deployments/objective, real crossings, legal
spawns, no sealed pockets) judges every roll, the 1000-spec
sample must stay valid, terrain measure and attribution read
whether a field is lopsided — and attribution is exactly the
tool that tells "tune the scenario" from "tune the troop" when
one bank turns out stronger. Authored scenario spawns are
checked against the new fields by the terrain scenario tests;
seeds or spawn positions move where the new ground strands them.

Old archetype fields change identity under this: the golden
hashes in `terrain_locales.rs` are re-captured with the reason
recorded, as they were for spawn-footprint clearing.

## Not solving

Race mechanics, lava damage, lighting/weather. (North–south
deployment — armies above and below an east–west river — was
listed here and is solved by river courses below.)

## Measured (2027-01-02)

- Validity: 1000/1000 sampled specs valid (69 re-rolls, max 3 a
  spec); 1000/1000 locale specs valid (98 re-rolls). Re-rolls rose
  from the centred generator, as expected when features move.
- Terrain measure, 5 fights an archetype an arm from seed 1: no
  archetype impossible; snow_pass (blue 5/5) and canyon (blue
  0/5) flagged under-15% at that sample. Canyon attribution at
  40 fights an arm: baseline blue score 62.5%, verdict
  inconclusive — the 0/5 was sample noise.
- River-bridge scenario at seed 7 (west river, north bridge)
  scored blue 95% under attribution, verdict tune-scenario, so
  the shipped scenario reseeded to 15 (crossing just east of
  centre, deploy heights offset): blue 37.5% at 40 fights an
  arm, verdict inconclusive. Generated fields keep the full
  placement range; the authored fight is the contestable one.
- Terrain-mixed-500 reseeded 7 -> 15 (seed 7's river stood on
  the authored companies); the batch perf arm now deploys in
  the generator's zones instead of authored centre lines.

## River courses (2027-01-02, follow-up)

Mitchell, same day: rivers should sometimes run other ways and
leave by other sides — in at the top and bending out the right,
left to right, in at the top and ending in a forest; a lake
ending beside those. `RiverSpec.course` names the course —
`Seed` (the default, never written to a file), `NorthSouth`,
`EastWest`, `Bend`, `ToForest`, `ToLake` — and
`GeneratedBattlefield.river_course` reports the concrete course
a roll ran (`None` with no river or on a hand map). The seed
resolves `Seed` with north–south common (40%) and the other
four sharing the rest; archetype and locale rivers seed-vary,
shipped scenarios pin `NorthSouth` so tuned fights stay tuned.

The river is a path now, not a column: crossings stand at a
share along it, decks squared to the water by its tangent, the
ford clear of every bridge by share and by tiles, the objective
on a chosen crossing. Deployments stand on opposite sides of
the course — west/east, south/north, outside/inside the bend,
west/east of the forest river, south/north of the lake river —
and the terminal grove or lake paints where the water ends.
The ridge runs parallel to the course where one fits (its pass
kept clear of the lake), the long wall runs parallel to an
east–west river with gaps on deployment lines, the town stands
off the bank whichever way the water runs, and the road joins
edge, deployment, crossing, deployment, edge on whichever sides
they stand. Validity judges crossings and road by component
shape, not rows or a named edge. A cavern stream still runs
north–south through the chambers.

Measured: seed courses over 1000 river fields —
north–south 383, east–west 152, bend 153, to-forest 147,
to-lake 165, no re-rolls. Pinned courses beside mountain, town
and walls in rotation, 200 seeds each: all valid, re-rolls
north–south 13, east–west 11, bend 6, to-forest 10, to-lake 40
(max 3 a spec). The 1000-spec sample stays 1000/1000 (74
re-rolls) and the 1000 locale specs 1000/1000 (91 re-rolls).
Golden hashes re-captured: path painting, share-along-course
crossings, the generic road and deployment-row wall gaps moved
every river/ridge/road/wall field; the cavern is unchanged.
Pinned north–south fields keep their old dice rolls but not
their exact tiles, so shipped scenarios re-anchor their
objective and spawns when they pin the course. The terrain
measure (5 fights an archetype an arm, seed 1, courses
seed-chosen) reads river_bridge 40/60 commanded, river_ford
20/80, marsh_crossing 60/40, no archetype impossible; the
course sheet (`terrain_sheet river-courses`) shows east-west,
bend, to-forest, to-lake and north-south with companies
deployed opposite the water and the objective on the crossing.

## Landscape blocks (2027-01-02, follow-up)

Mitchell, same day: a tagged catalogue of reusable hand-built
pieces sampled sparsely and combinably into procedural maps —
rotatable Lego, sometimes a forest is just a forest, sometimes
a walled town also has a wizard tower. The catalogue
(`sim::battlefield::BLOCKS`, 25 pieces) is data: template rows
in the hand-map legend with transparent tiles, entrances and a
marked place, optional height rows, tags, fit zones, biome
affinities and palette swaps, landmark/supporting role, combo
partners, spacing, and a night tag with a note — metadata for
the lighting milestone, no lighting rules. Pieces are original
biome combinations (marsh drowned chapel, ice shrine, obsidian
observatory, cliff monastery, caravanserai) beside the asked
lumberjack camp, walled village gate, castle courtyard and
wizard tower; `BLOCK_SETS` names composed arrivals.

A spec asks by name (`landscape_blocks`) or by tag
(`block_tags`, repeated tags count, a pick may bring a combo
partner); with nothing asked, a locale recipe or a non-plain
biome rolls sparingly and the plain field stays common.
Placement scores ground against the piece's fit zones (primary
first), turns and mirrors it, keeps clear of deployments,
objective, crossings and the road's route, and accepts only
ground where it seals nothing; entrances join the road by path.
An asked piece that finds no ground re-rolls the field and is
refused by name (`block_unplaced`) after the bounded rolls.
`GeneratedBattlefield.placed_blocks` reports name, centre,
rotated size and rotation. The archetype table is built once
at first use now, since a spec carries vectors.

Measured (sim only): locales over 100 seeds each run plain
38–71% of fields, one piece 18–41%, a combo 6–21%; biomes
without a locale build on about a quarter of fields. Validity
samples stay 1000/1000 (archetypes and locales). Golden hashes
re-captured for forest/town/mountain fields, which may now
roll a piece. The catalogue sheet (`terrain_sheet
landscape-blocks`) drops every piece on plain ground, then
plain against walled town against walled town + wizard tower,
the asked combos in their country, one village across six
biomes and the tower at three seeds, and a night-palette
preview of the combo — palette only, no lighting rules. The
sheet caught the quarry sealing its own interior (entrance
facing its rock ring); fixed, with a test that every catalogue
piece drops on plain ground. House sprites already vary by
style (tile, timber-framed, stone, thatch), detail, windows
and chimneys; block palette swaps re-skin pieces per biome.
