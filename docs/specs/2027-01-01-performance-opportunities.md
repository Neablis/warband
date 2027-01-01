# Performance opportunities

A list to draw on whenever battles get slow. **Nothing here is approved to build, and nothing here has
been built.** Mitchell asked on 2027-01-01 for every possible gain, with nothing off limits. Each entry
says what is slow, how to fix it, what the player would notice, and how much it should win.

Read at `7e7cc8f`. Changes to the AI or the drawing since then may have moved the line numbers.

## The short version

1. **At 500 troops, the slowest steps got about six times slower at M6, and one function is most of it.** `mixed-500` took
   6 ms a step at M4 and M5 (99th percentile, same machine). It takes about 39 ms now. The budget is
   8.3 ms and a whole frame is 16.7 ms, so this is the first thing to fix, not a future worry.
2. **Most of that comes back without changing a single fight.** Seven small fixes (A1 to A7) took it from
   39 ms to about 12 ms in a throwaway copy, and every fight in the golden test ended exactly as before.
3. **Two fixes that change fights slightly get it inside the budget.** B1 and B2 took it to 5 ms. That
   is 500 troops with room to spare, before any simplification the player could see.
4. **500 does not need off-screen battles to be faked. 2,000 does.** See "Off-screen fights" (C1).
5. **Thinking less often for everyone breaks the combat.** With every soldier deciding 10 times a second
   instead of 60, duels with no winner went from 1% to 69%. Doing it only for soldiers away from
   the fighting left duels unchanged.
6. **Drawing is the next limit, and it is also mostly waste.** 500 soldiers are 16,000 objects, nearly
   all hidden, and everyone is drawn up even though only 90 to 150 of them are on screen.

### What the steps add up to

`mixed-500`, one minute of fighting, milliseconds a step. Each row keeps the ones above it.

| Step | Mean | 99th percentile | Same fight? |
|---|---|---|---|
| M4 (`2c66a75`), for comparison | 3.8 | 6.2 | |
| M5 (`aa3c098`), for comparison (fight ended at 14 s) | 4.8 | 6.5 | |
| M6 as merged (`d44d2fa`), for comparison | 11.4 | 39.5 | |
| **Today** (five runs) | **11.0 to 11.7** | **37.1 to 40.1** | |
| A1 cheap checks first for bows | 6.4 to 6.5 | 18.1 | yes |
| + A2 nearest enemy by position | 6.1 | 17.4 | yes |
| + A3 look around only when it is used | 5.3 | 15.4 | yes |
| + A4 pick targets lazily | 5.2 | 16.6 | yes |
| + A5 small lists, slots and squads once a step | 4.1 | 12.0 | yes |
| + A6, A7 lunge, engagement, neighbours once | 3.8 to 4.0 | 11.0 to 13.2 | yes |
| + B1 bows re-check targets ten times a second | 2.3 | 5.8 | no |
| + B2 nerve without sorting | 2.2 | 5.0 | barely |
| + B4 ten decisions a second away from the fighting | 1.4 | 3.9 | no |

And by size, over the first 400 steps (6.7 seconds). "All" is every row above except B4:

| Troops | Today, mean / 99th | All | All + B4 | All + B4 + four cores (B3) |
|---|---|---|---|---|
| 500 | 23.2 / 48.3 | 2.7 / 3.7 | 1.6 / 3.4 | 1.4 / 2.6 |
| 1,000 | 21.0 / 38.2 | 8.2 / 11.7 | 3.7 / 6.8 | 2.8 / 5.4 |
| 2,000 | 55.5 / 66.9 | 25.5 / 30.9 | 8.5 / 15.0 | 5.8 / 12.2 |

The 1,000 and 2,000 fights are `mixed-500` with more soldiers in deeper ranks. They had barely met by
step 400, so their worst moments are still to come. Read those rows as a comparison, not a promise.

### How far to trust these numbers

- **Measured** means timed in a throwaway copy of the code, alone on the machine, in release. None of
  that code is in this repo. Most rows are one or two runs. Repeats agreed to about 5% on the mean and
  up to 20% on the 99th percentile, so a small difference between two rows means little.
- **Estimate** means reasoned from the code and the measurements around it. Measure before believing it.
- **The machine was a cloud VM** (4 cores, Xeon at 2.1 GHz), not Mitchell's M1 Max. At `2c66a75` the two
  were close on this fight: 3.8 and 6.2 ms here, 3.3 to 3.4 and 5.2 to 5.9 ms there. So today's numbers
  on the M1 Max are probably only a little better than these, but that run is still to be done.
- Graphics card time was not measured at all: the VM has none.

