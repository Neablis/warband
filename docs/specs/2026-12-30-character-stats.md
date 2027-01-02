# Character stats: proxies over derived numbers (2026-12-30)

Mitchell's ask: D&D proxies STR/DEX/CON/INT/WIS/CHA boxed over the real
derived stats, everything tweakable because gear can impact any of it —
hit hardness and speed, stamina, archer targeting speed, refire, arc
spread — plus splash stats (melee amount/area/max targets) and archer
multishot (count/spread). And a paused character examine panel.

## The shape

`crates/sim/src/stats.rs` owns it. A fighter carries `abilities` (the six
proxies), `modifiers` (gear-shaped deltas), and `stats: DerivedStats` —
the real sheet combat, bodies, arrows and the AI read. The sheet is
derived at spawn from the weapon's row (`tuning.ron`) + skills +
abilities + modifiers + the tuning in force, and re-derived if the tuning
changes mid-fight (sandbox sliders keep working live; current health/
guard/stamina are kept, capped at new maxima).

**Neutrality is the contract.** A score of 10 is an ordinary person and
changes nothing: all six at 10 and no modifiers derive the weapon's row.
`crates/sim/tests/stats.rs` pins that for all three weapons. Scores run
from 1 to 99. The weapon does not decide scores; the scores decide what
the weapon does.

A soldier written without scores gets `attributes::placed`: 10 in
everything and 4 points a level. A veteran's Charisma comes first, out of
those points (14, 15, 17, 18 at levels 5 to 8, 20 from 9), and the rest is
split between CON and the weapon's score (STR, or DEX for a bow).

A soldier is worth (`power::worth`) offence times durability, from scores
and gear and never from level:
`might(STR or DEX) x (1 + 0.01 x (DEX - 10)) x might(CON)`, where
`might(s) = 1 + 0.02 x (s - 10) + 0.022 x max(0, s - 43)`.

## Audit: what was data, what was hardcoded

| Number | Before | Now |
|--------|--------|-----|
| Global combat numbers (health/guard/stamina pools, speeds, attack timing/damage, guard, dodge, shove, arrow effects) | `content/tuning.ron`, sweepable via `Tuning::fields()` | unchanged, plus splash and multishot below |
| Class health/guard/guard arc/walk speed/quick & heavy damage, bow (draw, recover, damage, ranges, speed, scatter, arrows) | hardcoded rows in `troops.rs` | still the weapon rows, but only as *inputs* to derivation; the fight reads the derived sheet, so abilities/gear/scenario overrides move every one |
| Archer skill profile (draw, recover, damage mult, spread, arc scatter/sweep, pierce, arrows) | hardcoded in `skills.rs` | still the profile, folded into derivation for draw/refire/spread/scatter/sweep; damage-mult/pierce/refund stay profile effects at the loose |
| Reaction time (24→15 steps by AI skill) | formula in `ai.rs` | `stats.reaction_steps`, from AI skill alone |
| Archer target re-score interval (6 steps) | literal in `ai.rs` | `stats.targeting_steps`, 6 for everyone |
| Arrow damage | `tuning.quick.health_damage` read at landing | `stats.arrow_damage`, taken at the loose |
| Nerve pool (100) and rout thresholds | literals in `line.rs` | `stats.nerve`; thresholds scale with it |
| Melee multi-target | `max_targets` in tuning; every target full damage | splash share/radius/max targets, below |
| Arrows per shot | always one | `stats.multishot_count`, below |

## Proxy mapping (per point above or below 10)

- **STR** quick and heavy health and guard damage +2%, 4.2% above 43.
- **DEX** arrow health and guard damage +2%, 4.2% above 43; speed +1%,
  which divides the windup and recovery of blows and the draw and reload of
  the bow. Aim time is shortened by 9% a point, never below the draw; no
  score changes the spread.
