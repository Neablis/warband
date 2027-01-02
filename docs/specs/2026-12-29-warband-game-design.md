# Warband game: design

Status: approved 2026-12-29. Nothing is built yet. How the basic troops work is in `2026-12-29-basic-troops-design.md`. What each class is for is in `2026-12-29-class-roles-design.md`.

Amended 2026-12-29 after a review of the core loop, approved by Mitchell: opponents react no faster than people, a champion's quick attack fells a recruit, everyone can shove, falling in the sandbox wakes you as a nearby ally, and a test of the career comes before relics and classes.

Amended again 2026-12-29, approved by Mitchell: what you do in battle drives reputation and promotion, the time between battles is for building a force rather than talking, commanding is the main road, staying a soldier is viable all game, and "First command" replaces the recruit's week.

Amended a third time 2026-12-29, approved by Mitchell while planning the duel: a heavy attack beats a guard, a clean hit knocks its target out of step, and turning takes time.

Items marked **(my call)** were filled in by Claude and not explicitly chosen. All numbers are starting values, to be tuned in the sandbox.

## 1. Intent

A single-player, top-down, 16-pixel warband simulator in a classic fantasy world that runs with or without the player.

**The heart of the game is a living chain of command, where what you do in battle decides who you become.** Commanding is the main road: you choose, outfit, upgrade and lead troops, while someone above you gives the orders. Staying a soldier is also a full career, viable for the whole game. Other systems exist to make those careers matter, and stay simpler.

### Goals
- Battlefield choices, not conversations, define who you are and how the story goes.
- Building a force is a main pleasure: the right troops, gear and upgrades.
- A soldier's career is fun by itself, not a tutorial before owning a warband.
- Every major system gives both a commander and a career soldier a decision. One that serves only one of them is redesigned or questioned. Diplomacy, which belongs to high command, is the one exception (my call).
- Every soldier uses the same races, classes, skills and gear rules as the player.
- Fighting is good both in a duel and in a crowd.
- Basic troops do one classic job, so commanding them holds few surprises. Special troops and the player can be hybrids.
- Support roles are useful and fun to play.
- Most people are weak; a rare few are worth armies.

### Not in scope for now (my call)
Multiplayer, browser and mobile versions, deep town-running or trade, and socializing as an activity (campfire talks, reassuring troops, friendship meters).

### What would make it a failure, even if it works
- Duels are good but crowds are noise, or crowds are good but duels are dull.
- The player wins battles alone at low level, so the army is decoration.
- Officers' skill only matters while the player is watching.
- Refusing a bad order is always right, or always wrong, so it is not a choice.
- One career is always richer, safer or faster than the other.

## 2. The player's life

### The loop
1. **Orders:** you are told your job, and you can see the ground.
2. **Battle:** you fight, and choose whether to obey, exceed or refuse.
3. **Report:** one quick screen of what you did, who saw it and what it changed.
4. **Muster:** spend limited money and choose what comes next.
5. **The next battle,** shaped by your reputation and your choices.

### Battles
- Real-time control of one body, at every rank.
- Orders can be disobeyed. The cost is social (trust, reputation, discipline), not a "mission failed" screen.
- The player's local fight matters even when the wider battle is lost.
- Promotion depends on who saw you, what they think of you, and which posts are vacant. It is an offer: turning it down is not punished, and one can be accepted later.

### Deeds and reputation
Reputation comes from what you do in battle and who saw it.

| You | It can win you | It can cost you |
|---|---|---|
| Trust the unit beside you and hold | Their loyalty, and a line that holds | Being flanked if they break |
| Go beyond orders for something heroic | Fame, loot, promotion | Dead troops, a gap you left, an angry commander |
| Refuse a bad order | Living troops who will follow you | Pay, rank or gear, or a charge of cowardice |
| Obey a bad order | Your commander's favor | Troops you spent money and battles building |

- **Audiences judge separately.** Your troops, your commander and the enemy can read the same act differently.
- **A doubtful order is not always a bad one.** Sometimes the commander knows something you don't, and you find out afterward.
- **Troops earn traits by what they do in battle,** such as a recruit who held a gap becoming steadfast (my call). Personality shows in how they fight.

