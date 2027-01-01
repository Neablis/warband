# M6 pressure test: squads, strategems and the agency bar (paper only)

Status: paper pressure test, 2026-12-30. Nothing here is built, and writing it is not approving a
build. It tests Mitchell's M6 design against one question before any code: **does the player still
have enough to decide, once the squad is doing the thinking?**

The short answer, argued below: **not yet, on paper.** In the three battles walked minute by
minute, meaningful decisions clear the bar of about 6 a minute only in the contact minute of the
mixed-squad battle. The shield slot and the tenth-archer slot fail in every minute, for the same
reason M5 already named: those slots have a place to stand and a verb to repeat, but too few
moments where a different choice changes the fight. The design is not wrong; it is incomplete in
a specific, fixable way. Section 7 names the four changes that close the gap on paper, and
section 8 turns them into numeric bars a prototype either clears or does not.

## 1. The design being tested

Mitchell's design, restated so the test has a fixed target:

- **Army > Squad > troops.** A squad is a mix of archers, shields and warriors. Command runs
  Army > Squad > Veteran > Individual: orders and intent flow down, each level narrowing them.
- **Roles come from composition, not from troop type alone.** An all-archer squad kites. In an
  archer-and-shield squad, the archers stand behind the shields. The same archer behaves
  differently because of who else is in the squad. The squad's behavior pattern is its
  **strategem**, chosen from composition (and orders), not picked per soldier.
- **Inherited squad target.** The squad picks one target; members inherit it. Twenty archers cost
  one target check, not twenty. This is a performance cheat and a behavior statement at once:
  the squad fights as one thing with one intent.
- **Strip the macro individual AI.** The current per-soldier cleverness goes. What remains is
  dumb primitives: move to a slot, face a direction, strike or shoot the inherited target when
  in range and arc, brace, fall back. All intelligence lives at squad level and above.
- **A solo troop is a squad of one.** Same code path, same strategem selection, but an
  all-my-type strategem for one is worse than being part of a mixed squad. Solo is legal and
  sometimes right; it is not the strong default.

The two named risks: **dumb inefficient squads** (the squad layer makes troops visibly stupider
than the macro AI it replaces) and **the boring archer #10** (you possess one member of a
well-run squad and there is nothing for you to do that the squad was not already doing).

### What M5 handed us

The M5 playtest verdict is the ground this stands on:

- **Archer: kinda fun.** Shoot-and-run is too easy, the arc needs work, ammo runs out quick.
- **Warrior: wiped.** Worse than shield, cannot close on archers. Needs to be versatile, deadly,
  quick, with positional mobility.
- **Shield: only stands in front of archers.** Needs an active mechanic.

M6 does not get to assume these away. If the squad layer makes the shield's one job automatic
(stand in the front slot), it takes the last decision the shield player had. If the inherited
target aims the archer, it takes the archer's. The battles below watch for exactly that theft.

## 2. How this test counts

**Agency bar: about 6 meaningful decisions a minute**, sustained, not just in the best minute.
One every ten seconds. That is the standard the design is held to here.

A decision is **meaningful** when all three hold:

1. There are at least two live options a reasonable player might pick.
2. The options lead to visibly different fight states within about fifteen seconds.
3. The player has the information to choose on purpose, not by coin flip.

