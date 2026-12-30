# Warband stats + skills catalogue (brainstorm)

2026-12-29. Proposal only, nothing approved. Grounded in tuning.ron, power.rs,
basic-troops, class-roles, main design §3-4, and the core-loop review.
Class-roles §11 says skills are found in the sandbox, not on paper: this catalogue
is a menu to try, priced so sandbox trials start near sane, not a commitment.

## 1. Stats

### Core stats (per fighter, mostly data)

| Stat | L1 baseline | Scales with level? | Notes |
|---|---:|---|---|
| Health | 100 (archer/cleric/mage/rogue 80) | ×stat_mult | Hard to restore in battle |
| Guard pool | 100 (shield 150, archer 60) | ×stat_mult | Frontal only, arc below |
| Guard arc | 120° (shield 160°) | No (skills/gear only) | Coverage is identity |
| Guard stops projectiles | shield only | No | Belongs to guard/gear, not class |
| Stamina | 100 | **Never** | The hero brake; regen 18/s after 0.5s |
| Guard regen | 20/s after 1s, not while raised | Flat (flag: proportionally huge for recruits, negligible for champions; consider ×sqrt(stat_mult)) | |
| Nerve | 0-100, base by training/personality (recruit ~40, veteran ~70) | Base +2/level cap +16, mostly deeds/traits | Gates tactics ladder, rout |
| Walk speed | 3.0 m/s (shield 2.4) | No (gear/skills ±10% max) | Speed breaks counters if it scales |
| Guard speed | 1.5 m/s | No | Fast-and-hurt vs slow-and-safer choice |
| Turn rate | 720°/s | No; engagement tax halves it vs outside threats | Flanking must stay possible |
| Body radius / mass | 0.35m / mass class light-med-heavy | Gear | Shove/charge resistance vs speed/stamina |
| Reaction (AI) | 15-24 steps by ai_skill | Skill, not level | ≥250ms floor, invariant-adjacent |
| AI skill | 0-1 | Experience/training | Better choices, not reflexes |
| Ammo / charges | archer 20 arrows | Gear/skills | Charges = second cost type |
| Downed bleed timer | ~60s proposed | Traits/gear | Unlocks rescue loop |

No D&D attribute layer (STR/DEX/...). Chassis multipliers + seeded aptitude
(±10% on 2-3 stats, visible in muster as words) + race growth multipliers
(main design: race sets natural stat growth) give individuality without a second
math system to balance. Attributes would double every pricing question.

### Derived stats (for proxy pricing and muster display)

- **Points** = 2^((effective_level-1)/2); effective_level = highest class +
  0.5×(other class levels), cap highest+3 (core-loop review fix: 4/4/4 must not
  beat pure 9). stat_mult = sqrt(points) multiplies health, guard, damage.
- **Sustained DPS** = damage / max(cycle, stamina_cost/regen). Quick: 37.5 raw,
  heavy: 36.0. Effective DPS ≈ raw × p_hit × uptime ≈ ×0.31 in mirror duel.
- **Guard DPS** likewise (quick 37.5, heavy 43.2 stamina-capped).
- **EHP frontal / flanked** and their ratio (shield ~2.5, warrior ~2.0, archer
  ~1.6): can this class hold a line, on paper.
- **TTK** vs reference targets; **damage per stamina** (crowd currency);
  **opening rate** (guard breaks + staggers + pins per minute).

### Level scaling summary

Health/guard/damage ×stat_mult(effective level). Stamina, speed, turn, arc flat.
Nerve base slow. Skills unlock by individual class level (1/3/5/7/9), potency
scales with tree level, body with effective level. Practice cap ~12, then
transformation with cost. Gear = capped effective levels (+3 max total, split
offense/durability by slot), weight taxes stamina regen.

## 2. Point pricing of skills

