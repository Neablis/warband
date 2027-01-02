# M9 — Abilities, stats and leveling (planned 2027-01-01)

**One goal:** growing a soldier is worth doing. You fight, your soldiers earn experience, you decide
what they become, and the next fight feels different because of it.

Plan: `docs/plans/2027-01-01-m9-leveling.md` (decomposition map there).
Screens: `docs/specs/assets/2027-01-01-m9-level-up-mockup.html`,
`docs/specs/assets/2027-01-01-m9-skills-mockup.html`. Why it works this way:
`docs/architecture/ADR-005-a-level-is-only-attributes.md`.
**Status: approved to build as planned, Mitchell, 2027-01-01.** Aiming was added by Mitchell on
2027-01-02 ("Add aiming to M9"); how it looks still needs his approval before it is drawn. Merging and the playtest verdict stay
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

Shown to Mitchell with decision 13: 30 and 5 degrees are the whole cone; the circle is that wide at
middle range, grows with distance and ends about 1 body wide; aim time comes from DEX, about 3 s at
level 1, 2 s at level 5 and 1.2 s at level 9; holding costs stamina as now; he sees a picture before the
cone is drawn in the game.

My calls on aiming, **not yet confirmed by Mitchell:**

| Call | Why |
|---|---|
| The fully aimed cone is the same at every level; only the time changes | His words for levels were about time. At the same hold, a trained archer is still far more accurate |
| DEX no longer narrows a shot by itself | It would count twice, and DEX may already be worth too much |
| The cone tightens fast at first, then slowly | Loosing early is a real choice up close. Otherwise a full aim is always best |
| Steady Hands halves the full cone (its number was 0.18, now 0.5) | At 0.18 it would undo the change at level 3 |
| An enemy within 7 m adds 10 degrees; walking at full draw slows aiming to the walking share | An archer should lose up close. Moving Draw keeps its point |
| A fully aimed arc hits someone standing still every time, more than today | It follows from a circle 1 body wide. Measured; if arcs got stronger, 3 bodies wide is the fix |

My calls, approved with the plan:

| Call | Why |
|---|---|
| Every race gains 4 points a level: human 1 CON by nature + 3 placed, elf 3 DEX + 1, orc 3 STR + 1 | Equal totals keep races fair. Each can reach something the others cannot: only an elf can gain 4 DEX a level |
| "Dex to an elf scales better" means an elf **gains** more DEX. One point of DEX does the same for everyone | Otherwise two soldiers with 999 DEX would shoot differently (decision 4) |
| 8 points double what an attribute controls: STR melee damage, CON health and guard, DEX arrow damage | With 2 STR and 2 CON a level this is exactly today's strength at every level. CON no longer raises stamina |
| One rule everywhere, so about 19 old scenarios with trained archers change | DEX speeds up the bow as well. Measured before and after; anything one-sided is retuned |
| The aura comes from Charisma only. Veterans already placed in scenarios get enough to keep theirs | Level 5 giving an aura would be level doing something by itself |
| You can command as many soldiers as your Charisma score | Shown as a fact on the screen; nothing uses it until recruiting |
| A skill pick at levels 3, 5 and 7. Each pick is the next untaken step for the weapon in hand | Someone new to the bow starts with its first skill |
| Reaching the next level costs twice what the soldier is worth now: 2 at level 1, 8 at level 5. Growth stops at 12 | About one level a fight early on, slowing after |
| Experience counts win or lose | A lost fight still taught them something |
| Auto level is on for everyone at the start | The player turns it off for those they care about |
| Title = a word for the attribute that grew most + a word for the skills that work now: "Mighty Reaper" | Until something has grown, "Recruit" |
| The screen has an "Enemy level" setting | Otherwise the third fight is no test |

## Regression guard

- Skills moving to data changes nothing: same fights, same hashes, proven before any number moves.
- Scenarios with only swords and shields keep their results, except where a veteran's Charisma
  changes nerve or an aura. Each one that moves is listed with its reason.
- Aiming changes only fights with a bow in them. The eight built-in fights keep their hashes.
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
