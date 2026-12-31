# M6 — The company

**Goal:** one order language, spoken by the player and the AI alike, turns a
squad from a stat block collision into a company the player can command from
above and inhabit from inside — and both seats are worth playing.

Design: `docs/specs/2026-12-30-m6-pressure-test.md` (the original design,
failed on paper), `docs/specs/2026-12-30-m6-squad-ai-research.md` (intent
adoption), `docs/specs/2026-12-30-m6-repressure-test.md` (the revised design
and its final plan, plainly). Plan: `docs/plans/2026-12-30-m6-the-company.md`,
which carries the subagent decomposition map. This file is part 0: prose, the
gate, merges last.

**Mitchell approved the revised plan 2026-12-30**, including: veteran aura as
a generic field from sources (CHA/leadership, level/experience, skill, item
such as a banner), intent adoption, orders as the only command language,
squads as command groupings with no role slots, the player verbs, and the
command UI. Approval authorizes planning and building the parts in the plan.
It does not merge anything; Mitchell merges, batch by batch. It does not
close M4 or M5: their open gate boxes stay open and Mitchell's.

## Scope

In, in the plan's part order:

1. **Interfaces first.** `SquadOrder`, `Squad`, `Anchor`, `TargetPolicy`,
   adoption events, the aura source schema and field snapshot, the overlay
   snapshot, and the ablation switches are named and compile before any
   parallel part starts.
2. **Orders, intent adoption, squad grouping.** The only command language:
   move-to (anchor, facing, width), hold rank, advance, fall back,
   charge/chase, fire at will / hold fire, shield wall. Same orders for
   player, squad AI and army AI (invariant 3). A squad is a command
   grouping — membership, anchor, current order, target policy — with no
   role slots and no strategem behavior script; composition effects emerge
   from placement. Intent adoption: player choices trump AI choices and the
   AI accepts the choice as its own and accounts for it. A captain's order
   is adopted wholesale; a soldier's target is adopted as fact, not copied
   by all. Orders carry commitment: re-issuing costs time/cohesion and
   troops execute the current order until the new one lands, so order spam
   is not optimal.
3. **Player verbs, load-bearing, not polish.** Warrior dash-strike, shield
   brace-pulse and lane-shove, archer personal aim/arc/target. These carry
   the contact-minute agency numbers; cutting them cuts the gate.
4. **Aura as a generic execution-quality field.** Sources are data rows —
   CHA/leadership scaled by level, the level/experience veteran recipe, a
   named skill, an item such as a banner (carried, planted, dropped,
   destroyed) — emitting one field with radius, falloff, channels (order
   latency, formation correction, target discipline, nerve, capped
   recovery), stacking group and end conditions. No private veteran code
   (invariant 5): "veteran" is one recipe among several, and swapping the
   source kind for the same schema row gives the same field. Rookies alone
   still execute, badly and late, never refuse. Player parity: a possessed
   troop emits and receives exactly what its stats, skills and items say.
5. **Individual execution, macro AI stripped.** Spacing, facing, lane
   discipline, verb timing, local target choice within policy. The macro
   intelligence that chose purpose for individuals comes out; commands
   choose purpose, assignment divides work, local AI executes.
6. **Command UI, placement presets, visualizer, possess seats.** Select a
   squad, drag placement with competent one-drag presets, order toggles,
   an overlay showing order, adoption and aura state per squad, and
   possessing a soldier in any seat (warrior, shield, archer) and back.
7. **Ablations and the agency gate measurement.** Adoption, policy,
   formation and aura ablations; agency proxies split by seat and minute;
   the naive baseline arm; 500 perf; command-action counts; preset versus
   hand placement. Measurement runs alongside from part 1, not only here;
   part 7 is where the gate numbers are produced.

Out, cut by Mitchell's approval and not to be re-added mid-build:

- Veterans as command: no veteran callers, tactic triggers, or fourth
  command layer. That is M7 if it earns it. The aura above is in;
  veteran-as-commander is out.
- Army counter-picking AI. Enemy orders are scripted.
- Influence maps.
- Terrain (M8).
- Tuning to balance bands. Numbers are recorded; tuning is later, as M5's
  close decided. Aura and verb starting values are prototype data, adjusted
  only until the gate's visibility boxes can be judged, with every change
  recorded.
- Role slots, strategem-as-behavior, campaign, muster/hiring, new classes.

## Decisions taken in planning (recorded, overturnable by Mitchell)

- **Approach minutes are shortened by scenario design, not excused.** The
  re-pressure test clears contact in all three possessed seats and fails
  approach in all three. Prototype scenarios start nearer contact; the gate
  judges the contact minute at the bar and records approach and resolution
  honestly. If Mitchell wants approach judged at the bar instead, he amends
  the gate before part 7 measures.
