# Roadmap order design

> **Superseded in part 2026-12-31 by Mitchell:** stop rule 2 passed after M7.
> M9 is now abilities plus deeper stats/leveling (XP, archetype auto-level
> or manual level-up); a new M10 Gear lands before the mage and cleric;
> M11 is Career and the overworld (travel, hiring, setting squads); the
> lines renumber to M12 (mage/cleric arrive there) and quick battles to
> M13. Revised again 2027-01-01: races become M10 and everything from gear on
> moves down one. `TODO.md` is the live roadmap; the M9-M11 sections below are the
> original 2026-12-30 reasoning, kept for history.

Status: **approved by Mitchell, 2026-12-30:** the order and what each milestone is for. No build is
approved: each milestone is still planned with Mitchell first.

Mitchell asked for the order to put foundations first, reduce repeated work, and settle early the
unknowns that could force a pivot. Mitchell chose this order over the two in section 6. Scopes, limits
and test thresholds below are Claude's proposals.

## 1. What decides the order

1. **A milestone that changes the rules comes before one that tunes or builds on them.**
2. **The question most likely to change the whole plan is asked as soon as its answer can be trusted.**
   That question is whether the loop around the battles is fun, which First command asks.
3. **An unknown gets a cheap test before the milestone that depends on it,** with what counts as failing
   written down before the test.

## 2. What exists today

Read or measured on `main` at `2c66a75`.

| Finding | Where | Consequence |
|---|---|---|
| An order goes to every soldier of one type on a side, and any soldier's command can carry one | `crates/sim/src/world.rs` (`orders`), `command.rs` | There is no "my commander told my group". Tactics, First command and the ford would each rebuild it |
| The three guard and movement rules were due before M4, are not in `TODO.md`, and are not built as designed. Only shields pay stamina to block, by different numbers | `2026-12-30-guard-and-movement-design.md`, `combat.rs` | They change every fight. An AI champion goes from worth about 12 recruits to about 8. Tuning before them is wasted |
| Class stats are Rust constants. Sweeping the arrow slow left shield v archer at 0% | `troops.rs`; M4's record, "Tuning tools" | The matchups cannot be tuned from data yet |
| Nerve and engagement exist, only in fights marked `line_fight`, with their numbers written in the code | `line.rs` | A base to build on, but not tunable |
| The archer's six skills are Rust | `skills.rs` | Against ADR-003. Each new one adds to a later rewrite |
| The ground is always flat | `scenario_file.rs` (`Terrain`) | Movement, arrows and AI have never met an obstacle |

**Speed at 500.** Apple M1 Max, `--release`, `batch --timing`, seed 1, three runs each, on battery with
ordinary apps open and nothing compiling. Simulation only; drawing was not measured.

| Scenario | Mean step | 99th percentile | Worst step |
|---|---|---|---|
| `crowd-500` | 0.67 to 0.68 ms | 3.2 ms | 3.5 to 4.2 ms |
| `mixed-500` | 3.3 to 3.4 ms | 5.2 to 5.9 ms | 13.5 to 19.7 ms |

The budget is 8.3 ms for 99% of steps, so speed does not block this order. About 2.4 ms is left for
groups, terrain and spells together, so each milestone that adds to a step measures it again. The worst
steps are unexplained.

## 3. Before M5