## How to read an entry

- **Same fight** means the golden hashes do not move: no retuning, no playtest, nobody can tell.
  **Fight changes** means the results shift, so it needs batch runs and a look at the feel.
- **Player notices** is none, slight, noticeable or big.
- **Work** is small (hours), medium (a milestone part) or large (its own design).

## Index

| Id | What | Win at 500 | Player notices | Work |
|---|---|---|---|---|
| A1 | Bows: cheap checks first | **mean -44%, 99th -54%** (measured) | none | small |
| A2 | Nearest enemy by position | about -5% (measured) | none | small |
| A3 | Look around only when used | -13% (measured) | none | small |
| A4 | Pick targets lazily | 0 to -15% (measured) | none | small |
| A5 | Small lists, slots and squads once a step | -20%, 99th -28% (measured) | none | medium |
| A6 | Lunge and engagement checks | -12%, 99th -15% (measured) | none | small |
| A7 | Find neighbours once, push four times | -11%, 99th -8% (measured) | none | small |
| A8 | Shared threat facts for archers and shields | 0.1 to 0.4 ms (estimate) | none | medium |
| A9 | Aura, orders and tuning copies | 0.1 to 0.2 ms (estimate) | none | small |
| A10 | Lists that only grow | small, grows with fight length (estimate) | none | small |
| A11 | Stop scanning the fallen | up to 30% late in a fight (estimate) | none | medium |
| B1 | Bows re-check targets ten times a second | **mean -30%, 99th -41%** (measured) | none to slight | small |
| B2 | Nerve: no sorting, spread over steps | 99th -15% (measured), more if spread | none | small |
| B3 | Use all the processor's cores | -39% at 500, **-60% at 2,000** (measured) | none | medium |
| B4 | Fewer decisions away from the fighting | -37% at 500, **-67% at 2,000** (measured) | slight | medium |
| B5 | Arrows worked out once, on release | 0.05 to 0.5 ms (estimate) | slight | medium |
| B6 | Fewer push passes away from the player | 0.2 to 0.4 ms (estimate) | slight | small |
| C1 | Off-screen fights as squad against squad | 2,000 and up: 3 to 10 times (estimate) | slight to big | large |
| C2 | One mind per squad | half of the AI left after B4 (estimate) | noticeable | large |
| C3 | Only the front rank fights | 30 to 60% of melee AI (estimate) | slight, maybe better | medium |
| C4 | Volleys by the squad | most of the archer cost (estimate) | noticeable, maybe better | medium |
| C5 | 30 steps a second | -50% of everything (estimate) | noticeable | large |
| C6 | Shorter, more decisive battles | removes the slow tail (estimate) | big, by design | design |
| D1 | Ask who won once a frame | 0.7 ms; **11.9 ms at 2,000** (measured) | none | small |
| D2 | Do not place who is off screen | 1.1 ms (measured) | none | small |
| D3 | Do not keep 27 hidden objects a soldier | 1.2 ms (measured) | none | medium |
| D4 | One picture sheet | 270 to 835 batches down to 10 to 30 (estimate) | none | medium |
| D5 | One picture a soldier | half the sprites (estimate) | none to slight | medium |
| D6 | Simpler animation far away | 10 to 30% of drawing (estimate) | slight | small |
| D7 | The dead become part of the ground | grows with the dead (estimate) | none | medium |
| D8 | Arrows as sprites, not lines | 0.1 to 1 ms (estimate) | none | small |
| D9 | One ground picture | 0.05 to 0.2 ms now, more with terrain (estimate) | none | small |
| D10 | Ask for the squad summary once a step | 0.1 to 0.5 ms (estimate) | none | small |
| D11 | Paint every picture before the fight | removes stutters (estimate) | none, smoother | small |
| D12 | Far crowds as one block | needed past 2,000 on screen (estimate) | noticeable | large |
| E1 | Slow down instead of freezing | turns a freeze into slow motion | noticeable, better | small |
| E2 | Fight on its own thread | up to the whole step a frame (estimate) | none | medium |
| E3 | Fight log off the main thread | 0.05 to 0.3 ms, fewer spikes (estimate) | none | small |
| E4 | The panel redraws less | 0.2 to 1 ms (estimate) | none | small |
| E5 | Harder compiler settings | **nothing** (measured) | none | skip |
| F1 to F6 | Mage, cleric, terrain, light, worlds | keeps later work cheap | varies | as built |

## Where a step goes today

`mixed-500`, timed phase by phase. The timers themselves add cost, so read the shares, not the sums.

