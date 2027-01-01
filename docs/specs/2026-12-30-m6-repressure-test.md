# M6 re-pressure-test: revised design, same battles

2026-12-30. Mitchell asked to pressure test the revised design from
`2026-12-30-m6-squad-ai-research.md` against the same three battles as
`2026-12-30-m6-pressure-test.md`, see what improves and what gets worse,
and state plainly what approving the final plan means.

Same counting rules as the original: about 6 meaningful decisions a
minute is the bar; meaningful means two live options, visibly different
fight states within about fifteen seconds, information to choose on
purpose. Possessed seat and command seat counted separately. Approach,
contact, resolution minutes. This is paper, not evidence.

## What changed in the design being tested

- Orders are the only language: move-to (anchor, facing, width), hold
  rank, advance, fall back, charge/chase, fire at will / hold fire,
  shield wall. Same orders for player, squad AI, army AI.
- Squad is a command grouping: membership, anchor, current order,
  target policy. No role slots, no strategem behavior script.
  Composition effects emerge from placement.
- Intent adoption: player choices trump AI choices; AI accepts the
  choice as its own and accounts for it. Captain's order adopted
  wholesale; soldier's target adopted as fact, not copied by all.
- Individual execution quality: spacing, facing, lane discipline,
  verb timing, local target choice within policy.
- Player verbs: warrior dash-strike, shield brace-pulse/lane-shove,
  archer personal aim/arc/target.
- Command UI prototype: select squad, drag placement, order toggles.
- Cut: role slots, strategem-as-behavior, veteran callers/command layer
  (M7), army counter-picking, influence maps. Veterans stay in M6 as a
  localized aura, below (Mitchell, 2026-12-30).

## Battle A re-run: mixed squad vs charge, possess flank warrior

Setup unchanged: 6/6/6 mixed vs 20 charging warriors. Difference:
nobody assigned the warrior a flank slot; the commander dragged the
squad into a line, shields placed front, archers behind, warriors at
the ends because that is where they were placed.

| Minute | Possessed decisions | Command decisions |
|---|---|---|
| 1 approach | Where to stand relative to the line (edge wide, tucked, forward screen); when to show yourself vs stay hidden behind shields; first target as charge enters range; dash early to bait/spoil vs save it (4) | Drag placement width/facing; hold fire vs fire at will; advance vs hold rank; split warriors as own squad vs keep mixed (4) |
| 2 contact | Intercept spillers vs take from behind; dash-strike timing/angle; plug centre vs hold flank; shove lane; own target veteran vs wounded; cover archers vs save self; break to chase routers early vs stay (7) | Retarget policy to reserve; fall back vs stand; charge order for warriors only (3) |
| 3 resolution | Pursue vs hold; last targets; return to anchor vs loot ground (3) | Advance vs let leave; re-place line (2) |

