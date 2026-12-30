# Warband milestone ordering audit — risk × impact

2026-12-29. Proposal only. Read-only review of TODO roadmap, M0–M2, specs, candidates,
and the Dec 29 fun/core-loop docs.

## Verdict

The order is mostly right: inside-out (duel → crowd → triangle → loop → systems → world),
two real stop rules, First Command at #2 before relics/classes/terrain/world is exactly
the riskiest-first move. Three misorderings, all the same shape: **keystone dependencies
and measuring instruments are scheduled after the things they judge.**

1. **Balance tools at #6 is too late.** Triangle (#1) and lines (#5) are balance claims
   that cannot be judged without scenarios-as-data, fast batch, and the fun-evidence
   profile. Split: instrument-lite pulls into M2/#1; full balance tools stay late.
2. **Nerve and engagement are buried in the ford (#4)** but are keystones for #1, #3, #5.
   Lines hold, archers pin, clerics buy time, champions thin crowds — all resolve through
   engagement and nerve. Nerve-lite + engagement probe with/just after the triangle; full
   ford stays #4.
3. **Ability primitives (#3) before lines (#5)** risks the over-general puzzle. Cleric/mage
   are the watching roles, highest waiting risk; proving them as primitive compositions
   before proving a 40v40 melee line is decision-dense spends abstract engineering on the
   least proven fun. Content files/live reload (tooling) early; cleric/mage proof after
   lines-lite.

Missing gate: M2 measures frame rate and Mitchell's verdict, not comprehension or recruit
agency. Add explicit kill criteria to the playtest sheet.

## Risk matrix

Risk = probability assumption wrong/unfun (1–5). Impact = rework + invalidation (1–5).

| Item | Assumption | Risk | Impact | Exposure | Cheap probe earlier |
|---|---|---:|---:|---:|---|
| M2 crowd | Duel rules fun outnumbered/at 500; readable; shove = agency | 3 | 5 | 15 | Add comprehension + agency tests |
| 1 Triangle | Counters soft from physics; archer minute is decisions | 4 | 5 | 20 | Arithmetic done; needs batch instrument |
| 2 First command | Loop fun both careers; muster/report carry session | 4 | 5 | 20 | Paper/greybox now, an evening |
| 3 Primitives + cleric/mage | Compose without private code; support = playing | 4 | 4 | 16 | Greybox cleric/mage minute hardcoded first |
| 4 Ford | Orders/nerve/terrain readable; hands can do both | 4 | 4 | 16 | Nerve-lite with triangle; hand-load greybox |
| 5 Lines 40v40 | Minute decision-dense every role; AI doesn't decide | 4 | 5 | 20 | Lines-lite melee-only right after triangle |
| 6 Balance tools | Batch/replay measure honestly | 2 | 3 | 6 | It is the probe; lite version in M2/#1 |
| 7 Ultimates | Peak doesn't make pre-9 a wait | 3 | 2 | 6 | Hero-sway batch; correctly late |
| 8 One war | Loop sustains; no snowball; careers parity | 4 | 4 | 16 | Career-table bots before building |
| 9 World | Politics perceptible in battles | 4 | 3 | 12 | Fake briefings; if decisions unchanged, ship writing |
| 10 Legends | Godlike sways without breaking numbers | 3 | 2 | 6 | Hero-sway batch; correctly last |
| Candidate fun profile | Subscores detect broken minutes | 3 | 3 | 9 | Anchor test: duel > slog > decoration |

The three 20s are correctly near the front. But lines (#5) sits behind two 16s that
depend on lines being fun more than lines depends on them, and the instrument judging
all three 20s sits at #6 — low risk itself, but its absence raises effective risk of
everything above because wrongness is discovered late.

## Proposed reordering (splits and pull-forwards, stop rules unchanged)

- **M2 crowd:** add pause-and-answer comprehension (>2s/wrong = fail) and recruit agency
  counterfactual (play/passive/reckless same seed). Fold in scenarios-as-data.
- **1. Triangle + engagement/nerve-lite + instrument-lite** (fast batch, fun profile v1).
  Grade binary counters first. Run First Command paper probe in parallel.
- **2. Lines-lite 40v40 melee** (triangle troops). Kill criteria predeclared: >40% dead
  time, <3 self-caused moments, archer decisions <6/min.
- **3. First command** + career-table sidecar. Stop rule 2 unchanged.
- **4. Ability primitives + cleric/mage/relic proof** into a proven line battle, nerve
  present so cleric value can be priced.
- **5. Ford** (squads/orders/full nerve/terrain), hand-load probe before planning.
- **6. Lines full. 7. Balance tools full. 8. Ultimates. 9. One war. 10. World**
  (fake-briefing probe first). **11. Legends.**

## Cheap probes (none need a milestone)

First Command paper muster (evening); M2 comprehension test; recruit agency
counterfactual; commander hand-load greybox; career-table bots; fake politics briefings;
hero-sway batch; outside player, no explanation, duel then crowd.

**Bottom line:** ordered correctly in spirit. Instruments before the content they judge,
keystones before roles priced by them, lines-lite before primitives, every high-exposure
item gets a cheap probe with predeclared kill criterion before its milestone starts.
Exposure should be bought down with probes, not with building.