| Part of the step | Share |
|---|---|
| Archers deciding | **88%** |
| of which "can I shoot this one?" (`bow_target_shootable`) | 56% |
| of which finding the nearest enemy | 16% |
| The world itself: moving, pushing, blows, arrows, nerve, auras | 6% |
| Shields deciding | 5% |
| Warriors deciding | 2% |

The slowest time is the first 15 seconds, and seconds 5 to 10 most of all. The armies are in contact,
yet from second 5 to 15 **no arrow was in the air at any check and none landed**. Each of 150 archers
asks, every step, whether any enemy can be shot. The answer is no, so each asks about all 250. Each of
those questions looks at every soldier for a friend in the way. That is why it is slowest when they do
nothing. Archers standing idle that long may also be worth a look as a fight problem, not only a speed
one.

**`crowd-500` no longer tests much.** It now ends after about two seconds, by rout, with over 400 still
standing (seeds 1 to 4). At M5 it ran 42 seconds. A stress test for 500 in melee needs a scenario that
lasts.

---

## A. The same fight, faster

No retuning and no playtest needed. Do these first.

### A1. Bows: cheap checks first
- **Slow because:** `crates/sim/src/execution.rs:179` looks through all 500 for a friend in the lane,
  then again for a friend near the target, before the cheap questions: is the arc off cooldown, is there
  stamina, is the target even inside flat range? Often the answer never mattered.
- **Fix:** ask the cheap questions first and scan only if the answer can still change. Work out "fire
  anyway" only when a friend is in the way.
- **Win, measured:** 11.5 to 6.5 ms mean, 39 to 18 ms at the 99th percentile. The best gain for its size
  in this list.

### A2. Nearest enemy by position
- **Slow because:** `ai/broken.rs:182` builds a full description of each of 250 enemies (what they are
  doing, when their blow lands) and throws 249 away.
- **Fix:** compare distances only, then describe the one chosen.
- **Win, measured:** about 5% of the mean. Worth less once B1 is in.

### A3. Look around only when it is used
- **Slow because:** `ai.rs:328` runs `around` for every soldier every step: everyone within 8 m, with an
  angle for each. Archers then shoot and never read it.
- **Fix:** move the call below the archer and hold branches. Later, also skip it while marching with no
  enemy near.
- **Win, measured:** 6.1 to 5.3 ms mean.

### A4. Pick targets lazily
- **Slow because:** `world/targeting.rs:85` makes up to four passes over all enemies and asks "can I shoot
  this one?" of each. It also works out each sort key several times over.
- **Fix:** ask only about an enemy who would beat the best so far, and count claims before lanes.
- **Win, measured:** within the noise for `mixed-500`, about 15% for `crowd-500`.

### A5. Small lists, slots and squads once a step
- **Slow because:**
  - A soldier's record is 400 bytes, and every scan drags all of it through memory to read a position.
  - "Which squad am I in?" (`world/company.rs:18`) searches every squad's member list, many times a step.
  - "Where is my place in line?" (`execution.rs:55`) builds a fresh list of the whole squad for each
    member, so a squad of 100 does it 100 times.
  - Several places search the whole list for an id that is already the position in the list.
- **Fix:** once a step, make a short list of positions for each side, a squad number for each soldier and
  a place for each soldier. Read those. Look ids up directly.
- **Watch for:** anything that moves a soldier, splits a squad or changes an order mid-step must refresh
  it. Put the lists in one type with one owner, and add a debug check against the slow answer.
- **Win, measured:** 5.2 to 4.1 ms mean, 16.6 to 12.0 at the 99th. It also makes B3 and later work faster.

### A6. Lunge and engagement checks
- **Slow because:** `combat.rs:220` looks for a lunge target for every soldier every step, even those who
  pressed nothing. `line.rs:430` builds and sorts a neighbour list for each soldier to answer one yes or
  no: is an enemy close?
- **Fix:** look for the lunge only on an attack press. Stop the engagement search at the first enemy.
- **Win, measured:** 2.9 to 2.6 ms mean with B1 in place; `crowd-500` 4.9 to 3.8.

### A7. Find neighbours once, push four times
- **Slow because:** `bodies/separate.rs:51` runs four times a step, and each pass rebuilds the grid,
  then searches and sorts neighbours for everyone. The grid is rebuilt about seven times a step in all.
- **Fix:** gather neighbours once with a little slack (0.4 m was enough for identical golden fights), then
  do four passes over the same list. Next, share one grid across the whole step.
- **Watch for:** a dash or knock longer than the slack. Gather again if anyone moved further than it.
- **Win, measured:** 2.6 to 2.3 ms mean; `crowd-500` 3.8 to 3.1.

