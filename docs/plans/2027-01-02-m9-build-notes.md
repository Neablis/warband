# M9 build notes (hand-off, 2027-01-02)

State that lives nowhere else. The plan is the contract; this is what happened while building it.

## Stack and heads

| Part | PR | Head | State |
|---|---|---|---|
| 0 plan | #83 | this branch | conflicts with main (main moved); merges last |
| 1 contracts | #85 | a059d7b | reviewed, majors fixed |
| 2 bow skills | #87 | d274439 | reviewed; 1-3% slower per step than part 1; vs main not measured |
| 3 attributes, reworked | #89 | 5896518 | reviewed twice; 5 balance tests red |
| 4 named squads | #86 | 8db37c3 | reviewed; not yet in the stack above part 1 |
| 5 leveling rules | #92 | 5583460 | reviewed before the part 3 merge; has part 3 |
| 7 sword skills | #91 | 1c7f9c0 | reviewed, AI pricing fixed; has part 3; fight table in the PR is stale |

Not built: 11 (aiming rules), 12 (aim drawing), 6, 8, 9, 10. Stack order: 1, 2, 3, 11, 4, 12, 5, 6, 7, 8, 9, 10.
#88 and #90 are other sessions' PRs: leave them.

## The five red tests (waiting on Mitchell)

`champion_beats_a_few` (16/400 v 5), `champion_is_worth_about_eight_recruits` (0/400 v 8),
`a_better_order_beats_holding_as_placed` (company-mixed 0/40 both ways),
`a_level_that_returns_under_its_points_is_named` (0.47, needs >0.5),
`recruits_heavy_does_not_rock_a_champion` (guard 278, recruit heavy 60).

Enemies that give the old win rate again: chain-1 8 of 14, chain-2 22/36, chain-3 76/97,
champion-v-ten 4/10, archers-hold 10/20, guards-archers 12/32, company-mixed 15/28,
naive-baseline 14/28, shield-archer 15/21, one-v-three 1/3. Restoring quick damage alone takes the
champion to 297/400 v 5: its quick no longer fells a recruit.

## Answered 2027-01-02 (new session)

Asked in the session, his picks: go on building M9 ("Yes, carry on": helper agents, draft PRs, stop when
part 6 can be played, nothing merged to main); maxed soldier "About eight recruits"; aim "9% per point,
aim only"; Brace "Standing still only". The three rules are decisions 21 to 23 in the milestone file.

Still open: whether the "each attribute is worth placing" gate box should drop INT and WIS until magic
(recommended). Needed at the gate, not before.

## What Mitchell said (2027-01-02), in his words

- "yes, commit and push part 3."
- "Add aiming to M9"; then "Approve both" to: the picture (docs/media/m9-aiming-mockup.png) is right,
  and part 2's recorded-fight-results test may be deleted (done).
- "the cap should be 99, not 999" (done).
- "Yes, the stat numbers are critical for the skills to work." (the rework, done in part 3)
- "Finish part 3" to: may a new builder make the listed test edits, finish and push part 3 (done).
- "I don't want to waste time coding guardrails against things we haven't built yet." (in AGENTS.md)

## Surprises

- Auto mode denied builders' bulk commands three times ("Destructive or Unwanted Actions"). Ask
  Mitchell, quote the answer in the new brief, never work around. Commit and push as separate
  commands; edit tests with the Edit tool, not a script.
- Builders close to follow-ups above 150k context: dispatch a new one.
- `mutants.mjs` cannot run while tests are red.
- `aura.rs` sits at the 600-line cap; stats.rs and world.rs near it. company.rs passes 600 when
  parts 2 and 4 meet: dispatch one agent to move lines out. Part 5 took no turn on bodies.rs.
- `attributes::placed` builds scenario soldiers; part 6 must make the first Soldiers from spawns,
  each with a name and race.
- Part 9 must restore its reloaded skill library after every tuning load (session.rs).
- After part 6: stop and give Mitchell the PR and the exact command to play it on a Mac.
- Perf against main is owed at the gate. Gate and current-milestone markers: do not tick or move.

## Minor findings, batched for one cleanup builder

<details><summary>pr-85-abca58f.md</summary>

### Review: PR #85, M9 part 1 (contracts and the two files)