Points currency: `points_multiplier = offense_mult × durability_mult (corrected 2026-12-29: damage dealt before dying scales with DPS × survival time; sqrt was wrong by a square root)`.
Active skill value: equivalent DPS = uses/battle × effect × p_success /
battle_seconds (assume 180s battle, baseline effective DPS ≈12 at L1);
healing/steady counts as negative enemy DPS; guard damage converts at
1 guard ≈ 0.4 health-equivalent; a created opening counts the follow-up damage
discounted by exploitation probability (~0.5). Then Δpoints% ≈ Δoffense for pure offense (points_mult = O × D), similarly durability, multiplied if both.

**Budget per tier** (marginal worth vs plain fighter of same level; choices in a
tier share the budget so neither is strictly correct):

| Tier | Budget | Meaning |
|---|---:|---|
| L1 | +5% points | Basic job done plainly, one flavor |
| L3 | +8% | First real skill |
| L5 | +12% | Signature passive/active, commitment point |
| L7 | +15% | Mastery |
| L9 ultimate | priced as swing, not %: once/battle, ≤~20pt win-rate swing in 40v40 on good opening, ~0 wasted | |

Warning: if skills stack multiplicatively on top of level points, a skilled L9
is worth far more than 16. Either points formula assumes a normal skill loadout
(plain L9 NPCs worth less, ~11-12), or army points = base × Π(1+skill%).
Recommend the latter, explicit in muster pricing. Values below are % of carrier
points at unlock level, initial hypotheses for sandbox.

Primitive shorthand: **A**ction(windup/active/recovery/cost/move), **T**arget
(self/arc/line/circle/bolt/arcing/touch/aura), **E**ffect(dmg/guard-dmg/restore/
push/pin/status), **S**tatus, **Tr**igger, **C**ondition. New primitives needed
across catalogue: charges, zone, mark, attention, channel, summon, form-swap.

## 3. Warrior (Fighter, damage branch) — "Where can I get in, and can I get out?"

| Tier | Skill | Primitives | Cost | Opening | Counterplay | Pts |
|---|---|---|---|---|---|---:|
| L1a | Feint mastery: feint recovery halved | A modifier, Tr:on feint | 8 stam | Drawn guard/dodge | Don't bite; hold guard | +5% |
| L1b | Press: quick after blocked quick +50% guard dmg | Tr:on blocked, C:chain | stamina normal | Guard wear | Dodge second, shove | +5% |
| L3a | Whirlwind: heavy hits +2 targets, 2× stamina | A arc/targets | 50 stam | Packed crowd punished | Spread, guard, interrupt windup | +9% |
| L3b | Gap-runner: +20% speed 3s after passing an enemy | Tr:on pass, S:haste | 15 stam | Flank access | Screen, turn, pin | +7% |
| L5a | Duelist: mark one foe; clean hits on them stagger +50% | T:mark, C:marked | 20 stam, 1 mark | Single-target break | Swap opponent, guard, allies peel | +12% |
| L5b | Momentum: kill refunds 15 stamina, chain cap 3 | Tr:on kill, E:restore stam | passive | Snowball through broken line | Don't feed kills; focus him | +11% |
| L7a | Guard-splitter: heavy vs guarding target +30 guard dmg, -20 health dmg | C:target guarding | heavy cost | Wall cracking | Drop guard/dodge heavies, shove | +14% |
| L7b | Second wind: below 25% health, stamina regen ×2 for 10s, once | Tr:low health, S | once/battle | Comeback duel | Finish him, kite the window | +13% |
| L9 | **Red Harvest**: 8s, heavies cost half stamina, kills extend 2s (cap +6) | S, Tr:on kill | once, telegraphed shout | Broken line becomes rout | Scatter, guard, shove, wait it out | swing |
| Pool | Pommel strike (pin 0.5s, no dmg); Hamstring (slow 30% 4s on clean hit from side); War cry (nerve -10 enemies 6m, channel); Riposte (quick after block is instant-windup) | | | | | 5-12% |

## 4. Shield (Fighter, hold branch) — "Where is it about to give way?"

