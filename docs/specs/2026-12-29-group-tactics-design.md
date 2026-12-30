# Group tactics: design

Status: drafted 2026-12-29 with Mitchell, awaiting approval of this text. Nothing here is built, and
approving it is not approving a build.

It adds to `2026-12-29-warband-game-design.md` (command and nerve),
`2026-12-29-basic-troops-design.md` (what each type does without orders) and
`2026-12-29-class-roles-design.md` (openings and roles).

Items marked **(my call)** were filled in by Claude and not chosen by Mitchell. It describes roles
and behavior. Numbers are found in the sandbox.

**Belongs to:** no milestone yet, and not M2. It arrives in stages in the roadmap's later steps
(section 7).

## 1. Intent

Soldiers in a group should fight as if they see each other: block the way to their archer, or circle a
champion. Not all of them are wise enough to. Mitchell: "if you had 20 recruits vs a champion, some
amount of them would realize its smarter to circle them and team up on the champion, but not all
would have that wisdom."

### Goals
- A group does more than the sum of its soldiers, and you can see how.
- Training shows. Veterans and recruits behave differently in the same spot.
- Your troops never surprise you. When something is missing they drop to something simpler that you
  already know: in Mitchell's words, they fail to the lowest level of their training.
- There are several distinct tactics, each with a moment to use it and a way to beat it.

### Not covered
Squads and officers as such, the officer's map, terrain, support roles, and the numbers.

### What would make it a failure, even if it works
- A soldier under orders leaves their post to do something clever.
- You cannot tell why a group did what it did.
- One tactic is always right.
- Training stops mattering because ordering raw recruits works well enough.

## 2. What a soldier does: the ladder

A soldier does the highest of these that applies.

| Rung | When | Example |
|---|---|---|
| 1. **Orders** | An officer or the player said to | "Shield wall" |
| 2. **Copying a veteran** | No order, and someone nearby is calling a tactic | A recruit takes a place in the circle |
| 3. **Own training** | Nobody to follow | A veteran sees the moment and calls it |
| Floor: **the plain habit of their type** | None of the above | Shields hold, archers back away |

- Mitchell chose the order: orders, then copying veterans, then what they know themselves.
- **Fear pushes a soldier down the ladder (my call).** A shaken soldier stops copying, or stops
  obeying, and goes back to the plain habit, or runs, as nerve already allows.
- **Nobody invents a tactic they have not learned (my call).** With no order and no veteran, fresh
  recruits simply crowd in.
- **An order outranks a good idea (my call).** A soldier told to hold does not leave to screen a
  friend or chase an archer.

## 3. How a tactic happens: a veteran calls it

One soldier who knows the tactic sees the moment and calls it. Those nearby who follow take up places
around that one. Mitchell chose this, and that followers copy veterans.

- **The tactic lives in its caller.** Kill the caller and it falls apart, unless another who knows it
  picks it up. That is a reason to hunt veterans, for both sides.
- **An officer's or player's order is another way of calling.**
- **You can see who is calling (my call):** a shout and a pose readable at 16 pixels. Without this,
  hunting the caller is not a decision.
- **One caller at a time (my call).** A soldier follows the higher rank, else the nearest, and does
  not switch back and forth.
- Small personal moves, such as falling back to friends, are each soldier's own choice and need no
  caller.
- Both sides, and the player, use the same rules.

### How well it is done

| Who | Result |
|---|---|
| Veterans | Clean |
| Recruits copying a veteran | Good enough to work, slower to take their places (my call on how good) |
| Recruits ordered, with no veteran | **Ragged:** gaps, slow to close, breaks early |

Mitchell chose ragged over "you can't" to start with, and expects we might need to change it. The sign
to change (my call): ordering raw recruits works so well that you stop caring who is trained.

## 4. The playbook

Mitchell agreed to this first set, with both kinds of circle. More can be added when play asks.

