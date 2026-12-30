# Guard and movement: design

Status: **the three rules of section 3 were chosen by Mitchell on 2026-12-30** ("Use the three rules").
Section 4 is still open. Not approved to build: planning is a separate session, after M3 and before M4.

## 1. What Mitchell asked for

- Blocking: "I find it pretty strong during play, expecially in the champion vs 20. We might need to
  think of a stronger counter to blocking, An idea could be overwhleming through the block in one hit
  causing it to fall through to health?"
- Running away: "lets think about this mechanically rather than a ai tweak, what can we do to force
  running away to be a non optimum strategy?"
- Retreat: "at some point we will need moral system, because otherwise the player is always doomed to
  die in failed battles, retreating should not only be viable, but a real process to fight another day"

Morale and retreat get their own design later. The rules here must leave room for it: breaking away is
costly alone and possible with cover.

## 2. What was measured

Throwaway changes on M3's code (`claude/m3-part8-pictures-and-editor`), shipped tuning unless a row says
otherwise. None of that code is kept.

**Look-ahead player.** The game's AI and M3's scripted players cannot show the best way to play, so a new
stand-in was written. Ten times a second it tries ten things in a copy of the fight (guard still, forward
or back; quick; heavy; shove; dodge; circle; back off; turn and run), looks one second ahead and takes the
best. It acts 200 ms late and does not know the enemy's dice. It reads the present exactly, so it is
better than a person. Its scoring of a position is a guess, and fights stop at 90 s.

### Why a champion feels strong against twenty

Look-ahead player as the champion, 32 fights for the first row and 20 for the rest:

| It may use | Wins | Loses | Not over at 90 s | Recruits left |
|---|---|---|---|---|
| Everything | 34% | 0% | 66% | 0.7 |
| No guard | 75% | 20% | 5% | 0.4 |
| No backing off or running | 45% | 5% | 50% | 0.6 |
| No backing off, running, dodging or circling | 5% | 95% | 0% | 5.2 |

So **against a crowd the strength is free movement, not the guard.** With everything allowed it holds its
guard up 15% of the time. The unfinished fights are mostly a chase after the last recruit.

**In a duel the guard is the strength.** Against the master it wins 98%, and 32% without a guard
(80 fights each).

### What each rule does

AI and scripted rows are 300 or 400 fights. "Blocker" is M3's `cautious` player.

| Rule, alone | Blocker v master | Blocker v veteran | AI v AI duels | AI champion v 12 | Champion v 1, seconds |
|---|---|---|---|---|---|
| Today | 51% | 66% | 80 / 49 / 34% | 52% | 9 |
| Spill: guard damage past what is left hurts | 48% | 60% | unchanged | 52% | 9 |
| Overwhelm: two blocks in half a second stagger | 51% | 66% | unchanged | 53% | 9 |
| A blocked quick costs 5 stamina, a heavy 12 | 34% | 55% | 79 / 50 / 34% | 32% | not run |
| Backing off at half speed | 52% | 68% | 78 / 48 / 36% | 22% | 5 |
| No recovery at a run | 50% | 59% | 78 / 48 / 28% | 24% | 9 |

- **Spill and overwhelm hardly matter.** A recruit's blows never outrun a champion's guard, and only two
  recruits attack at once. Spill helps the champion against recruits, not the reverse.
- **Blocking that costs stamina** hits the player who only blocks and answers, and leaves AI duels alone.
  Stamina does not grow with level, so it is the one cost a champion feels from a recruit.
- **Backing off at half speed** ends the endless chase (KI-20261230-a).

### The three rules together

Half speed backwards, blocked blows costing 5 and 12 stamina, and no recovery at a run:

| | Today | First two rules | All three |
|---|---|---|---|
| Look-ahead champion v twenty (32 fights): wins / loses | 34 / 0% | 69 / 6% | 3 / 91% |
| Recruits left | 0.7 | 0.6 | 6.1 |
| Same, 300 ms late (24 fights): wins / loses | 12 / 9% | 46 / 37% | 0 / 100% |
| Blocker v master | 50% | 39% | 41% |
| AI champion v 12 | 51% | 7% | 2% |
| AI champion is even with about | 12 | 9 | 8 |
| AI duels: ordinary / veteran / master | 80 / 48 / 35% | 80 / 48 / 37% | 79 / 48 / 32% |
| One v three, AI | 0% | 0% | 0% |

The combined rows include one small AI change: a tired fighter turns its back to leave instead of walking
backwards.

**Breaking away** (200 fights, guard up for a second, then going, followed for 15 s, all three rules):

