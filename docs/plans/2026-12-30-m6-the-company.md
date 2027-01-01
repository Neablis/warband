# Plan: M6 The company

Milestone: `docs/milestones/M6-the-company.md`. Specs:
`docs/specs/2026-12-30-m6-repressure-test.md` (approved revised design,
final plan plainly), `docs/specs/2026-12-30-m6-pressure-test.md`,
`docs/specs/2026-12-30-m6-squad-ai-research.md`. Mitchell approved the
revised plan 2026-12-30, including aura as a generic source field
(CHA/skill/banner/level), intent adoption, orders as the only language,
squads as command groupings with no role slots, player verbs, command UI,
and the cuts: veterans-as-command, army counterpick, influence maps,
terrain, balance tuning. This plan is part 0, on PR #57
(`sunny/m6-pressure-test`), prose and process only, merges last. Building
is authorized part by part from this map; merging is Mitchell's.

How to read this plan: the map is the dispatch contract. A part is ready
only when a fresh subagent can build it from its row, the contracts part 1
lands, and its `### Part K:` section, without asking the coordinator what
to touch. If it cannot, resplit here, not mid-build
(`docs/guidelines/building-a-milestone.md`).

## Subagent decomposition map

| Part | Owner | Files owned | Interface contracts | Depends on | Worktree / branch | Acceptance | Context |
|---|---|---|---|---|---|---|---|
| 1 | one fresh phase-implementer | `crates/sim/src/company.rs`, `crates/sim/src/company_tests.rs`, `crates/sim/tests/company.rs` | Defines all: `SquadId`, `Anchor`, `TargetPolicy`, `SquadOrder`, `Squad`, `AdoptionEvent`, `Verb`, `AuraSource`, `AuraChannels`, `AuraField`, `CompanySnapshot`, `Ablations` | none | wt-a / `sunny/m6-part1-interfaces` | red-first contract tests; scoped sim tests; golden hashes unchanged | ~8 files |
| 2 | one fresh phase-implementer | `crates/sim/src/world.rs`, `crates/sim/src/command.rs`, `crates/sim/src/troops.rs`, `crates/sim/tests/world.rs`, `crates/sim/tests/troops.rs` | Uses part 1 contracts; adds no new public type without a sequenced contract part | 1; parallel with 3, then 4 and 6 | wt-a / `sunny/m6-part2-orders-adoption` | red-first order and adoption tests; scoped sim tests; hash change recorded with reason | ~12 files |
| 3 | one fresh phase-implementer | `crates/sim/src/combat.rs`, `crates/sim/src/bodies.rs`, `crates/sim/src/breath.rs`, `crates/sim/src/arrows.rs`, `crates/sim/tests/combat.rs` | Uses `Verb` and `Command` shape from part 1; verbs are commands, same for AI and player | 1; parallel with 2 | wt-b / `sunny/m6-part3-player-verbs` | red-first verb tests with exact costs; scoped sim tests; matrix row recorded, not tuned | ~12 files |
| 4 | one fresh phase-implementer | `crates/sim/src/aura.rs`, `crates/sim/src/aura_tests.rs`, `crates/sim/src/stats.rs`, `crates/sim/src/line.rs`, `crates/sim/tests/stats.rs` | Uses `AuraSource`, `AuraChannels`, `AuraField` from part 1; source recipes are data rows | 1; parallel with 6 after 2 and 3 land | wt-b / `sunny/m6-part4-aura-sources` | red-first field, stacking and source-swap tests; scoped sim tests; hash change recorded | ~12 files |
| 5 | one fresh phase-implementer | `crates/sim/src/ai.rs`, `crates/sim/src/execution.rs`, `crates/sim/src/policy.rs`, `crates/sim/tests/ai.rs`, `crates/sim/tests/policy.rs` | Uses orders, adoption, verbs and `AuraField`; adds no contract; macro purpose-choosing comes out | 2, 3, 4; parallel with none | wt-a / `sunny/m6-part5-execution` | red-first execution tests; scoped sim tests; naive-baseline matrix rows; hashes recorded | ~15 files |
| 6 | one fresh phase-implementer | `crates/view/src/overlay.rs`, `crates/view/src/input/gather.rs`, `crates/view/src/input_tests.rs`, `apps/sandbox/src/controls.rs`, `apps/sandbox/src/session.rs`, `apps/sandbox/src/main_tests.rs`, `content/scenarios/company-mixed.ron`, `content/scenarios/company-shield-archer.ron`, `content/scenarios/company-archers-hold.ron` | Uses `CompanySnapshot`, `SquadOrder`, `Verb` from part 1 and squad state from part 2; view holds no rules | 1, 2; parallel with 4 | wt-a / `sunny/m6-part6-command-ui` | red-first input and preset tests; scoped view and sandbox tests; picture of overlay and presets in the PR | ~14 files |
| 7 | one fresh phase-implementer | `crates/sim/src/fun.rs`, `crates/sim/src/fun_agency.rs`, `crates/sim/src/fun_raw.rs`, `crates/sim/src/trace.rs`, `crates/sim/tests/fun.rs`, `crates/sim/tests/trace.rs`, `apps/batch/src/format_text.rs`, `apps/batch/src/format_json.rs`, `content/fun-baselines.ron`, `content/scenarios/company-naive-baseline.ron` | Uses `Ablations` and adoption and aura events; adds metrics only, no rule | 5, 6; parallel with none; timing runs alone | wt-b / `sunny/m6-part7-ablations-gate` | red-first metric and ablation tests; scoped sim and batch tests; perf and fun evidence for every gate box | ~14 files |