| Tier | Skill | Primitives | Cost | Opening | Counterplay | Pts |
|---|---|---|---|---|---|---:|
| L1a | Brace: stationary guarding 1s → block-stagger halved, shove resist | S:braced, C:stationary | position | Charge breaks on you | Flank, magic, don't charge | +5% |
| L1b | Cover ally: adjacent ally behind you shares arrow protection | T:aura small, C:behind | position | Archer lane denied | Angle, arcing shots | +5% |
| L3a | Shield rush: dash 3m, push+pin first enemy | A move, E:push/pin | 30 stam | Gap plugged / caster reached | Dodge sideways, brace | +8% |
| L3b | Wall step: guard-speed +50% while allies adjacent both sides | C:neighbors, S | passive | Line advances under arrows | Break neighbors first | +7% |
| L5a | Bulwark: allies behind you +guard regen | T:aura, E:restore guard | position, not attacking | Line rotation | Kill/flank the shield | +12% |
| L5b | Taunt challenge: enemies 8m nerve check or target you 4s | T:circle, S:marked-by | 25 stam, channel 1s | Peels off cleric/archer | High nerve ignores; kill him | +11% |
| L7a | Last Wall: guard can't break while ally within 2m behind; stamina drains instead | C:ally behind, E:convert | stamina drain | Holds impossible gap | Kill ally, flank, drain stamina | +15% |
| L7b | Counter-shove: shove after blocking heavy pins 1.5s | Tr:on block heavy | 15 stam | Punishes heavy spam | Feint heavies, quicks | +13% |
| L9 | **The Line Holds**: 10s, you+adjacent allies can't stagger/break/rout | T:aura, S | once, banner visible | Lost line stands | Wait, flank outside aura, kill shield after | swing |
| Pool | Spear brace (charge dmg reflected as pin); Rotate (swap places with ally behind, both guard); Hold the door (doorway width block); Shield throw (ranged pin, lose guard 5s) | | | | | 5-13% |

## 5. Archer/Ranger — "Where is the angle, and who is exposed?"

| Tier | Skill | Primitives | Cost | Opening | Counterplay | Pts |
|---|---|---|---|---|---|---:|
| L1a | Aimed shot: 2× draw, no scatter, +50% dmg | A modifier | time, ammo | Exposed support punished | Move, shields, cover | +5% |
| L1b | Quick nock: draw 30% faster, scatter +50% | A modifier | accuracy | Volume into crowd | Spread, shields | +5% |
| L3a | Pinning shot: hit target slowed 40% 3s | E:status on projectile | ammo, 20 stam | Charge stuck for warriors | Guard (shield), dodge | +8% |
| L3b | Skirmisher: move at half speed while drawing | A move | scatter +25% | Angle kept vs advance | Cavalry/fast flank | +7% |
| L5a | Mark prey: marked target visible through line, allies' hits on them +stagger | T:mark (visible state) | 15 stam, 1 mark | Focus target | Break line of sight, kill archer | +12% |
| L5b | High-ground mastery: from elevation, range +30%, scatter halved | C:elevation | position | Hill archer fantasy | Take hill, shields, arcing return | +11% |
| L7a | Mage-hunter: arrows vs casting/channeling targets interrupt + bonus stagger | C:target channeling | ammo | Caster shutdown | Shield screen, cast behind line | +14% |
| L7b | Volley discipline: arcing shots scatter halved when allies also volley same point | C:coordinated | coordination | Packed mass punished | Spread, move on whistle | +13% |
| L9 | **Arrow Storm**: 5s, draw instant, unlimited arrows, scatter normal | S | once, visible stance | Pinned line shredded | Shields up, scatter, rush him | swing |
| Pool | Fire arrows (zone ignite, nerve); Bodkin (guard dmg 5→12 vs shield, health dmg halved); Hunter's patience (still 5s → next shot aimed free); Companion hawk (attention/scout, summon-lite) | | | | | 5-12% |

## 6. Cleric — "Who is about to fall, and can I reach them?"

