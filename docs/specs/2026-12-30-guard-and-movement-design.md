# Guard and movement: measurements and proposal

Status: **in discussion, nothing decided.** Mitchell approved starting this design on 2026-12-30, not a
build. Order: after M3, before M4.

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

### The proposal together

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
| One v three, AI | 0% | 0% | not run |

The combined rows include one small AI change: a tired fighter turns its back to leave instead of walking
backwards.

**Breaking away** (200 fights, guard up for a second, then going, followed for 15 s, first two rules):

| Who leaves | Turns and runs | Backs off facing them |
|---|---|---|
| A soldier from one equal | 0% die | 14% die |
| A soldier from three equals | 2% die | 100% die |
| A champion from six recruits | 0% die, hit 1.6 times | 100% die, hit 14 times |

Today both columns are the right answer: backing off is as safe as running.

## 3. Proposed rules

One idea: **breath.** No new button.

1. **Stopping a blow costs stamina,** by the weight of the blow and not by who threw it: 5 for a quick,
   12 for a heavy. With too little left, the guard breaks.
2. **Walking backwards is half speed.** Sideways and forward are unchanged; between them it changes
   smoothly. To get away you turn your back, and a guard does not cover your back.
3. **You do not recover while running.** Neither stamina nor guard comes back above about 70% of walking
   speed. To recover, stand or walk slowly, which needs distance or a friend in between.

Rule 3 is what leaves room for retreat: alone you arrive tired with them still behind you, and with cover
you can stop and breathe.

**Not proposed:** spill and overwhelm (no effect worth a rule), and a sprint (a new button, and a new
choice the AI must learn, for what rules 2 and 3 already do).

## 4. Open questions

- Should a very good player be able to beat twenty?
- Is a champion being worth about 8 recruits instead of 12 acceptable, or are the champion's numbers
  raised to bring 12 back?
- How does the player see that running gives no breath back?

## 5. Known gaps

- `one-v-three` stays lost under every rule tried (KI-20261229-g).
- All of the numbers above come from stand-ins. Mitchell playing the duel and champion v twenty decides.
- Golden hashes, `crates/sim/tests/balance.rs` and the numbers in the specs would all be re-taken.