### Between battles
- **The muster** is where a commander hires, outfits, upgrades and assigns troops, with too little money for everything. Losing troops hurts because you built them.
- Conversation is never an activity of its own. What people think shows in the report, in who will serve with you, and in how they fight.
- **Diplomacy** arrives only at high command.
- Key moments (ambush, summons, a fight on watch) are played on foot in the battle view.
- Pay, loot shares and rations flow through the chain of command.
- A soldier can finish a contract, buy their way out, or desert and be hunted.

### Two careers, one set of systems

| System | As a commander | As a career soldier |
|---|---|---|
| Hiring | You pick troops | Commanders bid for you, and you choose whom to serve |
| Outfitting | You equip a force on a budget | You put everything into one body and one style |
| Upgrades | Better troops and unit roles | Mastery and elite posts, such as champion, banner bearer, bodyguard or scout (my call) |
| Orders | You give them, and answer to those above you | You get harder jobs: kill their champion, hold the bridge |
| Defying orders | You save or spend your troops | Nearby soldiers may follow your lead, even without rank |
| Reputation | Better recruits and bigger commands | Better offers, enemy fear, and allies who hold because you are there |

A famous soldier changes a battle by steadying allies, frightening enemies and opening gaps, not by winning it alone. You can move between the careers in either direction (my call).

### Command
- **Level** is what you can do. **Rank** is who listens to you. They are independent.
- Officers get a rough battle map showing only what they have seen or been told.
- You can order anyone below you, at any depth. Whatever you don't order, your subordinates decide using their own skill and personality.
- A commander may fight in the front line and trust the captains. The result depends on who was chosen.
- Fighting and leading are separate abilities. Leadership is never shown as a number (my call); it is judged from record, witnesses and experience.
- Passing someone over for promotion can hurt them. They may sulk, leave, undermine the choice, or prove you wrong.
- Bypassing an officer to order their troops is noticed (my call).

### Starts
Recruit, mercenary leader, rich noble with a bought band, prince with assigned rank. All are one system: a person placed in a hierarchy. Authority is **granted, bought, inherited or earned**. Trust is tracked separately, per person.

### Death modes
| Mode | On death | Saving (my call) |
|---|---|---|
| Iron Man | The story ends | One automatic save |
| Legacy (default) | Continue as someone you knew, or a stranger | One automatic save |
| Easy | Wounded or captured, never killed | Free saving |

Legacy is built first, because taking over any person is the hard part.

## 3. Power, classes and gear

### Power curve
Revised by Mitchell 2027-01-02 (M9): growth is small and even, gear counts for more than levels early on, and levels show at high ones. What a soldier is worth is a fixed sum: **damage × speed × staying power × gear**, each from attributes where 10 is ordinary. For an ordinary soldier of a level that is `points = (1 + 0.04 × (level - 1))²`.

| Level | Who | Points |
|---|---|---|
| 1 | Recruit | 1.00 |
| 5 | Veteran | 1.35 |
| 9 | Famous champion | 1.74 |
| 12 | The end of practice | 2.07 |

The most attributes alone can give is about 15 (all at the cap of 99), and about 8 for a sword with 99 STR and CON. **Open, for Mitchell:** heroes, archmages and near-gods (13, 17 and 20; once 64, 256 and 700 points) have to get the rest from skills, magic and gear.

Points are a prediction of worth, not a stat. Automatic battles then correct the guess.