- **Interface-first:** part 1 (the 0.5 role) lands every contract below
  before parallel parts start; parts 2, 3 and 4 branch from it, part 6
  from part 2. A contract change after part 1 is a new sequenced part,
  never two builders editing toward each other.
- **Critical path:** 1, then 2, then 5, then 7 (1, 4, 5, 7 is equally
  long; 2 and 4 are both on it in practice).
- **Integration order:** 1, 2, 3, 4, 6, 5, 7.
- **Shared files (coordinator-sequenced):** `crates/sim/src/lib.rs`,
  `crates/view/src/lib.rs`, `content/tuning.ron`,
  `docs/milestones/M6-the-company.md`, `docs/STATUS.md`, `TODO.md`,
  `scripts/code-size.mjs`. No row owns one; the coordinator dispatches one
  owner to edit one at integration time (part 1 needs the `company`
  module line in `crates/sim/src/lib.rs`; parts 3, 4 and 7 need tuning
  rows; part 5 needs the `execution` module line and the `ai.rs`
  grandfather count lowered as it shrinks). A builder who needs one
  reports it instead of editing it.
- **Coordinator:** interfaces, integration, CI, tuning-row sequencing,
  merge order, gate evidence bookkeeping. Never implementation. Dispatch
  waves bounded by the two slots: part 1 alone; then 2 (wt-a) with 3
  (wt-b); then 6 (wt-a) with 4 (wt-b); then 5 (wt-a); then 7 (wt-b),
  timing alone with nothing else compiling.
- **Reviewer:** one fresh `part-reviewer` per part as it lands, attacking
  iteration order and dice draws, the sim wall, view holding no rules,
  adoption semantics (fact versus order), private veteran or class code
  hiding in aura or verbs, and whether each golden hash change is
  justified by the rule that changed. The riskiest part is 5 (macro AI
  removal inside the grandfathered `ai.rs`); it gets the extra review.
- **Measurement:** one measurement subagent from part 1 onward, running
  matrix and fun measures in parallel as parts land (never timing beside
  a compile), so a broken number is caught while its owner is still the
  obvious fixer. Part 7 produces the gate numbers; measurement does not
  wait for part 7 to start.

## Contracts part 1 fixes

Named here so builders compile against a contract, not each other's
half-finished code. Part 1 writes them in `crates/sim/src/company.rs`
with contract tests; shapes may gain fields only by a sequenced contract
part.

