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

## Scope guard (Mitchell, 2026-12-31)

M6 has one goal: **ordering squads** — the command seat and the
orders language above, judged by Mitchell ordering squads in the
company scenarios. Work that does not serve that goal is deferred,
not absorbed into M6's QoL tail:

- UI/UX tweaking beyond what ordering squads needs.
- The bow sprite.
- Individual troop tuning. Tuning tools and individual troops were
  the last milestone's (M5) work; M6 does not reopen them, and no
  class or troop numbers change here.

One exception, kept on Mitchell's word: scenario winnability. He
could not win the squad/command scenarios, which blocks the
ordering playtest itself, so retuning scenario compositions,
levels and positions (content only, no sim or view rules) is in
scope as QoL part C, recorded below. That is making the ordering
test playable, not the balance-band tuning cut above.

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
- [x] **Aura is visible and source-generic:** the same order to rookies
      alone, rookies with a source, and all veterans reads differently
      within seconds; aura on/off moves order-latency and
      formation-correction metrics (rookie latency about 1.2 s toward
      about 0.4 s at full aura, correction up to 2x); source swap —
      veteran recipe, banner, high-CHA rookie, same schema row — gives the
      same field and near-identical metrics; the rookie-only arm still
      completes orders, badly and late, never refuses.
- [x] **Not dumber than the naive baseline:** in the role scenarios, the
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
- [x] CI green on the top part's head, one full run. (PR #64 head, run 52934172685: changes/scripts/sim/workspace/ci-ok success.)
- [x] No cut item crept back: no veteran command layer, army counterpick,
      influence map, terrain, or balance-band tuning in the stack, checked
      in review against the out-of-scope list above. (Part 7 checked the
      stack diff: aura stays a field, enemy orders stay scripted, numbers
      recorded not tuned.)

## Part 7 gate evidence (2026-12-31)

Instrument: `batch --gate` (arms in `crates/sim/src/fun_gate.rs`), 60
fights per arm per composition, seeds 1-60, shipped tuning. Scripted
arms share one script: blue squads under Weakest policy (so policy and
adoption have something to differ from), soldier seats report their
nearest target as adopted fact every `gate.script_cadence_ticks`, the
command seat issues one Advance and lets it stand. Agency proxy:
debounced verb-class switches (`gate.decision_debounce_ticks`) plus
command actions plus adopted-target reports, per minute of the phase
window (approach / contact minute / resolution). All bars and
cadences are `gate.*` tuning rows. AI-seat proxies are not Mitchell's
playtest and tick none of his boxes.

Contact agency a minute (bar 6), all-on: archer 13.0 / 12.4 / 9.2
(mixed / shield-archer / archers-hold) clears it; warrior 1.4 / 1.6
(shield fallback, no warrior in that composition) / 0.2 (shield
fallback), shield 0.3 / 1.6 / 0.2, command 2.3 / 1.5 / 7.9 do not.
Approach reads higher (short window, recorded in the table). The
proxy says the archer seat decides and the melee seats, as the AI
plays them, mostly hold one intent; whether a person finds decisions
there is Mitchell's box, open.

Adoption ablation: contact agency all-on vs adoption-off is 13.0 vs
13.1, 12.4 vs 12.1, 9.2 vs 9.8 - no measurable drop, range crosses
zero; overkill share is unchanged (0.03/0.04, 0.05/0.05, 0.06/0.06).
Win rate moves only in archers-hold (25% vs 10%, ranges overlap).
By this measure adoption is close to decoration; the box stays open
and the finding is recorded, not tuned away. Part 7 did fix adoption
being invisible under Nearest policy (claimed targets now account
there too); it still does not move agency.

Aura: rookies alone order latency 64.6 / 66.0 / 35.7 ticks, rookies
with one veteran source 34.4 / 37.4 / 40.9, all veterans 17.8 / 18.6 /
17.0; correction channel on the seat 1.0 alone, 2.0 with source, 2.5
all veterans; latency channel 1.0 / 0.33 / 0.25. Source swap (veteran
recipe, banner item, high-CHA rookie, same row) max channel
difference 0.000000 at 0-20 m. Rookie-only squads complete the order
(executed changes 1.0 per squad), late. Aura-off and
source-present-field-zeroed arms (both carrying a source, or there is
no field to ablate) read near-identical, as they should.

Naive baseline: squad arm vs naive on dead share / casualty exchange:
mixed 100% / 0.17 vs 100% / 0.11; shield-archer 100% / 0.28 vs 100% /
0.12; archers-hold 94.1% / 0.55 vs 98.4% / 0.34. Not visibly dumber;
the naive arm is visibly worse on exchange everywhere.

500 perf (release, alone, htch-runtime Linux VM, seed 1, three runs):
`mixed-500` p99 10.24-10.35 ms, over the 8.3 ms budget as it was
before M6 (KI-20261230-d updated); `crowd-500` p99 8.00-8.20 ms,
inside. Box open on the measured number.