| Tier | Skill | Primitives | Cost | Opening | Counterplay | Pts |
|---|---|---|---|---|---|---:|
| L1a | Steady: touch channel 1.5s, +40 guard +25 stamina ally, 10s lockout/target | T:touch, channel, E:restore | 30 stam | Line survives one more heavy | Interrupt (stagger hit), focus target anyway | +6% |
| L1b | Drag-out: drag fallen 50% faster, drag stamina halved | A drag modifier | hands full | Rescue under fire | Guard the body, shoot dragger | +5% |
| L3a | Field dressing: behind-line heal 5 hp/s channel, out of engagement only | channel, C:not engaged | time, safety | Veterans return | Push the line to reach her | +8% |
| L3b | Sanctuary: zone 4m, allies guard regen ×2 | T:zone/aura | 40 stam, stationary | Rotation point | Area spell, flank zone | +8% |
| L5a | Nerve anchor: allies 8m nerve floor 40 while cleric standing/visible | T:aura, C:visible | position, exposure | Rout prevented locally | Kill/drive off cleric (felt immediately) | +12% |
| L5b | Triage: Steady also cleanses stagger/pin, lockout 6s | E:cleanse | 35 stam | Saved man acts now | Re-pin, focus cleric | +11% |
| L7a | Stabilize at range: downed ally bleed paused 30s, 12m, line of sight | T:bolt ally | charge 3/battle | Rescue window bought | Finish the downed, block sight | +14% |
| L7b | Martyrdom guard: redirect one killing blow on adjacent ally to your guard, once | Tr:ally lethal, E:redirect | once, your guard | Champion saved | Bait it, kill cleric first | +13% |
| L9 | **Not Today**: fallen allies 12m stand at 25% health | T:circle, E:restore | once, long visible channel | Lost line returns | Interrupt channel, guard bodies | swing |
| Pool | Blessed water (zone vs undead/fear); Confession (nerve restore behind line); Relic bearer (aura stronger, slower); Last rites (dead ally nerve +, no rout from that death) | | | | | 5-12% |

## 7. Mage — "Are they stuck yet?"

| Tier | Skill | Primitives | Cost | Opening | Counterplay | Pts |
|---|---|---|---|---|---|---:|
| L1a | Bolt: 30 dmg projectile, 1.5s cast glow | T:bolt projectile | 25 stam, charge | Single exposed target | Dodge, shield, bodies | +5% |
| L1b | Gust: cone push 2m, no dmg | T:arc, E:push | 30 stam | Space vs rusher | Brace, approach staggered | +5% |
| L3a | Shatter circle: r3m telegraph 2s, 40 guard dmg + stagger, 15 health | T:circle area | 50 stam, charge | Packed mass opened | Scatter, shields shrug, interrupt | +9% |
| L3b | Mud patch: zone slow 50% 20s | T:zone, S:slow | charge | Charge dies in mud | Go around, wait | +8% |
| L5a | Prepared mind: +2 charges, choose shapes at muster | charges | preparation | Right spell ready | Scout his preparation | +11% |
| L5b | Twin cast: second bolt at half dmg same cast | A modifier | +20 stam | Two supports threatened | Spread supports | +12% |
| L7a | Wall of force/fire: line zone blocks/punishes crossing 15s | T:line zone | charge, channel start | Chokepoint sealed | Wait, go around, dispel later | +15% |
| L7b | Blink: teleport 6m, 3s vulnerability after | A move, S | 60 stam, charge | Escape rusher / reach angle | Predict landing, archers | +13% |
| L9 | **Formation Breaker**: r6m, guard break + pin all caught, friendly half | T:circle big | once, 4s glow telegraph | Army-scale opening | Scatter on telegraph, bait it | swing |
| Pool | Dispel (end zone/status); Mirror image (attention decoy); Slow fall/feather (terrain); Enchant weapon (ally dmg type change, channel) | | | | | 5-13% |

## 8. Rogue (specialist) — "Who is holding them together, and who is watching?"

