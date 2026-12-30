# Warband core gameplay loop — deep review

Dec 29, 2026. Read-only review of the repo specs and sim code (nothing run, per Mitchell).
Six areas: RPS counters, progression, scenarios→rules, class expansion, large-scale sim,
iteration tooling. This is the synthesis; each area's full findings are summarized with
the concrete numbers.

## The one-sentence verdict

The design philosophy is right and unusually disciplined (counters as physics, openings
not bonuses, stamina as the hero brake, level ≠ rank, no private code). The risks are
quantitative: binary counters, multiclass arithmetic that currently beats specializing,
gear multiplication, and two missing keystone systems (engagement, nerve) that half the
fantasy scenarios silently depend on.

## 1. Rock-paper-scissors: counters are currently binary, make them graded

The triangle doesn't exist in code yet, so this is arithmetic on the spec numbers:

- **Shield > Archer is a stalemate.** 20 arrows × 5 guard damage = 100 < 150 guard.
  An archer landing every arrow frontally cannot break a shield before running dry, and
  the shield (2.4 m/s) can't catch the archer (3.0). Predicted 1v1: draw by timeout.
  Fix: arrow guard damage 5 → 8, so a full quiver (160) *barely* breaks a shield that
  never drops guard. Creates a clock both sides play around.
- **Archer > Warrior is too hard.** Closing 20m takes 6.7s; three arrows land for 75 of
  100 health, each staggering. Warrior arrives nearly dead. Fix: warrior guard *reduces*
  arrow damage (25 → 12–15) but guard-walking is slow — fast-and-hurt vs slow-and-safer
  becomes the decision. Shield guard still stops arrows fully; that's its identity.
- **Warrior > Shield is deterministic in 1v1.** Three heavies break 150 guard; shield
  quick (15) can't interrupt a heavy wind-up (below the 20 stagger threshold). Fix:
  shove interrupts heavy wind-up (say it explicitly), shield mass halves block-stagger.

Rules to adopt:
- **One primary tuning lever per counter**, affecting mostly that matchup. Arrow health
  damage currently sets four things at once; that's whack-a-mole waiting to happen.
- **1v1 needs a band too** (propose counter wins 55–68% at equal skill, flips with +0.3
  skill delta). A counter the player cannot flip with skill is hard regardless of 40v40.
- **Counter half-life across levels:** survive ±2 levels, invert by +4. Write as a test.
- **Price classes in points**, solved from the matchup matrix (Bradley–Terry fit), grid
  at equal-heads *and* equal-points. A class needing 1.3× price is a finding.
- **Degenerate tests named now:** all-archer kite, all-shield turtle (blocked on nerve),
  heavy spam, fire-anyway, focus-fire deletion, draw rate capped <5% per grid cell.
- Grid methodology: paired side-swapped seeds, CI printed, distance slices (15/25/35m),
  points-exchange reported, holdout seed block, 400 fights to iterate, 2000+ for gates.

## 2. Progression: slow, hard, godlike possible

Already right: level ≠ rank, use-based growth, practice cap ~12, ultimates at class 9,
stamina never scales.

**The mathematical danger:** class levels sum to character level, so 4/4/4 = level 12
(stat_mult 6.7×) beats pure 9 (4× + ultimate). Breadth would strictly dominate depth.
Fix with one formula:

```
effective_level = highest_class_level + 0.5 × (other class levels), capped at highest + 3
points/stat_mult use effective_level; unlocks/ultimates use individual class level
```

4/4/4 → effective 7 (broad toolbox, no ultimate). Pure 9 → 9. 9/3 → 10.5.

**Gear in the same currency, capped:** gear adds effective levels, split by slot
(weapons → offense, armor → durability), total capped at +3. A legendary kit makes a
veteran fight three levels up, never like a god. Weight taxes stamina regen.

**Deed XP, not kill XP:** awarded per battle, scaled by challenge
(clamp(enemy_points/your_points, 0.1, 3)) and consequence. Support deeds pay (heal that
returns someone to the fight, rally that stops a rout, shove that creates a kill).
Anti-grind is structural: challenge floor makes farming recruits worthless, per-battle
cap ~40% of a level, diminishing repetition, wounds and seasons pass.
Curve `100 × 1.6^(L-1)`: ultimate (8→9) is 20–30 battles at that tier; level 12 by
practice is a lifetime. Simulated world distribution: ~70% level 1–2, <0.5% level 9+.

**Skills:** five tiers at class levels 1/3/5/7/9, two exclusive choices per tier, all
primitive compositions. Skills widen *when* you're strong, never remove your counter.
One stamina pool; high-level skills cost more, not less.

