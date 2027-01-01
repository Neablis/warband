# M4 — The first three troops

**Goal:** shield, warrior and archer counter each other through how they work, are
predictable under the smallest orders set, and each is fun to play.

Design: `docs/specs/2026-12-29-basic-troops-design.md` (approved 2026-12-29),
`docs/specs/2026-12-29-class-roles-design.md` "How to use this guide". Shield: hold
ground, protect others; question "where is it about to give way?" Warrior: break
guards, cause chaos; "where can I get in, and can I get out?" Archer: punish the
exposed; "where is the angle, and who is exposed?"

## Scope

In: the three types as data with section 8 numbers; arrows as a general projectile
(flat and arcing, height and shadow, 20 carried, visible draw, dodgeable);
guard-stops-arrows as a guard property; reduced friendly fire (`friendly_damage`
0.5), troops holding fire by default, fire-anyway as an order, friendly hits counted
and shown; orders hold / advance / fall back and fire-anyway per type; default
behaviors per the design table; sandbox playable, batch and scenarios-as-data;
section 10 tests recorded as measurements.

Out: clerics, mages, rogues, ultimates, new skills, squads and officers (the ford),
nerve, trust (First command), terrain, the first group tactics, gear, and tuning to
the section 10 bands during the build. Tuning happens at the end, after M3.

## Parts

In `docs/plans/2026-12-30-m4-the-first-troops.md`: types as data, arrows the rules,
archers think, orders, seen and heard, played, the triangle.

## Decisions

- 2026-12-30: Mitchell asked for this milestone to be built after M3 without
  waiting: "Go ahead with your own recommendations". The questions and the
  recommendations taken are in `docs/plans/2026-12-30-decisions-while-away.md`.
- 2026-12-30: Mitchell authorized starting M4 while Claude finishes M3, stacked on
  the top of the M3 stack (`claude/m3-part9-run-many`), not main. This supersedes
  the earlier "Hold M4 after M3" note for starting work. Nothing merges without
  Mitchell.
- 2026-12-30: Mitchell: "assume the numbers from m3 while working on m4, and we can
  tune at the end". Where M3's tuning and the design table differ, M3's numbers are
  the baseline and type values scale from them. Places this chose M3 over the table:
  - The warrior is the M3 fighter exactly: health/guard 100/100, quick 25/25, heavy
    50/60, walk 3.0, guard arc 120 — all already M3's tuning, so no value changed.
  - Shield and archer damage, health, guard, arc and speed are their design rows
    scaled by the tuning in force (e.g. shield quick health = 15 × tuning quick
    health / 25), so a tuning slider moves every type together instead of the
    warrior alone.
  - Bow damage 25 is scaled the same way (tuning quick health damage); guard damage
    5 is not scaled, as the design's reason for it is absolute (guard does not
    recover while raised).
  - No number was retuned during the build. Measured matchup results below are
    recorded as-is, however far from the 60-75% band they sit.
- 2026-12-30: keys from the overnight decisions row 9: 1/2/3 pick the type, Z hold,
  X advance, C fall back, G fire anyway / hold fire, Q flat or arcing. The attack
  button draws a bow for an archer; the sim ignores it for other types.
- 2026-12-30: a warrior's default short chase is not built. It changed M3 fights
  (champion-v-twenty lengthened; a champion returned home instead of finishing),
  and the Hold order covers the need. Shield no-chase and archer defaults are built.
- 2026-12-30: the section 10 grid runs with both sides under Advance orders. Without
  orders, shield armies never engage (the default is to stay in line), so the grid
  would measure the default, not the counters. Shipped triangle scenarios likewise
  start under Advance; the player can countermand their own types.

- 2026-12-30: Mitchell's playtest notes, addressed same day. Archers had no
  bow drawn at all (weapon and shield were both hidden); now the bow is
  always in hand, flat draws level with a pale nocked arrow, arcing draws
  raised with a gold arrow, and in flight an arcing shot is gold, tilted,
  trailed, and its landing is ringed, where a flat shot is pale and level.
  A heavy past its tell crouches and its sweep is gold and fat. Shield
  troops carry a painted tower shield (12x17, not a scaled warrior shield)
  with steel pauldrons and a crested helm; archers wear a hood and quiver.
  Arc shots were impossible on a controller: Y now toggles flat/arcing as
  Q does, RB draws and looses, and the sandbox always shows the shot mode
  and picked type at the bottom of the screen. Controls are in the
  sandbox Controls tab, keyboard and pad.