Was possessed 2/6/2, command 4/2/1. Now 4/7/3 and 4/3/2.
Approach improves because position is the player's choice, not a slot
to occupy. Contact improves slightly. Command gains a real decision
(splitting squads) and a new burden (placement quality is now the
commander's fault, see worse list).

## Battle B re-run: shield+archer vs flank, possess shield

Setup unchanged: 6 shields, 8 archers, feint front, four flank left.
Difference: shield wall is an order the squad is under, not a slot;
the possessed shield can step, face, brace-pulse, lane-shove, and the
squad accounts for the gap instead of dragging him back.

| Minute | Possessed decisions | Command decisions |
|---|---|---|
| 1 approach | Brace-pulse timing against volleys; where on the line to stand (toward threatened end or centre); shield-wall facing adjustment as feint develops (3) | Placement width (wide thin vs narrow deep); rotate facing to refuse flank vs trust end; fire policy front vs flank watch (3) |
| 2 flank crisis | Step out vs hold; brace-pulse vs lane-shove; face flanker-on-archers vs flanker-on-you; stay out vs return; shove timing to open archer lane; give ground to shorten line personally (6) | Retarget archers to flankers; fall back to shorten; shield wall on/off to advance (3) |
| 3 static duel | Advance personally to provoke; lane-shove rhythm for archers; reposition to threatened end (3) | Advance to finish vs let leave; re-place (2) |

Was possessed 1/4/1, command 2/2/1. Now 3/6/3 and 3/3/2.
Contact minute now clears the bar, entirely on verb timing and
step-out rights. Approach and static minutes improve but still fail:
a shield in a missile duel is still mostly waiting, now with better
buttons. Honest read: revised design fixes the crisis, not the duel.
Battles starting nearer contact, or objectives that force movement,
remain necessary.

## Battle C re-run: archer #10 holding

Setup unchanged: 2 shields, 10 archers, hold ground, 16 advancing.
Difference: target policy is a default, not a cage; aim, arc, and
target are personal; breaking rank is adopted, priced positionally.

| Minute | Possessed decisions | Command decisions |
|---|---|---|
| 1 approach | Target choice (shield-man, archer behind, officer); flat vs lobbed arc; hold own fire for range/ammo vs loose; reposition within rank for lane; lead point (5) | Fire at will vs hold fire; placement depth; target policy priority (3) |
| 2 contact/break | Shoot sprinters vs policy target; arc over shields vs flat at sprinters; break early vs stay dressed; stop-and-loose vs keep running; nearest vs angle-cutter; spend last arrows vs save (6) | Release hold vs enforce; fall back order timing (2) |
| 3 running/resolution | Kite line; target picks; return to anchor vs keep distance; ammo spend (4) | Re-form vs keep kiting; advance (2) |

Was possessed 1/3/2, command 2/1/1. Now 5/6/4 and 3/2/2.
Biggest improvement in the test. Archer #10's arrow is now hers:
target, arc, timing, position. Approach nearly clears the bar.
Risk moves elsewhere: if personal target choice is always better than
policy, policy is dead and focus fire never happens (see worse list).

## Amendment: aura as a generic field, not a command layer

Mitchell, 2026-12-30: keep veterans in M6, not as a rung of command.
A veteran is a localized aura that improves morale and nearby rookies'
ability to follow orders. Rookies given an order do it badly; rookies
with a veteran in their midst, or all veterans, correct quickly and
perform the action. No veteran caller, no tactic triggers, no fourth
layer in M6; that stays M7 if it earns it.

Mitchell, same day: like everything else, the aura comes from stats
and skills. It could be charisma, or a skill, or an item like a
banner that generates it. Model the functionality, not the veteran.

So aura is a generic execution-quality field emitted by **sources**,
computed in `sim` from data, same for player-possessed and AI troops
(invariant 3). No private veteran code (invariant 5): "veteran" is
one source recipe among several, and a new way to inspire troops is a
new data row, not a new system. Source kinds in the prototype:

- **Charisma / leadership:** derived from CHA on the stat sheet
  (CHA already feeds nerve and command radius), scaled by level.
  A high-CHA rookie can steady a squad; a low-CHA veteran mostly
  steadies by example, below.
- **Level / experience:** the veteran recipe. Past a level/experience
  threshold in data, a troop emits a baseline field. Not by class.
- **Skill:** a named skill (e.g. a leadership or standard-bearer
  skill) adds or strengthens a source, priced like any skill.
- **Item:** a banner or standard carried, planted, dropped, or
  destroyed. The field follows the item's state, not the bearer's
  stats: carried it moves and can be dropped on death, planted it
  holds a position, destroyed or captured it ends.

**Source schema** (data, one row per source): emitter (troop, item,
planted point), radius and falloff curve, channels with strengths
(order latency, formation correction, target discipline, nerve,
recovery), stacking group, and end conditions (bearer death, item
dropped/planted/destroyed, skill condition). Channels are the same
derived fields the stat sheet already names, so gear and skills
modify aura strength through the same modifier path as everything
else, and the paused examine panel lists each source on the
character with its radius and channels, next to the other derived
stats. A troop receiving aura sees the total per channel and, in the
overlay, which sources contribute.

Starting values to prototype, all tuning data (veteran recipe):

- **Radius and falloff:** full strength within 8 m, linear falloff to
  zero at 16 m. Beyond that the veteran might as well not exist,
  which makes placement of veterans a command decision.
- **Order latency:** rookie base about 1.2 s from order landing to
  visibly obeying; full aura cuts it to about 0.4 s. All-veteran
  squads start near the floor without needing an aura source.
- **Formation correction:** steering back to anchor/width at up to
  2x rookie rate at full aura; re-dressing after casualties is where
  this shows.
- **Target discipline:** fewer target swaps off policy, tighter
  claimed-target accounting, volley timing held longer before
  breaking to personal targets.
- **Nerve:** morale checks and rout threshold improved, nerve
  recovery rate up to +50% at full aura. Nerve still degrades
  execution; it never confiscates player control.
- **Small stat bump, capped:** stamina and guard recovery up to +5%
  at full aura. Deliberately not damage or health: the aura makes
  rookies act like soldiers, it does not make them hit like veterans.
  Their own level still owns their stats.
- **Stacking cap:** within a stacking group, sources take the
  strongest plus 25% of the second, hard cap 1.5x a single full
  source. Parking three veterans in one squad is waste, by design;
  spreading them is the interesting choice. Different groups (a
  banner plus a veteran) may stack further only if data says so;
  default is one group for all morale sources, so a banner does not
  double a veteran for free.
- **Source loss shock:** when a source ends abruptly (bearer dies,
  banner falls or is destroyed), troops inside the radius take an
  immediate nerve dip and a brief latency spike (about 2 s) before
  settling to their unaided quality. Killing the veteran or dropping
  the banner is a tactic; protecting yours is a decision. A planted
  banner ending by capture shocks the side that lost it.
- **Player parity:** a possessed troop emits whatever sources their
  stats, skills, and carried items give them, no stronger. A rookie
  player character benefits from standing near a source exactly as
  an AI rookie does, which gives the soldier seat a reason to stay
  with the squad that is positional, not a leash. Picking up a
  dropped banner makes the player the source, with the target that
  paints on them.

What this buys the design: order quality becomes visible. The same
order given to rookies alone, rookies with a veteran, and veterans
reads differently on screen within seconds, which is the feedback
command seat needs and the reason to care who is in a squad before
muster exists. It also softens the basic-AI incompetence surface
without a strategem script rescuing anyone: competence is a source
standing there, killable, droppable, and placeable.

Risks and guards: aura as invisible stat soup (guard: overlay shows
aura radius and affected troops; latency/correction differences must
be visible in the prototype or the numbers grow until they are);
veteran as mandatory crutch making rookie squads useless (guard:
rookies alone still execute, badly and late, never refuse; gate
checks rookie-only arm completes orders); death shock cascade
routing a whole squad from one arrow (guard: dip capped, no chain
shock from shock-caused routs); stacking exploit (cap above).

**Paper counts delta, estimated.** Command seat gains about +1
meaningful decision in approach minutes (where the veteran stands,
spread vs concentrate) and +1 in contact when a veteran is threatened
or falls (protect, replace, or accept degradation). Possessed seat
gains at most +1 in contact (stay in aura vs break for the flank;
cover the veteran vs take the kill) and nothing in approach.
Revised possessed estimates: A 4/8/3, B 3/7/3, C 5/7/4. Contact
margins widen; approach still fails possessed, unchanged. These are
projections to falsify in prototype, not evidence.

**Metrics and ablation.** Order latency distribution, correction
time to dressed width after order/casualty, target swaps per minute
off policy, nerve recovery time, rout rate, all split by aura
exposure and by source kind. Ablation arms: aura on, aura off,
source present but field zeroed (separates the veteran's own fighting
from the field), source-killed-early scripted scenario for loss
shock, and **source swap**: veteran source replaced by a banner with
the same schema row, and by a high-CHA rookie, expecting the same
field and near-identical metrics. If the swap changes behavior, the
model has private veteran code hiding in it. If aura on/off does not
move latency and correction visibly, the mechanic is decoration and
gets cut or repriced before M7 builds on it.

## Delta table

Possessed seat, meaningful decisions per minute, minutes 1/2/3:

| Seat | Original | Revised | Bar |
|---|---|---|---|
| A flank warrior | 2/6/2 | 4/7/3 | 6 |
| B shield | 1/4/1 | 3/6/3 | 6 |
| C archer #10 | 1/3/2 | 5/6/4 | 6 |

Command seat:

| Battle | Original | Revised |
|---|---|---|
| A | 4/2/1 | 4/3/2 |
| B | 2/2/1 | 3/3/2 |
| C | 2/1/1 | 3/2/2 |

Verdict: contact minutes now clear the bar in all three seats.
Approach minutes improve everywhere, clear nowhere possessed.
Resolution improves, still below bar, excused only if approach is
shortened by design. The revised design passes the test the original
failed, conditional on verbs and adoption actually shipping, not
being cut as polish.

## What gets worse

1. **Command burden and placement micromanagement.** Drag placement
   makes the commander responsible for composition effects the
   strategem used to guarantee. Bad placement now looks like dumb AI
   but is player error; good placement every battle is RTS homework.
   Mitigation: sensible default placements per composition, one-drag
   presets; measure command actions per minute, cap the useful ones.
2. **Basic AI incompetence surface.** No strategem rescue: archers
   placed in front die in front. Target selection, friendly lanes,
   pursuit traps, wall facing are now execution-quality problems
   with no script hiding them. Five orders competent is the budget.
3. **Adoption incoherence.** Player archer's target adopted as fact
   must not waste 19 bows; captain's formation adopted wholesale
   must not strand the army plan. Two adoption semantics (fact vs
   order) is a rule players and code must both keep straight.
4. **Order spam.** If re-issuing orders is free and optimal, command
   seat becomes clicking, not deciding. Orders need commitment:
   changing order costs time/cohesion, troops execute current order
   until new one lands.
5. **Seat-switching confusion.** Possess, command, possess another:
   whose order stands, what did the AI adopt while you were gone.
   Needs visible order state per squad and adoption feedback.
6. **Composition emergence is fragile.** Shields front because placed
   there; after casualties and movement, emergence decays. Without
   slots, re-dressing is steering quality, and conga line risk moves
   from slot-chasing to anchor-chasing.
7. **Focus fire may die.** Personal target choice beating policy
   always means policy decorative, focus_share low, inherited-target
   performance cheat buys less. Policy must pay: volley timing,
   claimed-target accounting.

## New failure modes and guards

| Mode | Guard | Metric |
|---|---|---|
| Adoption incoherence | Fact vs order semantics; claimed-target accounting | Overkill share; bows on player target |
| Order spam | Order commitment/cohesion cost | Orders per minute vs outcome delta |
| Placement micro | Preset placements; drag is optional refinement | Command actions/min; time in command UI |
| Basic AI incompetence | Execution-quality budget; naive baseline arm | dead_share, casualty exchange vs baseline |
| Seat-switch confusion | Visible order/adoption state; overlay | Playtest: player explains current orders |
| Emergence decay | Steering re-dress; anchor discipline | ally_spread; dressed width over time |
| Policy death | Volley/policy payoff | focus_share band 0.40-0.85 |

Original falsification bars stand, plus: command actions at most
about 8 meaningful a minute (above is micro), adoption ablation must
show agency drop with adoption off (else invariant is decoration),
placement preset must reach within 10% win rate of hand placement in
scripted tests (else command seat is homework).

## The final plan, plainly

Approving this means agreeing to build, as M6:

**In scope**
1. Orders as the only command language, same for player and AI:
   move-to with anchor/facing/width, hold rank, advance, fall back,
   charge/chase, fire at will/hold fire, shield wall.
2. Squads as command groupings: membership, anchor, order, target
   policy. No role slots, no strategem scripts.
3. Intent adoption invariant, fact vs order semantics, tested by
   possessing troops and doing the wrong thing.
4. Individual execution quality replacing macro AI: spacing, facing,
   lanes, verb timing, local target within policy.
5. Player verbs: warrior dash-strike, shield brace-pulse/lane-shove,
   archer personal aim/arc/target. These are load-bearing for the
   agency numbers, not polish.
6. Command UI prototype: select, drag placement with presets, order
   toggles, overlay showing order/adoption state.
7. Aura as generic execution-quality field from sources (CHA/leadership,
   level/experience veteran recipe, skills, items like a banner):
   source schema with radius/falloff/channels/stacking group/end
   conditions, order latency, formation correction, target discipline,
   nerve recovery, capped recovery bump, source-loss shock, player
   parity, examine panel listing sources. No private veteran code,
   no veteran command or caller layer.
8. One-squad-vs-one prototype first, three compositions as data,
   possess-each-seat, ablations adoption/policy/formation/aura,
   agency retest against bars, 500 perf proof, naive baseline.

**Out of scope**
- Veteran callers, tactic triggers, and fourth command layer (M7).
  The aura above is in; veteran-as-commander is out.
- Army counter-picking AI; enemy orders scripted.
- Role slots, strategem-as-behavior, influence maps, terrain.
- Campaign, muster/hiring, new classes.
- Tuning to balance bands; numbers recorded, tuning later.

**Gate**
- Contact-minute agency at bar for warrior, shield, archer seats in
  prototype playtest; Mitchell possesses archer #10 and shield.
- Adoption ablation shows the invariant matters.
- Squad arm not visibly dumber than naive baseline; 500 perf holds.
- Command seat playable: placement presets competent, order spam
  not optimal.
- Mitchell says soldier seat and command seat are each worth playing.
- Aura visible: same order to rookies alone vs rookies with a source
  vs all veterans reads differently within seconds; aura ablation
  moves latency/correction metrics; source swap (veteran vs banner
  vs high-CHA rookie, same schema row) gives the same field;
  rookie-only arm still executes orders, badly and late, never refuses.

**What the prototype proves or falsifies**
Whether seat-switching works with one order language, whether verbs
plus adoption give soldier seats decisions, and whether basic orders
executed competently beat macro AI cleverness. It does not prove
army-scale command, veteran command, or campaign. It does prove
whether aura-driven execution quality reads on screen, and whether
sources really are interchangeable data.

**Parts, decomposition-map shape**
Part 1 interfaces (Order, Squad, Anchor, TargetPolicy, adoption
events, AuraSource schema and AuraField snapshot, overlay snapshot);
parallel: orders
execution, formation steering, aura field, command UI, overlay;
then possess/verbs, scenarios, measurement. Coordinator integrates, never implements. Reviewer and
measurement subagents in parallel per convention.

**Decisions still Mitchell's**
- Approve revised M6 as above, or amend scope.
- Approach minutes: shorten battles to start nearer contact, or
  accept approach as command-seat time.
- Squad size and composition presets for prototype.
- Whether command UI is prototype-grade or milestone-grade.
- Merge timing for PR #57 docs; nothing here merges itself.