| Who leaves | Turns and runs | Backs off facing them |
|---|---|---|
| A soldier from one equal | 0% die | 13% die |
| A soldier from three equals | 2% die | 100% die |
| A champion from six recruits | 0% die, hit 1.6 times | 100% die, hit 14 times |

Today both columns are the right answer: backing off is as safe as running.

### What a champion is worth afterwards

| All three rules | Against 8 | Against 10 | Against 12 |
|---|---|---|---|
| AI champion, wins (300 fights) | 57% | 19% | 2% |
| Look-ahead champion, wins (16 fights) | not run | not run | 100% |

The drop is mostly in how the AI plays the champion, not in what a champion can do. Raising the level is a
poor fix: against 12 the AI wins 9% at level 10 and 14% at level 11. Halving the cost of blocking gives 5%,
and giving half the recovery back while moving gives 4%.

## 3. The rules

One idea: **breath.** No new button.

1. **Stopping a blow costs stamina,** by the kind of blow and not by who threw it: 5 for a quick, 12 for
   a heavy. With too little left, the guard breaks. Stamina does not grow with level, so a champion feels
   a recruit's blows here and nowhere else.
2. **Walking backwards is half speed.** Sideways and forward are unchanged, and between sideways and
   backwards it changes smoothly. It applies with the guard up too. To get away you turn your back, which
   a guard does not cover.
3. **You do not recover while moving fast.** Neither stamina nor guard comes back above about 70% of
   walking speed, in any direction.

**What "moving fast" means.** The game has one pace, 3 m/s, and that counts as fast. So ordinary walking,
circling and closing in give nothing back either. Standing, attacking, stepping straight backwards and
moving with the guard up are all slow enough, though a raised guard still brings back stamina at half
rate and no guard, as today. On a controller, leaning the stick lightly is slow too; the keyboard has no
slow walk.

All the values are starting numbers for `content/tuning.ron`, tuned by playing.

**Why this leaves room for retreat.** Alone, you get away only by turning your back, and arrive no fresher
than you left. With a friend in between you can stop and breathe. The second half is reasoning, not
measured: nothing here tested a retreat with cover.

**Not taken:** spill and overwhelm (no effect worth a rule), and a sprint (a new button, and a new choice
the AI must learn, for what rules 2 and 3 already do).

### What the AI needs

- A tired fighter turns its back to leave when no blow can reach it, instead of walking backwards. This
  was in the combined measurements.
- It must know that moving gives no breath back. Measured without that, 8% of its duels against the master
  end as draws, against 2 to 3% today.
- `HangBack` keeps facing the enemy, so a lone last recruit is now caught (KI-20261230-a).

### What it does elsewhere

- **Archers** cannot back away from a warrior facing them, which the basic troops design wanted. An
  archer who turns and runs is still not caught, but cannot shoot.
- **A shield** walks at 2.4 m/s, which is above 70% of 3.0 but its own full pace. Planning must say whether
  the 70% is of the fighter's own speed. Proposed: its own.
- **Turning and running** from an equal is still never caught. It gains nothing alone, and ending such a
  chase belongs to morale.

## 4. Open questions

- **The meaning of "moving fast"** above is what was measured. It is wider than the word "running" used
  when Mitchell chose, so Mitchell confirms it.
- **What a champion is worth.** Proposed: accept about 8 for the AI champion as the new test range, and do
  not raise the champion's numbers, since in good hands it still beats twelve.
- **How the player sees it:** that a block cost breath, and that moving gives none back. Planning brings
  pictures.

A very good player can now almost never beat twenty (1 of 32 fights). That follows from the three
rules together, and is the first thing to loosen if it feels wrong: giving a quarter of the recovery back
while moving let the look-ahead player win 25% (16 fights).

## 5. What the plan must cover

- **Golden hashes** change once, in the part that turns the rules on. Before that, each rule arrives
  switched off, with the old hashes still passing.
- **These promises must still hold:** a quick beats a heavy, a guard beats a quick, a heavy beats a guard,
  a dodge beats a heavy; standing still loses to three; a mirrored duel is fair; a veteran beats an
  ordinary soldier at least 70% of the time; a champion beats five.
- **This one changes,** and only Mitchell can change it: "a champion is an even match for about twelve"
  (`champion_is_an_even_match_for_twelve`, and the worth in the game design, section 3).
- **Texts to correct:** the game design, section 4 (Guard, Stamina), and the README's controls if they
  describe either.
- **Playtest:** the duel, the master, and champion against twenty. Ask whether blocking still feels worth
  doing, whether running away tempts, and whether being unable to recover on the move is understood.

## 6. Known gaps

- `one-v-three` stays lost under every rule tried (KI-20261229-g).
- All of the numbers come from stand-ins. Mitchell playing decides.