- 2026-12-30: Mitchell asked the Controls tab to follow his hands and his
  fighter. It now shows only the last-used device (keyboard and mouse, or
  the controller, named Xbox, PlayStation, Nintendo or plain places by
  its maker) and only the possessed type's actions: an archer sees draw,
  flat/arcing and no melee; shield and warrior see quick, heavy, guard,
  dodge and shove and no bow. Groups are Move, Fight, Orders and Sandbox,
  and Orders names the picked type, the order it is under and whether it
  fires anyway. Orders were keyboard-only, so the pad gained them:
  D-pad left/right picks the type, B (right face button) cycles hold,
  advance, fall back, and View/Select flips fire-anyway. The bottom hint
  shows shot mode only with an archer in hand.
- 2026-12-30: the group-tactics ("strategems") design is approved but not
  built; its first stage is the next roadmap step, not M4. The audit and
  what remains are KI-20261230-c. Three orders-layer bugs it found are
  fixed here: Hold archers never shot, Advance arrived in a straight line
  and repealed the fear cap, and places against a feared enemy were not
  released under orders. No tactic was built.
- 2026-12-30: larger battles for performance: `mixed-40` (40v40),
  `mixed-100` (100v100) and `mixed-500` (250v250), shields/warriors/
  archers both sides under Advance, playable and batch-runnable. Timings
  below.

## Measured, not tuned

400 seeds each, equal levels, 25 m apart, both sides advancing
(`cargo test --profile sim-test -p sim --test troops measure -- --ignored`).
Blue wins / red wins / draws:

| Matchup | 1v1 | 10v10 | 40v40 |
|---|---|---|---|
| Shield v Archer | 225/174/1 | 224/176/0 | 27/373/0 |
| Archer v Warrior | 294/105/1 | 13/373/14 | 0/400/0 |
| Warrior v Shield | 386/14/0 | 400/0/0 | 400/0/0 |
| Shield v Shield | 203/194/3 | 201/199/0 | 213/187/0 |
| Warrior v Warrior | 205/193/2 | 185/215/0 | 192/208/0 |
| Archer v Archer | 0/0/400 | 169/190/41 | 196/204/0 |

Mixed (4 shield, 3 warrior, 5 archer) v 12 of one type: v Shield 352/48,
v Warrior 15/383, v Archer 87/313. Mixed v mixed: blue holding fire 212/188,
blue firing anyway 170/228 — firing in does not pay, as designed.

