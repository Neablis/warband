# AI iteration strategy: commands, local AI, veterans

Status: proposed by Sunny, 2026-12-30, at Mitchell's request. Not approved to build.
Since 2026-12-30 "The company" is M6, with a smaller scope: `2026-12-30-roadmap-order-design.md`.
Mitchell's decision this records: **stop tweaking shield AI in M4.** Shield troops
"hover in a pile near the archer" and need battlefield flexibility, but fixing that
by local tweaks is the wrong loop. Commands, local AI, and veteran logic have to be
designed together, in a future milestone, and iterated against measures.

Builds on: `2026-12-29-group-tactics-design.md` (the ladder, veteran callers),
`2026-12-29-basic-troops-design.md` (type defaults), `2026-12-30-line-fights.md`
(engagement, nerve, ground), and the M4 measurements in
`docs/milestones/M4-first-three-troops.md`.

## 1. The motivating failure: shields in a pile

M4 shield AI does each local job passably (face threat, interpose, protect
assignment with hysteresis, timed guard) and the composition is wrong: shields
cluster on the archer because every shield independently solves "be near the
archer, between her and danger," and nothing owns spacing, frontage, or the
decision of who is surplus and should be elsewhere. That is not a shield bug.
It is the signature of missing layers:

- No **command layer** saying what the group is for right now (hold this ground,
  screen the archers, advance to that line), so local AI invents a purpose.
- No **assignment layer** dividing work (frontage slots, who screens whom, who
  is reserve), so everyone takes the same job. Archer target distribution and
  shield protect caps were patches on exactly this.
- No **veteran layer** making quality visible: a veteran shield should hold a
  wider frontage, call the screen, and keep spacing recruits cannot.

Tweaking any one layer in isolation moves the pile; it does not dissolve it.

## 2. The three layers, and how they compose

### Commands (player and officers)
Intent, not micromanagement. A command names a group, a purpose, and a place:
hold ground, screen archers, advance to line, fall back, focus, commit reserve,
fire discipline. Commands are the same objects for player, AI officers, and
batch policies (invariant: same commands). A command sets the *job*; it never
sets a soldier's step-by-step movement. Command quality is bounded by who gives
it: recruits execute raggedly, veterans cleanly (group tactics section 3).

### Assignment (the missing middle)
Each command decomposes into slots: frontage positions along a line, screen
posts relative to protectees, reserve pool, archer targets. Assignment is
computed once per decision tick for the group, distributed (caps per threat,
overkill accounts), and stable: hysteresis and commitment windows so soldiers
do not thrash between posts. Surplus is explicit: a shield with no slot is
reserve, and reserve is a real job with a place to stand, not a pile.

### Local AI (the soldier)
Within an assigned slot, the soldier fights: duel brain in contact, type
default out of it, guard timing, dodge, shove, scavenging. Local AI may
deviate for survival (fear pushes down the ladder) but returns to its slot.
Local AI never re-decides the group's purpose.

### Veterans
Veterans are not stat sticks; they are bandwidth. A veteran:
- calls tactics (circle, screen, volley) that nearby recruits copy;
- holds assignment quality up: wider frontage, faster slot-filling, spacing kept;
- steadies nerve locally, so the ladder degrades slower around them;
- is visibly the caller (shout/pose), so hunting veterans is a decision.
Killing the caller degrades the group to the next rung, measurably.

Composition rule: **commands choose purpose, assignment divides work, local AI
executes, veterans raise the ceiling of all three, nerve lowers the floor.**
Every AI bug report gets classified into one layer before anyone touches code;
a pile is an assignment bug, a suicide charge is a local-AI/default bug, a
group ignoring a flank is a command bug.

## 3. How we iterate: the loop

Per tactic or behavior, in this order, no skipping:

1. **Scenario as data** that rewards playing the role (the shield-role lesson:
   hold-ground and flank-split measured role value; overwhelming-odds win rate
   measured nothing). Include the naive no-role baseline in the same scenario
   family.
2. **Measure before**: role value vs baseline (win/trade/survival), plus the
   layer's own metric: slot coverage and spacing variance (assignment),
   switches per minute (thrashing), time past the line (screening), caller
   uptime and degradation on caller death (veterans), order latency and
   raggedness by training (commands).
3. **One layer changes at a time.** A change that touches two layers is two
   experiments and gets split.
4. **Measure after**, same seeds. Relative ordering is evidence; absolute
   numbers are tuning-time questions.
5. **Mitchell plays it.** Behavioral gate: can he predict what the group will
   do, name why it did it, and does commanding it feel like a decision?
   Prediction written before results, per the triangle test.
6. **Record** in the milestone file with tables; gate boxes stay open until
   Mitchell ticks them.

Standing measures to fix first, because current ones mislead:
- Decisions/minute must count only inputs that changed what happens next
  (guard re-raises that cannot take effect are noise).
- Dominance needs an absolute ceiling beside the relative check.
- Dominant verb: damage share and action share separately, alarm on either.
- Agency: paired counterfactual (player present vs absent/passive) on the
  same seeds, so "AI decides, player decorates" is a number.

## 4. Proposed milestone shape (unnumbered, Mitchell schedules)

Working name: **The company** (commands, assignment, veterans). After M4;
before or alongside First command, since hiring choices only matter if command
does. Parts, each with a scenario and measure from section 3:

1. **Assignment core**: slots, frontage, spacing, reserve; shield pile
   dissolves in mixed-40 (spacing variance and slot coverage measured).
2. **Commands v1**: hold/screen/advance/fall back/commit as intent objects;
   player and AI officers identical; raggedness by training.
3. **Veteran callers**: circle and screen tactics called, copied, degraded on
   caller death; caller readable at a glance.
4. **Nerve on the ladder**: fear degrades command, then copying, then habit;
   rout and rally as processes, not switches.
5. **Gate**: predictability playtest, role-value tables, perf at 500, Mitchell
   says commanding feels like decisions.

Out: squads/officer careers as progression, terrain pathfinding beyond slots,
support roles, politics. Those consume this milestone; they are not it.

## 5. Risks

- **Assignment becomes the game**: slot solver complexity eating the milestone.
  Cap it: greedy assignment with hysteresis beat optimal assignment in M4
  patches; keep it dumb and stable.
- **Commands that play themselves**: if AI officers are optimal, the player is
  decoration. Officer quality must be bounded and visible; agency counterfactual
  is the alarm.
- **Veteran snowball**: veterans making groups so good that recruits are
  pointless. Price veterans in points; substitution tests decide.
- **Readability debt**: every layer needs a tell (caller pose, slot ghosts in
  sandbox debug, order banners). If Mitchell cannot say why a group moved,
  the layer is not done, whatever the numbers say.
- **Perf**: assignment is group-level and ticked, not per-step per-soldier;
  500-soldier p99 budget is a gate, measured on the M1 Max.

## 6. What stops now

Until this milestone is scheduled: no shield AI tweaks in M4 beyond bug fixes
that break scenarios outright. New AI observations go in the milestone file or
known issues, classified by layer (command / assignment / local / veteran /
nerve), so the future milestone starts from evidence, not anecdotes.