| Tier | Skill | Primitives | Cost | Opening | Counterplay | Pts |
|---|---|---|---|---|---|---:|
| L1a | Opening strike: first hit on engaged/unaware target = heavy-equivalent + stagger | C:attention, E:dmg | reveal on attack | Support dropped | Reserves, screen, watch backs | +6% |
| L1b | Slip: dodge distance +50%, through bodies | A dodge modifier | 25 stam | Escape / infiltrate | Pin, corner, area | +5% |
| L3a | Poison: hits apply slow stamina drain 10s | S:poison | charges | Champion tired early | Cleric cleanse, kill rogue | +8% |
| L3b | Smoke: zone blocks line of sight 8s | T:zone, attention | charge | Vanish / cover retreat | Area into smoke, wait | +8% |
| L5a | Caller-hunter: marked officer's tactics ladder disabled while rogue within 10m unseen | C:attention, mark | positioning | Enemy tactics collapse | Bodyguard, spot him | +12% |
| L5b | Second strike: opening strike refreshes if unseen 10s | Tr:unseen timer | patience | Two kills, then out | Keep watching after first | +11% |
| L7a | Sabotage: disable banner/horn/zone, channel 3s adjacent | channel, E:remove status | exposure | Rally denied | Guard the banner | +13% |
| L7b | Ghost step: move unseen through engagement zones at walk speed | C:attention | 40 stam | Impossible flank | Light, dogs/scouts later, screen | +14% |
| L9 | **The Quiet Knife**: next opening strike ignores guard entirely + nerve shock radius | C:unaware, E | once, must be unseen | Key person dies through guard | Never leave key person unwatched | swing |
| Pool | Caltrops (zone slow); Disguise (attention vs faction); Pickpocket orders (intel); Hamstring ambush | | | | | 5-12% |

## 9. Brief trees (specialist/rare; same tier budgets)

- **Bard/Buffer:** L1 Rally cry (nerve +15, 12m, channel, heard) / War drum (march speed); L3 Counter-song (enemy nerve -10) / Inspiration charge (ally stamina restore); L5 Rout reversal (fleeing allies 15m stop, once) / Dirge (deaths near you don't rout); L7 Anthem aura (nerve floor while singing, breaks on hit) / Mockery (enemy officer tactics -1 rung); L9 **The Song That Holds** (army nerve floor 50, 15s, stationary, visible). Risks: aura stacking (never stack, strongest only), passive bot (channel exposed).
- **Paladin:** L1 Smite (marked target bonus guard dmg) / Lay hands (touch heal charges, scarce); L3 Aura of resolve (nerve, only while guarding+visible) / Oath target; L5 Aura widens guarding / Shield of faith (ally guard share); L7 Charge of the righteous (momentum pin) / Aura cleanses fear; L9 **Line That Cannot Break** (aura: no rout while paladin stands). Risk: strictly-better fighter+cleric; gate by oath condition, charges, can't chase and buff.
- **Barbarian:** L1 Rage (dmg up, guard arc down, nerve locked, ends exhausted) / Intimidate; L3 Kill-fed stamina (capped) / Leap attack; L5 Rage shrugs stagger / Blood scent (wounded targets); L7 Unstoppable (pins halved in rage) / Terrifying (nerve aura); L9 **Red Mist** (charge through pins, then collapse stamina 0). Risk: snowball removing stamina brake; cap duration, exhaustion after.
- **Monk:** L1 Flurry (fast quicks, low guard dmg) / Deflect (guard vs projectiles, narrow arc); L3 Dodge-counter / Sweep (pin arc); L5 Stamina flow (dodge refunds on engage) / Pressure point (stamina dmg); L7 Dodge chain / Projectile catch-throw; L9 **Untouchable** (5s dodge-everything, no attack). Risk: kite forever; dodge stamina only refills by engaging, damage loses to guard.
- **Druid:** L1 Roots zone (slow/pin) / Beast form small (form-swap); L3 Mud+thorns zone / Summon beast (points-charged body, upkeep stamina); L5 Bigger zones / Strong form; L7 Overlapping terrain / Pack summon; L9 **The Field Turns** (roots across formation). Risks: summon points leakage, zone stacking (strongest only).
- **Sorcerer:** mage shapes paid in stamina/health, fewer shapes, metamagic modifiers (widen/quicken at cost), surge instability trigger; L9 overcharged spell wounds caster. Risk: strictly-better mage; fewer shapes, burns out in long battles.
- **Warlock:** reliable bolt (windup+HP cost), curse=mark+status, patron gifts stranger statuses, pact = post-12 path with visible price/debt events; L9 patron intervenes. Risks: bolt spam vs archers, pact as only road past 12.

## 10. Equipment abilities (same pricing)

Gear power budget spent as traits, each priced like a skill of its tier:
guard-breaker (+15 guard dmg heavies, ~+8%), arrow-proof weave (guard stops
arrows at high guard cost, +10%), featherweight (dodge cost -25%, +6%),
oathbound (nerve floor while oath kept, +8%), vampiric (kill restores 10 health,
+9%, combo risk with Momentum), banner of X (aura nerve, +12%, makes bearer
target), spring boots (dodge distance, +5%), mage-bane (interrupt on hit vs
channel, +8%), healer's kit (drag/heal speed, +6%), spiked shield (block deals
5 guard dmg back, +7%). Weight/stamina tax offsets; named items carry history.