- `SquadId(u16)`: stable within a fight, assigned in spawn order.
- `Anchor { pos: Vec2, facing: Vec2, width: f32 }`: where a squad stands,
  which way it faces, how wide. Placement is the commander's composition
  decision; there are no role slots to fill.
- `TargetPolicy`: `Nearest`, `Focus(FighterId)`, `Weakest`, `RangedFirst`.
  A default the individual may break at a positional price, never a cage.
- `SquadOrder`: `MoveTo(Anchor)`, `HoldRank`, `Advance`, `FallBack`,
  `Charge` (charge/chase), `FireAtWill`, `HoldFire`, `ShieldWall(bool)`.
  The only command language: player, squad AI and army AI all speak it.
  The old per-type `Order` in `troops.rs` is migrated by part 2, not kept
  as a second language.
- `Squad { id, side, members, anchor, order, target_policy,
  issued_tick, commitment_until }`: a command grouping and nothing else.
  No leader field that commands; a veteran in the squad is an aura source,
  not a rung.
- `AdoptionEvent { tick, squad, kind }` with kinds `OrderAdopted` (a
  captain's order taken wholesale) and `FactAdopted { who, target }` (a
  soldier's chosen target accounted for, not copied). Events are how the
  overlay and the metrics see adoption; adoption itself is a rule in
  part 2, not a display trick.
- `Verb`: `DashStrike { dir: Vec2 }`, `BracePulse`, `LaneShove { dir:
  Vec2 }`, `PersonalShot { target: Option<FighterId>, arcing: bool }`.
  Verbs ride on `Command` beside movement and attack, so AI troops use
  the same verbs the player does (invariant 3). Archer aim keeps the
  existing `aim` offset field.
- `AuraChannels { latency, correction, discipline, nerve, recovery }`:
  the execution-quality channels, each a plain multiplier or rate the
  execution layer reads. Recovery is capped in data at +5% and never
  touches damage or health.
- `AuraSource { id, emitter, radius, falloff, channels, stacking_group,
  end }` where `emitter` is `Troop(FighterId)`, `Item(ItemId)` or
  `Point { pos, side }`, and `end` names the end conditions (bearer down,
  item dropped, planted, destroyed, captured, skill condition lapses).
  Source recipes are tuning data rows keyed by kind: `Charisma` (CHA
  scaled by level), `Level` (the veteran recipe, past a level/experience
  threshold, not by class), `Skill(Skill)`, `Item` (banner/standard).
  One schema row per source; a new way to inspire troops is a new row.
- `AuraField`: per-fighter snapshot of total channels plus contributing
  source ids, so the overlay and examine panel can say why a rookie is
  suddenly competent, and the source-swap test can compare fields
  directly.
- `CompanySnapshot`: squads with anchor, order, target policy and
  commitment state, recent adoption events, aura radii and affected
  troops. Read-only; the view renders it and holds no rules.
- `Ablations { adoption, policy, formation, aura }`: bools, default on,
  settable from tuning/scenario data for measurement arms. An ablation
  switch is a measuring instrument, not a gameplay option.

## Part sections

### Part 1: interfaces

Theme: contracts only. No behavior, no hash movement.

Files: `crates/sim/src/company.rs` (the contracts above, serde where
scenario data needs it), `crates/sim/src/company_tests.rs`,
`crates/sim/tests/company.rs`. Coordinator-sequenced: the `pub mod
company;` line in `crates/sim/src/lib.rs`, dispatched to this owner at
integration.

Red first: contract tests that fail before the types exist — a
`SquadOrder::MoveTo` round-trips through serde with anchor, facing and
width intact; `Ablations::default()` is all on; `AuraChannels` recovery
is capped at the data ceiling when constructed from a recipe row;
`CompanySnapshot` of an empty world is empty. Then scoped sim tests and
the golden test: hashes unchanged, proved, not asserted.

Seen at the end: nothing playable; every later part compiles against
named types. That is the point.

### Part 2: orders, intent adoption, squad grouping

Theme: the only language, and the AI accepting the player's intent.

Files: `crates/sim/src/world.rs` (squad state lives in the world, orders
ride on commands as they already do, hash covers squad state),
`crates/sim/src/command.rs` (`Command` gains the squad order and verb
fields part 1 named), `crates/sim/src/troops.rs` (per-type `Order`
migrated out; identity only remains), `crates/sim/tests/world.rs`,
`crates/sim/tests/troops.rs`.

Rules: membership, anchor, current order, target policy per squad; split
and merge squads by command (splitting warriors into their own squad is a
real command decision); order commitment — a re-issued order lands after
its latency and cohesion cost, troops execute the current order until
then; adoption — a captain's order adopted wholesale (`OrderAdopted`), a
possessed soldier's target adopted as fact (`FactAdopted`) with
claimed-target accounting so nineteen bows do not chase one player's
target; breaking rank is priced positionally, never forbidden and never
dragged back. Enemy orders are scripted scenario data; no counterpicking.

Red first, exact: an order issued at tick T is not executed before its
commitment tick and is executed at it; re-issuing every 10 ticks for
600 ticks produces strictly fewer executed order changes than issuing
once per commitment window, and the spam arm's outcome is recorded for
part 7; a possessed archer's target produces exactly one `FactAdopted`
and claimed-target accounting keeps other archers on policy targets
unless policy says focus; a split squad keeps membership, anchor and
order with no member in two squads; deterministic replay: same seed,
same squad hash. Scoped sim tests; golden hash change recorded in the
milestone file with its reason in the same PR.

Seen at the end: squads can be ordered, split, and overridden, and the
fight accounts for the override instead of fighting it.

### Part 3: player verbs

Theme: classes fun to be. Warrior mobility and versatility, a shield
active mechanic, an archer whose arrow is hers — the M5 verdict, as verbs
the AI also uses.

Files: `crates/sim/src/combat.rs` (dash-strike, brace-pulse, lane-shove
resolution), `crates/sim/src/bodies.rs` (dash movement and shove
displacement), `crates/sim/src/breath.rs` (verb stamina costs through the
existing breath rules), `crates/sim/src/arrows.rs` (personal target and
arc for the possessed archer), `crates/sim/tests/combat.rs`.
Coordinator-sequenced: verb cost/cooldown rows in `content/tuning.ron`.

Rules: dash-strike closes distance and strikes on arrival, priced in
stamina and cooldown so it is a timing decision, not a speed stat;
brace-pulse is a timed shield action against a volley or charge;
lane-shove opens or closes a lane for archers and flankers; personal
shot chooses target, flat or lobbed arc, and moment, within the same
draw and ammo rules AI archers use. No verb is player-only; no verb is a
private class system — each is a shared primitive with data costs
(invariants 3 and 5).

Red first, exact values from tuning rows the part lands: dash-strike
cannot fire during its cooldown ticks and can on the first tick after;
it costs exactly its stamina row and fails cleanly (no partial move)
when stamina is short; brace-pulse inside its window stops what the
window names and outside it does not; lane-shove displaces by its row
distance and respects the existing shove resistance; a personal shot at
a named target arcs over a shield in the lane where the flat shot is
blocked. Scoped sim tests; one matrix row recorded per verb composition,
not tuned to a band.

Seen at the end: possessing a warrior, shield or archer gives timed
decisions in contact, which is what the agency gate counts.

### Part 4: aura field sources

Theme: execution quality as a field emitted by data, not a veteran
command layer.

Files: `crates/sim/src/aura.rs` (field computation, stacking, end
conditions, source-loss shock), `crates/sim/src/aura_tests.rs`,
`crates/sim/src/stats.rs` (CHA and level source derivation through the
existing modifier path; examine data lists sources), `crates/sim/src/line.rs`
(nerve channel applied where nerve already lives),
`crates/sim/tests/stats.rs`. Coordinator-sequenced: aura recipe rows in
`content/tuning.ron`.

Rules, starting values from the re-pressure test, all data: full strength
within 8 m, linear falloff to zero at 16 m; rookie order latency about
1.2 s (72 ticks) toward about 0.4 s (24 ticks) at full aura; formation
correction up to 2x rookie rate; target discipline as fewer off-policy
swaps; nerve recovery up to +50%; stamina and guard recovery up to +5%,
never damage or health; stacking strongest plus 25% of the second, hard
cap 1.5x one full source, one stacking group by default so a banner does
not double a veteran for free; source loss is a capped nerve dip plus
about 2 s (120 ticks) latency spike, no chain shock from shock-caused
routs. Banner state machine: carried moves with the bearer and drops on
death, planted holds position, destroyed or captured ends. Player parity
throughout; picking up a dropped banner makes the player the source.

Red first, exact: field strength is 1.0 at 8 m, 0.5 at 12 m, 0 at 16 m
for the veteran recipe row; two equal sources stack to 1.25x, three to
the 1.5x cap and no further; latency at full aura is the 24-tick row and
unaided is the 72-tick row; source swap — veteran recipe, banner item
and high-CHA rookie rows with identical schema values produce identical
`AuraField` snapshots tick for tick; killing the bearer ends the field
that tick, applies one capped dip and a 120-tick spike, and a second
source ending inside the spike does not chain; rookie-only troops still
complete a move-to order, late. Scoped sim tests; hash change recorded.

Seen at the end: the same order reads differently with and without a
source standing there, and the source is killable, droppable, placeable.

### Part 5: individual execution, macro AI stripped

Theme: commands choose purpose, assignment divides work, local AI
executes. The intelligence that picked purpose for individuals comes out.

Files: `crates/sim/src/ai.rs` (macro purpose-choosing removed; the file
shrinks and its grandfathered count is lowered by the coordinator in the
same integration), `crates/sim/src/execution.rs` (spacing, facing, lane
discipline, verb timing, local target choice within policy, anchor
re-dressing after casualties), `crates/sim/src/policy.rs` (target policy
and claimed-target accounting consumed, not re-decided),
`crates/sim/tests/ai.rs`, `crates/sim/tests/policy.rs`.
Coordinator-sequenced: `pub mod execution;` in `crates/sim/src/lib.rs`
and the `scripts/code-size.mjs` ratchet.

Rules: an individual executes its squad's order at its execution quality
(aura field, level, nerve) and does nothing cleverer; composition
emergence is steering quality — re-dress to anchor and width after
casualties without slot-chasing or conga lines; policy pays through
volley timing and claimed-target accounting, so personal choice does not
make policy decorative (`focus_share` band 0.40–0.85 recorded); archers
placed in front die in front — no strategem rescue hides placement.
Move-only extraction of execution code and behavior removal are separate
commits, so no diff hides a rule change inside a rename.

Red first, exact: with no order, a squad holds its anchor and does not
invent a purpose (no advance, no chase) over 600 ticks; after a casualty
in a dressed line, survivors re-dress to the ordered width within the
recorded tick bound at full aura and slower unaided; target swaps off
policy per minute are lower with discipline channel on than off, same
seed; the naive-baseline role scenarios (part 7's arm, run here as
matrix rows) show the squad arm not visibly dumber on `dead_share` and
casualty exchange. Scoped sim tests; hashes recorded with reasons; this
part gets the extra review.

Seen at the end: five orders executed competently, and dumbness that is
the commander's placement fault reads as such.

### Part 6: command UI, placement presets, visualizer, possess seats

Theme: the command seat playable at prototype grade, and seat-switching
that never confuses whose order stands.

Files: `crates/view/src/overlay.rs` (order, adoption and aura overlay
from `CompanySnapshot`), `crates/view/src/input/gather.rs` (select,
drag placement, order toggles, possess input as commands),
`crates/view/src/input_tests.rs`, `apps/sandbox/src/controls.rs`
(control groups for command and possess seats),
`apps/sandbox/src/session.rs` (seat state: command, possessed, back),
`apps/sandbox/src/main_tests.rs`, and the three prototype compositions
as data: `content/scenarios/company-mixed.ron` (6/6/6 against a charge),
`content/scenarios/company-shield-archer.ron` (shields and archers
against a flank), `content/scenarios/company-archers-hold.ron`
(archer-heavy holding). Scenarios start nearer contact, per the
milestone decision. View and sandbox hold no rules (invariant 2): every
input becomes a `Command` or `SquadOrder` sim already understands.

Rules: one-drag presets per composition place shields front, archers
behind, warriors at the ends because that is where they are placed;
drag is refinement; overlay shows each squad's order, commitment state,
recent adoption, aura radius and affected troops; possessing any soldier
and returning to command leaves orders standing and shows what the AI
adopted meanwhile.

Red first, exact: a preset placement for each composition produces the
recorded anchor, facing and width and member positions with no overlap;
dragging a placement emits exactly one `MoveTo` command, not one per
frame; order toggles emit the named `SquadOrder` and nothing else;
possess-then-release leaves the squad order and commitment tick
unchanged. Scoped view and sandbox tests; a picture of the overlay and
each preset in the PR, shown, not described.

Seen at the end: Mitchell can command, possess archer #10 or the shield,
and come back — the playtest the gate needs.

### Part 7: ablations and the agency gate measurement

Theme: produce the gate numbers, honestly, including the ones that fail.

Files: `crates/sim/src/fun.rs`, `crates/sim/src/fun_agency.rs`,
`crates/sim/src/fun_raw.rs` (agency proxies split by seat and minute:
contact, approach, resolution; override frequency; command actions a
minute; order latency and correction time split by aura exposure and
source kind), `crates/sim/src/trace.rs` (adoption, order and aura events
in the trace), `crates/sim/tests/fun.rs`, `crates/sim/tests/trace.rs`,
`apps/batch/src/format_text.rs`, `apps/batch/src/format_json.rs`
(ablation arms and gate table in batch output),
`content/fun-baselines.ron` (baseline updates carry their reason),
`content/scenarios/company-naive-baseline.ron` (the naive arm).
Coordinator-sequenced: ablation switch rows in `content/tuning.ron`.

Measurement, exact: three compositions, recorded seed set and fight
count stated with every number and its range; contact agency per seat
against the 6-a-minute bar by proxy, with Mitchell's playtest recorded
separately and never replaced by the proxy; adoption on/off, policy
on/off, formation on/off, aura on/off, source-present-field-zeroed and
source-swap arms; order-spam arm against committed orders; preset
versus hand placement win rates per composition against the within-10%
line; command actions a minute against the about-8 line; `mixed-500`
and `crowd-500` step p99 in release on this VM, timing alone, against
8.3 ms, with KI-20261230-d updated either way. A number whose range
crosses its line is reported as crossing it.

Red first: metric tests on synthetic traces with hand-computed values —
a trace with known verb switches, overrides and command actions yields
exactly those per-minute counts in the contact minute and not the
approach minute; each ablation switch changes exactly its own arm's
trace and no other. Scoped sim and batch tests; perf and fun evidence
attached to every gate box it can speak to.

Seen at the end: the gate table, filled with evidence or honest blanks,
ready for Mitchell's playtest and merge decision. Nothing merges itself.

## Risks the parts must not reintroduce

From the re-pressure test's worse list, each with its guard in a part
above: placement micromanagement (presets, part 6; preset gate, part 7);
basic AI incompetence surface (execution budget and naive baseline,
parts 5 and 7); adoption incoherence (fact versus order, part 2);
order spam (commitment, part 2; spam arm, part 7); seat-switch
confusion (visible order state, part 6); emergence decay (re-dress
steering, part 5); focus fire dying (policy payoff, part 5). Aura as
invisible stat soup is guarded by the overlay and the visibility gate;
veteran as mandatory crutch by the rookie-only arm; death-shock cascade
by the capped, non-chaining dip.
