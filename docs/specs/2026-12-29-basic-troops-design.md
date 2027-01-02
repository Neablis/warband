# Basic troops: design

Status: approved by Mitchell, 2026-12-29. Nothing here is built. It adds to
`2026-12-29-warband-game-design.md`; section 12 lists what it changed there. What each class is for, and how to
judge a new skill, is in `2026-12-29-class-roles-design.md`.

Items marked **(my call)** were filled in by Claude and not chosen by Mitchell. Every number is a
starting value, to be tuned in the sandbox.

## 1. Intent

You command troops, so you must be able to predict them. **Basic troops follow classic roles: archers
shoot, heavy troops block, warriors fight, clerics heal.** Special troops and the player can be hybrids.
That only works if the basic types are defined clearly first.

### Goals
- Each basic type has one job, one main action, one weakness and one default behavior.
- The types counter each other through how they work, never through hidden bonuses such as "+50% against shields".
- Choosing the right troops helps. Using them well can still beat a better choice.
- One set of rules works from one against one to a full battle line.

### Not covered
Races, gear quality, skill trees, cavalry, siege weapons, and the numbers for clerics and mages.

### What would make it a failure, even if it works
- A counter wins so surely that the fight is decided at the muster.
- An army of one type beats a sensible mix.
- Your own troops surprise you when you give a plain order.
- Firing into your own melee is simply the best tactic.

## 2. The five types

| Type | Job | One on one | In a battle line | Loses to |
|---|---|---|---|---|
| **Shield** | Hold ground, stop arrows | Outlasts, rarely kills | The wall others work behind | Heavy blows, magic, being flanked |
| **Warrior** | Break guards, kill | The best duelist | Breaks the line open | Arrows before contact, being surrounded |
| **Archer** | Punish anyone exposed | Deadly at range, helpless up close | Wears down a charge, controls ground | Shields, anyone who reaches them |
| **Cleric** | Keep people in the fight | Nearly harmless | Keeps the front up, brings the fallen out | Being targeted, too many falling at once |
| **Mage** | Break up tight groups | One slow, dodgeable spell | Forces formations to spread or die | Arrows, fast attackers, spread-out troops |

Rogues and buffers become **specialists**, not basic troops (my call). Sneaking is hard to command in
bulk, and rallying suits officers and banner bearers.

**The first triangle is shield, warrior and archer.** It is built and proven before clerics and mages.

| Counter | Why it happens |
|---|---|
| Shield beats archer | Only a shield's guard stops arrows, and arrows barely wear it down |
| Archer beats warrior | A warrior's guard stops blades, not arrows, so they are hurt before contact |
| Warrior beats shield | A heavy attack takes far more guard than a quick one, and shields are slow and hit softly |

### What they do without orders (my call)

These are the floor of the ladder in `2026-12-29-group-tactics-design.md`: what a soldier falls back to.

| Type | Default |
|---|---|
| Shield | Stay in line, face the nearest threat, keep guard up while threatened. Does not chase |
| Warrior | Attack the nearest enemy near the line, and prefer broken or pinned ones. Chases only a short way |
| Archer | Stand still, shoot the most exposed enemy in range. Fall back behind friends when an enemy gets close |
| Cleric | Stay behind the line, help whoever is closest to falling and can be reached |
| Mage | Stay behind the line, wait for enemies who can't get away, cast where no friend is at risk |

An order changes where they go and whom they attack. It never turns one type into another.

## 3. Arrows

Arrows are real objects with a position and a height. The ground stays flat to look at; height is shown
by a shadow under the arrow.

| Shot | How it works | Good for |
|---|---|---|
| **Flat** | Fast, and wide until aimed: a held draw steadies. The first body in its path stops it, friend or enemy | Clear lanes, flanks, exposed targets |
| **Arcing** | Flies over everyone and hits only where it lands. Each arrow lands at its own random point in one circle that shrinks while held and grows with distance | Shooting over your own line, wearing down a crowd |

- An arcing arrow is aimed at ground, not at a person, so someone who changes course is missed.
- Anyone can dodge an arrow as they dodge a blow.
- Archers cannot shoot while moving, and carry a limited number of arrows (my call). Without that, an
  archer can back away from a slower enemy forever.
- Troops use flat shots when the lane is clear and arcing shots when it is not. The player holds the
  attack button to draw, and switches between flat and arcing with a key (my call).

A rough geometry check, with guessed bow numbers: firing through one friendly rank left a clear lane
about 20% of the time, so archers behind a line need arcing shots. About a third of those hit someone
in a packed enemy block four ranks deep.

## 4. Friendly fire