### A8. Shared threat facts for archers and shields
- **Slow because:** each archer looks through everyone for an enemy archer mid-draw (`ai.rs:310`), and each
  shield does the same for drawing bows, incoming arrows and the middle of the enemy (`ai.rs:947`,
  `execution.rs:376`). `archer_shoot` (`ai/archer.rs:261`) scans everyone about six times, once for an
  answer it never reads (line 419). Scavenging compares every arrow on the ground with every other, and
  there can be 600.
- **Fix:** once a step and per side, list who is drawing, each arrow's landing spot and the side's middle.
  Merge the archer's scans into one. Count arrow clusters once a step. Delete the unread scan.
- **Win, estimate:** 0.1 to 0.4 ms. Scavenging alone reached 3.6 ms a step late in the fight, with the
  timers on, when quivers were empty.

### A9. Aura, orders and tuning copies
- **Slow because:** `arrows.rs:123` copies the whole tuning table every step, and `world/orders.rs:87` and
  `world/autonomy.rs:10` copy parts of it. `World::step` compares all of it every step to see whether a
  slider moved. `world/field.rs:13` rebuilds every soldier's aura from nothing, twice, and matches old
  against new by searching (`aura.rs:501`), which grows with the square of the crowd.
- **Fix:** borrow instead of copying, give tuning a version number, match auras by position, keep the
  lists between steps.
- **Win, estimate:** 0.1 to 0.2 ms at 500. At 1,000 auras alone were 0.23 ms and growing.

### A10. Lists that only grow
- **Slow because:** each time a bow changes target, `world.adoptions` gains a line that is never removed,
  and every squad summary copies the whole list (D10). `friendly_hits` grows too.
- **Fix:** keep the last few seconds, or only what the screen shows.
- **Win, estimate:** nothing at first, more the longer a battle lasts. It matters for long battles.

### A11. Stop scanning the fallen
- **Slow because:** the dead stay in the list, and every scan steps over them for the rest of the fight.
- **Fix:** keep a list of who is standing, in the same order, and scan that. A5's lists do this for the
  scans they serve.
- **Win, estimate:** up to 30% of what is left, late in a fight. Nothing at the start, when it is slowest.

---

## B. Nearly the same fight, much faster

These change results a little. Each needs the golden hashes re-recorded and a batch comparison, and
Mitchell to agree that the fight still feels right.

### B1. Bows re-check targets ten times a second
- **Slow because:** melee soldiers think every sixth step, but a bow re-checks its target and every other
  enemy on all 60 (`ai/broken.rs:121`, `|| has_bow`).
- **Fix:** let bows use the same rhythm, except when the target falls or flees, which is checked at once.
- **Player notices:** an archer may take up to a tenth of a second longer to give up on a blocked shot.
  A person could not tell.
- **Win, measured:** 4.1 to 2.9 ms mean, 12.0 to 7.1 at the 99th. This is the step that gets under budget.

### B2. Nerve: no sorting, spread over steps
- **Slow because:** every sixth step, `line.rs:231` gathers and sorts everyone within 12 m or more for
  each soldier. It costs 2.2 ms at 500 and 7.4 ms at 1,000, all in one step, so it sets the worst steps.
- **Fix:** a plain pass over A5's short lists was faster than the sorted grid. Then sample a sixth of the
  soldiers each step instead of all of them every sixth.
- **Player notices:** nothing. Nerve moves slowly.
- **Win, measured** (without spreading): 5.8 to 5.0 at the 99th; `crowd-500` 5.2 to 3.1. **Estimate** with
  spreading: another 0.5 ms off the 99th, and several at 1,000.

### B3. Use all the processor's cores
- **Slow because:** all soldiers decide one after another on one core.
- **Fix:** everyone decides from the same picture of the world, split across cores, and the answers are
  applied in list order. The one thing soldiers share while deciding is the count of who is already on a
  feared enemy (`places`): each must read the count from the start of the step.
- **Keeps invariant 4:** nobody's answer can depend on which core finished first. In the trial the
  `mixed` fights were identical with one and four cores. Fights with a feared champion may shift a
  little, because today each soldier sees the count change as the others choose. `World::step` stays
  on one core.
- **Player notices:** nothing.
- **Win, measured on four cores:** with A1 to B2 in, over the first 400 steps: 2.7 to 1.6 ms at 500,
  8.2 to 3.9 at 1,000, 25.5 to 10.2 at 2,000. The M1 Max has more and faster cores. After B4 there is
  little deciding left to share, so it adds less.
- **Watch for:** the trial started new threads each step. Keep a pool. That may be a new dependency, which
  is its own decision. `batch` already uses every core, one fight each, so leave this off there.