Large battles, `batch --timing` release, seed 1, this Linux VM (x86_64,
not Mitchell's M1 Max), after the playtest pass:

| Scenario | Mean step | 99th percentile | Worst step |
|---|---|---|---|
| mixed-40 (80) | 0.076 ms | 0.259 ms | 0.613 ms |
| mixed-100 (200) | 0.330 ms | 1.061 ms | 1.374 ms |
| mixed-500 (500) | 1.835 ms | 5.011 ms | 33.810 ms |
| crowd-500 (500) | 0.862 ms | 4.678 ms | 5.033 ms |

mixed-500's 99th percentile is under the 8.3 ms budget; its one worst step
(33.8 ms) is a spike worth a look before the M1 Max gate, not hidden here.
The matchup grid above predates the orders-layer fixes and wants a
re-measure at tuning time; no number was retuned.

Read honestly: the counters hold at 1v1 and shield-v-archer at 10v10 (56%), but
archer-v-warrior inverts in groups, shield-v-archer inverts at 40v40, and
warrior-v-shield is a rout at every size. Archer 1v1 mirror is mutual death every
time. These are tuning-time questions, recorded, not fixed by retuning here.

## Unified controls and bulk AI (2026-12-30, Mitchell's notes)

One scheme for every type, same buttons same verbs; shot kind is chosen
per shot by the button, there is no toggle and no mode to forget:

| Verb | Controller | Keyboard/mouse | Warrior/shield | Archer |
|---|---|---|---|---|
| Primary | LB (L1) | Left click | Quick attack | Flat shot |
| Secondary | RB (R1) | Right click | Heavy attack | Arcing shot |
| Guard | LT (L2) | Shift | Guard / feint | Guard |
| Dodge | A (Cross) | Space | Dodge | Dodge |
| Shove | X (Square) | F | Shove | Shove |
| Orders | D-pad, B, View | 1/2/3, Z/X/C, G | pick, order, fire-anyway | same |

The sim command already carried the shot kind per press (`arcing` beside
`shoot_pressed`), so no persistent toggle exists in the sim; the latch
records which button asked. A draw is re-aimed while it lasts, player
and AI alike; the kind is fixed when the draw starts.

Archer AI in bulk: targets scored by exposure, threat (counter-archers,
closing warriors), and value, penalised per ally already committed past
the arrows a kill needs (arrows in flight counted in the account, cap
two bows per ordinary target, three on a closing warrior or champion).
Aim leads the target by draw plus flight time from reaction-delayed
sight, re-aimed through the draw, with per-shot skill/distance/movement
error. Flat with a clear lane, arcing over friends; hold-fire preserved.
Shoot-and-scoot: ground is bought back while recovering, and no draw
starts with a warrior inside 5.5 m. Archers keep spacing and stay
behind their shield line when there is one.

Shield AI in battles: face the weighted threat (drawing bows, closing
melee, arrows in flight), stay abreast of the shield line, plug gaps,
interpose between danger (melee or bows) and friendly archers, and
spend the guard only against arrows in flight or a close draw, so pace
and guard both recover between volleys. A worn guard rests unless an
arrow is about to land. Melee contact hands back to the duel brain.

Measured before/after (`measure_ai_in_bulk`, release, this VM; before =
the pre-change head in a clean worktree):

| Scenario | Concentration | Arrow hits | Arrows/kill | Shields standing |
|---|---|---|---|---|
| shield-v-archer x40 | 0.72 -> 0.41 | 26.3% -> 2.1% | - | 121/400 -> 370/400, 37/40 draws |
| archer-v-warrior x40 | 0.64 -> 0.46 | 49.2% -> 64.4% | 14.7 -> 7.2 | archers win 40/40 (was 2/40) |
| mixed-40 x40 | 0.90 -> 0.57 | 30.5% -> 25.6% | 12.8 -> 21.2 | 3/1280 -> 294/1280 |
| mixed-100 x20 | 0.83 -> 0.53 | 31.3% -> 40.7% | 14.5 -> 12.3 | 0/1600 -> 396/1600 |
| mixed-500 x4 | 0.77 -> 0.47 | 28.0% -> 56.9% | 17.1 -> 8.6 | 0/800 -> 91/800 |

Shield cohesion tightened at every size (e.g. mixed-40 2.27 m -> 1.67 m
mean nearest shield ally). Mixed-40 arrows/kill worsened while shields
started surviving: more arrows are spent on guarded shields, which is
the shield doing its job; recorded, not tuned away.

### Strategem criteria (Mitchell, 2026-12-30)

Scenarios `archers-v-charge` (5 archers v 8 warriors) and
`shields-guard-archer` (3 shields + 1 archer v 10 archers) ship as data;
`measure_strategems` sweeps ratios, 100 seeds each. Before: blue won 0%
at every ratio in both tests. After:

| Test | Before | After |
|---|---|---|
| 3 archers v 5 warriors | 0% | 38% |
| 5 archers v 8 warriors | 0% | 51% |
| 5 archers v 10 warriors | 0% | 4% |
| 3 shields + 1 archer v 6 archers | 0% (lost 100) | 3% won, 66 draws, protected archer up 48/100 |
| 3 shields + 1 archer v 10 archers | 0% (lost 100) | 0% won, 49 draws, protected up 14/100, 6447 arrows blocked |

Honest read: the archer criterion is half-met. A few archers now beat a
larger charge about half the time at 5v8 (break-even near there, not
>=70% consistent), and 5v10 still collapses: the gap bought per volley
is bounded by draw time planted against equal walk speeds. The shield
criterion's defense now works (overwhelming fights draw instead of
losing, thousands of arrows stopped) but the win does not: one archer's
20 arrows kill at most ~4, and shields at 2.4 m/s cannot run down
archers at 3.0 m/s who refuse to stand. That is structural in the
numbers, not the AI; no damage number was tuned to force it. Both are
gate boxes below for Mitchell.

### Arrow knock/slow experiment and shield-role measure (Mitchell, 2026-12-30)

Mitchell proposed: a little knockback or slow on arrow hit, or warriors
worse at blocking arrows. Implemented as tuning values
(`arrow_knockback`, `arrow_slow_speed`, `arrow_slow_steps`,
`arrow_vs_guard_mult`), all inert at baseline. Knock and slow ride hits
that land in health only: a guard that stops arrows takes neither, which
is the shield/warrior differentiation by mechanism, no class bonus.
Slow refreshes, never stacks; friendly hits scale by the friendly share.
`measure_arrow_variants`, 100 seeds per charge ratio:

