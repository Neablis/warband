# Terrain locales: variety as data, generation as inputs

Mitchell, 2027-01-01: review generated terrain, add variety — beaches,
cliffs, races' places (dwarf cities, elf forests), lots of unique
locales; more hand-coded scenarios, and generation on demand from
inputs useful in the end game (M11 overworld tile supplies them).

## Review findings (what limits variety today)

- 7 archetypes, 5 biomes, 14 kinds. Every generated field is the same
  grammar: vertical river/ridge centre-lines, disc forest, disc town,
  wall lines, cavern chambers. Seeds move features; they never change
  the *kind* of place. Two seeds of `forest` read as one place twice.
- Deployment/objective logic assumes west-vs-east symmetry around a
  central feature. A beach (water on one side) or cliff race (along a
  ledge) is a different *layout*, not a different density.
- Sprites key only on kind + neighbours + variant. A dwarf hall and a
  farmhouse are both `Building`; an elf wood and a copse are both
  `Forest`. Place identity has nowhere to live.
- Hand specials: exactly one (`old_bridge_town`), 30x12, no heights.
- The generate panel exposes raw densities, not places: a player (or
  overworld) asks for "a beach", not forest 0.12 + river bridge.

## Contract (fixed before parts start)

New kinds (identity + tuning row, no private rules — invariant 5):
`Sand`, `Snow`, `Marsh`, `Lava`, `Ruin`, `AncientForest`, `StoneHall`.
Rows: sand 0.85 pace; snow 0.7; marsh 0.45 + 0.2 cover; lava blocks
move (no damage rule — that is a future primitive, not smuggled in);
ruin 0.7 + 0.35 cover passable; ancient forest = forest row values;
stone hall = building row values. Hand legend: `s` sand, `*` snow,
`%` marsh, `L` lava, `r` ruin, `A` ancient forest, `D` stone hall.

New biomes: `Coast` (sand base), `Desert` (sand), `Snowfield` (snow),
`Marshland` (marsh), `Volcanic` (rock). `Biome::ALL` grows; name().

`Locale` on `BattlefieldSpec` (`locale`, default `None`, serde
default so old scenario files load unchanged): the place asked for.
Variants: `Beach`, `CliffRace`, `DwarfCity`, `ElfForest`,
`MarshCrossing`, `SnowPass`, `DesertRuins`, `VolcanicField`,
`HarborTown`, `Canyon`, `DemonVolcanic` (added same day: volcanic
biome, lava channels/pools, rock, ruin/stone-hall fortress objective). A locale is a *recipe row* of generic
generator parameters (layout, base kind, feature kinds/densities,
elevation profile, water placement) interpreted by shared painting
code — no per-locale private code paths beyond the recipe table.
Explicit spec fields still raise floors as biome does today.

Layouts the generator gains (generic, recipe-chosen): `Coast`
(water band on one flank, beach, dunes), `Ledge` (cliff race: high
shelf, rock wall, narrow passes), `Canyon` (rock walls north/south,
floor between), plus today's centre-feature grammar. Deployment and
objective follow the layout; validity judges all alike.

Archetypes grow by one row per locale (names: `beach`, `cliff_race`,
`dwarf_city`, `elf_forest`, `marsh_crossing`, `snow_pass`,
`desert_ruins`, `volcanic_field`, `harbor_town`, `canyon`, `demon_volcanic`), each
shipping a `terrain-<name>` scenario (picker group + label), spec in
file = archetype row at its seed, symmetric 18-a-side companies,
objective = generated feature.

Hand specials grow: `dwarf_gate`, `elf_grove`, `beach_landing`, `demon_gate`
(painted rows, same validity, refused by name), each a scenario file.

Generate panel: a Locale picker above biome; choosing one sets the
spec's locale (biome/densities remain editable floors). Same inputs
the overworld will supply: locale + biome + densities + seed + size.

## Decomposition

| Part | Owner files | Exit goal |
|---|---|---|
| A sim | `crates/sim/src/{terrain.rs,tuning/terrain.rs,battlefield.rs,battlefield/*}`, `content/tuning.ron`, sim tests | kinds+biomes+locale recipes+layouts+archetypes+specials; validity sampled 1000 specs incl. locales at 3 sizes; determinism; old specs byte-identical fields |
| B view | `crates/view/src/{terrain_art.rs,terrain_art/*,ground.rs,draw/terrain.rs}`, `crates/view/examples/terrain_sheet.rs` | every new kind has unique ground+prop art (palms/dunes, snow pines, reeds, lava crust, ruins, ancient silver trees, rune stone halls); contact sheet screenshots per locale |
| C content/apps | `content/scenarios/terrain-*.ron`, `apps/sandbox/src/panel/{generate,scenarios}.rs`, `apps/batch/src/terrain*.rs` | scenario per archetype+special grouped/labelled; locale picker; batch terrain measure covers new archetypes; attribution spot-check + long-perf unchanged |

Parts run in separate worktrees from `origin/main`; B and C code
against the contract names above and integrate after A. Coordinator
integrates, runs full verification, measures, pushes one draft PR.
Merge and the fun verdict are Mitchell's.

## Not solving

Race mechanics/stats (M9–M11), lava/fire damage, dynamic lighting or
weather (noted separately), enterable buildings, troop retuning.
Dwarf/elf here is place identity and layout, not a race system.