- **CON** max health and guard +2%, 4.2% above 43.
- **INT**, **WIS** nothing. Kept for magic.
- **CHA** nerve +3%; command radius +5% (base 10 m; derived and shown,
  no rule spends it yet — the placeholder a command system will use). An
  aura comes from a score above 12 and is full at 20.

Target picking, reaction time, walk and turn speed, arrow speed, shot
spread, guard arc, splash and arrows a shot depend on no score.

A level is only attributes (ADR-005, `attributes`): nothing here reads one.

## Splash: the answer, then the stats

Before: **yes, each target took full damage.** Heavy hit up to 3 targets
in its arc (`heavy.max_targets`), quick 1, no falloff, no radius.

Now each attack has `splash_share`, `splash_radius`, `splash_max_targets`
on the derived sheet, fed from tuning (`quick.`/`heavy.` in
`tuning.ron`, all sweepable): the primary (first struck) takes full
damage; further targets within `splash_radius` of the primary take
`splash_share` of health and guard damage, up to the target cap in all.
Defaults — share 1.0, radius 99 m (anywhere in the arc), heavy 3, quick
1 — are the old behaviour exactly. A target outside the radius is passed
over, not spent, so a later step of the swing can still splash them.
Gear can move any of the three; no score does.

## Multishot

`multishot_count` / `multishot_spread` in `tuning.ron` (sweepable),
derived per fighter. Default 1 arrow. More looses that many arrows
together, **each paid from the quiver**; a short quiver looses what it
has. Flat arrows fan by the spread in radians about the aim. Lobbed ones
do not fan: each lands at its own random point in the one circle. No score buys an arrow; gear can add more, capped at
5.

## Gear modifiers: rules and caps

A `StatModifier { field, add, mult }` names one derived field (all 35
are nameable). Application order per field: sum the adds, then multiply
by the product of the mults **clamped to 0.5..=2.0 in total**, however
many items stack. Then per-field caps: shares 0..1, multishot 1..5,
splash targets 1..20, steps 1..600, speeds/pools sane ranges, and a
quick always stays quicker than a heavy. Non-finite values are refused
in files and ignored in derivation. No item gets private code: a missing
idea is a new `StatField` (invariant 5).

## What is tweakable now, and where

- **Globally, sweepable** (`tuning.ron` / win-matrix `--sweep`): everything
  that was, plus `quick.splash_share`, `quick.splash_radius`,
  `heavy.splash_share`, `heavy.splash_radius`, `shove.splash_*`,
  `multishot_count`, `multishot_spread`.
- **Per scenario group** (optional RON fields, old files untouched):
  `abilities: Some((str: 18, dex: 12, con: 14, int: 10, wis: 10, cha: 12))`
  and `modifiers: [(field: MultishotCount, add: 2.0, mult: 1.0), …]`.
  Scores validate 1..99, modifier adds ±1000, mults 0..4.
- **Per fighter in code**: `Spawn.abilities` / `Spawn.modifiers`.
- **Not yet**: gear as named items (the scenario `gear:` list still
  refuses, as before), command radius as a rule. The modifier primitive
  is what those will spend.
- **Since M5 part 1**: class rows are data, under `classes` in
  `content/tuning.ron`, sweepable like every tuning number
  (`classes.shield.guard`, `classes.archer.bow.damage`); `troops.rs`
  keeps identity only. Nerve and engagement numbers are data the same
  way (`nerve.*`, `engagement.*`). Defaults were the old rows exactly;
  golden hashes did not move.

## Examine panel

Paused (P) shows the possessed character, C toggles it, on by default.
Name/class/level, skills, current health/guard/stamina/arrows/nerve,
the six proxies with bars and what each moves, then derived stats
grouped Body / Melee / Bow / Guard / Nerve & command, each with a
plain-language translation ("heavy 50 dmg … breaks a shield's guard in
3", "draw 1.25s", "arcing shots land in a 1.1 m circle at 25 m"), gear
modifiers as deltas, and device-contextual hints. The words and sums are
`sim::stats::examine`, tested without a window; the sandbox only draws.