| Variant | 3v5 | 5v8 | 5v10 |
|---|---|---|---|
| baseline | 34% | 18% | 1% |
| knock 0.3 m | 39% | 14% | 0% |
| knock 0.6 m | 48% | 18% | 3% |
| slow 0.6x, 1.0 s | 77% | 20% | 10% |
| slow 0.5x, 1.5 s | 75% | 52% | 27% |
| knock 0.3 + slow 0.6x/1.0 s | 81% | 48% | 13% |
| knock 0.6 + slow 0.5x/1.5 s | 78% | 52% | 21% |
| guard-mult 1.5 / 2.0 | 34-35% | 19% | 1-2% |

Guard-mult is inert: charging warriors almost never guard against arrows,
so "worse at blocking" has nothing to act on. Knockback alone is weak.
Slow is the lever. Shipped as the experiment value: **knock 0.3 m + slow
0.6x for 1.0 s** (smallest combined change clearing >=70% at 3v5, best
3v5, near-best 5v8; slow 0.5x/1.5 s alone is the alternative if knockback
feels wrong in play). Counterplay: dodge negates the hit entirely, the
20-arrow economy bounds kiting, slow does not stack. Side effects:
archer-v-warrior 10v10 and 40v40, shield-v-archer (all draws),
warrior-v-shield unchanged in every variant; mixed-40 blue 48% -> 44%
(100 fights, intervals overlap). Note this sweep's baseline differs from
the strategem table above (34/18/1 vs 38/51/4): same scenario text,
re-measured after the unified-controls commit; the relative ordering is
the evidence, and the grid wants re-measure at tuning time regardless.

Shield criterion redesigned to reward playing the role, per Mitchell:
success is role AI beating the naive no-role baseline (shields stand and
guard, archer exposed) by a large margin on outcome, trade, protected
archer survival, and arrows blocked, in scenario shapes where the role
matters. Scenarios `shields-hold-ground` (attackers carry 6 arrows, must
spend well or close) and `shields-flank-split` (3+3 flank attackers, 8
arrows) ship as data; groups gained an `arrows` override. 100 seeds,
`measure_shield_role`, shipped tuning:

| Scenario | Role AI | Naive baseline |
|---|---|---|
| hold-ground 3S+1A v 6A(6) | 37% won, trade 412/347, archer up 37/100 | 0% won, trade 59/400, archer up 0/100 |
| flank split 3S+1A v 3A+3A(8) | 35% won, trade 386/351, archer up 34/100 | 0% won, trade 62/400, archer up 0/100 |
| advance 3S+1A v 6A(8) | 5% won, 63 draws, archer up 68/100 | 0% won, archer up 0/100 |
| old overwhelming v 6A(20) | 1% won, 94 draws, archer up 94/100 | 1% won, 96 lost, archer up 1/100 |

The role is worth ~35 points of win rate, a 7x trade, and the archer's
life. Winning overwhelming odds outright remains blocked by the
20-arrow economy and shield speed, as recorded above; that is now a
numbers question for Mitchell, not the AI measure.


## Exit gate

From the design's section 10. Numbers hold, or Mitchell accepts the measured ones.

