# Warband equipment, abilities, and point pricing (brainstorm)

2026-12-29. Proposal only, nothing approved. Menu to try in sandbox, priced so trials
start near sane.

## Correction first

Earlier review priced gear `points_multiplier = sqrt(offense × durability)`. Wrong by a
square root: +1 level multiplies offense and durability each by 2^(1/4)≈1.189 and points
by 1.414; sqrt(1.189×1.189)=1.189≠1.414. Correct: **`points_multiplier = offense_mult ×
durability_mult`** (damage dealt before dying scales with DPS × survival time).

## Pricing system

One currency: points, `points(level)=2^((level-1)/2)` (recruit 1, L5 veteran 4, L9
champion 16). Equivalent levels `ΔL=2·log2(points_mult)`. **Gear power: power 8 = +1
equivalent level in the item's primary domain** (power-p weapon adds p/4 stat-levels of
offense). Power 4 sword: offense ×1.189, +0.5 equiv levels. Power 10: ×1.54, +1.25.
Deliberately not "power 2 = one level" (power-10 item ≈5.7 recruits, gear replaces
person). Legendary item = serious edge; legendary kit transformative; neither makes a
recruit a champion. You still have to beat the owner.

Kit cap: offense and durability contributions each capped at +3 stat-levels. Full
legendary kit: points ×2.83, +3 equiv levels. Recruit in relics ≈ L4; champion in relics
≈45 pts ≈ L12. Past cap converts to nothing (muster decision: spread vs concentrate).
Split by domain: relic blade doesn't make you durable; plate doesn't make you lethal.

Trait price = expected battle swing: `trait_power_cost = 16·log2(1+swing)` (+6%→1.3,
+10%→2.2, +20%→4.2, +41%→8.0). Swing estimated uses×effect×p_success vs baseline
(sustained DPS ≈37.5 stamina-capped). Unexpressible (teleport) = sim-priced by batch
win-rate delta, recorded as such. Item budget: stat spend + trait spend + weight tax
(negative) ≤ power.

Budget lint (Layer 0): proxy points within ±10% of declared; dominance check (no weapon
beats same-power option on sustained DPS + guard DPS + damage/stamina all three);
weakness+counterplay prose required; single item ≤+2.5 stat-levels/domain; traits key on
visible states only. Validation: substitution test (10% points swap, flag <40% or >60%
everywhere, 1000 paired seeds), price regression residuals in proxy.toml, owner test
(recruit with item must not reliably beat its veteran owner), kit-cap test, golden seeds.

## Slots

Main hand (offense), off hand (shield/second weapon/focus/banner/empty grip bonus),
body (armor), head (small durability, perception/nerve tradeoffs), trinket ×2 (trait
budget), banner command-only (nerve radius, priced in command points), consumable belt ×2
(priced per battle). Two-hand weapons occupy both; shield + two-handed cast don't coexist.

## Weapons (offense index vs arming sword baseline quick 25/25 heavy 50/60)

Arming sword 1.00 baseline. Spear 1.15 reach 2.4 brace, helpless inside 1.2m. Pike 1.25
formed, useless alone. Greatsword 1.35 crowd, long windups, no shield. War axe 1.10
guard-breaker. Mace 1.05 block-stagger on quick. Dagger 0.85 cheap stamina, opening
synergy. Rapier 1.05 feint duelist, pitiful guard damage. War bow 1.30 ranged ammo 20.
Crossbow 1.15, 40 bolt 5s reload (watching-role risk). Sling 0.80. Staff 0.60 cast tool.
Flail 1.10 wraps guard arc, friendly-fire prone. Halberd 1.20 two-hand slow turn.

## Armor and shields (visible properties, never damage %)

Coverage arc, stops-projectiles threshold, mass. Cloth D0.90 guard80 arc120 speed3.1;
leather 1.00/100/120/3.0; mail 1.20/125/130/2.8 stops at high guard cost; scale
1.30/135/130/2.7; plate 1.45/150/140/2.5; relic plate 1.68 cap/170/150.
Shields: buckler 90/110° counter triggers; round 130/145°; kite 150/160° (basic-troops
shield); tower 190/175° offense 0.70 wall; banner shield nerve aura, bearer is target.

Weight tax: −2% stamina regen/kg over 15kg, dodge cost +1/5kg over. Stamina never scales;
gear must not scale it back. Upkeep ∝ power²/battle; unpaid → condition −1 power/battle.
Looted gear damaged in the winning fight (−1 until repaired). Troops buying own kit buy
toward traits (glory-hound offense, steadfast durability).

