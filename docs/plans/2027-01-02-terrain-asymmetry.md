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

North–south deployment (a river entering from the west edge and
running east with armies above and below it), race mechanics,
lava damage, lighting/weather. The orientation vocabulary here
is placement within the west–east frame every scenario, the AI
commander and the road already assume.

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