**Command ladder:** recruit → file-leader (4–6) → sergeant (10–20) → lieutenant
(40–80, runner latency) → captain (150–300) → commander (500+). Command judged
against expected outcome from points, so stomping weaklings earns nothing and holding a
ford at 1:2 earns a promotion. Career-soldier parallel ladder: champion, banner bearer,
bodyguard, scout. Command power must not require personal power, or vice versa.

**Godlike:** past 12 is transformation, not grinding — pact/relic/legend plus a visible
cost. Brakes stay: stamina, 120° guard, shove works on any level, surround. Batch
target: a level-13 hero in 200v200 swings win rate by roughly their points share
(25–35%), not to 95%. Twenty recruits with a veteran caller should sometimes kill a
careless champion.

**Death:** progression belongs to people, not the player. Successor inherits
relationships, gear, debts, a fraction of reputation — not levels. Kills death-farming.

## 3. Scenarios → rules (the keystones)

Eight scenarios worked backwards (archer high ground, cleric holding line, shield wall
vs charge, mage chokepoint, rogue flank, commander rally, champion duel, recruit saves
veteran). Two missing primitives enable almost all of them:

1. **Engagement/pinned state.** Engaged fighters turn slower toward outside threats,
   perception narrows, disengaging is taxed. Without it "pinned against heavies" is
   geometry, and geometry leaks. Design it once, generally, before archers.
2. **Nerve.** Half the scenarios resolve through nerve, not health. It gates the
   tactics ladder and replaces M2's attacker cap. Build before cleric/mage; their value
   is partly nerve and can't be priced without it.

Then: terrain as sim data (height changes *what you can hit* — LOS, scatter, range —
never +damage), armor as visible properties (coverage arc, stops-projectiles threshold,
mass — no percentages), downed-but-not-dead with bleed timer + drag channel, attention
cones, momentum scalar, channels interruptible only by stagger-causing hits.

Worked examples:
- **Archer on high ground:** height = LOS over friendly heads + reduced scatter, capped
  there or every battle is "take hill, win." Target +10–15 win-rate points, not decisive.
- **Cleric holding the line:** in-line help restores guard/stamina, not health.
  "Steady": touch, 1.5s channel, +40 guard/+25 stamina, 10s per-target lockout. Converts
  "breaks on next heavy" into "survives one more." Time-to-break extends 30–50%, not 300%.
- **Rally:** once per battle, nerve floor not refill, no resource restore, commander
  stationary and visible, effectiveness scales with trust in *this* commander.
- **Falsification test for the whole approach:** openings (pinned, broken, flanked,
  packed, shaken) must predict kills better than raw stat lines in batch. The `Caught`
  event enum already makes this countable.

Sequence: M2 crowd/shove → engagement + nerve → first three troops → terrain/ford →
downed/drag + cleric → attention + rogue → momentum/cavalry → mage area.

## 4. Class expansion: troop type ≠ class

Keep the five basic types as battlefield jobs (predictable for commanders); make the 12
D&D archetypes growth trees. Shield = Fighter defensive branch, Archer = Ranger basic
job, Buffer = Bard. Three availability tiers: Basic (Fighter, Ranger, Cleric),
Specialist (Rogue, Bard, Paladin, Barbarian, Monk, Druid), Rare (Mage, Sorcerer,
Warlock — a person, not a unit).

Seven new primitives needed, each general: charges, persistent zone, mark (visible
state, never hidden multiplier), attention, channel, summon (points-charged),
stat/action-set swap. No class gets a private resource bar.

Multiclass: potency scales with tree level, gates at 1/3/5/7/9 (signature passive at 5
is the commitment point), synergy nodes require depth in both trees (never 1+1), gear
conflicts enforce one-body-one-moment, entry doors in the world (oath, pact, grove,
school), no respec. AI policy = the class question operationalized; skill improves
target selection, not reflexes. Rank-and-file stay pure and low; specialists are named
persons passing the glance test.

Systemic risks: aura stacking (never stack, strongest applies), heal+guard loops,
summon points leakage, ultimate-trading at scale (rarity is the mitigation), the
mandatory dip (batch-test pure vs dip at equal total level).

Sequencing: triangle → cleric+mage+relic primitives → Rogue, Bard → Paladin, Barbarian
→ Ranger depth → Druid/Monk/Sorcerer/Warlock last.
**Open decision:** Mage/Sorcerer/Warlock as three trees, or one arcane tree with three
doors (prepared/innate/pact) and divergent L5 signatures? Lean: one tree, three doors.

## 5. Large scale, living squadmates, politics