Command seat: scripted useful command actions 1.4-1.8 a minute
(plain command seat) and 4.9-5.3 a minute (committed-orders arm),
under the about-8 line; playtest half is Mitchell's, open. Order spam
(every 10 ticks, 359 command actions a minute, 74-103 executed order
changes per squad - latency at shipped values lands inside the spam
cadence, so commitment does not cap execution) does not beat
committed orders: win 0/1.7/20% vs 0/0/18.3%, exchange 0.17/0.30/0.52
vs 0.18/0.28/0.53. Spam is not optimal; it is also not priced enough
to stop executing, recorded as found.

Presets vs scripted hand placement (shields 1 m forward, archers 1 m
back, warriors 1 m out; `gate.hand_*` rows): preset win 0 / 0 / 21.7%
vs hand 0 / 6.7 / 43.3%. Hand beats preset by more than the 10% line
in archers-hold; the box stays open. The compositions also lose
outright at 60 seeds with no script (blue 0 / 10 / 50%), and the
Weakest-policy script makes them worse (policy-off wins 15 / 15 /
76.7%): policy as scripted here is a liability, recorded, not tuned
(balance tuning is out of M6 scope).

Formation-off exchange drops in mixed (0.17 to 0.09) and is flat
elsewhere; formation ablation now actually zeroes correction (it was
unwired before part 7). A file group with no order written now
expands to the legacy Advance default (Hold must be said out loud);
direct spawns with no order still hold rank. That fixed two
integration failures the merged stack carried (batch swap test,
sandbox pin scout).

## QoL part C: company scenarios winnable under orders (2026-12-31)

Mitchell could not win the squad/command scenarios. Measured on
the PR #64 top (`38891a4`) with plain `batch`, seeds 1-60, blue
win: company-mixed 0%, company-shield-archer 0%,
company-archers-hold 0% (50% at part 7; the playtest-fix commits
since moved it), company-naive-baseline 0%, and scripted-command
variants of each (warriors commit, shields advance, fire anyway)
also 0%. company-commander-synergy was already 80% blue (same
company both sides, coherent orders win) and is unchanged.
company-practice draws if nothing is ordered, as designed.

The retune is content only — compositions, levels, positions —
following Mitchell's shape: a few high-level commanded troops
protecting archers against many level 1s. No sim, view, class or
tuning numbers changed (scope guard above). Each playable
scenario now separates three arms, measured with plain `batch`
on variant files, 100 fights from seed 1, shipped tuning. "Hold"
is the shipped file uncommanded; "naive" is the same composition
with blue shields standing and no orders (the naive-baseline
pattern); "commanded" is one scripted good order set as the
starting orders/placement, a proxy for the decision the scenario
asks for, not for live timing:

| scenario | blue | red | hold | naive | commanded |
|---|---|---|---|---|---|
| company-mixed | 4 L5 shields, 4 L5 warriors, 6 L3 archers | 19 L1 warriors | 31% | 0% | 74% shields commit (85% all advance) |
| company-shield-archer | 5 L5 shields, 6 L3 archers | 12 L1 flank warriors | 9% | 0% | 66% shields advance to meet the flank |
| company-archers-hold | 4 L5 shields, 12 L3 archers | 18 L1 warriors | 22% | 0% | 64% widen both lines and fire anyway |
| company-guards-archers (new) | 5 L9/L7 shields, 2 L7 warriors, 6 L3 archers | 24 L1 warriors | 33% | 0% | 79% shields advance (90% commit) |

company-naive-baseline mirrors the new company-mixed composition
and reads 0% as shipped. company-commander-synergy reads 82%
blue at 100 seeds, unchanged. The scenario list groups
company-guards-archers under Squads & command and
company-commander-synergy under Measures (it was ungrouped);
fun-baselines lists the new scenario and the two company files
it was missing. Whether these are fun to command is Mitchell's
playtest; no gate box is ticked by these numbers.

## Close-out (2026-12-31, Mitchell)

Mitchell, after playtesting the command controls through the QoL
rounds above: "I think the controls are getting pretty good" and
"Lets start closing the milestone out" (2026-12-31). That is a
controls verdict for the ordering goal, recorded as his words. It
is not the both-seats-worth-playing verdict: the soldier-seat fun
box, contact agency, and controller controls (untested by Mitchell)
stay open below, honestly.

The stack merges on that word with these boxes still open, carried
as known issues / M7 inputs, not polished past M6's one goal
(ordering squads):

- Contact agency proxies: archer clears, warrior/shield/command do
  not; Mitchell's per-seat playtest still owed.
- Adoption ablation flat: no agency drop with adoption off.
- 500 perf: mixed-500 p99 over the 8.3 ms budget on this VM
  (KI-20261230-d).
- Placement presets not within 10% of hand placement.
- Command-seat action cap: scripted half measured, playtest half open.
- Controller command controls built, untested by Mitchell.

M7 First command is next. M4/M5 open boxes stay open and Mitchell's.