### B4. Fewer decisions away from the fighting
- **Slow because:** a soldier marching 30 m from any enemy decides as often as one in a duel.
- **Fix:** a soldier more than 6 m from their target, and not drawing a bow, decides every sixth step and
  keeps walking in between. Different soldiers take different steps, so the work is even. Anyone near an
  enemy, and anyone near the player, decides every step as now.
- **The trap, measured.** Share of fights with no winner, nearly all because nobody landed a blow for
  20 seconds:

| Decisions a second | `duel-veteran` | `champion-v-ten` |
|---|---|---|
| 60, as now | 1% | under 1% |
| 30, everyone | 23% | 31% |
| 10, everyone | 69% | 66% |
| 10, only when over 6 m away | 1% | under 1% |

- **Player notices:** slight. Duels came out the same to the fight. But archers beat warriors 66% of the
  time instead of 74%, Blue won 35% of `company-mixed` instead of 50%, and 10% of `mixed-100` had no
  winner instead of none. So archers need an exception or a tuning pass.
- **Win, measured:** 2.2 to 1.4 ms at 500, 8.2 to 3.7 at 1,000, 25.5 to 8.5 at 2,000.

### B5. Arrows worked out once, on release
- **Slow because:** a flat arrow checks every soldier on every step it flies (`arrows.rs`, `fly`).
- **Fix:** check only the grid squares it crosses, which changes nothing. Or go further: decide who is
  hit when it is loosed, and only draw the flight.
- **Player notices:** the first version, nothing. The second, slight: nobody can step into or out of an
  arrow's way, which harms dodging and blocking. Use it only for arrows far from the player.
- **Win, estimate:** 0.05 ms now with about 50 in the air; 0.5 ms with several hundred.

### B6. Fewer push passes away from the player
- **Slow because:** keeping bodies apart is now the biggest part of the world step, about 0.6 to 0.9 ms.
- **Fix:** four passes near the fighting, one or two elsewhere.
- **Player notices:** slight: tight crowds overlap by a pixel or two in the distance.
- **Win, estimate:** 0.2 to 0.4 ms at 500.

---

## C. Different designs

Each needs its own design and Mitchell's approval. They are here because they are the only way to
battles of thousands, and some might make the game better as well as faster.

### C1. Off-screen fights as squad against squad
- **Slow because:** at the default zoom 90 to 150 of 500 soldiers are on screen, and the rest cost just as
  much. Zoomed out in the thickest spot it is about 280.
- **Fix, in tiers by distance from the player's soldier:**
  1. **Near** (on screen plus about 10 m): everything as now.
  2. **Middle:** B4 and B6. Real soldiers, fewer decisions.
  3. **Far:** squads fight squads. Each soldier keeps a position, health and a place in line, but blows
     are not simulated. Each pair of squads loses health at a rate taken from batch runs of the same
     matchup, and morale works by squad.
  4. **Another battlefield:** numbers only. M13's quick battles need this anyway.
- **Player notices:** this is where immersion is won or lost.
  - **If done badly, big.** You ride over a hill and a fight that was even collapses in two seconds,
    because the two rules disagree about who is winning. Or everyone is at full health, or standing in
    perfect rows that burst into a melee.
  - **If done well, slight.** What makes the difference:
    - Change tier well before the edge of the screen, about 10 m out, and back again only much further
      away, so nobody flickers between the two.
    - Hand over one or two squads a step, never all at once.
    - Keep each soldier's own health the whole time. Spread a squad's losses unevenly, front rank first,
      so the wounded are already there when you arrive.
    - Keep canned swings and clashes playing at the far tier, so it never looks frozen.
    - Test it: run the same battles near and far, and hold the far win rate and length within a few
      percent of the near ones. Add it to the alarms.
  - Fame and blame need care. "Who saw it" and "who killed the champion" have no answer in a far fight.
- **The hard question, for Mitchell:** the fight would depend on where the player stands. To keep "same
  seed, same fight", the tier must come from the soldier's position inside `sim`, never from the camera or
  the zoom. Even then, walking somewhere else changes a distant result. That is fair in a living war, but
  it means `batch` tests a different game from the one being played unless it uses the same tiers.
- **Win, estimate:** at 500, under 1 ms after the fixes above, so **not worth it there**. At 2,000, from
  8.5 to about 2 to 3 ms. Past that it is the only approach on this list that works.

### C2. One mind per squad
- **Slow because:** 100 shields each work out the same threat, the same target and the same order.
- **Fix:** the squad decides ten times a second: who to fight, where the line stands, when to loose, when
  to brace. Each soldier only carries out their part and looks after themselves when an enemy is in
  reach. Veterans and champions keep a full mind. This fits the company design (M6), where a leader gives
  the orders.