**Inside the 500 zone: no rule LOD.** M2's gate (99% steps ≤8.3ms) met with honest
engineering: counting-sort uniform grid with reused buffers (kills BTreeMap rebuilds
4×/step), AI target caching + grid queries (nearest_enemy is 0.96ms/step of the 8.3
budget), commands as Vec indexed by id, zero allocation in the step after warmup as an
explicit tested rule. Budget: AI ≤2.5ms, bodies ≤1.5, combat ≤1.5, rest ≤0.5, headroom
≥2.3 for p99 spikes.

**Beyond the zone, three tiers:** Tier 0 full sim ≤~500; Tier 1 squad proxy (composition
histogram, points, nerve, fatigue, officer Person, tick 2–5s, Lanchester-style with
matchup matrix); Tier 2 army/world daily. Conversion conserves casualties/points/nerve,
hysteresis prevents boundary thrash, named people never demote to numbers, per-entity
seeded RNG streams so tier transitions don't perturb anyone. Proxy calibrated against
Tier 0 batch; divergence >±5% win rate fails the check. The proxy is content; it must
be Proven.

**Living squadmates:** Person record (~250–400 bytes, thousands fine) separate from
Fighter and from unit numbers. Nobody stores prose: backstory generated on demand from
seed + origin + real recorded deeds, so the text is *true*. Deed detection as pure
observer over the existing event stream; counters → traits → behavior. Relations capped
~12, deeds ring of 8. The feeling comes from 3–4 remembered specifics in the report.

**Politics as battle-generator:** 6–12 factions, daily tick, grudge ledger, war aims.
Politics reaches a battle through composition (pools/doctrine/treasury), objectives and
constraints (the doubtful orders), nerve inputs (pay arrears, home soil, grudges),
reinforcement timing, aftermath feeding pools and vacancies. The random line troop
whose story ties to two kingdoms falls out of origin + grudge + promotion-from-numbers
sampled to fit unit history. Guardrail: every political fact must surface as a battle
input, muster fact, or report line, or it's cut.

## 6. Fast iteration: proxy formulas + sandbox pipeline

Four layers, cheap kills bad ideas before expensive ones see them:
Layer 0 schema+budget lint (seconds) → Layer 1 analytic proxy (seconds) → Layer 2
micro-scenarios + matrix (minutes) → Layer 3 substitution + skill sweep → Layer 4
Mitchell plays it (the Proven gate).

**Proxy:** sustained DPS stamina-capped, guard DPS, damage-per-stamina, EHP frontal vs
flanked (the ratio is a balance dial: shield ~2.5, archer ~1.6), TTK with fitted
p_hit × uptime (≈0.31 in mirror duel). Points budget:
`points_multiplier = offense_mult × durability_mult (corrected 2026-12-29: damage dealt before dying scales with DPS × survival time; sqrt was wrong by a square root)`. Three-way dominance check
(sustained DPS + guard DPS + damage/stamina all beating existing = overpowered on
paper). Calibration loop: regress measured win rates against proxy, adjust coefficients,
print last-calibration date and error with every prediction.
**Open decision:** gear power meaning — power 2 = one level (power 10 ≈ 5.7× points,
nearly six recruits) is the natural reading; confirm explicitly, every gear price hangs
off it.

**Content as data:** classes/gear/skills/scenarios as RON composing primitives, declared
points checked against proxy ±10%, weakness + counterplay prose required by lint.
**Suite:** mirror, triangle matrix, mono-vs-mix, substitution (replace 10% of points,
40–60% band), skill sweep, habit matrix, friendly-fire cap, hero check, duration.
Richer diagnostics (openings created/exploited, guard breaks, friendly fire) so "archers
are weak" becomes a design fix, not a numbers tweak. Intervals printed always; fixed
seed blocks predeclared; golden-seed snapshots + distribution baselines in CI.
**Sandbox:** content hot-reload (biggest iteration win), spawn palette, in-sandbox
batch panel, proxy readout, replay scrub, matchup heatmap, Proven checklist per item.

Build order: diagnostics+intervals → scenarios as data → parallel batch → content schema
+ lint + proxy → baselines/CI suite → sandbox hot-reload/palette/panel.

Caution: gates are bands, not points. Tooling flags the broken and useless; it must not
sand every class to 50% and delete the spikes that make peak moments.

## Decisions for Mitchell

1. Mage/Sorcerer/Warlock: three trees or one arcane tree, three doors?
2. Gear power: power 2 = one level (power 10 ≈ six recruits)?
3. Effective-level multiclass formula (depth beats breadth in raw power)?
4. 1v1 counter band 55–68% and skill exchange rate (+0.3 flips a counter)?
5. Engagement + nerve as the two keystones before archers/cleric?
