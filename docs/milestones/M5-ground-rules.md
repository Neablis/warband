# M5 — Ground rules

**Goal:** the rules everyone fights by are settled, and the troops counter each
other on top of them.

Design: `docs/specs/2026-12-30-guard-and-movement-design.md` (the three rules
chosen by Mitchell 2026-12-30, walking counts as moving fast, an AI champion
worth about 8 recruits), `docs/specs/2026-12-30-roadmap-order-design.md` M5,
`docs/specs/2026-12-30-character-stats.md`.

Mitchell, 2026-12-30: "Can you start on milestone 5 next?" That authorizes
starting and building. It does not merge anything, and it does not close M4:
M4's remaining gate boxes (predict, flip, glance, expert-vs-plain, mirror
splits, M1 Max perf, CI, per-type fun) stay Mitchell's, open, in
`docs/milestones/M4-first-three-troops.md`.

## Scope

In, in this order inside the milestone (roadmap order design, M5):

1. Data first, every fight unchanged: class stats as sweepable data, and the
   nerve and engagement numbers as sweepable data. Golden hashes do not move.
2. Then the rules: a blocked blow costs stamina (5 quick, 12 heavy), walking
   backwards is half speed (smoothly between sideways and backwards), and
   neither stamina nor guard recovers while moving faster than 70% of the
   fighter's own walk speed. Ordinary walking counts. The AI changes only
   what those rules need: a tired fighter turns its back to leave when no
   blow can reach it, it knows moving gives no breath back, and `HangBack`
   facing its enemy is caught. The view tells the player a block cost breath
   and that moving fast gives none back.
3. The worst steps at 500 explained, and fixed if cheap.
4. Then one tuning pass with the win-rate matrix: counters toward 60–75% at
   10v10 (40v40 recorded), mixed beats single, mirrors even, high-vs-low
   ratio similar across classes, the strategem scenarios. Every number
   changed is recorded before/after; the baseline update carries its reason.
   If the band is unreachable structurally, the honest tables and the
   diagnosis are the result; no number is forced.

Out: new AI beyond what the rules need, new skills, morale and retreat as a
process (M6 design), terrain, abilities as data.

## Parts

Stacked draft PRs, `claude/m5-partK-<slug>`; part 0 is this plan and merges
last. Part 1 branches from `main`; each later part from the one below.

- **Part 0, plan** (prose): this file, TODO/STATUS noting M5 started on
  Mitchell's word, the cheap-test proxy record below.
- **Part 1, data**: class rows (health, guard, arc, speed, quick/heavy
  damage, the bow) and nerve/engagement numbers move into
  `content/tuning.ron` as sweepable fields (`Tuning::fields()`), defaults
  exactly today's numbers. `troops.rs` keeps identity only: name, whether
  the guard stops arrows, whether there is a heavy or a bow. Golden hashes
  unchanged, proved by the golden test. The win-matrix sweep learns dotted
  class keys. Also the scripted order-while-fighting proxy measure (below),
  as an ignored measuring test.
- **Part 2, rules**: the three rules behind tuning switches, default off
  first (old hashes still pass), AI and view tells with them, then switched
  on in the shipped tuning: golden hashes change once, in that commit, with
  the reasons recorded here. `champion_is_an_even_match_for_twelve` becomes
  about eight, as Mitchell accepted; the other promises hold (quick beats
  heavy, guard beats quick, heavy beats guard, dodge beats heavy, standing
  still loses to three, a mirrored duel is fair, a veteran beats an ordinary
  soldier at least 70%, a champion beats five). Shield mechanical blocking
  from M4 is reconciled with the universal stamina cost, recorded here: one
  charge per blocked blow, never two.
- **Part 3, worst steps**: profile `mixed-500` and `crowd-500` step times,
  explain the worst step, fix if cheap, hashes unchanged.
- **Part 4, tuning**: before matrix, sweep, after matrix, baseline update
  with reason. The top part is retargeted to `main` and marked ready only
  when believed green; CI runs once there. Mitchell merges; nothing here
  merges itself.

## Decisions taken in planning (recorded, overturnable)

- **Class stats live in `content/tuning.ron`**, under `classes.shield` /
  `classes.warrior` / `classes.archer`, not a separate `content/classes`
  file: one data file is what the sandbox reloads, what batch takes with
  `--tuning`, and what the win-matrix sweeps, so a class number is sweepable
  the day it lands with no new loading path. The six ability proxies stay in
  code: they are the neutral point every derivation measures from, and
  moving the neutral point would change nothing in a fight. The derived
  numbers they box are the data.
- **The 70% is of the fighter's own walk speed** (the guard design's
  proposal): a shield at its full 2.4 m/s is moving fast; guarding
  (1.5 m/s for a warrior, half pace) and stepping straight backwards
  (half speed under rule 2) are slow enough to breathe.
- **Backwards is decomposed, not scaled**: the backward component of a walk
  is halved, the sideways component is untouched, so between sideways and
  backwards the speed changes smoothly and sideways stays full speed.
- **A blocked blow the blocker cannot pay for breaks the guard**, as the
  design says ("with too little left, the guard breaks"), even if guard
  points remain. Several blows in one step are charged together, as guard
  damage already is. A splash target beyond the primary pays the splash
  share of the cost.
- **One charge per blocked blow.** The universal 5/12 replaces the shield's
  M4 melee block stamina (3 per heavy, half that per quick); charging both
  would double-charge the shield for the same blow. What stays M4's: the
  shield's raise cost, hold drain and timed-intercept arrow rule, and
  `guard_block_stamina` as the cost of a blocked *arrow* (an arrow is
  neither a quick nor a heavy). A shield's timed melee intercept pays half
  the universal cost, the same skill the arrow rule rewards.