- **Prototype shape:** one squad against one first, three compositions as
  data (mixed 6/6/6 against a charge; shield+archer against a flank;
  archer-heavy holding), possess-each-seat, then the 500 perf proof.
  Command UI is prototype-grade: select, drag, presets, toggles, overlay.
  Milestone-grade polish is not in scope.
- **Aura starting values** are the re-pressure test's, as tuning data:
  full strength within 8 m, linear falloff to zero at 16 m; rookie order
  latency about 1.2 s cut to about 0.4 s at full aura; formation correction
  up to 2x rookie rate; nerve recovery up to +50%; stamina and guard
  recovery up to +5% and never damage or health; stacking strongest plus
  25% of the second, hard cap 1.5x one full source, one stacking group by
  default; source loss is a capped nerve dip and about 2 s latency spike,
  no chain shock.
- **Command actions are capped by design, not by a click limiter:** order
  commitment plus preset competence. The gate measures useful command
  actions per minute against the about-8 line; above it is micro.
- **Branch names are `sunny/m6-partK-<slug>`** for this milestone, matching
  part 0's `sunny/m6-pressure-test`. The decomposition checker, brief tool
  and part-branch hook accept `sunny/` alongside `claude/` from this plan.

## Parts

Stacked draft PRs; part 0 is this plan and merges last. The decomposition
map, owners, exclusive files, contracts, DAG, worktree slots and acceptance
evidence are in `docs/plans/2026-12-30-m6-the-company.md`. Summary:

- **Part 0, plan** (prose): this file, the plan, TODO/STATUS. PR #57.
- **Part 1, interfaces:** contracts only, hashes unchanged.
- **Part 2, orders + intent adoption + squad grouping.**
- **Part 3, player verbs.**
- **Part 4, aura field sources.**
- **Part 5, individual execution; macro AI stripped.**
- **Part 6, command UI, placement presets, visualizer, possess seats.**
- **Part 7, ablations and agency gate measurement.**

## Exit gate

Every box is ticked with evidence beside it or stays open. Only Mitchell
amends a gate. Proxy metrics never tick a Mitchell box.

- [ ] **Contact agency at the bar in every seat:** at least 6 meaningful
      decisions a minute in the contact minute for the warrior, shield and
      archer possessed seats and the command seat, in the three prototype
      compositions. Evidence: the agency proxies (`consequential_a_minute`,
      `turret_share`, `verb_switches_a_minute`, `ally_spread_metres`,
      `focus_share`, override and command-action counts) split by seat and
      minute over the recorded seed set, **and** Mitchell's playtest of
      each seat, including possessing archer #10 and the shield. Paper
      counts and proxies alone do not tick this.
- [ ] **Adoption ablation shows the invariant matters:** with adoption off,
      contact agency drops measurably against adoption on, same seeds and
      compositions (the drop and its range recorded; a drop whose range
      crosses zero at the recorded fight count does not tick this), and
      overkill share / bows on the player's target move the wrong way.
      If adoption off changes nothing, the invariant is decoration.
- [ ] **Aura is visible and source-generic:** the same order to rookies
      alone, rookies with a source, and all veterans reads differently
      within seconds; aura on/off moves order-latency and
      formation-correction metrics (rookie latency about 1.2 s toward
      about 0.4 s at full aura, correction up to 2x); source swap —
      veteran recipe, banner, high-CHA rookie, same schema row — gives the
      same field and near-identical metrics; the rookie-only arm still
      completes orders, badly and late, never refuses.
- [ ] **Not dumber than the naive baseline:** in the role scenarios, the
      squad arm is not visibly dumber than the naive baseline arm on
      `dead_share` and casualty exchange, recorded per composition. Five
      orders executed competently is the budget.
- [ ] **500 perf holds on this VM:** `mixed-500` and `crowd-500` step p99
      under 8.3 ms, release, timing run alone, machine named. Baseline
      honesty: KI-20261230-d records `mixed-500` p99 already over budget
      on this VM before M6; the box ticks on the measured number, not on
      improvement, and the known issue is updated either way.
- [ ] **Command seat is deciding, not clicking:** useful command actions
      at most about 8 a minute in scripted and playtest runs, and order
      spam (re-issuing on a fixed short cadence) does not beat committed
      orders on outcome over the recorded seeds.
- [ ] **Presets are competent:** preset placement reaches within 10% win
      rate of hand placement in scripted tests per composition, so drag
      placement is optional refinement, not homework.
- [ ] **Mitchell plays both seats and says each is worth playing:** the
      soldier seat (warrior, shield, archer) and the command seat, in the
      prototype compositions, and can say whose order stands after
      seat-switching. His words, recorded here.
- [ ] CI green on the top part's head, one full run.
- [ ] No cut item crept back: no veteran command layer, army counterpick,
      influence map, terrain, or balance-band tuning in the stack, checked
      in review against the out-of-scope list above.