A decision is **filler** when it fails any of those: re-issuing the order the squad is already
following, shooting the only target in arc, walking back to the slot the strategem assigned,
tapping a verb off cooldown because there is nothing else to press. Filler is not worthless
(feel matters, and M5's archer was kinda fun partly on filler), but it does not count toward
the bar.

Assumptions for the walk-throughs, stated so they can be argued with:

- Battles run about three minutes of contact-relevant time. Minute 1 is approach and first
  exchange, minute 2 is contact and crisis, minute 3 is resolution (break, rout, or grind).
- The player possesses one squad member and can also issue squad-level orders (anchor, target
  priority, strategem override) — the Army > Squad > Veteran > Individual chain with the player
  sitting at two rungs at once. Where a decision exists only because of that double seat, it is
  marked *(command)*; a pure possess-one-soldier mode would not have it.
- Squad size about 12–20. Enemy squads use the same rules (invariant 3: same commands for
  player and AI).
- Verbs are the M5 set plus the obvious squad-era ones: strike, shoot, brace, shove, dash.
  No new class mechanics are assumed unless section 7 proposes them as a fix.

## 3. Battle A: mixed squad against a charge

**Setup.** Player squad, 18: 6 shields, 6 warriors, 6 archers, mixed strategem (shields front,
archers behind, warriors on the flanks of the formation). Enemy: 20 warriors charging across
open ground. Player possesses a warrior on the right flank slot. This is the design's best case:
every type present, every role distinct, a clear threat with a clear clock.

| Time | What happens | What the player decides |
|---|---|---|
| 0:00 | Squads sight each other at bowshot-plus. Enemy anchor drives straight at us. Our strategem sets slots; archers inherit the enemy squad's front-rank warrior as target. | Anchor placement: hold the slight rise or give ground to stretch the charge *(command)*. Target priority: front rank, or the enemy veteran two ranks back *(command)*. |
| 0:20 | First volley. Charge keeps coming; arrows thin the front rank but do not slow it. | Hold fire for a closer, denser volley (ammo is quick to spend, per M5) or keep shooting *(command)*. Own slot: stay dressed on the flank or edge wide for a better intercept angle. |
| 0:40 | Charge is 30 metres out. Shields brace. Our warriors are the only mobile piece. | Commit warriors forward to meet the charge early, or hold them as the counter-punch *(command)*. Which flank the possessed warrior covers: stay right, or cross behind the shields to the thinner left. |
| 1:00 | Contact. Shields take the hit; the line bends but holds. Enemy warriors pile onto the shield slots; a few spill around the right end — toward the player. | Intercept the spillers or let them come to the archers and take them from behind. First verb timing: dash-strike the lead spiller now, or save the dash to escape if the line folds. |
| 1:20 | The shield line is losing the shove war in the centre. Two shields down. Archers still shooting the inherited target — now a warrior already engaged with our centre, arrows landing in a melee. | Retarget archers to the unengaged enemy reserve *(command)*, or trust focus fire. Break formation: leave the flank slot to plug the centre, accepting the right end opens. |
| 1:40 | Enemy veteran commits; enemy morale is fine, ours wavers. The charge's momentum is spent; it is a grind now, and grinds favour numbers. They have numbers. | Fall back by bounds to the rise *(command)* or stand and trade. Shove timing to open a lane for the archers to displace. Own target: veteran (risky, decisive) or the wounded warrior in front of you (safe, slow). |
| 2:00 | Whichever way minute 2 went, the fight is decided in shape: either their charge broke on the shields and the warriors are harvesting, or our centre is open and the archers are running. | Pursue or hold the squad together *(command)*. In the bad branch: cover the archers' retreat personally or save yourself for the rally. |
| 2:30 | Resolution. Remaining decisions are mop-up: chase routers, re-dress slots, pick the last targets. | Mostly filler, unless a second enemy squad appears — which is a different battle. |

**Reading.** Minute 2 is genuinely rich: intercept, break formation, retarget, verb timing,
target selection, fall back or stand. That is the design working — the squad holds the shape so
the player's deviations matter. Minute 1 is thinner than it looks: half its decisions are
*(command)* decisions, and if the player is only possessing the warrior, minute 1 is standing in
a slot watching arrows. Minute 3 decays, as resolution minutes do; the bar should not demand
6 a minute from a mop-up, but the design should not pretend minute 3 is agency either.

## 4. Battle B: shield-and-archer squad against a flank

**Setup.** Player squad, 14: 6 shields, 8 archers, no warriors. Strategem: shield line front,
archers behind. Enemy: 10 warriors and 6 archers; the warriors feint at the front while four of
them swing wide around our left. Player possesses a shield, second from the left end. This is
the M5 shield problem with a squad around it: the strategem's whole plan for the player is
"stand here."

| Time | What happens | What the player decides |
|---|---|---|
| 0:00 | Enemy archers open up; our shields brace, our archers answer. Inherited targets both sides: archer squads trading over the shield line. | Almost nothing. Brace is already on. The *(command)* decisions (anchor, target priority) exist but the possessed shield has none. |
| 0:25 | Enemy warriors advance on the front, shields up, slow. The wide four are visible if the player looks left. | Call the flank: rotate the anchor to refuse the left *(command)* — but rotating opens the front to their archers. Or trust the end shield to handle it. This is the minute's one real decision, and it is a command decision. |
| 0:50 | Front warriors reach the shield line. Shove war starts. The flank four are 20 metres from our left end, angling for the archers. | Brace timing against the first heavy blows. Step out of slot toward the flank (breaking the line the archers are hiding behind) or hold slot and let the end shield take 4-on-1. |
| 1:15 | Flankers hit the left end. If the player stepped out, it is 2 shields against 4 warriors with archers shooting over them. If not, the end shield is down and warriors are among the archers. | Shove to make space, or brace and absorb. Which flanker to face: the one on the archers or the one on you. Shout the retarget: archers onto the flankers at point blank *(command)*, accepting the front goes unsuppressed. |
| 1:40 | Crisis resolves one way or the other. Front line is still a shove war; nobody has died there. | Re-dress into slot or stay out as a free shield. Fall back the whole squad to shorten the line *(command)* or hold ground. |
| 2:00 | If the flank held: the enemy has spent its idea and the battle becomes an archer duel over a static shield line — the exact M5 picture, "shield only stands in front of archers," now with better posture. If it did not hold: rout or desperate stand. | In the held branch: nearly nothing, for a full minute. Brace, watch arrows, wait for ammo or nerve to decide it. |
| 2:30 | Enemy nerve or ammo gives out first, or ours does. | Advance the line to finish it *(command)*, or let them leave. |

**Reading.** This battle fails the bar in every minute for the possessed shield, and the failure
is structural, not tuning. The strategem assigns the shield a slot and the slot is the job.
The one crisis (the flank) creates a burst of real decisions around 0:50–1:40, and even there,
two of the best ones are *(command)* decisions. A player who only possesses the shield — the
career-soldier fantasy, half the game's heart — spends most of the battle as scenery with a
brace button. M5 said the shield needs an active mechanic; M6 as designed makes the shield's
passivity *more* correct, because leaving your slot now also breaks the formation the archers
depend on. That is the single clearest agency failure in this test.

## 5. Battle C: player is archer #10, holding

**Setup.** Player squad, 12: 2 shields, 10 archers. Strategem: archers in two ranks behind a
token shield pair, holding a position (the squad is ordered to hold; kiting is off the table
because the ground matters). Enemy: 16 mixed, advancing under their own shields. Player
possesses archer #10, back rank, right side. This is the named risk in its purest form: nine
other archers are doing exactly what the player is doing, aimed by the same inherited target.

| Time | What happens | What the player decides |
|---|---|---|
| 0:00 | Enemy at long range, shields up. Squad target: enemy front-centre. All ten archers loose on the strategem's cadence. | Shoot the inherited target (filler: no alternative is better) or hold for range. Ammo discipline is a *(command)* decision; archer #10 holding fire alone changes nothing measurable. |
| 0:30 | Enemy closes. Arrows are landing on shields; the arc is flat and the shields eat it. M5: the arc needs work. | Aim choice — if it exists. As designed, it does not: the inherited target plus a fixed arc means the player's arrow is identical to the other nine. This is the minute where the design most needs a personal lever and has none. |
| 0:55 | Enemy warriors break from behind their shields and sprint the last stretch. Range collapses. | Target override: the sprinters, not the inherited shield-man — if the player is allowed one. As designed, the inherited target is the squad's and the individual inherits it; archer #10 keeps shooting the shield while warriors arrive. |
| 1:20 | Contact at the token shields. Two shields cannot hold 16. The strategem wants to kite; the hold order forbids it. Something gives: either the squad breaks formation and runs (order disobeyed by survival) or it stands and dies in place. | Break early on your own: leave the rank, gain distance, keep shooting from the flank — the squad-of-one strategem, worse but alive. Or stay dressed and trust the squad to break together. This is a real decision, and it arrives once. |
| 1:45 | Running fight. Archers kiting in a loose body, warriors chasing. Shoot-and-run, which M5 found too easy. | When to stop and loose versus keep running. Which pursuer to shoot: nearest, or the one cutting the angle. Genuinely the archer's best minute — and it is the minute where the squad has stopped mattering and everyone is a solo. |
| 2:15 | Enemy either breaks off (we held long enough) or catches the squad against the ground it was holding. | Re-form on the anchor or keep kiting *(command)*. Last arrows: spend them or save for the walk home. |
| 2:40 | Resolution. | Mop-up filler. |

**Reading.** Archer #10 fails the bar too, but differently from the shield. The shield has no
decisions because its job is a place. Archer #10 has no decisions because its job is a target,
and the target is inherited. The inherited-target cheat is doing double duty: it saves the
performance and it deletes the archer's one personal skill — choosing what to shoot and how.
Note the irony at 1:45: the archer's agency returns exactly when the squad dissolves. A design
whose best archer minute is "the squad stopped working" has the incentive backwards, and
players will learn to break formation on purpose. That learning is the boring-archer-#10 risk
arriving by the back door.

### Slot variants: warrior and shield in the other battles

The three battles each possess one slot. Swapping the possessed slot changes the verdict less
than the composition does:

| Battle | Possess warrior | Possess shield | Possess archer |
|---|---|---|---|
| A: mixed vs charge | Best seat in the design (walked above). Mobility plus a flank slot plus break-formation payoff. | Centre shield: brace, shove timing, hold-or-give-ground. Richer than Battle B because the charge makes the line bend, but still slot-bound; about 4 meaningful a minute in contact, 1–2 before it. | Behind a working shield line with a charging target: the inherited target is correct and obvious, so aiming is filler; agency is hold-fire timing and the retarget call. About 3–4 a minute. |
| B: shield+archer vs flank | No warrior slot exists — which is itself the finding. A composition with no mobile piece gives the player no mobile seat, and the flank crisis can only be answered by breaking the one formation there is. | Walked above. Fails. | Archer behind the line: shoot the front (filler), or notice the flank early and pre-aim the left — a real decision the inherited target currently forbids. The flank minute is good if override exists, empty if not. |
| C: archer #10 holding | No warrior slot; the two shields are the only melee. Possessing one is Battle B's problem compressed: brace, die in place or break the hold order personally. | As left. | Walked above. Fails until the squad dissolves. |

Pattern: **agency follows mobility and target choice, and the strategem assigns both away from
exactly the slots that need them.** Warriors keep theirs because their slot is a flank and their
verb is positional. Shields lose theirs to the slot; archers lose theirs to the inherited
target. Any fix has to give those two slots a personal lever that works *inside* the formation,
not only by leaving it.

## 6. The decision table

Every player decision from the three walk-throughs, counted per minute. *(command)* decisions
are counted separately because they belong to the commander seat, not the possessed soldier;
the bar is judged on the possessed seat, with command shown so the double-seat total is visible.
Filler is listed, not hidden: a minute full of filler feels busy and still fails.

### Battle A — mixed squad vs charge, possess flank warrior

| Minute | Meaningful (possessed) | Meaningful *(command)* | Filler | Verdict vs 6/min |
|---|---|---|---|---|
| 1 (approach) | Edge wide vs stay dressed; cover right vs cross to left (2) | Anchor on rise vs give ground; target front rank vs veteran; hold fire vs keep shooting; commit warriors early vs hold (4) | Loose on cadence; walk to slot; re-face (3) | Possessed 2 — **fail**. Double seat 6 — pass, barely |
| 2 (contact) | Intercept spillers vs take them from behind; dash now vs save; break formation to plug centre vs hold flank; shove lane timing; own target veteran vs wounded; cover archers vs save self (6) | Retarget archers to reserve; fall back by bounds vs stand (2) | Strike whoever is in arc; re-dress slot (2) | Possessed 6 — **pass**. The design's best minute |
| 3 (resolution) | Pursue vs hold together; last target picks (2) | Advance vs let them leave (1) | Chase routers; re-dress; loose at stragglers (3) | 2 — fail, but resolution minutes are excused if minutes 1–2 pass. Minute 1 does not |

### Battle B — shield+archer vs flank, possess shield

| Minute | Meaningful (possessed) | Meaningful *(command)* | Filler | Verdict vs 6/min |
|---|---|---|---|---|
| 1 (approach) | Step out toward flank vs hold slot (1, late in the minute) | Rotate anchor to refuse flank vs trust end shield; target priority (2) | Brace on; watch volleys; shuffle in slot (3) | Possessed 1 — **fail badly** |
| 2 (flank crisis) | Step out vs hold (if not already); shove vs brace; face flanker-on-archers vs flanker-on-you; stay out vs re-dress (4) | Retarget archers to flankers; fall back to shorten line (2) | Shove off cooldown; re-face (2) | Possessed 4 — **fail**, closest approach |
| 3 (static duel) | Advance with line vs stay braced (1) | Advance to finish vs let them leave (1) | Brace; watch arrows; wait on ammo/nerve (3) | 1 — **fail**. The M5 shield picture, unchanged |

### Battle C — archer #10 holding

| Minute | Meaningful (possessed) | Meaningful *(command)* | Filler | Verdict vs 6/min |
|---|---|---|---|---|
| 1 (approach) | Hold own fire vs loose (weak: one bow of ten) (1) | Hold fire for range; target priority (2) | Loose at inherited target on cadence; stand in rank (2) | Possessed 1 — **fail badly** |
| 2 (contact, break) | Break early solo vs stay dressed; stop-and-loose vs keep running; shoot nearest vs angle-cutter (3) | Release the hold order vs enforce it (1) | Loose at inherited target while warriors close (1) | Possessed 3 — **fail** |
| 3 (running fight / resolution) | Kite line choice; last arrows spend vs save (2) | Re-form vs keep kiting (1) | Loose at pursuers; run (2) | 2 — **fail** |

### Verdict

| Seat | Minute 1 | Minute 2 | Minute 3 | Sustained |
|---|---|---|---|---|
| A: flank warrior | 2 | 6 | 2 | Passes only in contact |
| B: shield | 1 | 4 | 1 | **Fails** |
| C: archer #10 | 1 | 3 | 2 | **Fails** |
| Any seat, double-seat with command | 3–6 | 4–8 | 2–3 | Passes in contact, fails approach |

Two honest conclusions. First, **the commander seat is carrying the design.** If M6's fantasy is
"you are the veteran who also calls the squad," the numbers are close to workable. If the
fantasy includes the career soldier who only possesses one body — and the game's heart says it
does — the shield and archer seats fail as designed. Second, **approach minutes fail
everywhere.** Before contact, the strategem has already made every decision worth making, and
the player watches it be right. Either approach needs its own decisions (scouting, anchor
games, feints the player can answer) or battles need to start closer to contact. Pretending the
approach minute counts is how the bar gets gamed.

## 7. Where agency fails, and the design change that fixes each

Four changes, each aimed at a named failure above. None of them re-adds macro individual AI;
all four are player-facing rights and payoffs layered on the dumb primitives.

1. **Player override rights (fixes Battle C minute 1–2, Battle B's archer).** The possessed
   member may override the inherited target for themselves, at a cost: override arrows are
   unaided (no squad focus bonus), and the override decays back to the inherited target after
   a few seconds unless renewed. The squad keeps its one target check; the player buys target
   choice with effectiveness. Same right, smaller, for slots: the possessed member may leave
   slot without the strategem dragging them back, but the slot stays empty and the formation
   is visibly weaker for it. Override is a right with a price, not a mode.
2. **Aim and arc choice (fixes Battle C minute 1, M5's arc complaint).** The possessed archer
   picks flat or lobbed arc and a lead point; AI archers use the strategem's arc. Flat is fast
   and shield-eaten; lobbed drops behind shields but is slow and ammo-hungry in effect (more
   misses). This makes archer #10's arrow different from the other nine on every shot, which is
   the whole complaint. It also gives the shield something to read: lobbed arcs overhead are
   information.
3. **Break-formation payoff (fixes Battle A minute 2's incentive, Battle C's backwards
   lesson).** Leaving slot must sometimes be *right*, measurably: flank and rear strikes from
   outside the formation carry the opening bonus, intercepting a flanker before it reaches the
   archers is worth more than the slot you left, and returning to slot is fast and rewarded
   (formation integrity restores a guard or nerve trickle). The point is a rhythm — dressed,
   break, return — instead of two stable states (dressed and bored, broken and free) where
   broken wins.
4. **Verb timing as the shield's active mechanic (fixes Battle B, M5's shield verdict).** The
   shield needs a timed verb with a window and a whiff cost: brace-pulse that negates and
   shoves if it meets a heavy blow inside its window, and leaves the shield open if it does
   not; or a lane-shove that opens a firing lane for the archers behind for two seconds. Either
   turns "stand in front" into "read the blow, answer it," several times a minute, without
   leaving the slot. The warrior gets the matching treatment M5 asked for: dash-strike with
   positional payoff (arrive on a flank, not just arrive), so closing on archers is a timing
   and angle problem instead of a stat check the warrior loses.

Projected counts with all four, stated as a projection and not evidence: Battle A possessed
4 / 7 / 3, Battle B 3 / 6 / 3, Battle C 4 / 6 / 4. Approach minutes still do not clear 6 for
the possessed seat; that gap is closed by starting battles nearer contact or by approach-phase
command decisions, and the prototype should say which. If the projection is wrong, section 8 is
how we find out cheaply.

## 8. Dumb-squad failure modes

The other named risk: squads that are visibly stupider than the macro AI they replace. Each
mode below is a way the dumb primitives plus one inherited target produce behaviour a player
reads as broken. For each: the mechanism, what the player sees, the cheap guard, and the metric
that catches it if the guard fails.

| Failure mode | Mechanism | What the player sees | Cheap guard | Caught by |
|---|---|---|---|---|
| **Conga line** | Slot movement is "walk to slot"; when the anchor moves or turns, members path in file through each other's slots, arriving one at a time | The squad snakes around corners and through gates, front member fighting alone while the tail is still turning | Slots move with the anchor as a rigid frame; members steer to their slot in the frame, not to a fixed point, and the anchor's turn rate is capped by squad width | `ally_spread_metres` spiking during turns; time-to-dressed after a turn order |
| **Inherited-target trap** | The squad target dies, routs, or becomes unreachable (behind a wall, out of arc) and re-acquisition only happens on the squad's slow tick, or picks the same class of bad target again | Twenty archers shooting a corpse's position, or a shield-man they cannot hurt, while warriors eat them | Re-acquire immediately on target death/rout; target validity (reachable, in arc, not fully shielded) is part of the one check, not an afterthought | `focus_share` near 1.0 with near-zero damage; shots at invalid targets per minute |
| **Grinder march** | Anchor drives at the enemy anchor; slots are rigid; nobody's primitive says "stop, this is a bad trade" | The squad walks in formation into a killing ground and dies dressed, ranks perfect | Strategem carries a stop condition (range band, casualty rate, nerve) that halts or falls back the anchor; halting is a squad decision, not per-soldier fear | `win_over_passive` and casualty exchange vs the naive baseline (section 10); deaths while dressed and unengaged |
| **No split fire** | One inherited target means one victim; overkill on a dying target while three others advance untouched | Ten arrows into one warrior, nine wasted; the other chargers arrive at full health | The inherited target is a *priority*, and members whose shot would be pure overkill (target below one arrow of health, already covered by N shooters) take the next target in the squad's short list. Still one acquisition pass, a list instead of a point | Overkill share of damage; `focus_share` above the band in section 9 |
| **Slot rigidity** | Slots are absolute; a shield whose slot is in a fire lane or a warrior whose slot faces a wall stays, because the primitive is "be in slot" | Troops standing in obvious death, or facing empty ground while the fight is two metres left | Slots are relative and soft: a member may offset within a small radius for cover, arc or a local threat without leaving the formation; the strategem reassigns slots when composition changes (deaths) instead of leaving holes | Deaths of members in slot with no enemy in their arc; hole-in-formation time after a death |
| **Veteran override thrash** | Army, squad and veteran layers each re-issue intent on their own tick; the individual primitive obeys the newest, so orders flip-flop | The squad advances, halts, advances; archers swap targets every second; nobody commits | One writer per field with precedence Army > Squad > Veteran > Individual, plus hysteresis: an intent stands for a minimum dwell unless its target dies or a higher layer overrides. Overrides are events, not polls | Intent changes per squad per minute; `verb_switches_a_minute` spiking without contact |
| **Retreat cascade** | One squad's fall-back moves its anchor through a friendly squad; slots interpenetrate; nerve reads the rout next door; the second squad breaks, and so on | One beaten squad unzips the whole army, formations dissolving into a crowd running through each other | Fall-back anchors route to a rally point that does not cross friendly anchors; nerve from a routing neighbour is damped if your own squad is dressed and unengaged. Squads are the unit of nerve, not just of movement | Routs per battle vs baseline; `ally_spread_metres` collapse during fall-back |

Two of these deserve emphasis because they are the design's own cheats biting back. The
inherited-target trap and no-split-fire are the same cheat seen from two sides: one target
check is cheap precisely because it refuses to notice that the target stopped mattering or
stopped needing ten arrows. The guard in both cases keeps the cheat (one acquisition pass per
squad) and spends a little of the savings on a short priority list and validity checks. If even
that is too much, the honest fallback is per-member targeting for archers only, and the
performance proof in section 10 says what that costs at 500.

## 9. Falsification criteria for the prototype

Bars are set before building, so the prototype can fail. Metrics are the ones being added
(`consequential_a_minute`, `turret_share`, `verb_switches_a_minute`, `ally_spread_metres`,
`focus_share`) plus the existing set (`dead_share`, `decisions_a_minute`, `win_over_passive`,
`moments`). Where a metric's exact definition is still being settled in its own work, the bar
here is on the plain-language quantity; the definition must be fixed before the run, not after
seeing the number.

| Quantity | Bar | If it misses |
|---|---|---|
| `consequential_a_minute`, possessed seat, contact minutes | Median at least 6 across the three battle scenarios, each slot | The agency claim fails. Do not tune around it; the missing decisions are structural (section 7) |
| `consequential_a_minute`, approach minute | At least 3 possessed, or battles start nearer contact by design | Approach is dead time; shorten it rather than decorating it |
| `turret_share` (share of possessed time stationary, shooting/braced, no decision pending) | At most 0.35 for archer and shield seats | The seat is a turret. Archer #10 or the static shield is back |
| `verb_switches_a_minute` | Between 2 and 12 in contact: below is one-verb spam, above is thrash | Below: verbs lack timing value. Above: override thrash (section 8) |
| `focus_share` (share of squad damage on the inherited target) | Between 0.40 and 0.85 | Above: no-split-fire / target trap. Below: the inherited target is decorative and the cheat buys nothing |
| `ally_spread_metres` | Squad spread stays within 1.5x its dressed width except during ordered fall-back | Conga line or dissolution; formation is not holding |
| `dead_share` | No worse than the naive baseline (section 10) on the same seeds | Squads made troops stupider in a way players will see |
| `decisions_a_minute` (all decisions, incl. filler) | Reported, not barred; the gap to `consequential_a_minute` is the filler rate | A wide gap with a passing consequential count means busywork is carrying feel; note it, do not celebrate it |
| `win_over_passive` | A passive player (possess, never decide) wins at most 0.35 of seeds the deciding player wins | The squad plays itself; possession is spectating |
| `moments` (player-caused openings/kills per battle) | At least 3 per battle for each possessed slot | The player is not causing the fight's turning points, whatever the decision count says |
| Slot parity | No possessed slot's consequential rate below 60% of the best slot's, same battle | One seat is the boring seat; composition is assigning agency away (section 5) |
| Solo vs squad | Squad-of-one loses the mirror match-up to a mixed squad of equal cost, but wins sometimes (0.15–0.40 of seeds) | Above: solo is the strong default and squads are a tax. Below: solo is a trap option |
| Perf at 500 (section 10) | p95 sim step at most 8 ms, release, alone on the machine; target acquisitions at most 1 per squad per decision tick | The inherited-target cheat is not paying for itself |

Any single miss is a finding, not a tuning note. Two or more misses in the agency rows
(consequential, turret, moments, slot parity) falsify the design as specified and send it back
to section 7's changes — or to Mitchell, if the changes are already in.

## 10. Cheapest prototype slice

The smallest build that can fail the bars above. One squad against one squad, three compositions
as data, no army layer, no campaign, no new content beyond scenarios.

**In:**

- One friendly squad, one enemy squad. Compositions from scenario data: mixed (Battle A),
  shield+archer (Battle B), archer-heavy holding (Battle C), plus the mirror for solo tests.
- Formation slots in an anchor frame: slot per member by type and composition, anchor position
  and facing, soft-slot offset radius.
- Strategem selection from composition: kite (all-archer), screen (archer+shield), mixed line.
  Selected once at spawn and on composition change, not per tick.
- Inherited squad target: one acquisition per squad per decision tick, short priority list,
  validity checks, immediate re-acquire on death/rout.
- Dumb primitives only: move to slot, face, strike/shoot inherited target in range and arc,
  brace, fall back to anchor. The macro individual AI is switched off in these scenarios, not
  deleted — the baseline needs it (below).
- Possess any member; player override rights, aim/arc choice, break-formation payoff and verb
  timing from section 7, each behind its own flag so they can be ablated one at a time.
- The overlay (below) and the metrics, wired to these scenarios.

**Out:** army layer and multiple friendly squads, veteran promotion and the veteran rung as
anything but a flag on one member, nerve changes beyond what exists, terrain, new troop types,
game-mode integration. If the slice needs any of these to pass, that is a finding about the
design's cost, recorded as such.

### Visualizer overlay spec

The overlay is how dumb-squad failure modes get seen instead of argued about. View-only
(invariant 2): `sim` exposes a read-only snapshot; the overlay draws it and holds no rules.

- **Slots:** ghost marker at each member's slot in the anchor frame, tether line to the member
  when displaced beyond the soft radius. Empty slots (death, break-formation) drawn hollow.
- **Anchor:** cross at anchor position, facing wedge, dressed-width outline of the formation.
- **Target lines:** one thick line per squad, anchor to inherited target; thin lines member to
  actual target only when a member is off the inherited target (override or split fire), so
  deviation is visible at a glance. Invalid target (dead, unreachable) flashes the line red
  for the tick it persists — the target trap should be impossible to miss.
- **Strategem label:** squad's strategem name and the reason it was chosen ("screen:
  6 shield / 8 archer"), plus current intent (advance, hold, fall back) and its source layer
  (army, squad, veteran, player override), so thrash shows its author.
- **Veteran and possessed markers:** distinct glyphs, readable at 16 pixels.
- Toggle per layer (slots / targets / labels), default on in the prototype scenarios, off
  elsewhere. Acceptance is a screenshot per battle at the crisis minute, slots and lines
  legible, attached to the part's PR.

### Possess-each-slot scenario

One scenario, one seed set, four runs: possess the warrior, the shield, the archer, and the
veteran in the same mixed squad against the same charge (Battle A), plus a fifth run solo
(squad of one, same cost). Scripted player policy for batch numbers; Mitchell plays each seat
once for the fun verdict, which outranks the numbers. Report per seat: consequential a minute,
turret share, moments, win rate. This is the slot-parity bar's evidence and the direct test of
"boring archer #10": if archer #10's row is the weak one, the design knows where it stands.

### Naive baseline comparison

Three arms, same scenarios, same seeds, same costs:

1. **Naive baseline:** current macro individual AI, no squads. This is what M6 replaces; M6 must
   not be visibly dumber (`dead_share`, casualty exchange, win rate) and must be cheaper at 500.
2. **Dumb primitives, no squad:** slot-less primitives with per-member targeting. Isolates what
   the squad layer adds over merely stripping the AI. If this arm matches the squad arm, the
   squad layer is decoration.
3. **Squad design:** the slice above, with section 7 flags ablated one at a time in follow-up
   runs.

Report all three side by side; a win against only the passive player proves nothing.

### 500 perf proof

Existing `mixed-500` / `crowd-500` scenarios, rebuilt as squads (about 25 squads of 20).
Release build, timing run alone on the machine, per the repo's timing rule. Evidence: p50/p95
sim step time, target acquisitions per tick (instrumented counter, asserted at most 1 per squad
per decision tick), and the same numbers for the naive baseline arm. Bar in section 9. The
claim being proved is narrow: the inherited-target cheat plus dumb primitives hold 500 troops
inside half a frame, with headroom the macro AI does not have. If the baseline already holds
500 comfortably, the cheat's performance justification is gone and the design must stand on
behaviour alone — say so in the report either way.

## 11. Decomposition map

Per the PR #56 convention (`docs/plans/README.md`, `docs/guidelines/building-a-milestone.md`):
part 0 is this document plus the milestone file; part 1 is interface-first; parallel parts
branch from it; shared files are coordinator-sequenced and owned by no row. This map is a
proposal for the plan session, not an approved build.

| Part | Owner | Files owned | Interface contracts | Depends on | Worktree / branch | Acceptance | Context |
|---|---|---|---|---|---|---|---|
| 1 | one fresh phase-implementer | `crates/sim/src/squad.rs` | `Squad`, `Slot`, `Anchor`, `Strategem`, `SquadIntent`, `TargetList` types and the read-only overlay snapshot; fixed in the plan | none | wt-a / `claude/m6-part1-interfaces` | red-first contract tests; scoped sim tests; existing hashes unchanged | ~6 files |
| 2 | one fresh phase-implementer | `crates/sim/src/formation.rs` | uses part 1 types; adds slot-frame movement and soft-slot steering, no new public types beyond the contract | 1; parallel with 3, 5 | wt-a / `claude/m6-part2-formation` | red-first tests: dressed width held through a turn, no conga line (spread bound); scoped sim tests | ~8 files |
| 3 | one fresh phase-implementer | `crates/sim/src/strategem.rs` | uses part 1 types; strategem selection from composition, inherited target acquisition, priority list, validity and re-acquire | 1; parallel with 2, 5 | wt-b / `claude/m6-part3-strategem` | red-first tests: one acquisition per squad per tick (counter), re-acquire on target death same tick, split-fire overkill rule | ~8 files |
| 4 | one fresh phase-implementer | `crates/sim/src/possess.rs` | player override rights, aim/arc choice, break-formation payoff, verb timing windows, each behind a flag named in the plan; same commands for AI (invariant 3) | 1, 2, 3 | wt-a / `claude/m6-part4-possess` | red-first tests per flag, ablated; override decay and cost asserted exactly | ~10 files |
| 5 | one fresh phase-implementer | `crates/view/src/squad_overlay.rs` | draws part 1's snapshot only; holds no rules | 1; parallel with 2, 3 | wt-b / `claude/m6-part5-overlay` | scoped view tests; screenshot per battle at crisis minute in the PR | ~6 files |
| 6 | one fresh phase-implementer | `content/scenarios/m6-battle-a.ron`, `content/scenarios/m6-battle-b.ron`, `content/scenarios/m6-battle-c.ron`, `content/scenarios/m6-possess-each-slot.ron` | scenario data only, against the existing scenario schema plus part 1's squad fields | 1, 4 | wt-b / `claude/m6-part6-scenarios` | scenarios load; batch runs complete on the seed set; naive-baseline arm reproducible | ~5 files |
| 7 | one fresh phase-implementer | `apps/batch/src/squad_report.rs` | reads existing fun metrics plus the new metric set; three-arm comparison table (section 10) and 500 perf run | 3, 6 | wt-a / `claude/m6-part7-measure` | report reproduces section 9's table with numbers; perf run alone, release, machine named | ~8 files |

- **Interface-first:** part 1 lands `Squad`, `Slot`, `Anchor`, `Strategem`, `SquadIntent`,
  `TargetList` and the overlay snapshot before parallel parts start. A contract change after
  that is a new sequenced part, not two builders editing toward each other.
- **Critical path:** 1 → 3 → 4 → 6 → 7. Formation (2) and overlay (5) hang off part 1 and
  must land before 4 and 6 respectively, but neither is on the longest chain.
- **Integration order:** 1, 2, 3, 5, 4, 6, 7, stacked upward; part 0 (this doc and the
  milestone file) merges last.
- **Shared files (coordinator-sequenced):** `crates/sim/src/lib.rs`, `crates/view/src/lib.rs`,
  `apps/batch/src/main.rs`, `content/tuning.ron`, `docs/STATUS.md`, the M6 milestone file.
  No row owns one; a builder who needs one reports it.
- **Coordinator:** interfaces, integration, CI, tuning, merge order. Never implementation.
- **Reviewer:** one fresh `part-reviewer` per part, attacking iteration order and dice draws,
  the sim wall, view holding no rules, the one-acquisition counter, and whether any golden
  hash change is justified by the rule that changed.
- **Measurement:** part 7's owner runs matrix, perf and fun measures in parallel from part 3
  landing, so a broken number is caught while its owner is still the obvious fixer. Timing
  runs go alone.

## 12. Bottom line

The squad design is the right shape and the wrong completeness. Composition-driven strategems
and the inherited target will make troops fight as a body, cheaply, and Battle A's contact
minute shows the payoff: a formation that holds the shape so the player's deviations matter.
But as specified, the design assigns away the shield's decisions to a slot and the archer's to
an inherited target, and both seats fail the 6-a-minute bar in every minute walked — the same
two seats M5 already flagged. That is fixable without resurrecting the macro AI: override
rights with a price, aim and arc choice, a break-formation payoff with a return rhythm, and
timed verbs for the shield and warrior. Build the cheapest slice that can prove those fixes
wrong, hold it to the bars in section 9, and let Mitchell possess archer #10 before believing
any of it.

## Appendix: agency metric baselines (2026-12-30, this branch)

Implemented in the fun profile: `consequential_a_minute` (moments caused per
live minute), `turret_share` (live samples barely moving),
`verb_switches_a_minute` (command verb changes; override proxy until orders
exist to override), `ally_spread_metres` (mean ally distance from centroid;
coherence proxy), `focus_share` (share of ally damage on the most-hit enemy;
inherited-target proxy). Waiting-for-orders is the existing `dead_share`.
Inherited-target staleness and override benefit proper need the prototype's
orders and squad target; they are specified in section 8, not faked here.

Baselines, 40 fights, seed 1, `ai:0.5` stand-in, batch `--fun`:

| Scenario | dead | decisions/min | consequential/min | turret | verb switches/min | ally spread | focus |
|---|---|---|---|---|---|---|---|
| recruit-in-forty | 3% | 127.2 | 29.9 | 29% | 270.6 | 6.5m | 3% |
| duel | 1% | 123.9 | 28.1 | 61% | 260.5 | 0.0m | none |

Honest read: these proxies measure a scripted stand-in, not a human. Verb
switches at ~265/min is AI command flicker, not decisions; consequential/min
near 30 counts every moment event, far above the paper bar of 6 meaningful
decisions. The metrics are useful as regression and comparison signals
(squad vs naive, slot vs slot, before vs after), and their absolute bars in
section 8 must be calibrated against Mitchell playing the prototype, not
against the stand-in. Focus share 3% in recruit-in-forty is the number the
inherited target should move most visibly.