### Growth
- Revised by Mitchell 2027-01-01 (ADR-005, M9). **Experience comes from what the enemy was worth,** not from using a skill. Half goes to whoever did the damage, half is the player's to hand out.
- **A level is only attributes.** Some come by nature, some are placed. Two soldiers with the same attributes, gear and skills fight the same at any level.
- A level costs twice what the soldier is worth, so each costs a little more than the last. Weak opponents teach less.
- Attributes start at 10 for everyone and stop at 99. STR is melee damage, DEX bow damage and speed of hand, CON health and guard, CHA morale, the aura and following orders. INT and WIS are for magic, which any class may learn some of.
- Support actions earn growth when they matter: healing a real wound, or a rally that stops a rout.
- Any person can enter any tree. Neighboring trees have synergies; the strongest skills need deep commitment. A skill may need its gear in hand.
- Nobody selects an archetype. Auto leveling keeps building what a soldier already is, and their title comes from their skills and attributes.
- **Each class has an ultimate,** unlocked at class level 9 and usable once per battle. It is that class's best moment made huge, everyone can see it coming, and enemies have them too.
- Race sets how much of each level is natural and how much is placed. Any race can do anything, some with more difficulty.
- **Practice stops near level 12.** Going further needs an extraordinary event: a pact, a relic, divine favor or slaying a legend. Anyone can have one, including your corporal or rival.

### Classes
A class is what someone holds and has learned, not a fixed label: give a swordsman a bow and they start becoming an archer with the attributes they have. Familiar archetypes with original names, trees and numbers, using D&D's shape (abilities, races, archetypes, multiclassing). If any SRD text is reused, confirm and follow its license's credit terms.

### Gear
`power (0-10) = place (0-4) + craft (0-3) + owner's standing (0-2) + luck (-1 to +1)`

- Each power step multiplies strength, and counts for more than a level early on (numbers in M11). Legendary items can exceed 10.
- **Gear can require an attribute.** A soldier below it cannot use that piece: a giant sword needs the strength to swing it. Today's sword, shield and bow require nothing.
- Power is a budget spent on damage, protection, weight and traits. Culture and environment decide the spending and the look.
- Gear exists before it is looted: its owner fights with it.
- Troops can be equipped by the player, or paid to choose for themselves.

## 4. Combat model

This is the riskiest part of the game, and the reason the sandbox comes first.

### One rule set for duels and crowds
- **Health** is hard to restore in battle.
- **Guard** absorbs blows from the front and recovers with a moment of safety. At zero it breaks, leaving the fighter open to a serious hit. Stopping a blow also costs stamina by the kind of blow, not by who threw it (a quick 5, a heavy 12); with too little left the guard breaks however many guard points remain.
- **Stamina** pays for attacks, dodges, skills and blocked blows, and does not grow with level. It is what eventually stops a hero.
- **Breath and movement** (M5 ground rules, chosen by Mitchell 2026-12-30): walking backwards is half speed, smoothly between sideways and backwards, guarding included, so getting away at full pace means turning your back, which a guard does not cover. Moving fast (above about 70% of your own walk speed, ordinary walking included) gives neither stamina nor guard back; standing, guarding pace and stepping straight backwards are slow enough to breathe.
- **Nerve** decides whether a soldier holds, hesitates or runs. Friends, officers, losses and visible threats move it. It also decides how far down the ladder of `2026-12-29-group-tactics-design.md` a soldier falls.
- **Openings** are visible states anyone can use: a broken guard, someone pinned or facing the wrong way, a packed crowd. Peak moments come from using one well, never from a hidden bonus.

| Situation | How the same rules play out |
|---|---|
| Equals dueling | Breaking guard takes about four quick blows or two heavy ones, so timing, spacing, feints and stamina decide it |
| Champion (STR and CON near 99) against recruits | One heavy blow breaks a recruit's guard, and one fells a recruit who isn't guarding, so they plow through until tired or surrounded |
| One against several equals | Guard covers only the front, so movement matters more than swordplay |
| In a line | Neighbors cover your sides; you exploit openings others create, and make openings for them |

**Better fighters choose better; they do not have faster reflexes than a person.** No AI answers something it sees in under 250 ms. Quick attacks land sooner than that, so everyone, player or AI, must expect them rather than react to them. Skill shows in spacing, timing, baiting and fewer mistakes.

Enemies do not politely take turns. Low-nerve soldiers hang back because they are afraid, so a frightening fighter really does get more room. How groups fight together is in `2026-12-29-group-tactics-design.md`.

### Actions
Every action has a wind-up, an active moment and a recovery. Wind-ups must be readable at 16 pixels through pose, flash and sound.