**Reviewed:** branch claude/m9-part1-contracts, head abca58f, base origin/main. Draft PR #85.
Read: PR body; full diff (content/*.ron, library.rs, soldier.rs, fighter.rs, scenario*.rs, world.rs,
world/hash.rs, tuning/mod.rs, tests/library.rs, app sweeps); on origin/claude/optimistic-tesla-5sybau
the plan, milestone and ADR-005; and as context skills.rs, stats.rs, casualties.rs, combat/events.rs,
parts of combat.rs, bodies.rs, scenario_file.rs, session.rs. Nothing was built or run (read through
git refs, as asked).

**Verdict:** nothing changes a fight today; no blocker in behaviour. Two contract gaps should be
settled before part 2 starts, because the files they need are marked "1 only" in the plan.

#### Findings

##### 1. major - crates/sim/src/fighter.rs (`skills: Vec<Skill>`), scenario.rs `Spawn.skills`, library.rs:31 (`SkillId`)
Failure: part 2 deletes the `Skill` enum ("every match on a skill go"). `Fighter.skills` and
`Spawn.skills` are still `Vec<Skill>`, and the plan's "Shared files, in turn" lists `fighter.rs` and
`scenario.rs` as "1 only". Part 2 therefore cannot compile inside its permitted files. Also
`Spawn` derives Serialize/Deserialize (scenarios are written out, e.g. old_lineups' digest test and
`a_written_scenario_keeps_who_each_spawn_is`) and `SkillId` has neither, so `Spawn.skills:
Vec<SkillId>` does not compile either; library.rs is not part 2's file. (The builder reported "no
serde" but not this consequence, so I disagree that it is harmless.)
Fix: decide now what `Spawn.skills` holds (keys as `Vec<String>`, resolved to ids in World::new, is
what "files use the skill's key" suggests) and either make that change here with old `Skill` mapped
across, or amend the plan so part 2 takes a turn on fighter.rs, scenario.rs (and library.rs if serde
is needed).

##### 2. major - crates/sim/src/library.rs `Limit`/`LiveSheet`, fighter.rs
Failure: `Limit::InARow { times, quiet }` and `Once { lasts }` need per-fighter, per-skill memory
(Momentum's count and quiet timer; that Second Wind has happened and how long it has left;
Brace's `StillBehindGuard` step count). No contract holds it. `LiveSheet` has only the resulting
values, fighter.rs is "1 only" and world/hash.rs is "2, then 3", and part 8 owns neither effects.rs
nor world.rs. Part 7 can only invent a side table on `World`, hashed from `state_hash` in world.rs,
which is at 594 of 600 lines with parts 2, 4 and 7 all adding to it. If it keeps the memory anywhere
unhashed, two states where Second Wind is spent and unspent hash the same.
Fix: add an empty-by-default effect-memory field to `Fighter` in this part, hashed only when
non-empty (same pattern as `live`), or record in the plan where part 7 keeps it and who hashes it.

##### 3. major - crates/sim/src/soldier.rs:35 (`skills: Vec<SkillId>`), library.rs `SkillId`
Failure: a `SkillId` is a row position in one particular book, and `Soldier` carries no book. Part 9
reloads skills.ron while the roster is in memory. A designer deletes or inserts a row above
`PiercingShot`; the roster's ids now name different skills, with no error, and the next fight uses
them. The plan asks for "says so and carries on without it", which only happens if the removed row
was last.
Fix: either store keys on `Soldier`, or add (and document on `SkillId`) a remap from the old book to
the new by key, which part 9 must call before swapping books.

##### 4. minor - crates/sim/tests/library.rs `whatever_a_skill_changes_mid_fight_changes_the_state_hash`
Failure: every sheet is compared only with neutral. Neutral writes nothing and any non-neutral sheet
writes the whole `hash_live` block, so the hash differs even if the changed field is not hashed.
Edits that leave it green: delete `blow.within,` (or `blow.pin`, `blow.windup`) from the tuple in
world/hash.rs `hash_live`; no unused-variable warning either, since they are field reads. Then two
worlds differing only in Press's time left hash the same.
Fix: compare all sheets pairwise distinct, and add variants of one `next_blow` differing only in
guard, windup, pin and within (and two different non-neutral values of a share).

##### 5. minor - crates/sim/src/library.rs `check_effect` / `Library::from_ron`
Failure (a): the loader accepts shape/change pairs no engine in the plan can act on:
`While(..., Stat(..))` or `While(..., Bow(..))` (no sheet is re-derived mid-fight),
`Always(Gain(..))`, `Always(NextBlow(..))`. A designer writes one through live reload, it loads, and
nothing happens.
Failure (b): only build -> tree is checked, not tree -> build. A new tree in skills.ron with no build
in growth.ron loads; part 5's auto level can then choose a tree that has no share.
Fix: refuse, by the row's key, the pairs that have no meaning (parts 2, 7, 8 define which), and
require a build per tree that has a weapon gear (or state that part 5 handles none).

#### Builder's reported differences
No disagreement with the reports themselves, except finding 1 (SkillId and serde). Two consequences
worth passing on:
- Wide Swing: part 7 cannot add the StatField itself; stats.rs is "2, then 3". Sequence it now.
- Loading tuning gives the shipped library: after part 9, hot-reloading tuning.ron
  (session.rs `reload_tuning`, a part 6 file) silently reverts an edited skills.ron. Part 9 must put
  its library back after every tuning load.

#### Notes for the coordinator (not this diff)
- bodies.rs:108: the parting hit takes health with no event and no attacker, so part 5's
  casualties.rs cannot pay experience for it; bodies.rs is not part 5's.
- `take_back` ("only points from this visit"): `Soldier` keeps no per-visit record, as the plan
  listed it; part 5 needs a snapshot argument.

#### Clean
- Correctness of what runs today (names/squad/race expansion, name-count refusal).
- Invariants: sim wall, no rule outside sim, no name `if`; identity read by no rule found.
- Same seed: no hash-map iteration; SkillId hash matches the old enum (tested); LiveSheet
  hashed only when not neutral gives no practical collision between two sheets; identity left out of
  the hash on purpose; old_lineups digest still skips empty identity.
- Player's hands: nothing drawn or played changed.
- Speed: one `LiveSheet` comparison per fighter per hash; identity clone at spawn only.
- Rust: no new dependency; the one `#[expect]` has a reason and a test behind it.
- Tests: apart from finding 4, no test seen that would pass with its subject broken in shipped data.
- Conventions: comments explain why; shared-file edits match part 1's sweep.
- content values: growth, builds, title words, experience and mixing match the plan and skills.rs.

#### Earlier fixes
None: no earlier review given.

#### Not checked
- Tests, clippy, golden hashes: not run here; taken from the PR body.
- The mutants run was not repeated.

</details>

<details><summary>pr-86-ed54ab3.md</summary>

### Review: PR #86, M9 part 4 (squads have names and can be mixed)

#### Reviewed
- Branch claude/m9-part4-named-squads, base claude/m9-part1-contracts abca58f, head ed54ab3.
- Read: the whole diff; world/grouping.rs and tests/squads.rs in full; the parts of cards.rs, command.rs,
  placement.rs, world.rs, world/company.rs, world/placement.rs (split, merge), world/hash.rs (hash_company),
  ai/archer.rs, execution.rs, panel.rs, panel/layout.rs, scenario_file(/groups).rs it touches; PR body;
  plan and AGENTS.md invariants; rust.md, testing.md; /home/user/warband-wt-b/target/part4-cards.png.

#### Verdict
No blocker, no major. Three minor findings. Fine to take once answered.

#### Findings

##### 1. minor - crates/sim/src/ai/archer.rs:299 (also crates/sim/src/execution.rs:314): a second bow squad reads the first one's fire_anyway
These call world.fire_anyway(own.side, own.troop), which (world/company.rs:415) reads the FIRST squad of
that side with a standing member of that weapon, not the archer's own squad. Unchanged lines, but this part
makes several squads with bows normal from spawn (before, only a split could).
Scenario: groups "Ash Company" (bows) and "Grey" (bows, fire_anyway: true). Ash is first, so Grey's bows never
fire through friends: the file's flag is silently ignored. In the reverse order Ash's bows fire anyway though
nobody told them to, and the answer flips mid-battle when the first squad's last bow falls.
No shipped scenario names squads, so nothing shipped is affected today.
Minimal fix: read the flag of the shooter's own squad (squad_of(own.id), then that squad_extra) at both call
sites. Hashes of unnamed files do not move. world/company.rs is shared and near the cap: coordinator's order.
A red test: two named bow squads, only the second told, assert its bows' choice.

##### 2. minor - crates/sim/src/world/grouping.rs:110-118: groups of one named squad with different orders, the last one wins silently
Each spawn with Some(order) overwrites squads[at].order, executing and legacy. A squad now can be several
groups. Scenario: shields `order: Some(Hold)`, then swords of the same squad `order: Some(Advance)`: the shields
advance too; swap the two rows and the swords hold. Nothing says so. fire_anyway likewise spreads from one
group to the whole squad. Before this part a squad's groups shared a weapon; conflicting orders were possible
then, but a named mixed squad is now the ordinary way to meet it.
Minimal fix: refuse at load (scenario_file) two groups of one side and squad whose orders differ, or state the
rule in the `squad` field's comment and pin it with a test.

##### 3. minor - apps/sandbox/src/panel/cards.rs:423: no test notices if the card stops widening
a_card_widens_for_words_that_would_not_fit_it tests `widened` alone. Deleting the
`let width = widened(...)` line in card_widget leaves it (and every other test) green, apart from an unused
function lint on non-test builds, and long names run under the morale square again.
Minimal fix: none required (drawing is Mitchell's to see); accept, or say so in the PR.

#### Builder's known items
- company.rs at 600/600, edited by part 2 too: agree; a merge-order matter for the coordinator, not a fault here.
- One name on both sides not refused: agree it is not serious (cards show one side only), but it is a departure
  from the plan's sentence "Two sides never share a name".
- Old whole-type orders move a whole mixed squad: agree. Related display: apps/sandbox/src/panel.rs:304 reads
  sim.world.order(side, picked) from the first squad holding that weapon, so with two such squads the Controls
  tab can show the other squad's order while you are possessed. Not new code; same root as finding 1.
- Export line in view/src/overlay.rs: fine.

#### Attacks with no finding
- Grouping order and determinism: Vec walks in spawn order only, no hash map, no dice; unnamed files group as
  before (an unnamed spawn can only match a squad whose name is still empty); names are given after grouping.
- Names in the hash: hash_company lists its fields and name is not one; no rule reads it.
- view/sandbox holding a rule: kind_of / weapons_standing only choose selection and preset MoveTo commands,
  which the shared command path carries; order_applies stays in sim.
- Keys 1-3 on mixed squads: most standing weapon, tie to the earlier key, none standing gives none, as planned.
  By design a weapon that is the most in no squad has no key, and presets 7/8/9 place a whole squad by its
  majority weapon.

#### Clean
Correctness (apart from 1, 2), invariants, same seed same fight (no golden hash changed), player's hands,
speed (names cloned with the squad list; a handful of squads, no per-soldier cost), Rust (one #[expect] on a
compiled-in file, reason holds; no new dependency), tests that assert nothing (apart from 3), conventions and
file ownership (company.rs/world.rs edits follow the shared-file table).

#### Earlier fixes
None: no earlier review given.

#### Not checked
- Tests and clippy not run: no worktree is built at ed54ab3 (warband-wt-b is at the base abca58f) and other
  agents are working in them. The PR's claimed results and red-first list were not reproduced.
- The picture exists and shows four cards, two mixed, without overlap at 1280x720. The small-window layout
  (72 px card) was judged from the numbers only.

</details>

<details><summary>pr-87-e4423a0.md</summary>

### Review: PR #87, M9 part 2, "The bow's skills come from the file"

#### Reviewed
- Branch claude/m9-part2-bow-skills, base claude/m9-part1-contracts at abca58f, head e4423a0. Commits 81a05e5 (pins), 74aafea (change), e4423a0 (move).
- Read: PR description (red-first and mutant lists), plan (map, contracts, Part 2, shared files), the diff of skills, library, ai/archer, arrows, flight, aura, aura_tests, bodies, company, company/ablations, fighter, scenario, scenario_file, groups, stats, stats_examine, world, world/field, tuning.ron, notice.rs, tests library/company/stats/troops, tests/skills_data.rs in full; library.rs, skills.ron, world/hash.rs (the skills part).
- Ran in /home/user/warband-wt-a at e4423a0: `cargo test -p sim --profile sim-test --test skills_data --test library`: 9 and 29 passed. Worktree stayed clean.

#### Verdict
No blocker, no major. The change reproduces the old numbers, order of application and mixing rules; the four pinned scenarios still match. Four minor findings.

#### Findings

1. minor: `crates/sim/src/world/field.rs:36-40`: the world-level "asleep with other gear" wiring for auras is untested.
   Scenario: change `gear: f.troop` to `gear: TroopKind::Archer` and a sword or shield fighter who knows Steady Hands emits its aura in a fight. No test fails (by reading, not run): `aura_tests` calls `troop_source` directly with its own `Known`; the World test in `skills_data.rs` uses PiercingShot, which has no aura recipe; the only shipped scenario with skills is all archers.
   Fix: in `a_skill_for_other_gear_changes_nothing_on_the_sheet` (or beside it) give a non-archer SteadyHands and assert the world has no `AuraSourceKind::Skill` source for it (or its field equals the unskilled one), with the archer as the positive case.

2. minor: `crates/sim/src/bodies.rs:79-82`: "guard_walk only while guarding" has no test of the "only".
   Scenario: put the arm back to `Stance::Guarding | Stance::WindUp { .. }` with `* f.live.guard_walk`; every test stays green (the only test walks behind a raised guard, and the share is 1.0 in all real fights today). When part 8 lands Wall Step, a wind-up would move 50% faster unnoticed.
   Fix: a second assertion that a fighter in WindUp with guard_walk 1.5 moves as far as with 1.0.

3. minor: `crates/sim/src/aura.rs:374-378` with `crates/sim/src/skills.rs:21-25`, called from `world/field.rs` every step (`world.rs:433`): which aura recipe a fighter's skills give is worked out again per step, by string compare of skill key and then of tree key.
   It cannot change during a fight (skills and gear are fixed), and the plan asks for such things once at spawn. Cost: nothing for unskilled fighters; at 500 fighters with 3 skills each and one recipe, up to 1500 key compares plus up to 500 tree lookups a step. Small today; it grows with each skill recipe row.
   Fix: resolve the awake recipe ids once at spawn (beside `stats.archer`) and have `troop_source` compare ids. aura.rs is at its size cap, so keep the resolving in skills.rs. Answering "too cheap to matter" is reasonable.

4. minor: plan, Part 2 "Evidence": `long-battle-500` step time before and after is not recorded (PR says timing was not to be run).
   Scenario: the part merges with its stated acceptance unmet. By reading, cost should drop (bodies and arrows no longer rebuild a profile, which allocated a Vec, per archer per step; `DerivedStats` grows by one `ArcherProfile`), but that is not a measurement.
   Fix: run it alone when nothing else compiles, or say in the PR who runs it.

#### Integration notes (not findings against this diff)
- The local part 1 branch in /home/user/warband-wt-b has an unpushed commit 83af221 (origin is still abca58f). `git merge-tree 83af221 e4423a0` conflicts in `crates/sim/tests/library.rs`. It also makes `Soldier.skills` keys (`Vec<String>`); part 2 needs no source change for that as far as reading shows (not compiled).
- `apps/sandbox/src/panel/notice.rs` is listed as part 4's file and is edited here (one line, needed to compile). It merges cleanly with origin/claude/m9-part4-named-squads.
- `skills::profile` still filters by level against tier (as before). Part 3 removes level from `derive`; its builder needs to know this reader of level exists.

#### Clean
- Correctness: effects apply in the fighter's skill order as the old match did; points, focus bonus, mixed damage and refire match; the AI hold arithmetic matches (u32, cannot overflow or divide by zero).
- Invariants: no Bevy or clock in sim; no rule in sandbox; no skill or class named in an `if`.
- Same seed, same fight: no hash-map iteration, no new dice draws, trees counted in a Vec in list order; golden.rs untouched; `BEFORE` values unchanged between 81a05e5 and head (only `end_of` error handling changed), and 81a05e5 adds only the test on top of abca58f, so the pins were taken against the old code.
- Player's hands: no input or warning path changed.
- Speed: apart from finding 3, per-step work went down.
- LiveSheet reads: arrow_taken scales health only; guard_walk only in Guarding; both tests would fail with the factor dropped.
- Rust: no new `#[allow]` or dependency.
- Tests in skills_data.rs: draw number, hold plus and times, other gear (sheet and arrows), key round trip, level refusals each fail if their subject broke (apart from findings 1 and 2).
- Conventions: comments explain why.
- Move only (e4423a0): `Ablations` is identical apart from the new module header and imports.

#### Earlier fixes
None given.

#### Not checked
- Clippy, full sim test run, sandbox tests, fmt and lint: taken from the PR.
- The red-first failures and the mutant run: not re-run; tests were judged by reading.
- Step-time measurement, and nothing on screen.

</details>

<details><summary>pr-89-5896518.md</summary>

### Review 2: PR #89, M9 part 3 "A level is only attributes" (rework)

#### Reviewed
- claude/m9-part3-attributes, head 5896518, base claude/m9-part2-bow-skills (d274439). Draft PR #89.
- Read: PR body and Red first table; plan map, Part 3, Part 5, shared-files table; the sim/content/view
  source diff; tests/attributes.rs and stats.rs in full; the test and docs diffs for ai, battle, combat,
  fight, fun, golden, library, skills_data, stats, trace, troops, world; fun_gate*.rs, old_lineups.rs,
  bars.rs, groups.rs check; the earlier review pr-89-c2d86b6.md.
- Ran on a `git archive` copy in the session scratchpad (no worktree or tracked file touched):
  champion-v-five variants, a FEARED mutation, `cargo test -p batch` (39 passed).

#### Verdict
No blocker, no major. Six minor. The failing champion test is weaker champions, not a bug.

#### The failing tests
champion_against(5), 400 fights, shipped defaults, champion's sheet scaled with StatModifier
(which leaves `worth`, so fear, unchanged):

| Champion | Wins |
|---|---|
| as written (278 health/guard, quick 69.5, heavy 139) | 16 |
| old pools (400) | 80 |
| old damage (quick 100, heavy 200) | 330 |
| quick damage 100 only | 297 |
| old pools and old damage | 388 |

Restoring the old level 9 numbers restores the old result (measured 396 to 399 before). The collapse is
mostly that a quick no longer fells a recruit (69.5 against 100 health). No hidden bug in the champion
path. combat's stagger failure is arithmetic: a recruit's heavy 60 >= 20% of 278.
champion_against picks up the written scores from champion-v-ten.ron, so balance.rs tests the champion.

#### Test edits against what was approved
No assertion was loosened beyond the listed classes. battle.rs levels 5->26 (points 4.00) and 3->11
(points 1.96, the comment's "two") are as approved. Two edits are outside the list given to this review,
for the coordinator to confirm: skills_data.rs deletes the pinned-fights test (the PR body says the user
approved it) and gives its spawns `Abilities::START` so exact draw numbers still hold (not a weakening).
One side effect of the champion scores is finding 1.

#### Findings

##### 1. minor: crates/sim/tests/ai.rs:901 and :924 (and tests/attributes.rs fear test)
The 4x fear threshold is no longer pinned from above. The old level 5 case was worth exactly 4 recruits;
now `level >= 5` gets CHAMPION, so the loop over [5, 9] runs the same 7.73 fight twice, and attributes.rs
only has 7.73 (feared) and 2.76 (not). Run: with `FEARED = 7.0`, tests ai (58), attributes (16),
troops (23), world (38), golden (4) all pass, and combat fails only its already-pending test.
Fix: add a case just over 4 (for example scores worth about 4.1 feared, about 3.9 not) and drop the
duplicated level 5 pass or give it those scores.

##### 2. minor: crates/sim/tests/attributes.rs:389 (earlier finding 5, not fixed)
The hash rule compares scores with `placed(troop, level)`, but the test uses level 1, where that equals
`Abilities::START`. Comparing with START in world/hash.rs leaves this test green; only the golden hashes,
which get re-recorded, would notice.
Fix: at level 9, assert scores equal to `placed(Warrior, 9)` hash the same as none given.

##### 3. minor: crates/sim/tests/golden.rs:113-117 (earlier finding 2, not fixed)
The reasons for company-mixed and company-archers-hold omit that the placed level 5s now have CHA 14,
so 12% more nerve (class base CHA 12 was neutral before), which matters in a line fight. Their aura
source also changes from Level to Charisma. Someone explaining a later move from the comment would miss a
cause. By reading; the first review measured the nerve effect on the earlier head.
Fix: add "and their Charisma 14 raises their nerve" (also the PR table).

##### 4. minor: crates/sim/src/stats_examine.rs:181 (and doc at :72)
Scores now run to 99 but the bar is still out of 30, clamped. Opening the examine panel
(apps/sandbox/src/panel/examine.rs:69) on a placed level 20 (STR 43) and on the STR 99 champion shows
the same full bar; anything from 30 to 99 is indistinguishable.
Fix: divide by `Abilities::TOP`, or keep 30 deliberately and say why (the number is printed beside it).

##### 5. minor: crates/sim/src/attributes.rs:29 (user rule: no guards for things not built)
`top` clamps placed scores to 99. Files stop at level 20 (groups.rs TOP_LEVEL), where placed gives 43,
and the sandbox generator stops at 9; only a level above 44 reaches the clamp, which nothing builds. The
`(255, 20, 99, 99)` row at tests/attributes.rs:137 tests only that.
Fix: drop the clamp and the row, or answer that the plan's "scores are 1 to 99" wants it.

##### 6. minor: docs/specs/2026-12-29-skills-catalogue.md:14-15, :39, :50
Still says health, guard and damage are multiplied by stat_mult(level), which this part removes.
Fix: one line pointing at ADR-005 and the new worth rule (or mark the table as superseded).

#### Clean
Correctness (formulas and the placed table checked against the plan); Invariants (no engine or clock in
sim, no rule in view, no name `if`); Same seed, same fight (no new iteration or draws; goldens have rule
changes behind them); Player's hands; Speed (`worth` computed once with the sheet); Rust (no new `#[allow]`
beyond a test `expect`, no dependency); shared files and ownership.

#### Earlier fixes (pr-89-c2d86b6.md)
1. except[].level skill check: holds (groups.rs, with a test).
2. golden comment names the nerve cause: does not hold (finding 3).
3. aura comments and dead level row: holds; comments corrected, row kept and said why. The sandbox
   `aura.level.*` sliders still move nothing in a fight.
4. bars: holds (straight CON; CON <= 99 cannot reach the sheet cap; test added).
5. level 9 hash case: does not hold (finding 2).
6. old logs: answered in the PR body.

#### Not checked
Sandbox tests and build (Bevy; not run by the builder either, CI's to find). View tests and clippy
(builder's result). The whole sim suite (builder's 618 passed, 5 failed). The 200-fight before/after table.
company_lessons and battle's champion-share failure were not experimented on. Bars on screen.
scripts/mutants.mjs not run by anyone (needs sim green).

</details>

<details><summary>pr-89-c2d86b6.md</summary>

### Review: PR #89, M9 part 3 "A level is only attributes"

#### Reviewed
- Branch claude/m9-part3-attributes, head c2d86b6, base claude/m9-part2-bow-skills (d274439). Draft PR #89.
- Read: the whole diff; stats.rs, power.rs, attributes.rs, aura.rs, skills.rs in full; the relevant parts of
  aura_tests.rs, world/hash.rs, bars.rs, groups.rs, golden.rs, skills_data.rs, stats_examine.rs, line.rs,
  fun_gate*.rs, sandbox log tests; plan Part 3 and ADR-005 (origin/claude/optimistic-tesla-5sybau); PR body.
- Experiments ran on `git archive` copies in the session scratchpad. No worktree or tracked file touched.

#### Verdict
No blocker, no major. Six minor findings. Neither of the two failing tests hides a bug. The golden moves are
caused by rules this part changes. Red-first evidence holds.

#### The checks asked for

##### The two failing tests: explained by the intended changes
In a scratch copy of the head I put the old behaviour back for placed soldiers: bows get no speed from grown
DEX; bow melee grows with level; aura potency for CHA 14 is 0.2 and for CHA 17 is 0.6; CHA does not move
nerve or command radius.
- company_lessons passed, and company-mixed gave exactly its old golden (1410, c92a9aa45edb700e).
- skills_data pinned fights passed (all seeds).
So nothing outside these intended changes moves either test.

##### Red-first: sound
The new tests/attributes.rs run against d274439 (only `derive` call given its old level argument) fails 9 of 11,
with the values in the PR table (31 vs 50, 124 vs 100, 25 vs 50, (14,12) vs (30,28), 12 vs 14, "1 to 30",
2.0 vs 1.0). The 2 that pass there (`own_scores_or_gear_alone_change_the_state_hash`,
`the_tuned_guard_pool_wis_and_dex_still_reach_the_sheet`) are characterisation tests and are not in the table.
Mutation `u8::MAX` -> 1 in derive is caught by 5 tests in skills_data.

##### Golden hashes
- one-v-three: confirmed. Forcing CHA 14 potency back to 0.2 restores the old hash 1dd03820561f2c70.
- crowd-500: confirmed. Making CHA not move nerve/radius restores the old 118 steps, 53d36f78b062bc44.
- company-mixed / company-archers-hold: rule-driven, but the written reason is incomplete (finding 2).

##### derive passing u8::MAX
Same result as before for every skill that passes file validation, except through the gap in finding 1.

#### Findings

##### 1. minor: crates/sim/src/stats.rs:437 (with scenario_file/groups.rs:302)
`check()` runs `skills::validate` only over `group.levels`, not over `except[].level`. Before, `profile` hid a
skill the fighter's level had not reached; now it is passed u8::MAX.
Scenario (run on both trees): `class: Archer, levels: [7], skills: ["Patience"], except: [(slot: 0, level: 1,
skill: (0.5, 0.5))]` loads. The level 1 fighter had full_damage_mult 1.0 on d274439 and has 1.9 on c2d86b6.
No shipped file does this.
Fix: validate skills against each `except` level too (or against the lowest level in the group). `profile`'s
`level` argument now has only this one caller passing a sentinel, so its filter and the doc line "every awake
skill the level has reached" (skills.rs) are dead: drop the argument, or say why it stays. Test callers in
library.rs and troops.rs pass 7.

##### 2. minor: crates/sim/tests/golden.rs, comments above company-mixed and company-archers-hold (also PR body)
The reasons list bow DEX, bow melee and Charisma auras. They omit that level 5 sword and shield soldiers now
have CHA 14, so 6% more nerve, and these are line fights where nerve decides routs. With only CHA's effect on
nerve removed, company-mixed still takes 1993 steps but ends in a different hash (de88e2bab0a8335a, not
b9c8d2d7227dee9a). Anyone explaining a later move from these comments would miss a cause.
Fix: add "and their Charisma 14 raises their nerve".

##### 3. minor: crates/sim/src/aura.rs:2-4, crates/sim/src/company.rs:417-419, aura.level tuning row
Nothing emits `AuraSourceKind::Level` any more, but `AuraTuning.level` stays in tuning.ron, in the sandbox
sliders (tuning/fields.rs:306-313) and in validation. Moving the `aura.level.*` sliders to change veterans'
auras does nothing (they now use `aura.charisma`). The module doc still says "charisma scaled by level, level
past a threshold (the veteran recipe)", and company.rs says "Charisma scaled by level". aura_tests' `veteran`
helper and fun_gate_swap's source-swap also exercise the dead row.
Fix: correct the three comments; retire the recipe and variant, or record that it is kept and why (fun_gate,
fun_gate_swap, view tests and tests/company.rs name it, so retiring it may be coordinator work).

##### 4. minor: crates/view/src/bars.rs:130
(a) No test covers `sturdiness`: the bars tests use a level 1 duel and never read a health or guard width, so
`fn sturdiness(..) -> f32 { 1.0 }` leaves them green. There is no red-first evidence for this change, and the PR
says the bars were not looked at.
(b) `derive` caps max_health at 100000, the bar does not: with `con: 999` in a scenario (now legal) the
denominator is about 100 * 1.3e19, so a soldier at full health shows a 1 px bar. Same once CON is more than
about 40 over the class base.
Fix: cap the bar's pool the same way as the sheet (or base the bar on `f.stats` scaled back by the class row),
and add one test that reads the width for a high-CON fighter at full health.

##### 5. minor: crates/sim/tests/attributes.rs, own_scores_or_gear_alone_change_the_state_hash
The new hash rule is "leave scores out when they equal `placed(troop, level)`". The test uses level 1, where
`placed == class_base`, so reverting world/hash.rs to `class_base(*troop)` leaves it green. Only the golden
hashes catch it (all three golden tests fail), and those get re-recorded.
Fix: add a level 9 case: scores given equal to `placed` hash as none given.

##### 6. minor: crates/sim/src/aura.rs AuraTuning (`deny_unknown_fields`), four fields removed
A fight log recorded before this part carries `tuning` with `cha_level_floor`, `cha_level_full`,
`level_threshold`, `level_full`. `replay`/reading it now fails to parse with an unknown-field error, so an old
playtest log cannot be read at all (it would also replay differently, since rules changed). Found by reading,
not run. Fix: accept and ignore the four fields, or say in the PR that older logs no longer open.

#### Note, not a finding
Placed swords and shields now grow STR, and STR still adds splash share and radius (+0.32 at level 9). With the
shipped tuning this changes nothing (share 1.0, radius 99, clamped). If splash share is lowered in the sliders,
veterans splash more than before. Worth a row in part 10. The PR's "only Charisma can move a sword or shield
fight" holds for shipped numbers.

#### Clean
Correctness (apart from 1 and 4b); Invariants (no engine or clock in sim, no rule in view, no name `if`);
Same seed, same fight (maths::powf, no new iteration or draws, goldens justified); Player's hands; Speed
(nothing new per soldier per step in sim; `placed` runs per fighter per hash call, trivial); Rust (no new
`#[allow]` beyond a test `expect`, no dependency); Conventions (apart from 3); shared-file and ownership order.

#### Earlier fixes
None given.

#### Not checked
Sandbox tests (the PR says not run; not run here either); view tests and clippy (took the builder's result);
the rest of the sim suite (builder's 620/2); the plan's 200-fight before/after (measurement subagent); mutants
script; the bars on screen.

</details>

<details><summary>pr-91-3b25397.md</summary>

### Review: PR #91, M9 part 7 "How skills act in a fight, and the sword's six" (extra fresh pass)

#### Reviewed
- Branch claude/m9-part7-sword-skills, head 3b25397, base claude/m9-part3-attributes (c2d86b6). Draft.
- Read in the diff: everything. In full: effects.rs, library.rs, combat/pins.rs, combat/start.rs, breath/lane.rs,
  tests/sword_skills.rs, skills.ron. In part: combat.rs, world.rs, world/field.rs, world/hash.rs, stats.rs, skills.rs,
  breath.rs, bodies.rs (dash strike), arrows/flight.rs, ai.rs, ai/wall.rs, ai/shield.rs, view figure.rs,
  figure/spear.rs, draw/mod.rs. Plan parts 7 to 9, its map and contracts (origin/claude/optimistic-tesla-5sybau);
  AGENTS.md; guidelines/rust.md; the PR body.
- Probes ran in a `git archive` copy in the session scratchpad. No worktree or tracked file was touched.
  On that copy `sword_skills` (19) and `golden` (4) pass.

#### Verdict
No blocker. The six sword skills do what their rows say, once, in a fixed order. Two majors: both are about the shield
skills in part 8, which this engine cannot carry as it stands. No skill in this PR reaches them, so nothing is wrong in
a fight today. Five minors.

#### Findings

##### 1. major (blocks part 8, harmless today): crates/sim/src/effects.rs:98-134, `refresh`
It cannot give an effect to someone else, which Cover and Bulwark (`While(FriendBehind, FriendsBehind, ..)`) need.
- Fighters with no skills are skipped (line 101), so their live sheet is never reset. Probe: a fighter with no skills
  and `arrow_taken` set to 0.5 still has 0.5 after `refresh`; one with a skill goes back to 1.0. So a recruit covered
  once keeps the half damage after the shield leaves, and a second step of `*=` makes it a quarter.
- Each fighter's sheet is assigned whole (`f.live = live`, line 132) in the same pass that reads conditions. A shield
  writing to a friend with a higher id is overwritten when the loop gets there; to a lower id it is kept. The result
  depends on id, which the plan's red-first test for part 8 forbids.
- `apply` multiplies (lines 289-292). Two shields covering one person would give a quarter, and the plan says the best
  one counts. Whether a share given by a friend multiplies with the person's own skill is not written down.
- `holds` gets one fighter, and `refresh` no neighbours, so the two friend conditions have nowhere to get an answer.
Part 8's map row does not own effects.rs and says it "adds none" to the contract, so its builder is stuck or goes
outside the map.
Fix: split `refresh` into passes: count down and reset every sheet that is not neutral (keeping `next_blow`), with or
without skills; work out conditions from unchanged state; then write own effects, then friends' effects taking the
best. Either do the reset and the split here, or have the coordinator give part 8 effects.rs and the signature change.
This is not a guard for something unbuilt; it can equally be done in part 8, as long as the map says so first.

##### 2. major (blocks part 8, harmless today): three live numbers are read on only one of the paths that need them
Part 7 wires `guard_to_stamina`, `no_shove` and the longer pin into ordinary swings. Other paths do the same things:
- arrows/flight.rs:209-215: an arrow stopped by a guard drains guard and breaks it at 0, whatever `guard_to_stamina`
  says. Last Stand ("guard cannot break") breaks under arrows.
- bodies.rs:417-423, `dash_strike`: the same, for a sword's dash.
- breath/lane.rs:40-54, `lane_shove`: ignores `no_shove` and pins for `tuning.pin_steps`. Probe: a target with
  `no_shove` is pinned for 60 steps; a shover with a 90-step pin waiting pins for 60 and the 90 is still waiting. So
  Brace does not stop a lane shove and Counter-shove does nothing with one. Computer shields use lane shoves in line.
Fix: read the fields on all paths, best through one shared helper for "a guard takes this much" and one for "may this
person be pinned, and for how long". If left to part 8, its map row needs flight.rs, bodies.rs and lane.rs.

##### 3. minor: crates/sim/src/ai.rs:904-918, with Wide Swing the computer starts heavies it cannot pay for
The AI checks `own.stamina >= tuning.heavy.stamina` (25). With Wide Swing a heavy costs 50 in all
(start.rs:154-158). Probe, holding the attack: at 50 stamina a heavy comes out; at 40, 30 and 25 only a quick does.
So between 25 and 50 stamina the AI commits to a heavy from heavy range (1.8 m) and throws a quick (1.6 m), which can
fall short; a planned feint becomes a real quick. stats_examine.rs:240 also counts heavies per stamina bar at 25 each,
twice too many.
Fix: multiply by `own.stats.heavy_stamina_mult` in both places. (ai/wall.rs:70 has the same line, but only shields get
there, and no shield skill changes the cost.)

##### 4. minor: a Follow Through heavy gives much less warning than its speed explains
Probe: normally the heavy lands at step 42; with Follow Through it turns heavy at step 7 and lands at step 21.
- ai.rs:722-733 `heavy_lands_in` uses `tuning.heavy.windup`, so it expects step 42. The AI dodges when under 8 steps are
  left (`dodge_safe_steps`), so it never dodges such a heavy. `busy_for` (ai.rs:702) is wrong the same way.
- The heavy pose and the flashing tip start after `tuning.quick.windup` = 14 steps (view draw/mod.rs:221,
  figure.rs:543, figure/spear.rs:86). That leaves about 6 steps (0.1 s) of tell instead of about 27 (0.45 s). Only the
  sound event comes at step 7.
Kept minor because the first blow after a broken guard usually lands on the person whose guard broke (60 steps), who
could not dodge anyway. Anyone else attacked within the 3 seconds is affected. The view and AI already ignored DEX's
effect on wind-up before this PR; this makes the gap much larger.
Fix: expose the fighter's real wind-up steps from `sim` (`windup_steps` already has them) and use it in those places.
It must be worked out from the seen state for the AI, so that it does not read ahead of its reaction delay.

##### 5. minor: crates/sim/src/bodies.rs:384-390, a dash strike does not count as Press's next blow
A dash strike that is blocked sends `Blocked` with kind Quick, so it sets Press off. But the strike itself does not
read or use up the waiting blow. When a quick is blocked and the next attack is a dash, that dash does plain guard
damage and the 50% stays for a later swing. The skill text says "the next one".
Fix: have the dash take the waiting blow as `begin_swing` does, or say in the row that it means a swing. Add a test.

##### 6. minor: effects.rs:98-117 and 205-213, fighters with nothing to do are visited every step
The plan says `refresh` runs for those with a `While` and `react` for those with a `When`, and "a fighter with no such
skill is never visited". Here anyone with any skill is walked twice a step, and each skill looks its tree up by
comparing strings (`usable`, `SkillBook::tree`).
Measured: best of 3000 runs of `refresh` + `react` with no events, 500 fighters, release build, 4-core cloud machine
WITH OTHER BUILDS RUNNING, so a rough figure only: no skills 0.8 us a step; three sword skills 16 us; three bow skills
33 us, all of it wasted because bow skills are all `Always`. It grows in line with numbers, so about 130 us at 2000
archers, under 1% of a 16.7 ms step. Nothing allocates per step, and there is no search over other soldiers.
Fix: work out once, at spawn, whether a fighter has any effect that acts in a fight (or a list of them), and skip the
rest.

##### 7. minor (a question for part 8): effects.rs:181-183, "still behind guard" is true while walking
`guard_age` counts steps with the guard up, moving or not. Probe: a shield that walked 2.3 m behind its guard counts as
still for 60 steps. If Brace means standing still, it will hold for a shield on the march. A brace pulse also sets
`guard_age` to 0 (breath.rs, `BracePulse`), so using it would switch Brace off for a second.
Fix: settle which is meant before part 8; then either rename the condition or also require no movement.

#### Asked for in particular
- Determinism: events are handled in the order they were added, then health by fighter id; a skill list is a `Vec`.
  No hash map, no dice, no clock. All of `Memory` is hashed (floats by bits), and so is the live sheet, each only when
  not neutral, so old hashes stand.
- Twice or not at all: one swing that fells several people pays for each, capped at three in a row. When two people
  break a guard together only the largest blow gets `GuardBroke`; the other gets `Blocked`, so each attacker fires one
  trigger. Dash and verb events come before `refresh` but are in the slice `react` reads. Nothing after `react` in the
  step adds a trigger's event. Falling in the same step as felling someone gives nothing. Second Wind acts on exactly
  600 steps and cannot restart.
- Timers across wind-ups: the wait stops only while the blow it is for is winding up, so it cannot run out mid-swing
  and change the length. A feint or a stagger keeps the blow waiting and the clock goes on. Each swing, shoves
  included, clears what the last one took.
- Possessed or AI: nothing in the engine reads `possessed`.

#### Clean
Invariants; same seed, same fight; Rust (no new `#[allow]`, no dependency; the test file's `#[expect]` has its reason);
tests that assert nothing (each skill test names its effect and its limit, and the PR's red-first list fits the code);
conventions. No guards for unbuilt things worth removing.

#### Earlier fixes
None to check: no earlier review of this PR was in the folder.

#### Not checked
- The PR's 200-fight table and the mutation run were not repeated. Clippy was not run; the PR reports it clean.
- The two failures known on the base were not run.
- No timing on a quiet machine; whole-step cost at 500 with and without skills was not measured.
- Findings 1, 3, 4, 6 and 7 and the lane shove in 2 were checked by probe or by reading plus probe; the arrow and dash
  parts of 2, and 5, by reading only. Nothing was looked at on screen.

</details>

<details><summary>pr-92-8ef9caf.md</summary>

### Review: PR #92, M9 part 5 (experience, levels, auto level, titles)

#### Reviewed
- Branch claude/m9-part5-leveling-rules, head 8ef9caf, base claude/m9-part3-attributes (fa464fb).
- Read: casualties.rs, leveling.rs, titles.rs, lib.rs diff, tests/leveling.rs, tests/titles.rs, soldier.rs, library.rs,
  skills.rs, attributes.rs, power.rs, world.rs, relevant parts of bodies.rs, line.rs, combat.rs, arrows/flight.rs,
  scenario_file(.rs, groups.rs), growth.ron, plan (all), PR body.

#### Verdict
No blocker or major. 5 minor. Fix 1-3 together if casualties.rs is reopened for the part 3 rework.

#### Is the inferred parting hit sound and deterministic?
Deterministic: yes. Fighters are scanned in id order, nearest uses total_cmp then id, the ledger is read by no rule and
is not hashed, and earned sums follow event order.
Detection: sound today. opportunity_left is written only by bodies.rs:105-107 (sets it) and line.rs:497 (counts down);
note() sees cooldown-1 (or cooldown if it killed), above the previous mark of 0. All three other damage paths
(combat.rs, arrows/flight.rs, dash_strike in bodies.rs) emit Hurt, so the unexplained health is the parting hit.
Not exact: findings 1 and 2. The plan's "Shared files, in turn" gives part 5 a turn on bodies.rs ("2, then 5, then 8"),
so the builder did not have to infer: move_fighters could record (who, health taken) in the step buffers, as it does
`knocked`, and the ledger pay that before the blows. That removes findings 2 and the cooldown case, and lets the payee
be chosen from positions at the moment of the hit.

#### Findings

##### 1. minor - crates/sim/src/casualties.rs:223-233, 274-284
Payee can be someone across the field. A soldier takes a parting hit from the enemy he is engaged with; in the same step
his friends kill that enemy. note() runs after the blows, nearest_enemy skips Down fighters, so the next standing enemy,
at any distance (a far archer, a routed man), is paid the 4 health. Fix: choose the payee when the hit happens (record it
in bodies.rs), or include fighters who fell in this step.

##### 2. minor - crates/sim/src/casualties.rs:210-233 (blows paid before the parting hit)
The parting hit happens first (movement), the blows later, but pay() runs the blows first against the health from before
both. Victim at 10, parting hit leaves 6, a heavy for 50 kills: the striker is paid for 10, the parting payee for nothing.
Total is right, split is not. Fix: pay the parting hit first (needs the record from bodies.rs).
Same root, already declared in the PR: opportunity_cooldown of 0 or 1 (tuning/fields.rs:263 allows it) leaves every
parting hit unpaid.

##### 3. minor - crates/sim/tests/leveling.rs:141 (a_parting_hit_pays_the_enemy_it_was_given_ground_to)
Only one enemy, so who is paid is not tested. Changing min_by to max_by in nearest_enemy (casualties.rs:278), reversing
the id tie-break, or dropping the Down/escaped filters leaves every test green. Fix: add a second, farther enemy and assert
it earns nothing.

##### 4. minor - crates/sim/src/leveling.rs:125 (`amount.min(roster.pool)`)
No test gives more than the pool holds (raise() gives exactly the pool; level_twelve takes 0). Replacing it with `amount`
stays green, and then give(who, 100) on a pool of 50 panics on `roster.pool -= taken` in a debug build and wraps in release.
Fix: one case giving more than the pool, asserting only the pool's amount moves.

##### 5. minor - crates/sim/src/leveling.rs:89-103 (by_soldier) and 356-368 (muster)
Matching is by name only, across both sides, and nothing refuses a repeated name (groups.rs check() only counts them).
If a scenario gives an enemy (listed first) the name of one of yours, muster puts your soldier's level, scores and kit
on the enemy and leaves your man as written, and by_soldier pays you what the enemy did to your side. Two roster soldiers
with one name are both paid the first one's earnings, and the second overwrites the first's spawn.
Fix (either): refuse a repeated non-empty name when a scenario file is loaded (shared file, coordinator's turn), or part 6
keeps leveling.ron's names unique and tests that. Not a reason to add a new identity type.

Notes, not findings: leveling.rs PICK_LEVELS repeats library.rs TIERS (line 16). A race key that is empty or misspelt gets
no points on levelling (level_up); nothing validates race keys, which part 6 should keep in mind when it builds the roster.

#### What the part 3 rework breaks or changes here (not defects)
- casualties.rs:261: power::points(victim.level) becomes victim.stats.worth; drop `use crate::power`; update the doc on
  World::earned (line ~325).
- leveling.rs:16-17: TOP_SCORE is 99 already (the plan's "999 goes" is out of date), but must be read from where Abilities
  keeps it; today Abilities::validate uses a literal 1..=99 (stats.rs), so a const has to exist there.
- content/growth.ron comment above `experience`: "2.00, 2.83, 4.00" becomes 2.00, 2.16, 2.33 (the plan assigns this
  comment to part 5; the diff does not touch the file).
- tests/leveling.rs and tests/titles.rs: class_base goes, so both stop compiling; use Abilities::START.
- Exact values in tests/leveling.rs: lone kill of a level 5 (200,200) -> (63,62); costs [200,283,400,566,800] ->
  [200,216,233,251,269]; human sword at level 3 (14,12)->(18,16) becomes (10,10)->(14,14), and its opening assert
  at line ~229; comments saying "a level costs twice what the soldier is worth" (test name) should say twice
  points(level), since a soldier's worth is now something else.
- Unchanged: leveling::cost, titles.rs, capacity, auto level, the casualties.rs unit tests (level 1 victims are worth 1.0),
  the parting-hit test.

#### Clean
Invariants (no Bevy or clock, no rule in view/sandbox/batch, nothing by relic, skill or race name, no path only player or AI
can take). Same seed, same fight (no hash maps, no golden hash touched, ledger unread by rules). Player's hands (nothing on
screen or input). Speed (pay is O(1) per Hurt, powf per hit; the new loop is O(n) per step, plus an O(n) scan per parting hit,
about 500*500/45 = 5.6k distance checks a step at 500 in the worst case; no allocation). Rust (no new allow or dependency).
Shared files (lib.rs: two mod lines; bodies.rs and world.rs untouched). Correctness of award, give, share_evenly, take, pick,
auto_level, take_back, titles against the plan.

#### Earlier fixes
No earlier review given.

#### Not checked
Did not run tests, clippy or mutants (told not to change worktrees; another builder is active). The PR's Red first list and
mutant survivors are taken as written; its survivors ("each changing nothing") look right on reading. The base's red test
company_lessons was not re-checked. M9 milestone file is on part 0, not read.

</details>

Also: one squad name on both sides is not refused (part 4); scenario race keys are not checked
against growth.ron. Majors in these files are fixed, or moved to part 8's row (friend effects and
live numbers on arrows, dashes and lane shoves).

## Mitchell on balance (2027-01-02), in his words

- "I anticipate it's going to be really hard to keep everything balanced with out the correct tools and a
  strong foundation for how to approach balancing, as we go through this, I want you to challenge me to be
  thinking through strong primitives, especially as we add skills and equipment."

So: when a skill, a number or a piece of gear is proposed, say what primitive it is, what it is priced at,
what counters it, which breakpoints it crosses (hits to kill), and how it will be measured.
- "I kinda want to go deeper on this after we finish the current work since we are getting near session max."
  Pick it up after M9's build. Where it got to: every balance measure has to be a fight code can run (a duel,
  3 and 8 recruits, archers closing from 20 m, 12 against 12), giving a row per skill or item, not one number.
  Code cannot judge fun, timing skills the computer uses badly, or ground no test fight has. Not yet a proposal.

## In flight when Mitchell said the session was near its limit (2027-01-02)

Three helpers, nothing of theirs verified yet. If this session ends first, check each branch on the remote:

| Helper | Branch | Was at | Doing |
|---|---|---|---|
| part 11 aiming | `claude/m9-part11-aiming` (new, base part 3) | not pushed | aim at 9% a point |
| part 4 into the stack | `claude/m9-part4-named-squads` | 8db37c3 | merge part 3, fire-anyway fix, PR #86 onto part 3 |
| part 3 curve | `claude/m9-part3-attributes` | 5896518 | plan's "Steeper at the top" (Mitchell: "Do both") |

Then: merge part 3 up into 11, 4, 5 and 7 (part 11 into 4, 5, 7), review 11 and the curve, then part 6.

**Part 3 curve reported done** (pushed 008eb6e, PR #89): builder ran sim, 625 passed, 1 failed (the orders
test); sim clippy, fmt, lint clean; champion 388/400 v 5, 213/400 v 8. Not run: workspace check, view tests.
Left: `crates/view/src/bars.rs:129` still uses 2% a point, so a soldier with CON above 43 shows full bars
too long; use `sim::attributes::might` and change the test at bars.rs:401 (CON 60 is now x2.374). Not
reviewed.

**All three helpers reported; nothing else was started.** None of this is reviewed.

- Part 4: pushed 8d979d0, PR #86 on part 3 (3 commits, fire-anyway fixed per squad). Builder: only the five
  then-red sim tests fail; view, sandbox, clippy, lint clean. It merged part 3 at 5896518, before the curve.
  Left: the panel's fire toggle shows the first bow squad's setting and sets every bow squad of that weapon.
- Part 11: pushed b4ebe54, draft PR #96 on part 3, now conflicting because part 3 moved (the curve).
  Builder: sim 631 pass, 7 fail: the 5 then-red, plus `fun.rs::gate_arms_differ_only_where_they_say` and
  `skills_data.rs::a_trees_hold_multiplies_the_draw` (312 v 322, capped by the 240-step release). Goldens
  company-mixed and company-archers-hold moved. Perf and mutants not run. DEX 99 gives 40 aim steps, DEX 1 947.
- For Mitchell, from part 11's tables (PR #96): arcs at 20 and 30 m hit 33% an arrow at full aim because the
  3-arrow fan puts two outside the circle (100% and 99% without it); Skirmisher against ten swords went
  from 55% wins to 0% (a finding by the plan's rule), Deadeye 0% to 51%; friendly hits more than doubled in
  two scenarios.

## Third session, 2027-01-02

Mitchell answered the three questions from PR #96 (decisions 24 to 26; rules in the plan, end of part 11).
The gate box "an arc's circle from about 4.6 bodies to 1 at 25 m" no longer matches decision 24: his to reword
at the gate. Part 11 is reviewed once, after these are in, not before.
