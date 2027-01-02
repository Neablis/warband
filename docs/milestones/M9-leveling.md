# M9 — Abilities, stats and leveling (planned 2027-01-01)

**One goal:** growing a soldier is worth doing. You fight, your soldiers earn experience, you decide
what they become, and the next fight feels different because of it.

Plan: `docs/plans/2027-01-01-m9-leveling.md` (decomposition map there).
Screens: `docs/specs/assets/2027-01-01-m9-level-up-mockup.html`,
`docs/specs/assets/2027-01-01-m9-skills-mockup.html`. Why it works this way:
`docs/architecture/ADR-005-a-level-is-only-attributes.md`.
**Status: approved to build as planned, Mitchell, 2027-01-01.** Aiming was added by Mitchell on
2027-01-02 ("Add aiming to M9"), and the stat rework the same day (decisions 14 to 20).
How aiming looks still needs his approval before it is drawn. Merging and the playtest verdict stay
Mitchell's.

Mitchell, 2027-01-01: "the goal of a milestone is to refine a gameplay mechanic". So this is one
battle, one level-up screen, and the same battle again. It is not a chain of battles.

## Solving

1. **Experience.** Damage to an enemy earns experience by what that enemy is worth. Half goes to
   whoever did the damage; half is a pool the player hands out, or shares evenly with one button.
2. **A level is only attributes.** Each level gives some attributes by nature and some to place.
   Race sets the split. Nothing else in a fight reads the level.
3. **Race growth.** Human, elf and orc as growth rows only. How races look is M10.
4. **Auto level, on or off.** On, a soldier keeps building what they already are.
5. **Titles.** What a soldier has become, read from skills and attributes. Never selected, and no
   effect in a fight.
6. **Gear, not class.** A soldier holds a sword, a shield and spear, or a bow, and can change between
   fights. Attributes stay as they are. Skills tied to other gear sleep.
7. **Skills as data.** The bow's six move over unchanged first, then live reload, then six for the
   sword and six for the shield.
8. **Squads are named and mixed.** "Ash Company: 3 swords, 1 shield", not "Warrior squad".
9. **A scenario made to test this,** and the screen after it.
10. **Aiming.** A bow starts inaccurate and steadies while the draw is held. Training makes that
    faster. This is the answer to archers being too strong.

## Not solving

- A chain of battles, saving to disk, pay, hiring, or death that lasts. Everyone returns for the next
  fight, the fallen too.
- **How races look,** racial starting scores and hiring by region (M10 and later).
- **Gear as items** (M11). The three weapon kits are today's three troops.
- **The relic.** It moves to M11 with the rest of gear (my call).
- New buttons in a fight, ultimates, mage and cleric, and growth past level 12.
- A command limit inside a battle. It will block recruiting when recruiting exists. Losing Charisma
  in a battle never shrinks a squad.

## Decisions

Mitchell, 2027-01-01:

1. Fight, level up, fight again, in one scenario made for it.
2. Experience by enemy worth. Half earned, half handed out.
3. "Troops are just troops with different gear." A sword soldier can take a bow and start becoming an
   archer; their attributes are what they were at that moment.
4. "Leveling is the combine attributes." Level 1 with 999 DEX shoots the same as level 20 with 999
   DEX.
5. Skills can be tied to gear. Without the gear they cannot be used.
6. Charisma sets how many troops you can command (recruiting only) and the aura that helps troops
   nearby.
7. Attribute text is plain facts, the same for everyone. No "little value for warriors".
8. A full set for sword and shield, like the bow's. The twelve in the picture are the starting set.
9. Nobody selects an archetype. It guides auto leveling, and a title may come from skills and
   attributes.
10. A squad is whoever is in it, and may have its own name.
11. Race changes growth: some attributes by nature, some to place. Humans get less by nature and
    place more; elves get more DEX and place less; orcs lean to strength.
12. Races are their own milestone after this one. Approach their looks like gear: one shared body,
    changed by race and by gear, with no separate art per race and no loss of speed.
13. Bows need aiming (added to M9 on 2027-01-02). An arc's landing circle starts 4 to 5
    characters wide and shrinks while held. A direct shot starts at about 30 degrees and gets down to
    about 5. The arrow can go anywhere inside. Higher levels need less time.


Mitchell, 2027-01-02, the stat rework:

14. "The weapon shouldn't decide the stats, the stats decide the weapons impact." Everyone starts at 10 in
    all six. Races differ by how they grow.