**No single habit should win.** Quick attacks beat heavy ones by landing first. Guard beats quicks, because a blocked quick leaves its attacker open. A heavy beats guard: two break it, and blocking one rocks the blocker, so there is no free hit back. A dodge beats a heavy.

A clean hit knocks its target out of step for a moment, so striking first is worth something. A blow too small for its target, like a recruit's on a champion, does not.

**The shove** is how a weak soldier makes an opening for others. How it works is (my call): it does no damage. It knocks the target about 1.5 m straight back and pins it for a moment: they can't walk, turn or dodge, though they can still strike and guard to the front. Alone it gains little, because the target still faces you. With a friend at the target's side or back, it gets past their guard, though the knock moves the target and the friend may have to follow. It works on a fighter of any level, guarding or not; a dodge avoids it, and someone just pinned can't be pinned again at once. Everyone has it, player and AI alike.

### Controls (my call)
| Input | Action |
|---|---|
| WASD, mouse | Move, face |
| Left click, hold | Quick attack, heavy attack |
| Right click | Raise guard; cancels a heavy wind-up as a feint |
| Space | Dodge step |
| F | Shove |
| 1-4 | Skills |
| Q | Quick orders: hold, advance, fall back, follow me, attack that |
| M | Officer's map |

### Troops and support roles
The rank and file are five basic types: shield, warrior, archer, cleric and mage. `2026-12-29-basic-troops-design.md` defines them, along with arrows, spell shapes and friendly fire, and it wins where this table is less exact. Skills are not fixed yet: they are found in the sandbox, guided by `2026-12-29-class-roles-design.md`. Rogues and buffers are specialists, not basic troops.

| Role | Active job | Countered by |
|---|---|---|
| Cleric | Buy the front time, bring the fallen out, heal behind the line | Must stand close to danger |
| Buffer (specialist) | Time a rally before a charge or break | Weak alone |
| Archer | Pick off exposed targets, suppress a line | Shields, bodies, cover |
| Rogue (specialist) | Slip around edges, strike people already fighting | Reserves, alert guards, light |
| Mage | Break formations with slow, visible spells | Archers, rogues |

- **Can archers snipe mages at the back?** Yes, with an angle. Flat shots are accurate but bodies and shields stop them. Arcing shots pass over the line but scatter. Height or a flank makes a snipe possible, and a casting mage glows.
- **Can rogues sneak around?** Yes. Being noticed depends on facing, light and attention, and soldiers in a fight barely watch their backs. A rogue gets one or two kills, then needs a way out.

## 5. Simulation scale

| Where | How it runs |
|---|---|
| Player's zone | Real-time individuals, up to about 500 |
| Other zones in the battle | Squad against squad every few seconds, using points, nerve, terrain and officer skill |
| Rest of the world | Armies resolved daily with quick calculations |

- Larger battles use zones and waves. A collapsing zone sends enemies to its neighbors.
- Matchups modify points: recruits who cannot hurt a dragon do not beat it by number.
- Converting between levels of detail preserves casualties, points and nerve.
- Quick results are checked against many real simulated fights, so shortcuts stay honest.

### People
Distant soldiers are unit numbers ("40 dwarf spearmen, veteran"). On meeting the player, one becomes a permanent person whose class, gear and history fit the unit, and the unit's count drops by one. Officers, nobles and rivals are always real people.

## 6. Style

16-pixel characters with limited colors and dark outlines, plus dusk, campfire and spell lighting. "8-bit" is the look, not a hardware limit. Characters and gear are drawn from layers (body, shape, material, culture colors), so generated items need no individual art. Officers can zoom out, where soldiers become simpler marks.

## 7. Approaches considered

### Engine
| Option | Trade-off |
|---|---|
| Godot + C# | Strong editor and UI tools; weaker fit for raw crowd simulation |
| **Rust + Bevy (chosen)** | Built for large numbers of things; steeper learning, and breaking changes about every three months |
| TypeScript in browser | Fastest to share; most tools built by hand, least performance headroom |

### Sandbox
| Option | Trade-off |
|---|---|
| Throwaway browser page | Fastest start; every rule rebuilt later |
| **Permanent sandbox on the game's own code (chosen)** | Slower first fight; everything proven there is already in the game |