## 44 gear traits (primitive compositions, power cost)

Weapon: Guardbreaker 2.5 (heavy guard +15, breaks 150 in 2), Keen 1.5 (stagger at 15%),
Momentum 1.8 (kill→+15 stamina chain-capped), Duelist 1.2, Reach mastery 1.0, Hooking
1.4 (pull guarding target), Serrated 1.6 (bleed), Shocking 1.1 (guard break→nerve −5
nearby), Merciful 0.5 (fells→downed, ransom), Executioner 1.3, Featherweight 1.7
(attack stamina −20%), Balanced 1.0 (feint recovery halved).
Armor/shield: Braced 1.8, Bulwark 1.6 (allies behind guard regen), Thorns 1.0, Second
wind 1.4 (guard break→+30 stamina once), Last wall 2.8 (guard can't break, ally behind,
stamina drains), Arrow-catcher 1.2, Sure-footed 1.3 (pin halved), Quiet 0.9, Warm 0.7,
Heraldic 1.1 (nerve aura, enemies prioritize you).
Trinket: Steady hand 1.2 (scatter −30%), Hawk eye 1.0, Iron nerve 1.5, Luck stone 2.0
(fell→downed 1hp once), Blood vial 1.6, Swift boots 1.4, Grip gloves 0.6, Saint's finger
1.3, War horn 1.5, Smoke charm 1.7.
Cursed (negative cost): Hungry blade −1.0, Heavy soul −0.5, Glory-seeker −0.3,
Oathbound −0.8, Whispering −0.4.
Set/culture: Shieldwall kin 1.9, Steppe rider 1.2, Dwarf-forged 0.8, Elf-woven 0.9,
Legion issue 1.0, Funeral black 0.7, Pilgrim's kit 1.1.

## Relics (power 8–12, named, history, upkeep, owner fights with it)

Banner Shard of the Ninth (ally falls→allies +40 guard/nerve, sim-priced line-only),
Ford-Keeper's Pike (terrain-conditional, price 60%), Widow's Argument greatsword
(Momentum + Hungry curse), Saint Brigid's Buckler (support-priced), Boots of the Ninth
Mile (strategic > battle value), Quiet Bell (death-trigger, price per wearer class),
Oathkeeper's Mail (Last wall + Oathbound, target +30–50% time-to-break), Arrow of the
Last Archer (consumable). Relics break practice-cap-12: extraordinary event with
obligations, not stat stick.

## Consumables (points/battle)

Field dressing 0.15, stamina draught 0.20 (hero-brake bypass: cap 1, crash after — most
dangerous item here), fire pot 0.35, smoke bomb 0.25, caltrops 0.20, war paint 0.10,
blessed oil 0.15, good ration 0.08.

## Worked examples

Militia spear power1 points×1.09 +0.26 levels (line value, alone worse — correct).
Knightly longsword+Guardbreaker power6 ~+0.75, matchup-flipping vs shield, batch
mandatory. Mail+round shield ×1.31 +0.78 line anchor. Tower shield+Bulwark personal
×1.12 understates ally value. War bow+Hawk eye ×0.91 alone, positive in line (role
pricing, substitution only). Luck stone value ∝ wearer value. Widow's Argument recruit
≈1.4pts still loses to veteran; champion 22pts, sway not solo.

## Decisions for Mitchell

1. Formula correction O×D. 2. Power 8 = +1 equiv level, kit cap +3/+3. 3. Role-priced
items worth <1 alone, priced by substitution? 4. Stamina draught exists at all?
5. Cursed items giving budget back: fun muster decision or complexity?

## Decisions (Mitchell, 2026-12-29)

- **Gear power: power 8 = +1 equivalent level** in the item's primary domain, kit cap
  +3/+3 stat-levels. Gear amplifies a person; it never substitutes for one.
- **Role pricing accepted:** items like the war bow and tower shield may declare points
  below 1.0 alone and are judged by substitution tests in line battles, not duels.
- **2027-01-02 (Mitchell, M9 stat rework):** levels are much smaller (`docs/plans/2027-01-01-m9-leveling.md`,
  part 3), and gear should count for more than levels early on. So every "equivalent level" above is out of
  date. Worth stays offence × durability × gear. M11 sets gear's numbers again.
- **2027-01-02:** gear can require a minimum attribute. A soldier below it cannot use the piece.