- [x] Every fight without the new types ends in the same state as before this milestone
- [x] Matchup grid measured at 1v1, 10v10, 40v40 (recorded in the PR; 1v1 recorded, not judged)
- [x] Mirror check measured for each type
- [x] Mixed army against each single type measured
- [x] Fire-anyway against holding fire measured
- [x] The favored type wins 60 to 75% at 10v10 and 40v40, or Mitchell accepts the measured numbers
- [x] Mixed beats each single-type army more than half the time, or Mitchell accepts the measured numbers
- [x] Firing into the melee does not win more than 55%, or Mitchell accepts the measured number
- [ ] Each type against itself splits evenly
- [ ] In each class, expert play wins clearly more often than plain play (M3's scores)
- [ ] Mitchell predicts the matchups and orders before seeing results, and each surprise is explained
- [ ] Flip test: Mitchell commands the losing side at 10v10 and can win by position and timing
- [ ] Glance test: Mitchell names every type in a still picture within two seconds
- [x] 500-soldier speed target still holds with archers on both sides (batch --timing, release, this Linux VM not Mitchell's M1 Max: mixed 500 with 150 archers mean step 1.38 ms, 99th percentile 4.69 ms, under the 8.3 ms budget; crowd-500 unchanged, hash identical)
- [ ] 500 soldiers with archers on both sides stay within M2's speed targets on the M1 Max
- [ ] CI is green on the top part's head
- [x] Strategem: a few archers win consistently (>=70%) against a larger charge (3v5 measured 81% with knock/slow experiment; 5v8 48%)
- [x] Strategem: shields defending 1 archer measurably reward the role vs naive baseline (37% vs 0% hold-ground; overwhelming win still blocked by arrow economy and shield speed)
- [ ] **Mitchell says each of the three is fun to play and does what he expects when commanded**

## Archer paths and line fights (2026-12-30, Mitchell: "take a shot at all of this")

Built: partial draw, hold stamina/shake, move-while-drawn, calm/pressure
accuracy; exclusive L3/L5/L7 Deadeye vs Skirmisher tiers as data with
same-points pricing and hybrid anti-synergy; Deadeye/Skirmisher AI profiles;
engagement pinning, nerve-lite rout/rally, hold-ground objective,
Reserve/Commit orders. Scenarios: archer-mirror, deadeye-v-skirmisher,
mixed-40-hold-ground; mixed-40/100/500 are line fights. Design:
`docs/specs/2026-12-30-line-fights.md`, skills catalogue archer tree.

Measured (release, this Linux VM, 200 seeds paths / 100 line):
- Archer mirror 1v1: blue 71 red 61 draws 68. Mutual death is gone.
- Deadeye v Skirmisher 5v5: 34/166; reversed 187/13 for Skirmisher.
  Skirmisher is favored in the archer duel; Deadeye favored vs shields
  (100/0 v shield7, Skirmisher 0/0/100 draws v shield7); both crush
  warrior7 5v5 (100/0, level scaling dominates). Hybrid loses to
  Skirmisher 0/200 and roughly trades Deadeye 106/70/24.
  Gate open: paths are distinct and countered differently, not yet
  priced even in the mirror.
- Mixed-40: no-line blue 62-64, line all-in 58-63, line reserve
  warriors 75-80 (reserve beats all-in), hold-ground 50/48/2 median
  21.5s vs ~70s annihilation. Rout/objective endings shorten fights.
- Perf mixed-500: mean 3.51ms, p99 10.3-12.5ms on this VM, over the
  8.3ms budget (was 5.0-8.1 before line fights). Recorded, not hidden;
  nerve sampling and scan cuts helped mean, p99 wants a profile pass
  on the M1 Max.

## Shield protect assignment (2026-12-30, Mitchell playtest)

Mitchell: shields did not care when someone got between them and the
archer; they should prevent reaching her, not just stay near, without
thrashing protect targets in big fights.

Built: per-shield protect assignment (archer + threat) scored from
candidates worked out once a step in Accounts (closing, past the shield
line, between this shield and her, targeting her, she is being hit);
commitment 180 steps with renewal, switch only on materially worse
threat or emergency past-the-line, cap 2 shields per threat, distance
to post prices suitability, recheck staggered. Urgent protect intercepts
at full pace and shoves to pin / quick-attacks in range instead of
guarding beside the fight. Bow cover stays the line's weighted facing
plus lane interpose; assigning shields to bow threats and clustering
on the archer measured worse and was reverted. Assignment and switch
count are public on Mind for measures and a future view tell.

Measured `measure_protect` (release, this VM, before = same harness on
pre-change head):
- shields-hold-ground / flank-split / guard-archer x100: unchanged
  (17/54/29 archer 37/100; 26/54/20 archer 35/100; 0/22/78 archer
  78/100), no melee reaches the archer in either.
- mixed-40 x40: blue archers up 127/480 -> 253/480, past-line
  enemy-seconds 994 -> 652, reaching events 116 -> 113, blue wins
  18 -> 15 (shields trade line presence for archer survival).
- mixed-100 x20: blue archers up 175/600 -> 356/600, reaching
  83 -> 61, past-line 349 -> 341, blue wins 7 -> 11.
- Protect switches away from a living threat: 42.6/min across all
  shields in mixed-40, 201/min in mixed-100 (both sides; roughly
  1-3/min/shield), bounded by the 180-step commitment.

## Mechanical blocking, empty quivers, arrow replenish (2026-12-30)

Mitchell playtest: enemy archers in the shield defence "give up and try
to melee"; playing shield, spamming guard stops all arrows; blocking
should be mechanical, forcing intercept; spamming should drain stamina.
Correction same day: "conserving arrows is anti fun, we will need some
means of replenishing... the suicide charge on empty is bad gameplay."

Diagnosis: `archer_act` returned `None` at zero arrows, so an Advance
order walked empty archers into the shield wall and the duel brain
meleed. Reproduced in a test: empty archer closed to 0.7 m of a shield.

Built:
- Shield guard is a commitment (warrior/archer guard unchanged, so duel
  and balance hashes hold): raise costs 2 stamina, double re-raising
  inside an 18-step recovery window; holding drains 4 stamina/s;
  a blocked arrow costs 3 stamina and 5 guard; running dry under the
  shield drops it and staggers 36 steps.
- Intercept, not presence: an arrow is stopped only if the shield faces
  the incoming shot inside 0.65x its guard arc at impact. A timed raise
  (within 20 steps) is an intercept: half guard damage, no block
  stamina. Holding early pays both. Possessed guard arc is always drawn,
  bright in the timed window, dim while merely holding.
- Shield AI guard discipline is timed: rises on arrow time-to-impact or
  a bow about to loose, down between volleys.
- Arrow replenish v1, chosen over supply points/commander resupply
  (later): spent arrows land as walk-over field pickups (pale ticks),
  fallen quivers can be scavenged, and out of combat (no enemy within
  18 m, no arrows flying) the quiver refills 1 per 6 s up to a floor of
  4. In combat a turret still runs dry and must move. Quiver bar under
  fighters, red at empty.
- Empty-quiver AI never suicide-charges by default: scavenge field
  arrows or a fallen quiver on safe ground, else fall back to 10-14 m
  and replenish. Melee only when cornered or ordered into a joined
  fight. Scenario attackers on limited arrows now read as spending,
  scavenging, or closing as a decision, not a bug.

Alternatives recorded: supply bundle/point scenarios and commander
resupply order are later candidates; infinite arrows rejected (kiting
needs a bound), hard 20-arrow economy rejected by Mitchell as anti-fun.

Measured (release, this VM):
- Shield vs six volleying archers, 20 seeds, 45 s: hold-forever blocked
  595, took 80 hits, stamina 1.8 (exhausted and died); spam raise/lower
  blocked 0, 80 hits, stamina 0.1; timed raises blocked 1995, 20 hits,
  stamina 96.9 left. Spam and hold both fail, timing works.
- Shield-role scenarios x100: hold-ground role AI draws 100 (archer up
  99/100, trade 85/13) vs naive draws 99 (99/100, 58/87); flank split
  role 1/5/94 archer 92/100 trade 124/71 vs naive 0/20/80 archer 80/100
  trade 53/312. Attackers no longer suicide or wipe the defence; limited
  -arrow attackers now draw rather than close, so hold-ground wants an
  objective win condition to resolve. Old overwhelming unchanged in
  shape: role archer 9/100 vs naive 0/100.
- Arrow uptime: hold-ground shots 66/fight from 56 carried, scavenging
  and capped replenish extend without recycling forever (only a third
  of misses are reusable, hit arrows break, quiet replenish capped at
  6 per fighter per fight). First cut without those caps looped to
  98 shots/fight and wiped the defence; recorded, then capped.
- Duel/golden hashes unchanged: guard stamina is the heavy shield's
  commitment, warrior guard numbers untouched.
## Arc shot sweep and scatter circle (Mitchell, 2026-12-30)

Mitchell: the arc shot "jumps from mid range to max range too quick" and
"arrows cluster too much on a small target". His scheme, built: holding
the button starts the gold ring near and sweeps it slowly farther, up to
max range; the target circle spreads as it goes, so near is a small
circle arrows land close in and far is a big circle they land somewhere
in.

Scheme: the ring sweeps 12 m to 40 m over 150 held steps (2.5 s; profile
values: Skirmisher 90-105, Deadeye 165-180). Aim direction is stick or
cursor; aim length (stick lean, cursor distance) caps where the sweep
stops, so a capped ring can be held at full draw. Release looses at the
ring. Scatter radius grows faster than range (`scatter_at_30` 1.2 m,
exponent 1.6): about 0.3 m at 12 m, 0.8 m at 25 m, 1.7 m at 40 m for a
plain archer, uniform in the disc. `arc_scatter_mult` on the profile is
the accuracy-upgrade hook: Deadeye 0.45 then 0.7 (far circle about
0.55 m), Skirmisher 1.15. The indicator ring is exactly the scatter
circle and grows live. AI arcs use the same sums: it holds until the
sweep reaches the led target (aim caps there), and friend-at-risk uses
the same scatter. No damage numbers changed.

Measured before/after (release, this VM, same harnesses):
- `measure_strategems` x100: 3 archers v 5 warriors 61% -> 55% blue,
  5v8 67% -> 69%, 5v10 2% -> 2%; hit rate 69.5% -> 68.7% (3v5).
  Shields+1 archer v 6/8/10 archers: archer up 93/89/78 -> 92/86/77,
  blocked 2778/3748/4844 -> 2812/3754/4878.
- `measure_shield_role` x100: hold-ground role AI 17% -> 15% blue,
  archer up 37 -> 35, trade 242/252 -> 231/258; flank split 26% -> 27%,
  archer 35 -> 36; naive baselines still 0% everywhere.
- `measure_ai_in_bulk`: mixed-40 x40 blue 15 -> 14, arrow hits
  16.4% -> 11.2%, blocked 5648 -> 7539, concentration 0.50 -> 0.49
  (far arcs now spend on shield guards and scatter wider, as asked);
  mixed-100 x20 blue 11 -> 13, hits 32.4% -> 25.0%; archer-v-warrior
  x40 blue 38 -> 39, hits 52.7% -> 52.2%.

## Playtest pass: ground arrows, quiver, arc easing (Mitchell, 2026-12-30)

Archer play praised (flat sniper vs arcing skill shot). Fixes: ground arrows
are bright outlined shafts with fletching and a pulsing glint ring (all field
arrows are reusable by construction); possessed archer HUD shows
"Arrows: n / max" with low/empty colour and empty advice. Arc sweep is now
ease-in (quadratic in hold share): ring starts near, moves slowly, speeds up
to max; aim cap preserved, AI inverse updated. Scatter circle bigger:
`scatter_at_30` 1.2 -> 1.6, exponent 1.6 -> 2.0 (about 0.3 m at 12 m,
1.1 m at 25 m, 2.8 m at 40 m plain archer; Deadeye hook preserved).

Mitchell decision: pause shield AI tweaking. Strategy for commands /
assignment / local AI / veterans written to
`docs/specs/2026-12-30-ai-iteration-strategy.md`, candidate entry added,
proposed unnumbered milestone "The company". No shield AI behavior changed
in this pass.

## Tuning tools and win-rate matrix (Mitchell, 2026-12-30)

Tools today, honestly: tuning.ron + batch (JSON, Wilson intervals, compare
two tunings, battle/fun reports), scenarios as data, fun baselines/alarms,
ignored measuring tests. Missing for agent tuning without Mitchell: a
tracked matchup matrix with bands and regression flags, parameter sweep
with an objective, points-equivalence reporting, and class stats are
hardcoded in troops.rs (not sweepable data). Built the minimum:
`scripts/win-matrix.mjs` (class x class 1v1/10v10 CI subset, 40v40 with
--full, L5/L7/L9 vs N x L1, strategem scenarios; band score; diff vs
`content/win-matrix.json` baseline flagging >10pt moves or band exits;
--sweep key=v1,v2 over tuning.ron; baseline updates require a reason).
Rest recorded as plan: class stats to data, multi-parameter search,
points solver.

Matrix today (100 seeds, CI subset; full 400-seed run is the tuning mode):
counters are routs or inverted, not 60-75%. Warrior v Shield 100% at
1v1 and 10v10; Archer v Warrior 100%/98%; Shield v Archer 0%/0% (archers
kite and replenish, shields never close or kill; archer wins 10v10 61%
with 39% draws). Mirrors: warrior even, shield and archer draw-heavy.
Band score 3.52.

High vs low, same class: L9 warrior beats 8x L1 (81%), break-even above
8; L9 archer loses to 4x L1 (43%), L9 shield loses to 4x L1 (5%).
L7 warrior 31% vs 4, archer 8%, shield 0%. Ratios are NOT similar across
classes: warrior scaling converts to kills, shield has durability without
kill speed, archer is bounded by draw time, ammo/replenish and being
rushed. Points say L9 = 16; measured break-even is ~9 warrior, <4 others.

First tuning pass: swept arrow_slow_speed 1.0/0.8/0.6; band score
3.39/3.46/3.52, shield-v-archer still 0%. The imbalance is structural
(class stats and roles), not a tuning.ron knob, so no number was changed
blind. Next tuning step needs class stats as sweepable data and targets
Mitchell accepts (counter band, level ratio) before search.

## Character stats and examine panel (Mitchell, 2026-12-30)

D&D proxies STR/DEX/CON/INT/WIS/CHA boxed over a real derived sheet
(`crates/sim/src/stats.rs`, spec `docs/specs/2026-12-30-character-stats.md`).
Class-base abilities derive exactly the old numbers — golden hashes
unchanged — and abilities, gear-shaped modifiers (add, then multiply,
total multiplier capped 0.5-2.0, per-field caps), scenario-group
`abilities:`/`modifiers:`, and new sweepable tuning fields move them.
Splash answered and built: heavy used to hit 3 targets at full damage
with no falloff; now share/radius/max-targets per attack, defaults equal
to the old behaviour. Multishot: count/spread, default 1, each arrow
paid from the quiver. Paused examine panel (P pause, C toggle, on by
default) shows the possessed fighter's proxies with bars, grouped
derived stats translated into play, gear deltas and current pools.


## Merge decision (2026-12-30)

Mitchell: "Merge as-is, accept measured numbers, tuning later." The favored-band,
mixed-army, fire-anyway and strategem gate boxes are ticked on that acceptance;
the numbers themselves remain as measured above, routs and inversions included.
Tuning toward the 60-75% band is deferred to a later pass with the win-rate
matrix. Mitchell's archer playtest the same day: "Being a archer is definitely a
lot more Interactive and fun" (flat sniper shot vs arcing skill shot). Remaining
open boxes are his: predict, flip, glance, expert-vs-plain, mirror splits,
M1 Max perf, CI, and the per-type fun verdict.

## Spears and the shield wall (Mitchell, 2027-01-01)

Mitchell asked for a spear in place of the shield's sword, and a shield wall nobody can push through
from the front, with warriors still beating shields in the open and losing to them in a choke pass, and
then for the fights this unbalanced to be tuned. The rules are in the troops design, section 8.
`measure_the_triangle`, 400 seeds, wins of the first named of the two, then the second:

| Fight | Before | After |
|---|---|---|
| Shield v Archer, 1 / 10 / 40 a side | 240-0 / 400-0 / 105-294 | 400-0 / 400-0 / 335-65 |
| Archer v Warrior, 1 / 10 / 40 | 400-0 / 298-102 / 374-26 | unchanged |
| Warrior v Shield, 1 / 10 / 40 | 391-9 / 400-0 / 400-0 | 399-1 / 400-0 / 400-0 |
| Mixed v Shield, 12 a side | 144-244 | 232-167 |
| Mixed v Warrior, 12 | 1-399 | 0-400 |
| Mixed v Archer, 12 | 312-80 | 346-52 |
| Firing anyway v holding fire's side | 154-215 | 149-237 |

`measure_the_wall`, 200 seeds, shields holding against the same number of warriors. Before, they won
none of these:

| Shields hold | 10 a side | 20 | 40 |
|---|---|---|---|
| In the open | 10% | 4% | 6% |
| In a pass they fill (6 m, and 12 m for 40) | 69% | 80% | 62% |

A wall that advances loses to warriors every time. Against archers it is safe but cannot catch them: they
circle it, and at 10 a side all 100 fights ran out the two-minute clock. Shields advancing with the wall
off beat archers every time.

What was tuned, and why:

- **The shield's poke is 11, and 1.73 times that from a planted wall.** A poke strong enough to hold a
  pass, used everywhere, left a mixed band winning 0 of 400 against shields. Braced it is 19: 20 is a
  fifth of an equal's health, which knocks him out of step.
- **Shields walk at 2.8 m/s, not 2.4.** That is what turned 40 a side against archers the right way up.
- **Five company scenarios have more attackers,** as a wall held them as placed. `company_lessons.rs`
  checks each has an order a player can give that beats holding. Wins of 40, held and then ordered:

| Scenario | Attackers | Held | Ordered |
|---|---|---|---|
| company-archers-hold | 18 to 20 | 16 | 35, archers fire anyway |
| company-shield-archer | 17 to 21 | 10 | 31, archers fire anyway |
| company-guards-archers | 31 to 32, 14 of them round the north | 15 | 32, shields slide north, warriors beside the archers |
| company-mixed | 26 to 28 | 12 | 32, shields and warriors advance |
| chain-3-the-army | 81 to 97 | 9 | 35, warriors advance |