### Defining abilities, classes and relics
| Option | Trade-off |
|---|---|
| Rust code for each ability | Unlimited, but slow to try ideas and hard to balance in bulk |
| **Data files combining shared primitives (my call)** | Fast to change; a truly new idea first needs a new primitive |
| Embedded scripting language | Flexible without recompiling, but slower in crowds and a second language to maintain |

## 8. Architecture

```
 content files (classes, skills, relics, scenarios)
        |
        v
 sim  -- plain Rust, no Bevy ------------------+
   rules, combat, abilities, soldier AI,       |
   orders, nerve, later world and careers      |
        |                                      |
        v                                      v
 view -- shared Bevy layer               batch runner
   drawing, light, sound, input          no graphics, many fights
        |
   +----+-----+
   v          v
 sandbox     game
```

- **The sandbox and game are two thin programs over the same `sim`, `view` and content files.** Neither may hold combat rules of its own.
- `sim` has no Bevy dependency, which confines engine upgrades to `view` and the two programs.
- One Bevy version is pinned and upgraded only between milestones. Version 0.20 was the latest found on 2026-12-29; confirm it and add-on compatibility at setup.
- `sim` advances in fixed steps (60 per second to start). The same start, seed and inputs give the same result on the same build. That enables replays and tests.
- Soldiers make decisions less often than they move, with those decisions spread across steps.
- Player input and AI produce the same commands. There is no separate player rule path, so the player can take over any soldier.

### Ability primitives
Everything a class, skill, spell or relic does is composed from:

| Primitive | Examples |
|---|---|
| Action | wind-up, active time, recovery, cost, movement |
| Target | self, arc, line, circle, flat shot, arcing shot, nearby allies |
| Effect | damage, guard damage, restore, push, drag, stun, change nerve, apply status |
| Status | timed changes to stats or behavior, with stacking rules |
| Trigger | on hit, block, guard break, kill, ally falls, cast, timer |
| Condition | from behind, target already fighting, in darkness, weaker than me |

Illustrative relic (final format is left to the builder):

```ron
Relic(
  name: "Banner Shard of the Ninth",
  stage: Experimental,
  when: AllyFalls(within: 6.0),
  effects: [
    To(NearbyAllies(6.0), RestoreGuard(40)),
    To(NearbyAllies(6.0), ChangeNerve(15)),
    To(Wearer, SpendStamina(20)),
  ],
)
```

If an idea can't be expressed, the missing piece is added to `sim` as a general primitive. No item or class gets private special-case code. Triggers have a chain limit so relics can't set each other off forever.

### From experiment to game
1. **Experimental:** loads only in the sandbox.
2. **Proven:** has automated tests, behaves in the batch runner, and the project owner says it is fun. The game can load it.

Promotion changes a label. No code is copied or rewritten.

## 9. First project: the sandbox

### What it does
- Pick a scenario, or place any soldiers by race, class, level and gear.
- Take control of any soldier on either side, or watch.
- When your soldier falls, wake as the nearest standing ally (my call: there are no squads yet), or watch if there is none. This is an early test of Legacy's promise that the story goes on in someone else; it can be switched off.
- Pause, slow down, step forward, and restart with the same seed.
- Change numbers live, and save good values back to the content files.
- Reload edited content without restarting.
- Show overlays for reach, guard, stamina, nerve, vision and AI intent.
- Record and replay a fight.
- Run a matchup many times without graphics, and compare two versions.

### Scenarios
| Scenario | It works if |
|---|---|
| 1 v 1, equal | The player loses to a better fighter and knows why |
| 1 v 3, equal | Standing still loses; smart movement can win |
| Champion v 20 recruits | Plowing through feels great, and carelessness still kills |
| Two champions | Lasts several exchanges, not one blow or a slog |
| Hold the ford with a squad | Orders and position change the result |
| Two lines, 40 v 40 | There is always a useful decision to make |
| Same line, as each support role | The role has its own decisions and visible impact |
| 500 soldiers | Smooth and readable |

