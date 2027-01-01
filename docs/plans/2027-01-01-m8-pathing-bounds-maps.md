# M8 pathing, bounds and map size (2027-01-01)

Mitchell's playtest: a shield targeting an archer across the river
slid up and down the bank; troops leave the field; map size should
fit the battle; special locations hand-authored, ordinary fields
generated.

## Pathing

Research verdict: shared integration/flow fields keyed by
destination (Supreme Commander 2 flow-field tiles, Age of Empires
IV portal flow), local steering for bodies, no navmesh (the grid
already says what blocks), HPA* portals only if whole-map fields
measure too dear. The bug: only the squad anchor had a field; the
chase steered straight at the enemy and collision sliding did the
rest.

Shipped: `FlowCache` shared destination fields (anchor, per-squad
advance destination = nearest enemy squad centroid, side centroids,
objective), rebuilt only on destination-tile or routing-revision
change; clearance pricing beside blocking tiles; bilinear gradient
sampling so direction turns smoothly at tile edges; Advance/Charge,
shield front, FallBack, archer approach all route through
`execution::route_toward` with no direct seeking blended in while
blocked; sealed targets hold/retarget instead of bank-sliding
(connected-component check via field reachability); stuck measure
watches Advance/Charge against advance-field route cost.

## Bounds

Terrain rectangle is the field. Movement, knock, dash and
separation clamp inside it; a rout is exempt — leaving is escape.
Flat battles (no terrain) are unchanged.

## Map size

`size: (0, 0)` is dynamic: sized from army total (square-root
growth, 56–176m across) and objective radius at generation.
Explicit sizes are the author's. Archetypes expose `spec_for` and
generate valid at skirmish/company/host sizes (tested).

## Hand-authored specials

`hand: Some((rows: [...]))` in the same `BattlefieldSpec`: legend
characters per terrain kind, deployments west/east, objective the
middle, same validity checks, refused by name never re-rolled.
`SPECIALS` table plus `content/scenarios/terrain-old-bridge-town.ron`.
The full game generates ordinary fields from attributes and keeps
hand work for remembered places; not a ton of hand-coded maps.

## Measurement (2027-01-01, shared VM, release)

Terrain measure, 5 fights/archetype/arm seed 1: validity
1000/1000; commanded blue river_bridge 40%, ford 20%, forest 0%
(0/5, flag raised by the measure), town 60%, mountain 60%,
cavern 20%, walled 20%; naive blue 0% everywhere. Stuck/fight
1.6–6.0 with Advance/Charge now watched (not comparable to the
old MoveTo-only count). Perf 500 on this contended VM: flat mean
34.2ms, river terrain 47.8ms (1.40x) — absolute numbers are the
VM's, the ratio is the reading; earlier M8 measure read 1.30x.