- **M4 closes.** Its open gate boxes are Mitchell's judgements, the remaining measurements and CI.
- **The architecture cleanup is done.** It landed on `main` on 2026-12-30 (Neablis/warband#49).
- **No new class skills in Rust until M9,** so the rewrite does not grow.

## 4. The milestones

### M5: Ground rules
**Proves:** the rules everyone fights by are settled, and the troops counter each other on top of them.

- **In:** the three guard and movement rules; class stats as data; nerve and engagement numbers as data;
  then one tuning pass with the win-rate matrix; the worst steps at 500 explained.
- **Out:** new AI beyond what those rules need, new skills.
- **Order inside:** data first, with every fight unchanged. Then the rules. Then tuning.
- **Gate should include:** counters inside a band Mitchell accepts, the duel and crowd still fun to
  Mitchell, and speed on the M1 Max.

### M6: The company
**Proves:** you can lead a group, or serve in one, and predict what it will do.

- **In:** groups with a leader; orders given to a group by someone above it; places in a line, with
  reserve as a real job; retreat as a process; a veteran who calls Surround and Screen.
- **Out:** the other six tactics, officers' careers, trust, terrain.
- **Before planning:** a design session on morale and retreat, which Mitchell asked to hold before First
  command. `2026-12-30-ai-iteration-strategy.md` is the starting point and is itself not yet approved.
- **Gate should include:** groups stop piling onto one enemy (KI-20261230-c), Mitchell predicts what a
  group does before seeing it, killing the caller visibly breaks the tactic, and the outcome depends on
  what the player does.
- **Limit:** a feature First command does not need moves out of M6.

### M7: First command
**Proves:** the loop is worth repeating, as a commander and as a soldier. As the game design, section 9.

- **Built to last:** a person who outlives one battle, and a battle's result as something the next battle
  reads. Later milestones use both.
- **Built to be thrown away if needed:** the muster and report screens.
- **Stop rule 2 stays here, unchanged:** nothing below starts until Mitchell has played it both ways and
  wants the next battle as a commander, and the next job as a soldier.

### M8: Terrain
**Proves:** position on real ground changes who wins. This is what remains of the ford once M6 has taken
squads, orders and nerve.

- **In:** ground that blocks, slows or gives height, for movement, arrows and the AI; the ford scenario.
- **Why before abilities:** spells also need to know what blocks them, so targeting is built once.

### M9: Abilities as data
**Proves:** a class can be made of shared pieces with no private code.

- **In, in this order:** the archer's six skills moved to data with their fights unchanged; reload without
  restarting; one relic; the cleric; the mage.
- **If the archer's skills do not fit the format,** it is changed before anything new is built on it.

### M10: The lines
**Proves:** 40 v 40 with all five basic troops always offers a useful decision, support roles included.

- **In:** the five-troop line, and role-swap checks (replace 10% of a side's points with a role).

### M11: Quick battles and the career table
**Proves:** a battle nobody watches can be settled in moments and still be fair, and neither career is
always richer, safer or faster.

- **In:** a quick result checked against many real fights; the career table from `docs/candidates.md`.
- **Why before One war:** a war full of unwatched battles rests on this. If quick results cannot be made
  honest, One war has to be designed differently.

### Later, order unchanged
Ultimates, then One war, The world, Legends. They get numbers when planned.

### What happens to today's roadmap rows

| Today | Becomes |
|---|---|
| The first group tactics | M6, with six tactics left for later |
| First command | M7 |
| Ability primitives | M9 |
| The ford | Split: squads, orders and nerve to M6, terrain to M8 |
| The lines | M10 |
| Balance tools | No milestone of its own. Batch comparison and the matrix exist; role swaps go to M10; saved replays are unscheduled |
| Ultimates, One war, The world, Legends | Same order, after M11 |

## 5. Cheap tests

None is a milestone. A failure changes the plan as the last column says.

| Test | When | It fails if | Then |
|---|---|---|---|
| Play `mixed-40` as one warrior | Before M5 is planned | You are waiting more than 40% of the time, or cause fewer than three things you notice | M6 is planned around the single soldier first |
| Give orders in the same sitting | Same | You cannot fight and order at once, even in lulls | M6 plans for orders in lulls, or fewer of them |
| First command on paper: three made-up reports, a tight budget, both careers | Before M6 is planned | You do not care about the choices or the next battle | The loop is redesigned before M6 and M7 |
| A throwaway map with one chokepoint | During M6 | Groups jam, or cannot hold their places | M6's places in a line are changed before First command is built on them |
| Quick results against real fights, for one matchup | During M10 | They differ by more than 5 points of win rate and no simple correction helps | M11 is redesigned before it starts |

The 40%, three and 5 come from `2026-12-29-fun-research-and-pressure-test.md` and
`2026-12-29-core-loop-review.md`.

## 6. Approaches considered

| Approach | For | Against |
|---|---|---|
| **Two foundations, then First command (chosen)** | First command is judged on rules and groups that will last | The biggest question waits two milestones; the paper test covers part of that wait |
| First command next | Answers the biggest question soonest | Judged with troops that pile up and orders that will be rebuilt, so "not fun" would not say why |
| Every foundation first, terrain and abilities too | Least rework | The most work done before knowing the loop is fun |

## 7. Risks

- **M6 grows too big.** The limit in its section is the guard. If its plan still does not fit one stack,
  the veteran and the two tactics become their own milestone, before First command.
- **The new rules make fights worse.** M5's gate asks again whether the duel and crowd are fun.
- **Tuning is redone anyway.** M6, M8 and M9 will move the numbers. M5's pass only has to make the counters
  sound, not final.

## 8. What this changed elsewhere

1. `TODO.md`: M5 to M11 as rows, the later list shortened, stop rule 2 under M7.
2. The game design, section 9: its build order and stop rule 2, which refer to steps by number.
3. The group tactics design, section 7, and the guard and movement design's "after M3 and before M4".
4. ADR-003's "Built after First command" stays true.
5. `docs/candidates.md`: mark what M6 and M11 absorb.
6. KI-20261230-d: add the M1 Max figures from section 2.

Each milestone gets its file when it is planned, not now.

## 9. Not placed

Health and stamina without bars, smarter shoving, saved replays, a minimum supported computer, and the
six other tactics. None blocks a milestone above.