## 11. Mandatory-dip and combo risks

- **Fighter L1-L3 dip** (feint/press or brace) correct for everyone → gates:
  signature at L5, potency by tree level, effective-level formula.
- **Cleric L1 Steady dip**: every army wants it; lockout + channel + tree potency
  must make plain cleric better than dipped warrior. Batch: pure vs dip equal level.
- **Rogue opening strike dip** for warriors: require attention condition + reveal;
  warrior body is watched, rogue kit is not free.
- **Momentum + vampiric + kill-fed rage**: stamina/health snowball removing the
  hero brake. Chain caps, exhaustion, one refund source rule.
- **Aura stack** paladin+bard+cleric+ banner: never stack, strongest applies,
  diminishing nerve returns per battle.
- **Mark + smite + opening strike** burst on support: conditional+visible, three
  people coordinating should kill; prevent one multiclass doing all three (gates).
- **Heal+guard loop** cleric+shield: throughput must lose to focused heavy guard
  damage; battle-length distribution is the test.
- **Ultimate trading** at 40v40: rarity (class 9 famous/expensive) + telegraphs.
- **Blink/ghost-step + opening strike**: teleport assassin; vulnerability window,
  unseen requirement.
- **Zone stacking** mud+roots+smoke+wall: strongest only, visible borders.

## 12. How to use this catalogue

Per class-roles §6/§8: try in sandbox, answer six questions, check chances /
skill pays / plain useful / hands-on, ultimates last. Price check first with
proxy (budget lint ±10%), then matchup matrix, then substitution test. A skill
that can't state its opening, counterplay, and point value doesn't enter sandbox.

## Archer paths (built 2026-12-30, PR #42)

Foundation: partial draw (damage/speed/spread scale with draw fraction),
hold-at-full-draw stamina drain and shake, move-while-drawn at a
path-dependent share, accuracy by calm/pressure/stamina. Release looses;
player and AI use the same `shoot_held` command.

Exclusive tiers, same points each side (1.08 / 1.12 / 1.15 multipliers):
L3 Steady Hands vs Quick Fingers, L5 Piercing Shot vs Moving Draw,
L7 Patience vs Rhythm. Deadeye: long draw, enormous pierced arrow, few
arrows, stillness accuracy, cheap hold. Skirmisher: partials at near-full
value, moving draw, many arrows, stamina refund on hit. Synergy compounds
within a path; a hybrid pays full points and gets anti-synergy, by design.
Counters differ: Deadeye is rushed and dodged; Skirmisher plinks on
shields and is cornered. Skills are data (`crates/sim/src/skills.rs`),
scenario groups name them in `skills: [...]`.