- **Player notices:** noticeable, for better and worse. Lines look drilled and act together. But the
  approved group tactics idea, that only some recruits have the wisdom to circle, needs soldiers who
  differ. Keep small differences in reaction and courage for each one, or armies look like robots.
- **Win, estimate:** about half the AI cost left after B4, and a cost that grows with squads, not soldiers.

### C3. Only the front rank fights
- **Slow because:** the fifth rank looks for openings it cannot reach.
- **Fix:** each fight has a limited number of places around it. Those without one hold their rank, and step
  up when a place opens. No search, no intent.
- **Player notices:** slight, and maybe better: less piling up (KI-20261230-c). Flanking must still be
  possible, so ranks at the edge need to spread.
- **Win, estimate:** 30 to 60% of melee deciding in deep lines.

### C4. Volleys by the squad
- **Slow because:** 75 archers each look for a clear lane past the same friends.
- **Fix:** the squad picks an area and a rhythm. Each archer checks only their own shot. Arcing volleys
  land as a pattern over the area instead of 75 aimed arrows.
- **Player notices:** noticeable, maybe better: a volley is easier to read and fear than a drizzle. Lone
  archers and the player keep aimed shots.
- **Win, estimate:** most of the archer cost, which is most of the AI cost. Small once A1 and B1 are in.

### C5. 30 steps a second
- **Slow because:** rules run 60 times a second. Drawing already blends between steps.
- **Fix:** run the rules at 30 and retime every attack, block and dodge.
- **Player notices:** noticeable. Controls feel up to 17 ms slower, and tight timings like the perfect
  block get coarser. Every number needs tuning again and every old log stops replaying.
- **Win, estimate:** half of everything in `sim`. A last resort, because B4 gets most of it for free.

### C6. Shorter, more decisive battles
- **Slow because:** `mixed-500` still has 169 standing after a minute, mostly archers far apart.
- **Fix:** tune for battles that break and end. Fewer fighting at once also helps: reserves that wait
  out of the way, and reinforcements that arrive in waves.
- **Player notices:** big, and it is a design choice first. Waves could be a real gain in drama.
- **Win, estimate:** removes the long tail. Waves also cap the worst moment, whatever the army's size.

---

## D. Drawing

Time on the main processor to prepare a frame, without the fight or the graphics card: 3.7 to 3.9 ms at 500,
7.0 at 1,000 and **21.3 at 2,000**. With D2 and D3 it was 2.0, 2.7 and 5.2.

### D1. Ask who won once a frame
- **Slow because:** `draw/place.rs:119` asks who won the fight for each of a soldier's 23 sprites, and the
  answer searches the list for someone standing on each side. That grows with the square of the crowd.
- **Fix:** ask once a frame. Work out feet, facing and pose once a soldier, not once a sprite.
- **Win, measured** for asking once: 1.3 to 0.6 ms at 500, 3.5 to 0.9 at 1,000, 14.5 to 2.6 at 2,000.

### D2. Do not place who is off screen
- **Slow because:** all 500 are fully posed, turned and placed, and their pictures looked up, every frame.
- **Fix:** skip anyone outside the view plus a margin. Also skip the seven swing dots unless someone is
  swinging.
- **Win, measured:** 3.7 to 2.5 ms of frame time.
- **Player notices:** nothing, if the margin is wider than the longest weapon and shadow.

### D3. Do not keep 27 hidden objects a soldier
- **Slow because:** each soldier owns 31 objects (`draw/sprites.rs:168`, `bars.rs:109`, `overlay.rs:307`):
  23 sprites, 7 bars and a debug label. Usually four are visible. Bevy tracks all 16,000 every frame, and
  the dead keep theirs.
- **Fix:** keep the four. Share a small pool of sparks, rings, puffs and swings, handed out when
  something happens. One set of bars, for the soldier being played. Make labels only when debug is on,
  and stop writing "hidden" to all 500 every frame.
- **Win, measured:** 3.7 to 2.4 ms. With D2, 2.0. It also suits the wish to drop health bars.

### D4. One picture sheet
- **Slow because:** each pose, weapon angle and colour is its own small picture (about 200 in one fight).
  The graphics card must stop and start for each change, and soldiers overlap in depth order, so the
  pictures alternate. Counted in `mixed-500`: 269 batches for 406 sprites at the default zoom, and 835
  for 1,391 zoomed out in the thickest spot.