**Arrows and spells can hurt your own side, at reduced damage. Melee never does.** Mitchell chose
reduced damage on 2026-12-29.

- A friendly hit does **half** damage to health and guard (my call on the amount). It is one setting,
  `friendly_damage`, from 0 to 1.
- The rule is the same for the player, troops and enemies.
- **Troops hold fire by default when a friend is at risk.** For a flat shot, that means a friend in the
  lane, which opens with distance as far as the shot's cone. For an arcing shot, a friend within twice the circle's radius (and how near a landing arrow hits) of the aim point. For a spell, a friend
  inside the circle. An archer the computer shoots for leaves a further `aim.friend_gap` (0.35 m) on
  both checks; the soldier you control does not.
- **"Fire anyway" is an order.** It is a battlefield choice: hitting your own people costs you their
  trust, and the report names who was hit.
- Archers who are holding fire look for another target, then move to find a clear one. They do not
  stand idle without showing why.

In the geometry check, aiming at the enemy's front rank during a melee landed 4 to 12% of arrows on
friends. Aiming one or two ranks deeper brought that to 0 to 4%.

**The risk in reduced damage:** in an even melee, an area attack now hurts the enemy twice as much as
you, so firing in could become the best answer every time. The playtests measure exactly this. If it
pays too well, raise `friendly_damage` first, then the cost in nerve and trust.

## 5. Magic and support

For later, but settled now so that arrows are built in a way magic can share.

| Shape | How it is aimed | Use |
|---|---|---|
| **Bolt** | Point it; the first body stops it, like a flat shot | Hurt one person |
| **Area** | Place a circle, which everyone can see before it lands | Move or break a group |
| **Touch** | Snaps to the ally nearest the cursor, at short range | Save one person |
| **Aura** | No aiming; stand in the right place | Steady nearby allies |

- **A single target decides who lives. An area decides where people can stand.** An area spell should
  beat a bolt only when it catches about three people or more.
- A mage glows while casting, and a hit that interrupts a wind-up interrupts the spell.
- Helpful magic reaches only friends, so it has no friendly fire question.

**Clerics do not pour health back in the line.** There they buy time; real healing needs safety behind
it. This keeps fights from lasting forever, and saves troops you paid for. The skills themselves are found
in the sandbox, guided by `2026-12-29-class-roles-design.md`.

## 6. Special troops and the player

- A hybrid is built from the same pieces as the basic types. It has no rules of its own.
- **Hybrids gain options, not free power.** Everything they do spends one stamina pool, and training
  split between jobs reaches the top of neither as fast.
- They cannot do two jobs at once: a shield-cleric can hold or heal, not both in the same moment.
- They must look special at a glance, so an enemy commander can tell them from the rank and file.

## 7. From one fighter to a battle

| Size | What a type means there |
|---|---|
| 1 v 1 | Timing, distance and dodging. A counter is an advantage, not a verdict |
| 10 v 10 | Position: who protects the archers, who gets around the side |
| 40 v 40 | Shape: line depth, reserves, when to commit the warriors |
| Distant battles | No individuals. Results use matchup tables measured from real simulated fights |

Counters can change with size, and some should. A mage is weak alone and strong against forty.

## 8. Starting numbers for the first triangle

Relative to the M1 fighter, who **is** the warrior, with the numbers in M1's plan. If tuning M1 changes
them, the warrior follows and the other two are looked at again. Anything not listed is the same as in
M1. Level scales offense, health and guard as it does now.

| | Shield | Warrior | Archer |
|---|---|---|---|
| Health | 100 | 100 | 80 |
| Guard | 150 | 100 | 60 |
| Guard angle | 160 degrees | 120 degrees | 120 degrees |
| Guard stops arrows | Yes | No | No |
| Walking speed | 2.8 m/s | 3.0 m/s | 3.0 m/s |
| Quick attack, health / guard | 11 / 20 | 25 / 25 | 15 / 15 |
| Heavy attack, health / guard | 25 / 35 | 50 / 60 | None |

| Bow | Value |
|---|---|
| Time per shot | Draw 1.25 s (visible), reload 1.25 s. A full aim takes 3 s at 10 DEX |
| Flat shot's cone | 30 degrees unaimed to 5 fully aimed |
| Damage to health | 25 |
| Damage to a shield's guard | 5 |
| Flat range and speed | 20 m, 30 m/s |
| Arcing range and flight time | 12 to 40 m, 1.2 seconds |
| Arcing circle, radius at 30 m | 1.92 m unaimed to 1.26 fully aimed (3 bodies wide at 25 m), growing evenly with distance |
| Arrows carried | 20 |