15. "Scaling should be smaller": gear counts for more than levels early on, skills are the real impact at
    early levels, and levels show at high ones. A straight line, no doubling: STR +2% melee damage, DEX +2%
    bow damage and +1% draw, aim and swing speed, CON +2% health and guard, for each point.
16. The cap is 99. (Decision 4's 999 was an example of the same rule.)
17. INT and WIS do nothing yet and are kept for magic, which will not be only for mages and clerics:
    "maybe warriors get a flame strike".
18. Stats stay out of the game's inner workings: no score changes target picking, reaction time, walking,
    turning, arrow speed, splash, or an arrow's spread except through aim time. INT's extra arrow becomes a skill.
19. CHA is morale, the aura, and following orders better, "like shield wall".
20. What a soldier is worth, and what a level costs, come from a fixed sum of attributes and gear, and are as
    flat as the new strength. Gear can require an attribute (built with gear, M11).

Mitchell, 2027-01-02, answering the build's questions:

21. A maxed soldier is worth "About eight recruits" on stats alone. This bends decision 15: growth gets
    steeper at very high scores, and stays a straight line everywhere a level up to 20 can reach. He was told
    it bends that rule and was not yet measured.
22. Aim time gets 9% a point of DEX, for aim only (3.0, 1.7 and 1.2 seconds at levels 1, 5 and 9). Settles
    the "he has to pick" below.
23. Brace works "Standing still only".
24. Lobbed shots: "All 3 inside, 3 bodies wide". The three arrows are no longer fanned; each lands anywhere in
    the circle, which ends 3 bodies wide instead of decision 13's 1. This is for lobs only.
25. Skirmisher, which aiming took from 55% to 0% against ten swords: "Give the tree a real aiming bonus". He
    sees the rule with its price and counter before it is built.
26. Friendly hits: "Make computer archers more careful", a wider gap around friends.

Shown to Mitchell with decision 13: 30 and 5 degrees are the whole cone; the circle is that wide at
middle range, grows with distance and ends about 1 body wide; aim time comes from DEX, about 3 s at
level 1, 2 s at level 5 and 1.2 s at level 9 (**decision 15's 1% a point gives 3.0, 2.8 and 2.6: he has to
pick**, plan part 11); holding costs stamina as now; he sees a picture before the
cone is drawn in the game.

My calls on aiming, **not yet confirmed by Mitchell:**

| Call | Why |
|---|---|
| The fully aimed cone is the same at every level; only the time changes | His words for levels were about time. At the same hold, a trained archer is still far more accurate |
| The cone tightens fast at first, then slowly | Loosing early is a real choice up close. Otherwise a full aim is always best |
| Steady Hands halves the full cone (its number was 0.18, now 0.5) | At 0.18 it would undo the change at level 3 |
| An enemy within 7 m adds 10 degrees; walking at full draw slows aiming to the walking share | An archer should lose up close. Moving Draw keeps its point |
| A fully aimed arc hits someone standing still every time, more than today | It follows from a circle 1 body wide. Measured; if arcs got stronger, 3 bodies wide is the fix |

My calls in the stat rework, **not yet confirmed by Mitchell:**

| Call | Why |
|---|---|
| A veteran in an old scenario pays for their Charisma out of their own 4 points a level | The aura stays, and nobody has more points than a soldier you could raise. Level 9 is STR 21, CON 21, CHA 20 |
| Worth is damage × speed × staying power. CHA, INT, WIS and skills add nothing to it | What Charisma does is for others and is not measured yet. A commander with high CHA is therefore cheap for now |
| A bow's reload gets 1% a point with the draw | It is the bow's version of recovering from a swing |
| Nerve stays at 3% a point of CHA, and the aura still runs from 12 to 20 | He named no new number |
| The bow kit keeps its 80 health, where a sword has 100 | It is the light kit, not the person. Taking a bow still lowers health |
| Fear still needs 4 times the worth, so no one is feared for their level | Champions in old tests get 99 STR and 99 CON, worth 7.7 recruits |
| INT's extra arrow waits in `docs/candidates.md` | Both bow trees are full at levels 3, 5 and 7. It needs no code: one row in the skills file |

My calls, approved with the plan. Where decisions 14 to 20 changed one, it says so:

| Call | Why |
|---|---|
| Every race gains 4 points a level: human 1 CON by nature + 3 placed, elf 3 DEX + 1, orc 3 STR + 1 | Equal totals keep races fair. Each can reach something the others cannot: only an elf can gain 4 DEX a level |
| "Dex to an elf scales better" means an elf **gains** more DEX. One point of DEX does the same for everyone | Otherwise two soldiers with 999 DEX would shoot differently (decision 4) |
| ~~8 points double what an attribute controls~~ **Replaced by decision 15** | CON still does not raise stamina |
| One rule everywhere, so every old scenario with anyone above level 1 changes (was: about 19, with trained archers) | Growth is smaller for everyone. Measured before and after; anything one-sided is retuned |
| The aura comes from Charisma only. Veterans already placed in scenarios get enough to keep theirs | Level 5 giving an aura would be level doing something by itself |
| You can command as many soldiers as your Charisma score | Shown as a fact on the screen; nothing uses it until recruiting |
| A skill pick at levels 3, 5 and 7. Each pick is the next untaken step for the weapon in hand | Someone new to the bow starts with its first skill |
| Reaching the next level costs twice what the soldier is worth now: 2.00 at level 1, 2.69 at level 5 (was 8), 3.92 at level 11. Growth stops at 12 | Decision 20. About two thirds of a level for a won fight against your own level, at any level |
| Experience counts win or lose | A lost fight still taught them something |
| Auto level is on for everyone at the start | The player turns it off for those they care about |
| Title = a word for the attribute that grew most + a word for the skills that work now: "Mighty Reaper" | Until something has grown, "Recruit" |
| The screen has an "Enemy level" setting | Otherwise the third fight is no test |

## Regression guard

- Skills moving to data changes nothing: same fights, same hashes, proven before any number moves.
- A fight where everyone is level 1 keeps its hash through the stat rework. Every fight with someone higher
  moves, and is listed with its reason.
- Aiming changes only fights with a bow in them: no built-in fight's hash moves for it.
- No soldier's numbers are worked out again during a step. Large battles get no slower.

## Exit gate

- [ ] Mitchell plays the leveling scenario for at least three fights in a row: hands out experience,
  levels someone by hand, leaves others on auto, gives a sword soldier a bow, and says growing them
  is worth doing. Mitchell's verdict, not a proxy.
- [ ] Two soldiers with the same attributes, gear and skills have identical numbers at level 1 and
  level 20, for all three weapons.
- [ ] The bow's six skills run from the file with every hash unchanged, and no skill's name appears
  in `crates/sim/src` outside tests.
- [ ] Changing a number in the skills file changes the next fight with no rebuild. A broken file
  keeps the last good one and says what is wrong.
- [ ] Mitchell has approved the picture of the cone and circle, and the game's own picture matches it.
- [ ] Holding a draw narrows a direct shot from 30 degrees to 5 and an arc's circle from about 4.6
  bodies to 1 at 25 m, and arrows land anywhere inside. Player and computer archers follow one rule.
- [ ] Hit rates at levels 1, 5 and 9, at 10, 20 and 30 m, are in this file, and at the same short hold
  a higher level hits more often.
- [ ] Every old scenario with a bow is measured before and after aiming, 200 fights each, with arrows
  that hit friends. Archers win less than before, and Mitchell accepts any scenario that became one-sided.
- [ ] The `company_lessons` orders test, failing since part 3, is measured again with aiming in, and
  passes or is settled by Mitchell.
- [ ] Each of the twelve new skills is measured with and without, 200 fights each. Any that wins under
  45% or over 70% is fixed, or accepted by Mitchell by name.
- [ ] Every race and every weapon is measured at equal levels, and each attribute is worth placing
  for at least one build. The table is in this file.
- [ ] Old scenarios before and after are in this file. None that was winnable for both sides has
  become impossible for one.
- [ ] A mixed, named squad keeps its name and members when someone changes weapon, and takes orders
  as one squad.
- [ ] `long-battle-500` and `crowd-500` are no slower than `main`, measured alone on one machine.
- [ ] CI green on the top part.

**Boxes the stat rework touches.** Only Mitchell changes a box, so they stand as written:

- *Each attribute is worth placing for at least one build* cannot pass for INT and WIS, which do nothing
  until magic. Proposed: say STR, DEX, CON and CHA.
- *None that was winnable for both sides has become impossible for one* will fail at first for old battles
  where a few high levels held off many recruits (plan, part 3). He picks: fewer enemies, or accept it.
- *At the same short hold a higher level hits more often* holds, but only just: 33% against 29% at 10 m. His
  answer on aim time decides it.
- M2's and M5's ticked boxes about a level 9 champion beating five recruits, and matching about eight, will
  not hold for level 9. A champion with 99 STR and CON should meet them (worth 7.7), which part 3 measures.