- **Fix:** pack every picture into one sheet, so neighbours share it.
- **Player notices:** nothing.
- **Win, estimate:** 10 to 30 batches, and 0.5 to 2 ms a frame. It matters much more once there is a
  ground, light and magic. Do it before those, not after.

### D5. One picture a soldier
- **Slow because:** body, weapon, shield and shadow are four sprites.
- **Fix:** paint them into one picture for each pose, in 16 directions instead of 32 weapon turns, at
  least for soldiers away from the player. A shadow can be part of it.
- **Player notices:** slight: weapons turn in bigger jumps. Keep the full version for the player, the
  nearest enemies and champions, whose wind-ups must be read.
- **Win, estimate:** half to three quarters of the sprites.

### D6. Simpler animation far away
- **Fix:** beyond about 10 m from the player, walk cycles at half rate, no hop or sway, no hit flash, no
  swing dots, no sparks. Zoomed out, a small "fighting" loop instead of each wind-up.
- **Player notices:** slight. Wind-ups of enemies who could reach the player must always be exact.
- **Win, estimate:** 10 to 30% of drawing after D1 to D3. More in graphics time with many effects.

### D7. The dead become part of the ground
- **Slow because:** the fallen are drawn and sorted for ever, and there are over 300 by the end.
- **Fix:** a second after a fall, stamp the body onto a ground picture and delete its sprites. Stamp
  spent arrows and blood the same way.
- **Player notices:** nothing, or better: the field fills up. Bodies cannot be searched, moved or
  burned unless they are still real. Keep named soldiers real.
- **Win, estimate:** grows with the dead. It makes long battles cheaper as they go on.

### D8. Arrows as sprites, not lines
- **Slow because:** `draw/sprites.rs:226` draws each flying arrow with seven lines and each one on the
  ground with four, on screen or not. 600 on the ground is 2,400 lines a frame.
- **Fix:** sprites from the sheet (D4), only those in view, and fewer kept on the ground.
- **Win, estimate:** 0.1 ms with few, near 1 ms in a heavy archer fight.

### D9. One ground picture
- **Slow because:** the grass is 225 sprites, all moved every frame.
- **Fix:** one rectangle with a repeating picture. For real terrain, large tiles of about 32 m, each
  painted once to a single picture, and only those in view.
- **Win, estimate:** small now. It is what keeps the coming background nearly free, so build terrain on it.

### D10. Ask for the squad summary once a step
- **Slow because:** `company_snapshot` (`world/company.rs:111`) works out the auras of everyone and copies
  every squad. The labels, the routing warning, the panel and the controls each ask for their own, several
  times a frame.
- **Fix:** make it once a step and let everyone read it. Overlay arcs, at 0.15 ms, could skip the far ones.
- **Win, estimate:** 0.1 to 0.5 ms with the company view open.

### D11. Paint every picture before the fight
- **Slow because:** a pose is painted the first time it is seen, so first contact paints dozens at once.
- **Fix:** paint them while loading. D4 needs this anyway.
- **Win, estimate:** no change to the average. It removes small stutters when the lines meet.

### D12. Far crowds as one block
- **Fix:** zoomed far out, draw a squad as one picture of a formation that sways and thins as it loses
  men, and change to soldiers as the camera comes closer.
- **Player notices:** noticeable. Blend over half a second and keep the banner fixed, so the eye has
  something to follow.
- **Win, estimate:** only worth it past about 2,000 on screen, or for a map view.

---

## E. The program around the fight

### E1. Slow down instead of freezing
- **Slow because:** when a step takes longer than 16.7 ms, the game falls behind and runs several steps in
  the next frame to catch up, which makes that frame longer still. Bevy allows up to a quarter of a second
  of catching up, about 15 steps. Today that is most of the opening: the middle step there takes 28 ms.
- **Fix:** allow two steps a frame, then let the fight run slower than real time.
- **Player notices:** slow motion in the worst moments instead of a freeze. Better, and controls still
  answer.
- **Win:** no speed, but the worst case becomes bearable. Worth doing whatever else is done.

### E2. Fight on its own thread
- **Slow because:** the fight and the drawing share the main thread, so they add up.
- **Fix:** run the next step while the current one is drawn. The view already blends between two steps.
- **Player notices:** nothing, or up to one step (17 ms) of extra delay on controls. Check the feel.
- **Win, estimate:** the frame costs the longer of the two instead of the sum: 2 to 4 ms at 500.

### E3. Fight log off the main thread
- **Slow because:** `apps/sandbox/src/log/mod.rs:263` turns each step into text and writes it to disk at
  once, and a slow disk holds up the frame.