| Tactic | What you see | Starts when | Dropped when | How it is beaten (my call) |
|---|---|---|---|---|
| **Surround** | They spread around one enemy and strike from the sides and back | Outnumbering someone too strong to face head on | The target breaks out, or other enemies arrive | Keep a friend or a wall at your back; break out early |
| **Ring** | Back to back, facing out | Outnumbered or surrounded | A way out opens, or too few are left to close it | Arrows and spells into the packed middle |
| **Shield wall** | Shoulder to shoulder, guards up, moving slowly | Facing a charge or arrows | Someone gets behind it, or the fight breaks into duels | Heavy blows, magic, going around |
| **Flank** | A few swing wide while the rest hold the front | The enemy is busy facing someone | They are spotted and met, or the front gives way | A reserve turns to meet them |
| **Screen** | Fighters step between a threat and a weaker friend | An enemy heads for your archer | The threat falls or turns away | A second attacker from another side, or go over with arrows |
| **Hunt the soft target** | A few slip past the front for an archer or a wounded soldier | A gap opens and nobody is watching | The gap closes, or they would be cut off | Screen |
| **Wait for the opening** | They hang just out of reach, then rush together | Facing someone frightening | The target is pinned, turned or guard broken (rush), or fear wins | Don't give one; go after the waiters one at a time |
| **Fall back to friends** | Give ground toward allies, facing the enemy | Alone or badly outmatched | They reach company | Cut off the way back |

Screen is the answer to "would melee block me from their archer": yes, if someone there knows to, or
follows someone who does.

A shield wall needs shields (my call). Any soldier may be taught the others.

## 5. The champion against twenty

Measured in M2 and reported to this design session, not re-run here: a computer champion beats twenty
recruits 66 times in 100 when at most two attack at once, 8 at three, and never when all pile in. With
recruits' circling switched off it still never beats twenty, but beats five 397 times in 400.

So against a big crowd, what saves a champion is not how clever the crowd is but **how many stay out**.
M2 limits it to two attackers on a feared champion, which Mitchell accepted "for now" and expects this
design to replace.

The replacement (my call):

- **Fear thins the crowd.** Recruits who do not dare hang back, as the main design already says of a
  frightening fighter. This holds for recruits who know nothing.
- **Knowledge aims it.** A veteran turns the hanging back into Wait for the opening and the crowding
  into Surround.
- **The fixed limit goes** only when fear does its job in the simulated fights. Tactics alone cannot
  replace it: untrained recruits who all crowd in are the case the champion never wins.

## 6. Checking it

1. **Predict.** Before a run, Mitchell says what a group will do with and without a veteran, and under
   each order. Every surprise is a design bug until explained.
2. **Veterans matter.** A side with a few veterans does clearly better than the same side without.
3. **Callers matter.** Killing the caller visibly breaks the tactic and changes results.
4. **Each tactic has its moment and its answer.** Used at the wrong time it does worse than the plain
   habit.
5. **The champion against twenty** still meets the main design's line: plowing through feels great, and
   carelessness still kills.
6. **Glance test.** Mitchell names the tactic from a still picture.

## 7. Where it goes in the roadmap

M2 does not change, and nothing here starts before stop rule 1 is met.

| Step | What arrives |
|---|---|
| The first three troops | The ladder's lower rungs, the veteran who calls, and the first tactics |
| First command | Veterans and recruits as a choice at the muster |
| The ford | Tactic orders, the ragged version, fear pushing down the ladder, with squads and nerve |

Which tactics come first (my call): Surround, Wait for the opening, Shield wall, Screen and Fall back
to friends. Ring, Flank and Hunt the soft target follow. Each step is planned separately and may move
these.

## 8. Approaches considered

| Question | Options | Choice |
|---|---|---|
| How soldiers act together | **A veteran calls it:** clear to see, can be broken. Everyone decides alone: natural and messy, walls and rings rarely come out clean. One mind per side: smartest, but soldiers would act on things they cannot see | A veteran calls it (Mitchell) |
| Ordering a tactic nobody learned | **A ragged version:** orders never do nothing. They can't: training matters more, orders get refused. As well as anyone: veterans stop mattering under orders | Ragged, for now (Mitchell) |

## 9. What this changes elsewhere, once approved

1. **Main design, section 4:** a pointer here from Nerve and from the line about low-nerve soldiers.
2. **Basic troops design, section 2:** its defaults are the floor of the ladder.
3. **Roadmap:** the three steps in section 7 point here.

## 10. Left to the sandbox and the builder

Which soldiers know which tactics and how they learn them, how far a call carries, how raggedness
shows, how the player calls a tactic from the ranks, how tactic orders are given, and every number.