An arrow takes only 5 from a shield's guard because guard does not recover while raised. At a sword's
25, six arrows would break a shield and the first counter would run backwards.

What M1's rules mean here:

- A warrior's heavy breaks a shield's guard in three, and blocking one rocks the blocker, so the shield
  gets no free hit back. That is the third counter.
- A clean hit worth a fifth of the target's maximum health knocks them out of step. An enemy arrow does
  that to an equal. A friendly arrow, at half damage, does not, and nor does a shield's quick attack.

### The spear and the shield wall

Mitchell, 2027-01-01: a spear instead of a sword, and a shield wall that is a real thing.

- **Spear.** Half as long again as a sword and half as wide a sweep: it pokes straight ahead. A heavy
  that lands drives the man back 1.5 m, out of a sword's reach.
- **When there is a wall.** Shields holding in a line are a wall. The shield wall order (H) keeps it
  while they move. Any other shape or order is no wall. A wall drawn a new line stays one: its shield
  wall is turned on, and H turns it off.
- **What it does.** They stand 0.9 m apart and nobody comes through from the front, walking or dashing.
  They thrust from behind their shields. Standing at his place, a shield also gets his guard and breath
  back with the shield up, blows and arrows cost him less, and his poke hurts 1.73 times as much, as
  the spear is braced. On the march he gets none of these, so a mixed band can beat shields in the field.
- **How it is beaten.** Go round an open end, or break a man's guard: he is then a gap. Rock beside the
  end man closes that end, so a wall that fills a pass has no way round.
  Shields who do not fit between the rocks stand in the rank behind.
- **What the commander sees.** The line being drawn shows each soldier's real place, and with the shield
  wall on, a thick bar along the front as far as nobody gets through. It stops short where there is a
  way round. With the wall off there is no bar.

## 9. How it is built

- A type is **data**: numbers, actions and a default behavior. No type gets private code, as the
  project's rules require.
- Arrows are one general projectile: path, height, what stops it, what it does where it lands. Bolts
  reuse it later.
- "Stops arrows" belongs to the guard, not to a class, so any special troop with a shield has it.
- The 500-soldier speed target still holds with archers on both sides.
- **Orders, the smallest set that lets the tests run (my call):** hold here, advance, fall back, and for
  archers hold fire or fire anyway. Each goes to every soldier of one type at once. Real squads and
  officers still come with the ford.
- **Trust does not exist yet at this step.** Until First command adds it, the sandbox only counts and
  shows friendly hits.

## 10. Testing the triangle

In this order:

1. **Predict.** Before any run, Mitchell writes who should win each matchup, and what a unit will do
   under each order. Every surprise is a design bug until explained.
2. **Matchup grid.** Each type against each other at 1 v 1, 10 v 10 and 40 v 40, equal levels, starting
   25 m apart, 400 seeds each. The favored type should win **60 to 75%** at 10 v 10 and 40 v 40. At
   1 v 1, results are recorded, not judged.
3. **Mirror check.** Each type against itself splits evenly.
4. **Mixed army.** A mix of all three beats each single-type army of the same size more than half the time.
5. **Fire anyway.** The same mixed battle with archers holding and with archers firing into the melee.
   Firing in should not win more than 55% of the time.
6. **Flip test.** Mitchell commands the losing side at 10 v 10 and can win by position and timing.
7. **Glance test.** Mitchell names every type in a still picture within two seconds.

**It is done when** the numbers above hold, or Mitchell accepts the measured ones, and Mitchell says
that each of the three is fun to play and does what they expect when commanded.

## 11. Approaches considered

| Question | Options | Choice |
|---|---|---|
| How types counter | Damage bonuses: easy to tune, hidden from the player. **How things work: visible, harder to tune** | How things work |
| Arrows | Instant hits: cheap, no dodging. **Real arrows with height: dodging and shooting over a line come free** | Real arrows |
| Friendly fire | Off: archers stack behind melee with no thought. Full: truest, most punishing. **Reduced: mistakes matter without ruining a fight** | Reduced (Mitchell) |
| When to build | All five after First command: hiring has nothing to choose. All five before: a long wait. **Three before, two after** | Three before |

## 12. What this changed elsewhere

1. **Roadmap:** a new step, "The first three troops", between M2 and First command. M1 and M2 keep
   their scope and gates.
2. **Main design, section 4:** the support roles table points here; rogue and buffer become specialists.
3. **Main design, section 9:** the build order gains the step. First command uses these three types, so
   hiring and outfitting has a real choice. Clerics and mages come with the ability primitives.

## 13. Left to the builder

File format, how arrows are stored and drawn, how troops pick targets, exact poses and silhouettes, key
choice for flat or arcing, and any number not given here.