- **Fix:** hand lines to a writer thread, or write a second's worth at a time. Keep a flush on a crash.
- **Win, estimate:** 0.05 to 0.3 ms, and fewer random spikes. Sandbox only.

### E4. The panel redraws less
- **Slow because:** the side panels are rebuilt every frame and look through all soldiers as they go.
- **Fix:** work out the numbers ten times a second and show those.
- **Win, estimate:** 0.2 to 1 ms with panels open. Hide the panels when judging speed.

### E5. Harder compiler settings: skip
- Linking the whole program as one (`lto = "fat"`, `codegen-units = 1`) was **measured and won nothing**:
  4.1 ms without, 4.4 with. It would make builds much slower. Try again only if the code changes shape.
- `make play` already builds in release. A plain `cargo run -p sandbox`, as in `docs/playtests/01-duel.md`,
  does not, so never judge speed that way.

---

## F. Keeping what comes next cheap

Costs that do not exist yet. Each is cheap to avoid now and dear to remove later.

- **F1. Mage and other magic.** The risk is hundreds of particles as objects, and an area spell that asks
  about every soldier on every step. Draw an effect as one animated sprite, or particles on the graphics
  card. Cap how many show at once, and fade distant ones first. Spells on the ground use the grid and tick
  ten times a second. Player notices: nothing below the cap; above it, big battles look a little less busy.
- **F2. Cleric and auras.** Today each soldier checks each aura every step. Refresh auras ten times a
  second, by grid. Player notices: nothing.
- **F3. Terrain.** Finding a path for each soldier would be worse than today's archers. Find one path for
  each squad, or one shared map of directions for each goal that everyone reads. Look up height and cover
  from a grid. Sight lines must not be checked soldier by soldier: that is A1 again.
- **F4. Light, shadow and weather.** Full-screen effects cost the graphics card, which nothing here
  measured. Use a few big lights, not one for each torch, at half resolution.
- **F5. Sound.** At most four of each sound play at once, which is a good limit. Choose the nearest four,
  and use one "battle roar" loop for the rest. Player notices: better. **Built 2027-01-01**
  (`content/ambience/README.md`).
- **F6. The world outside the battle.** Distant battles settle as numbers from batch results (M13). Never
  simulate a fight nobody can see.

---

## Suggested order

1. **Now, as a small fix of its own:** A1, A3, A6, A7, then A5. Same fights, no playtest, and 500 goes
   from 39 to about 12 ms. Add E1.
2. **Then, with a batch comparison:** B1 and B2. 500 is inside the budget, with room.
3. **Before backgrounds and the mage:** D1, D2, D3, D4 and D9.
4. **For 1,000:** B4, with archers treated separately, then B3.
5. **For 2,000 and up:** design C1, with C2 and C3.

Leave C5 and D12 until everything else has been tried.

**Use it like this:** measure first, pick the cheapest entry that covers the gap, measure again alone, and
write the before and after into the entry. Delete entries once they are built.

## Stopping it happening again

The slowdown came in with M6. That milestone recorded 10 ms at the 99th percentile, but its merged
commit takes 39 on this machine. The likeliest reason is that the timing was taken before the last fixes
went in, which the squashed history cannot confirm. Three cheap guards:

- Time `mixed-500` on a milestone's last commit, not partway, on a machine named in the record.
- Compare with an older commit **on the same machine**, which a cloud VM is fine for. `scripts/perf.mjs`
  does this, but only for `duel` and `champion-v-ten`, so it could not have caught this. Add the first
  600 steps of `mixed-500`.
- Count work instead of time: a test that `mixed-500` asks "can I shoot this one?" under some number of
  times a step cannot be fooled by a busy machine. Today it is about 33,000.

## Already tried

From KI-20261230-d, at M5: sending the AI's searches through the existing grid made them slower (4.6 to
9.5 ms) and changed fights, because each search allocates and sorts. Comparing squared distances changed
`crowd-500` through rounding. A5's plain short lists avoid both problems: they keep the order and the
arithmetic, and allocate nothing.

## How it was measured

- `batch --scenario mixed-500 --timing`, three runs each, and the same at `2c66a75`, `aa3c098` and
  `d44d2fa`, all built on the same machine.
- A copy with a timer around each phase, for the shares.
- A copy with each fix added in turn, timed over the first 3,600 steps of seed 1. `golden.rs` was run on
  A1 to A7 together and passed.
- Win rates for B4 from `batch`, seed 1 up: 400 duels, 400 archer fights, 200 each of the champion and
  company fights, 60 of `mixed-100`. No other entry's effect on results was checked.
- Drawing: the real `view` code in Bevy with the graphics card turned off, 200 frames from step 200.