### Balance check
Replace 10% of one side's points with a role and run hundreds of mirrored battles. As a starting rule, flag a role that wins under 40% in every scenario (useless) or over 60% in every scenario (dominant). This measures viability; fun is judged by playing.

### Build order
1. **Duel:** movement, attack, guard, dodge, stamina, one capable AI, restart, live tuning, and a minimal no-graphics runner.
2. **Outnumbered:** 1 v 3, champion v 20, the shove, waking as an ally, and an early 500-soldier speed check.
3. **The first three troops:** shield, warrior and archer, each countering the next, with arrows, friendly fire and a few basic orders. Tested as the basic troops design says.
4. **Ground rules:** guard and movement, class stats and nerve as data, then tuning.
5. **The company:** groups with leaders, places in a line, retreat, veterans who call two tactics.
6. **First command:** a small test of the loop and both careers, described below.
7. **Terrain:** ground that blocks, slows or gives height, and the ford.
8. **Abilities as data:** the archer's skills first, then reload, one relic, the cleric and the mage as proof.
9. **The lines:** 40 v 40 with all five basic troops, the specialists, and role swaps.
10. **Quick battles and the career table:** unwatched battles settled in moments and still fair.
11. **Ultimates:** one per class, once every basic class is fun without one.

Steps 4 to 11 were reordered on 2026-12-30, approved by Mitchell: `2026-12-30-roadmap-order-design.md`.

**Stop rules:**
- Do not move past step 2 until the owner finds both the duel and the crowd fun.
- Do not move past step 6 until the owner has played First command both ways: as a commander, and wants to take the force they built into the next battle; as a soldier, and wants the next job. Good combat alone does not prove this game.

### First command
Steps 1 to 5 test only the fighting. This step tests the loop around it as cheaply as possible, before relics and classes are built on top.

- Three linked battles, played twice: once leading a handful of troops, once as a soldier in the ranks.
- At least one doubtful order, which can be obeyed, exceeded or refused, with consequences in the next battle.
- A report after each battle: what you did, who saw it, what it changed.
- A small muster after each report. The commander hires, outfits and upgrades shields, warriors and archers on a tight budget. The soldier spends on their own gear and chooses between offers.
- Whoever dies stays dead.

It uses the fighting and groups from steps 1 to 5. It has no relics, clerics, mages, terrain, diplomacy or world. The rest is designed when it is planned.

**The questions it answers:** as a commander, do you want to take the force you just built into the next battle? As a soldier, do you want the next job?

### Performance target (my call)
500 live soldiers at 60 frames per second on the owner's M1 Max, with the simulation using at most half of each frame. A minimum supported computer is chosen later.

### Testing
- Automated tests for each primitive and formula.
- Fixed-seed fights that must repeat exactly.
- Batch runs for balance.
- Hands-on play for feel, against the scenario table.

## 10. After the sandbox

1. **One war, both careers:** one army, one handmade region, the full loop, with promotion to captain or a soldier's career to the end of it.
2. **The world:** generated per career (my call), with factions, towns, distant armies and all starts.
3. **Legends:** near-gods, pacts, relics, and continuing after death.

Each gets its own design and plan.

## 11. Risks

| Risk | Response |
|---|---|
| Duel and crowd fun pull apart | Both are tested in steps 1 and 2, before anything else |
| 16-pixel wind-ups are hard to read | Tested in step 1 with pose, flash and sound; exaggerate as needed |
| Bevy upgrades break things | Engine-free `sim`, pinned version |
| Primitives become an over-general puzzle | Add one only when a real skill or relic needs it |
| Points mispredict real fights | Correct them from batch results, including matchups |
| The fighting is fun but the loop around it is not | First command tests it in step 6, before relics, magic and the world |
| A soldier's late game is the same battle with bigger numbers | Harder jobs and elite posts; the soldier's side is played in First command, not left for later |
| Hiring and outfitting feels like other warband games | It happens inside a chain of command, where someone above can waste what you built |
| Scope | The sandbox must earn each later stage |

## 12. Left to the builder

Exact file format, crate names, spatial lookup method, UI library, sprite layering method, AI technique, and all starting numbers not given here.