- **The counter band judged in part 4 is 60–75% at 10v10** for the favored
  type, 40v40 recorded, as the roadmap gate proposal and M4's deferred
  tuning both name it. Mitchell accepts or amends the band at the gate; the
  matrix's own 55–80% cell bands stay the regression flag, not the target.

## Cheap test before M5: proxy record, Mitchell's box open

The roadmap's cheap test is Mitchell playing `mixed-40` as one warrior and
giving orders in the same sitting (fails if waiting over 40% of the time,
fewer than three things he notices he caused, or he cannot fight and order
at once). An agent cannot play as Mitchell, so this is a **proxy record, not
the test**: the scripted stand-in in the player's warrior slot, and a
scripted order-while-fighting measure. Mitchell's playtest box below stays
open and is the evidence that counts.

Proxy, 2026-12-30, this Linux VM, release batch, `mixed-40`, 40 fights from
seed 1, player `ai:0.5`, shipped tuning before M5 changes anything:

- Waiting share (`dead_share`: up, no enemy in reach, nothing done or
  suffered for 2 s, not closing): **6%** (2–9%). The fail line is 40%.
- Things caused: median **4.0 moments** a fight (3–5) — an enemy felled, its
  guard broken or staggered, an ally striking what the player opened, a
  heavy blocked or dodged. The fail line is fewer than three noticed; a
  stand-in notices nothing, so this is the count available to notice.
- Win rate 36% against 28% for the passive player on the same seeds
  (+9 points, −4 to +21): what the slot's choices change is small and the
  range crosses zero at 40 fights. Draws 62%: most of these fights end by
  the clock or the rout line, not a wipe. Longest lull 7.4 s; contact at
  5.5 s; mop-up share 21%.
- Order-while-fighting feasibility is instrumented in part 1 as an ignored
  measuring test (`measure_mixed40_proxy`): a scripted warrior fights while
  issuing type orders on a fixed cadence, and the measure records that the
  orders land, the warrior keeps acting, and what the orders change. A
  script has no attention to run out of; whether a person can do both at
  once is Mitchell's box, not this measure's.

Read honestly: the proxy clears the waiting and caused-count lines by a wide
margin and says nothing about hands, attention, or fun. If Mitchell's
sitting fails the test, M6 is planned around the single soldier first, as
the roadmap says; M5's rules do not depend on the answer.

## Exit gate

- [x] Class stats and nerve/engagement numbers are sweepable data; part 1
      left every golden hash unchanged
- [x] The three rules are in, switched on in the shipped tuning; hashes
      changed once, in the switch-on commit, reasons recorded
- [x] Promises hold: quick > heavy, guard > quick, heavy > guard,
      dodge > heavy, standing still loses to three, mirrored duel fair,
      veteran ≥ 70% against an ordinary soldier, champion beats five
- [x] A champion is an even match for about eight (Mitchell accepted
      2026-12-30), measured and recorded
- [x] The view tells a block cost breath, and that moving fast gives no
      recovery, readably
- [ ] Counters inside a band Mitchell accepts (proposed 60–75% at 10v10,
      40v40 recorded), mixed beats single, mirrors even, high-vs-low ratio
      similar across classes, strategems recorded — or the honest tables
      and structural diagnosis, for Mitchell to accept or amend
- [x] The worst steps at 500 explained (and fixed if cheap)
- [ ] Speed on the M1 Max (Mitchell's machine; this VM's numbers are
      recorded as this VM's)
- [ ] CI green on the top part's head
- [ ] **Mitchell plays the duel, the master and champion against twenty,
      and says blocking still feels worth doing, running away does not
      tempt, and no recovery on the move is understood; the duel and crowd
      are still fun**
- [ ] **Mitchell plays `mixed-40` as one warrior and gives orders in the
      same sitting (the roadmap cheap test; the proxy above is not it)**

## Close, 2026-12-30: Mitchell's fun verdict, tuning stopped

Mitchell said "close up m5" after playing. Verdict, in essence verbatim:
still not "fun" exactly. Archers are kinda fun, but easy to shoot and run
from everyone, arc shots still need more work, arrows run out pretty
quick; archers feel tuned while warriors/shield are boring. Warriors get
wiped out quickly, feel like a worse shield, have little ability to close
distance to archers, and shields beat them in his fights; warriors need to
be versatile, deadly and quick to move around the battlefield without
breaking balance. Shields' entire role is standing in front of archers;
when everyone else is dead they just stand there; they need a different
mechanic, a way to play them. He is afraid to spend a lot of time tuning
more, because better AI layering will improve a lot of this: at the moment
all classes are raw stat blocks running at each other. Squad functionality
comes later, and the intelligence given to individuals will need stripping
out and rebuilding in a good way.

Accepted direction: stop tuning here (part 4 tuning pass not run, by
Mitchell's call, not by omission). Numbers vs human feel discrepancy
recorded: AI-vs-AI matrix had warrior beating shield 100%, while Mitchell
playing shield beats warriors; the matrix measures stat blocks colliding,
a human times guard, shoves and picks angles. Optimizing that matrix
harder would optimize the wrong game. M6 reshaped verbs-first: warrior
mobility/versatility and a shield active mechanic as player verbs first,
then squad AI in layers (commands choose purpose, assignment divides
work, local AI executes) around them. Classes fun to be first, then fun
to command.

Gate boxes left open honestly: counters band (tuning stopped), M1 Max
speed, Mitchell's mixed-40 cheap test. CI box ticked only when the close
merge CI is green.
