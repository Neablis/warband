# Combat Sandbox (Duel and Crowd) Implementation Plan

> **For agentic workers:** Task 1 is M0, Tasks 2 to 11 are M1, Tasks 11B to 14, with 12A and 12B, are M2. Build them with the `build-a-milestone` skill; the milestone files in `docs/milestones/` group the tasks into parts. Where a step says `cargo test --workspace`, run only the packages you touched: CI runs the whole workspace once, on the milestone's top part. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build the first playable part of the permanent sandbox: a 1 v 1 duel, 1 v 3, champion v 20 recruits, and a 500-soldier speed check, all on one combat rule set.

**Architecture:** All rules live in `sim`, a plain Rust library that advances in fixed steps and takes the same `Command` from players and AI. `view` is a shared Bevy layer that draws `sim` and gathers input. `sandbox` and `batch` are thin programs over them.

**Tech Stack:** Rust stable (1.97.1 or newer), Bevy 0.20.1, bevy_egui 0.43.2, glam 0.33 (the version Bevy 0.20.1 uses, so `sim` and `view` share one vector type), serde 1, ron 0.12, rand_chacha 0.10, clap 4.6.

**Spec:** `docs/specs/2026-12-29-warband-game-design.md`

**Scope:** This covers spec section 9, build steps 1 and 2, ending at the spec's first stop rule. Steps 3-9 (the first three troops, First command, ability primitives, the ford, lines and support roles, balance tools, ultimates) get their own plans afterwards, because the playtests here will change them.

## Global Constraints

- `sim` must not depend on Bevy. `sandbox`, `batch` and `view` must not contain combat rules.
- Player input and AI produce the same `Command` type. No player-only rule path.
- `sim` runs 60 steps per second. The same scenario, tuning, seed and commands give the same result on the same build.
- `points = 2^((level - 1) / 2)`. Offense and durability each scale by the square root of points.
- Stamina does not scale with level; it is what eventually stops a hero.
- Performance: 500 live soldiers at 60 frames per second on an M1 Max, with `sim` using at most half of each frame (8.3 ms).
- Characters are 16 pixels tall with limited colors and dark outlines, drawn from layers.
- Pin exact Bevy and bevy_egui versions (`=0.20.1`, `=0.43.2`). Do not upgrade during this plan.
- Distances are meters, durations are steps (60 = 1 second), rates are per second.
- Bevy names below are from memory unless Task 1 confirms them by compiling. If one fails to compile, use docs.rs for 0.20.1 and keep this plan's own function names.
- Sprites sharing a Z-level have no guaranteed draw order in Bevy 0.20, so every sprite gets an explicit Z.

## M1's parts

Planned 2026-12-29. Decisions and their reasons: `docs/milestones/M1-the-duel.md`. One stack; part 1 branches from `main`, each other part from the one below.

| Part | Branch | Tasks | Needs from below |
|---|---|---|---|
| 1 Bodies in a world | `claude/m1-part1-bodies` | 2, 3 | `power` |
| 2 Striking and guarding | `claude/m1-part2-combat` | 4, 5 | `World`, `Tuning`, `Stance`, `Command` |
| 3 An opponent, and fights without graphics | `claude/m1-part3-opponent` | 6, 7 | the whole of combat |
| 4 See it and control it | `claude/m1-part4-playable` | 8 | `Driver`, `Scenario`, `Event` |
| 5 Sandbox tools | `claude/m1-part5-tools` | 9 | `Session`, `ViewPlugin` |
| 6 Hits that feel right | `claude/m1-part6-feel` | 10 | `feel::reaction` |
| 7 A log of each fight | `claude/m1-part7-fightlog` | 10A | `Session`, `InputLatch` |
| 8 A controller | `claude/m1-part8-gamepad` | 10B | `InputLatch`, the fight log |

- **Riskiest: part 2.** Every later number rests on it, so it gets the extra review.
- **After part 4 is reviewed, Mitchell plays it.** Build part 5 meanwhile. Do not start part 6 until Mitchell has answered: a fix to a rule or a control goes on the lowest part it touches, then upward.
- Commands and steps inside each task are for its builder. Where a task's commit steps would mix two themes, keep one logical change per commit.

## M2's parts

Planned 2026-12-29. Decisions and their reasons: `docs/milestones/M2-the-crowd.md`. One stack; part 1
branches from `main`, each other part from the one below.

| Part | Branch | Task | Needs from below |
|---|---|---|---|
| 1 An ordinary soldier | `claude/m2-part1-ordinary` | 11B | M1 |
| 2 Outnumbered | `claude/m2-part2-outnumbered` | 12 | the ordinary soldier |
| 3 The shove, rules | `claude/m2-part3-shove` | 12A, `sim` | the crowd scenarios |
| 4 The shove, played | `claude/m2-part4-shove-view` | 12A, `view` and `sandbox` | `Command.shove_pressed`, the pin fields and events |
| 5 Waking as an ally | `claude/m2-part5-waking` | 12B | the crowd scenarios |
| 6 Five hundred soldiers | `claude/m2-part6-five-hundred` | 13 | all of it |

- **Riskiest: part 2.** The champion's results may not land in range, so it gets the extra review.
- Parts 1 and 2 come first so Mitchell can try the weaker opponent and the crowds early. The build does
  not wait; a change they ask for goes on the lowest part it touches, then upward.
- Where a task below says to commit, keep one logical change per commit.

## Review Focus

1. A click shorter than one simulation step: the attack still happens (Task 8).
2. The window loses focus while guard is held: guard is released, not stuck (Task 8).
3. A hand-edited `tuning.ron` is malformed or has an impossible value: a readable error appears and the old values stay (Task 2, Task 9).
4. Two bodies share the exact same position: they separate, with no invalid numbers (Task 3).
5. The controlled fighter falls: the sandbox switches to watching, and restart restores control (Task 9). From Task 12B, with allies standing, the player wakes as the nearest one and nothing held carries over.

## File Structure

```
Cargo.toml                     workspace, pinned versions
content/tuning.ron             every combat number
crates/sim/src/
  lib.rs                       exports
  power.rs                     level -> points, stat multiplier
  tuning.rs                    Tuning, load, save, validate, field table
  fighter.rs                   Fighter, Stance, Side, FighterId
  command.rs                   Command
  world.rs                     World, step order, winner, state hash
  bodies.rs                    movement, spatial grid, separation
  combat.rs                    attacks, guard, stamina, dodge, Event
  dice.rs                      Dice, the only user of the random library
  ai.rs                        Mind, decide
  driver.rs                    Driver: AI plus one possessed fighter
  scenario.rs                  Scenario and built-in list
  fight.rs                     run one or many fights to the end
crates/view/src/
  lib.rs                       ViewPlugin, SimState resource
  figure.rs                    paints layered 16-pixel figures, weapons and shields
  draw.rs                      sprites, interpolation, camera
  input.rs                     InputLatch
  bars.rs                      health, guard and stamina bars
  report.rs                    the line that says why you fell
  overlay.rs                   reach, arcs, AI intent
  feel.rs                      flash, hit pause, shake
  sound.rs                     synthesized sounds
apps/sandbox/src/main.rs       window, panel, scenario picker
apps/sandbox/src/session.rs    restart, pause, possess (no Bevy types)
apps/batch/src/main.rs         many fights without graphics
docs/playtests/                playtest results
```

---

### Task 1: Workspace and power curve

**Files:** Create `Cargo.toml`, `crates/sim/Cargo.toml`, `crates/sim/src/lib.rs`, `crates/sim/src/power.rs`, `crates/view/`, `apps/sandbox/`, `apps/batch/`

**Interfaces:**
- Produces: `power::points(level: u8) -> f32`, `power::stat_mult(level: u8) -> f32`

- [ ] **Step 1: Confirm Rust.** Run `cargo --version`. Expected: 1.97.1 or newer. If missing, stop and ask the project owner to install it from rustup.rs.
- [ ] **Step 2: Create the workspace** with the four members above, versions from the tech stack in `[workspace.dependencies]`, and `opt-level = 1` for dev with `opt-level = 3` for dev dependencies. The repository and its `.gitignore` already exist. Commit `Cargo.lock`.
- [ ] **Step 3: Write the failing tests** in `power.rs`

```rust
#[test] fn points_double_every_two_levels() {
    assert_eq!(points(1), 1.0);
    assert!((points(5) - 4.0).abs() < 1e-4);
    assert!((points(9) - 16.0).abs() < 1e-3);
    assert!((points(20) - 724.0).abs() < 1.0);
}
#[test] fn stats_grow_by_square_root_of_points() {
    assert!((stat_mult(9) - 4.0).abs() < 1e-3);
}
```

- [ ] **Step 4:** Run `cargo test -p sim`. Expected: FAIL, functions not found.
- [ ] **Step 5: Implement both functions.** Level 0 is treated as level 1.
- [ ] **Step 6:** Run `cargo test -p sim`. Expected: PASS.
- [ ] **Step 7: Prove the engine compiles.** `sandbox` opens an empty 1280x720 window titled "Warband Sandbox" with nearest-pixel image filtering and an egui window reading "ready". Run `cargo run -p sandbox`. Expected: the window opens with no errors in the terminal.
- [ ] **Step 8:** Run `cargo tree -p sim | grep -c bevy`. Expected: `0`.
- [ ] **Step 9: Commit** `feat: workspace and power curve`

### Task 2: Tuning file

**Files:** Create `crates/sim/src/tuning.rs`, `content/tuning.ron`

**Interfaces:**
- Produces: `Tuning` (Clone, PartialEq, Serialize, Deserialize, `Default` = the values below); `AttackTuning`; `Tuning::from_ron(&str) -> Result<Tuning, String>`; `Tuning::to_ron(&self) -> String`; `Tuning::validate(&self) -> Result<(), String>`; `Tuning::fields() -> &'static [Field]`; `Field { name: &'static str, min: f32, max: f32, get: fn(&Tuning) -> f32, set: fn(&mut Tuning, f32) }`

| Field | Value | Field | Value |
|---|---|---|---|
| max_health, max_guard, max_stamina | 100 | guard_arc_deg | 120 |
| walk_speed / guard_speed | 3.0 / 1.5 | guard_regen / delay | 20 per s / 60 |
| body_radius | 0.35 | stamina_regen / delay | 18 per s / 30 |
| dodge_speed / dodge_steps | 7.0 / 12 | broken_steps | 60 |
| dodge_safe_steps | 8 | broken_damage_mult | 2.0 |
| dodge_stamina | 20 | guard_after_break | 0.5 (fraction) |
| stagger_steps | 12 | stagger_threshold | 0.20 (fraction of the target's maximum) |
| turn_rate | 720 degrees per s | press_memory_steps | 10 |

| AttackTuning | windup | active | recovery | reach | arc_deg | guard_damage | health_damage | stamina | max_targets | block_recoil | block_stagger |
|---|---|---|---|---|---|---|---|---|---|---|---|
| quick | 14 | 3 | 16 | 1.6 | 70 | 25 | 25 | 12 | 1 | 8 | 0 |
| heavy | 42 | 4 | 26 | 1.8 | 90 | 60 | 50 | 25 | 3 | 0 | 24 |

`block_recoil` is added to the attacker's recovery when the blow is blocked. `block_stagger` is how long the blocker is staggered.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn round_trips() {
    let t = Tuning::default();
    assert_eq!(Tuning::from_ron(&t.to_ron()).unwrap(), t);
}
#[test] fn shipped_file_matches_defaults() {
    assert_eq!(Tuning::from_ron(include_str!("../../../content/tuning.ron")).unwrap(), Tuning::default());
}
#[test] fn malformed_file_is_an_error_not_a_panic() {
    assert!(Tuning::from_ron("(max_health: ").is_err());
}
#[test] fn impossible_value_names_the_field() {
    let mut t = Tuning::default();
    t.walk_speed = -1.0;
    assert!(t.validate().unwrap_err().contains("walk_speed"));
}
#[test] fn every_field_default_is_inside_its_slider_range() {
    let t = Tuning::default();
    for f in Tuning::fields() { let v = (f.get)(&t); assert!(v >= f.min && v <= f.max, "{}", f.name); }
}
```

- [ ] **Step 2:** Run `cargo test -p sim tuning`. Expected: FAIL.
- [ ] **Step 3: Implement.** `from_ron` calls `validate`. `validate` rejects non-finite values and anything outside the field's range, and a heavy wind-up that is not longer than the quick one. Step counts are whole numbers in `Tuning`; `set` rounds. Attack fields are named `quick.windup` and so on, and every number in both tables has a `Field`.
- [ ] **Step 4:** Write `content/tuning.ron` from `Tuning::default().to_ron()`. Run the tests. Expected: PASS.
- [ ] **Step 5: Commit** `feat: tuning file with validation`

Once the owner starts tuning, `shipped_file_matches_defaults` changes to "the shipped file loads" (Task 11).

### Task 3: World, movement and bodies

**Files:** Create `fighter.rs`, `command.rs`, `world.rs`, `bodies.rs`, `dice.rs`, `scenario.rs` in `crates/sim/src/`

**Interfaces:**
- Consumes: `Tuning`, `stat_mult`
- Produces:

```rust
pub struct FighterId(pub u32);                    // Copy, Ord, Hash; index into World::fighters
pub enum Side { Blue, Red }
pub enum AttackKind { Quick, Heavy }
pub enum Stance {
    Ready, Guarding,
    WindUp { kind: AttackKind, elapsed: u16 },
    Active { kind: AttackKind, left: u16 },
    Recovery { left: u16 },
    Staggered { left: u16 },   // knocked out of step, by a clean hit or by blocking a heavy
    Dodging { dir: Vec2, left: u16 },
    Broken { left: u16 },
    Down,
}
pub struct Fighter {
    pub id: FighterId, pub side: Side, pub level: u8, pub ai_skill: f32,
    pub pos: Vec2, pub prev_pos: Vec2, pub facing: Vec2,
    pub health: f32, pub guard: f32, pub stamina: f32,
    pub stance: Stance,
    pub since_guard_hit: u16, pub since_stamina_use: u16,
    pub guard_was_held: bool,                     // last step's Command.guard, so a new press can be told from a hold
    pub remembered: Option<Remembered>,           // a press made just too early
}
pub enum Press { Attack, Dodge }
pub struct Remembered { pub press: Press, pub left: u16 }
pub struct Command { pub mv: Vec2, pub face: Vec2, pub attack_pressed: bool, pub attack_held: bool, pub guard: bool, pub dodge_pressed: bool } // Default = do nothing
pub struct Spawn { pub side: Side, pub level: u8, pub ai_skill: f32, pub pos: Vec2 }
pub struct Scenario { pub name: String, pub spawns: Vec<Spawn>, pub player: Option<usize> }
impl World {
    pub fn new(scenario: &Scenario, tuning: Tuning, seed: u64) -> World;
    pub fn step(&mut self, commands: &BTreeMap<FighterId, Command>) -> Vec<Event>;
    pub fn winner(&self) -> Option<Side>;         // a side with no one standing loses
    pub fn state_hash(&self) -> u64;
}
impl Dice { pub fn new(seed: u64) -> Dice; pub fn chance(&mut self, p: f32) -> bool; pub fn range(&mut self, lo: f32, hi: f32) -> f32; }
impl Grid { pub fn build(fighters: &[Fighter], cell: f32) -> Grid; pub fn near(&self, pos: Vec2, radius: f32) -> impl Iterator<Item = FighterId>; } // ascending id
```

A fighter turns toward `face` by at most `turn_rate` a step. A zero `face` keeps the facing, and an exact half turn always goes the same way.

`Event` starts as an empty enum here and gains variants in Task 4. Maximum health and guard are the tuning value times `stat_mult(level)`.

- [ ] **Step 1: Write the failing tests** (`duel_at(distance)` is a test helper: two level 1 fighters facing each other on the x axis)

```rust
#[test] fn walks_at_tuned_speed() {
    let mut w = duel_at(10.0);
    let start = w.fighters[0].pos;
    for _ in 0..60 { w.step(&only(0, Command { mv: vec2(0.0, 1.0), ..default() })); }
    assert!((w.fighters[0].pos.distance(start) - 3.0).abs() < 0.05);
}
#[test] fn diagonal_is_not_faster() { /* same as above with mv (1,1): distance 3.0 +- 0.05 */ }
#[test] fn half_a_turn_takes_a_quarter_second() { /* face reversed: not there after 14 steps, there after 15 or 16 */ }
#[test] fn bodies_do_not_overlap() {
    let mut w = duel_at(0.5);
    for _ in 0..30 { w.step(&none()); }
    assert!(w.fighters[0].pos.distance(w.fighters[1].pos) >= 0.69);
}
#[test] fn identical_positions_separate_cleanly() {
    let mut w = duel_at(0.0);
    for _ in 0..60 { w.step(&none()); }
    assert!(w.fighters.iter().all(|f| f.pos.is_finite()));
    assert!(w.fighters[0].pos.distance(w.fighters[1].pos) >= 0.69);
}
#[test] fn champion_has_four_times_the_health_but_equal_stamina() { /* level 9: health 400, guard 400, stamina 100 */ }
#[test] fn grid_matches_brute_force() { /* 200 random fighters, 20 queries, same ids as checking everyone */ }
#[test] fn same_seed_same_hash() { /* two worlds, 300 identical steps, equal state_hash each step */ }
```

- [ ] **Step 2:** Run `cargo test -p sim`. Expected: FAIL.
- [ ] **Step 3: Implement.** Step order is fixed: advance stances, apply commands, move, separate bodies, resolve hits, regenerate, raise the tick. Separation moves each body by the mean of its pushes away from those it overlaps, computed before any body moves, over 4 passes a step (equal pushes per pair kept packed crowds from ever settling); an exact overlap uses a direction derived from the two ids. Dead fighters do not collide. `state_hash` covers the bit patterns of every numeric field plus stance and tick.
- [ ] **Step 4:** Run `cargo test -p sim`. Expected: PASS.
- [ ] **Step 5: Commit** `feat: simulation world with movement and bodies`

### Task 4: Attacks and health

**Files:** Create `crates/sim/src/combat.rs`; modify `world.rs`

**Interfaces:**
- Produces: `Event` variants `WindUpStarted { who, kind }`, `Swung { who, kind }`, `Hurt { who, by, kind, amount, caught }`, `Staggered { who }`, `Fell { who, by, kind, caught }`, `TooTired { who }`
- Produces: `enum Caught { Open, FromBehind, WindingUp(AttackKind), Swinging, Recovering, Staggered, DodgingLate, GuardBroken }`: what the target was doing when the blow landed

**Rules**
- `attack_pressed` in `Ready` or `Guarding` starts a quick wind-up and pays its stamina. Without enough stamina there is no attack, only `TooTired`.
- An attack or dodge pressed when the fighter cannot act is remembered for `press_memory_steps` and happens on the first step they can. A later press replaces it. One refused for stamina is not remembered.
- Attacking with guard held attacks: guard drops for the attack and comes back up after it.
- If `attack_held` is still true when the quick wind-up ends, it continues as a heavy: pay the difference in stamina and finish at the heavy's wind-up length. If the difference can't be paid, it lands as a quick. This gives quick attacks no added delay. `WindUpStarted` is sent with `Quick` at the start and again with `Heavy` at that moment, which is the heavy's **tell**.
- Facing is locked during `Active`. During wind-up the attacker moves at guard speed; during active and recovery they do not walk.
- A swing hits standing enemies within reach (measured to the body edge) and arc, nearest first, up to `max_targets`, once per swing. Allies are never hit.
- Damage is the tuning value times the attacker's `stat_mult`.
- A health hit of at least `stagger_threshold` of maximum health puts the target in `Staggered`, unable to act, whatever they were doing. It lasts `stagger_steps`, or until the end of time the target is already committed to if that is later (the rest of an active swing and its recovery, of a recovery, or of a stagger), so a hit never frees anyone early. A wind-up is not committed time, since guard can cancel it: a quick or heavy interrupted while winding up is lost and costs `stagger_steps`. `Broken` stays `Broken`.
- When several blows fell someone in one step, `Fell` names the largest, then the lowest id.
- All hits in a step are collected first and applied together, so list order gives no advantage.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn quick_attack_lands_after_its_windup()        // no Hurt before step 14; Hurt with amount 25.0 soon after
#[test] fn holding_turns_quick_into_heavy()             // Hurt amount 50.0, after step 42; WindUpStarted Quick at 0 and Heavy at 14; 25 stamina spent in total
#[test] fn quick_hits_one_heavy_hits_three()            // four enemies in the arc
#[test] fn out_of_reach_or_behind_is_a_miss()
#[test] fn allies_are_not_hit()
#[test] fn one_swing_hurts_each_target_once()
#[test] fn simultaneous_killing_blows_kill_both()       // both at 1 health: two Fell events, winner() is None
#[test] fn recruit_cannot_stagger_a_champion()          // quick 25 and heavy 50 of 400 health: no Staggered
#[test] fn champion_quick_fells_an_unguarded_recruit()  // level 9 v level 1: one quick, Hurt 100.0, then Fell
#[test] fn equal_hit_interrupts_a_windup()
#[test] fn a_clean_hit_costs_the_target_their_turn()    // both free to act, one lands a quick; the other attacks as soon as they can: the first is out of recovery before it lands
#[test] fn a_hit_never_frees_anyone_early()             // hit with 20 steps of recovery left: still not free after 12
#[test] fn an_early_click_is_remembered()               // pressed 10 steps before recovery ends: attacks. 11 steps: does not
#[test] fn attacking_with_guard_held_is_not_a_feint()   // guard held throughout: Swung, no Feinted, Guarding afterwards
#[test] fn caught_names_what_the_target_was_doing()     // one case for each Caught that attacks alone can cause
#[test] fn no_stamina_no_attack()                       // TooTired, no WindUpStarted
```

- [ ] **Step 2:** Run `cargo test -p sim combat`. Expected: FAIL.
- [ ] **Step 3: Implement** `combat::advance_stances`, `combat::apply_commands` and `combat::resolve_hits`, called from `World::step`. When both sides are entirely down, `winner()` stays `None` and `World::is_over(&self) -> bool` is true.
- [ ] **Step 4:** Run the tests. Expected: PASS.
- [ ] **Step 5: Commit** `feat: quick and heavy attacks`

### Task 5: Guard, dodge and stamina

**Files:** Modify `crates/sim/src/combat.rs`

**Interfaces:**
- Produces: `Event` variants `Blocked { who, by, kind, guard_lost }`, `GuardBroke { who, by }`, `Dodged { who, by }`, `Feinted { who }`

**Rules**
- A hit from within the front `guard_arc_deg` of a `Guarding` fighter drains guard instead of health, and the attacker's recovery grows by the attack's `block_recoil`.
- If the attack has a `block_stagger` and the guard lost is at least `stagger_threshold` of maximum guard, the blocker is `Staggered` for that long. Guard is down while staggered. This is what makes a heavy beat a guard. A recruit's heavy takes too little of a champion's guard to do it.
- At zero guard: `Broken` for `broken_steps` instead, with no recoil for the attacker. The broken fighter is unable to act, taking `broken_damage_mult` damage. Afterwards guard returns to `guard_after_break` of maximum.
- Guard regenerates only when not `Guarding` or `Broken`, after its delay. Stamina regenerates after its delay, at half rate while `Guarding`.
- Dodge moves in `mv` (or backwards if zero) and avoids hits during its first `dodge_safe_steps`. It starts only from `Ready` or `Guarding`. A swing avoided once is avoided for all its active steps. A dodge pressed too early is over before a heavy lands, so timing matters.
- A new press of guard during any wind-up cancels it as a feint. Stamina already paid is lost. A feint also forgets any attack or dodge remembered from before it.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn equals_break_guard_in_four_quick_blows()     // 3 blocks: guard 25; 4th: GuardBroke
#[test] fn champion_breaks_a_recruit_in_one()
#[test] fn equals_break_guard_in_two_heavies()          // guard 40, then GuardBroke
#[test] fn blocked_quick_can_be_answered()              // the blocker's quick lands before the attacker can act
#[test] fn blocked_heavy_cannot_be_answered()           // the blocker attacks as soon as they can: the attacker is free first
#[test] fn recruits_heavy_does_not_rock_a_champion()    // level 1 on a guarding level 9: Blocked, still Guarding
#[test] fn heavy_can_be_dodged_after_its_tell()         // pressed 22 steps after the tell: Dodged, and the rest of the swing misses too
#[test] fn blows_from_behind_ignore_guard()
#[test] fn broken_fighter_takes_double_and_cannot_act() // Hurt amount 50.0
#[test] fn guard_returns_to_half_after_breaking()
#[test] fn guard_does_not_regenerate_while_raised()
#[test] fn dodge_avoids_early_but_not_late()            // hit on dodge step 4: Dodged; on step 10: Hurt
#[test] fn guard_cancels_a_heavy_as_a_feint()           // Feinted, no Swung, stamina not refunded
#[test] fn stamina_never_goes_negative()                // 2,000 steps of random commands; all pools stay in 0..=max
```

- [ ] **Step 2:** Run `cargo test -p sim combat`. Expected: FAIL.
- [ ] **Step 3: Implement the rules above.**
- [ ] **Step 4:** Run `cargo test -p sim`. Expected: PASS.
- [ ] **Step 5: Commit** `feat: guard, dodge, feints and stamina`

### Task 6: An opponent worth fighting

**Files:** Create `crates/sim/src/ai.rs`, `crates/sim/src/driver.rs`

**Interfaces:**
- Produces:

```rust
pub enum Intent { Approach, Circle, BackOff, Block, Dodge, Strike, Punish, Feint, HangBack }
pub struct Mind { pub intent: Intent, pub target: Option<FighterId>, /* private memory, dice */ }
pub fn decide(world: &World, me: FighterId, mind: &mut Mind) -> Command;
impl World { pub fn seen(&self, who: FighterId, steps_ago: u16) -> Option<&Seen>; } // the oldest kept if the fight is younger
pub struct Driver { pub possessed: Option<FighterId>, pub minds: Vec<Mind> }
impl Driver {
    pub fn new(world: &World, seed: u64) -> Driver;
    pub fn step(&mut self, world: &mut World, player: Command) -> Vec<Event>;
}
```

**Behavior**
- Intents are reconsidered every 6 steps, spread across steps by a roll from each fighter's own dice, so neither side gets the earlier turn. Commands are produced every step.
- `ai_skill` (0 to 1) sets reaction delay from 24 steps down to 15 (250 ms, about what a person can do), and the chance of a wrong choice from 40% down to 5%.
- **The delay covers everything the AI sees of others.** `World` keeps the last 25 steps of every fighter as `Seen { pos, vel, facing, stance }`. `decide` reads other fighters only through `World::seen`, as they were its delay ago, with their position carried forward by the velocity seen. So a heavy is known 15 steps after its tell at the earliest, and a late dodge can fool the AI. Its own state it knows at once. It never reads the player's command.
- A quick wind-up is 14 steps, so no AI can block one by reacting. It blocks quicks by expecting them: it raises guard when it is in the enemy's reach and the enemy is free to strike. Skill makes that guess better, not faster.
- It keeps just outside reach, punishes recovery and broken guard, dodges or backs away from heavies, uses heavies on an enemy who keeps guarding, backs off when stamina is under 25%, and sometimes feints from skill 0.5 up.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn cannot_react_faster_than_a_person()     // skill 1.0, out of reach, two worlds alike until the enemy winds up in one: same Commands for the next 14 steps
#[test] fn cannot_know_a_heavy_before_its_tell()   // the same, but both wind up and one becomes a heavy: same Commands until 15 steps after the tell
#[test] fn breaks_a_guard_that_never_drops()       // skill 0.5 v an enemy that only guards: GuardBroke within 20 s in at least 90 of 100 seeds
#[test] fn sometimes_guards_before_a_quick_lands() // 100 seeds, skill 1.0 v an enemy that only uses quicks: at least one Blocked
#[test] fn punishes_a_broken_guard()               // Strike or Punish within 30 steps
#[test] fn backs_off_when_exhausted()
#[test] fn possessed_fighter_obeys_only_the_player() // default Command: it never moves by itself
#[test] fn full_ai_duel_is_repeatable()            // same seed: same final state_hash and length
#[test] fn duel_always_ends()                      // 100 seeds, each over within 120 seconds
```

- [ ] **Step 2:** Run `cargo test -p sim`. Expected: FAIL.
- [ ] **Step 3: Implement.** Each `Mind` owns `Dice` seeded from the fight seed and fighter id.
- [ ] **Step 4:** Run `cargo test -p sim`. Expected: PASS.
- [ ] **Step 5: Commit** `feat: dueling AI`

### Task 7: Scenarios and the no-graphics runner

**Files:** Modify `scenario.rs`; create `crates/sim/src/fight.rs`, `apps/batch/src/main.rs`

**Interfaces:**
- Produces: `scenario::builtin() -> Vec<Scenario>`, `scenario::by_name(&str) -> Option<Scenario>`; `fight::run(&Scenario, &Tuning, seed: u64, max_steps: u32) -> FightResult { winner: Option<Side>, steps: u32, standing: [u32; 2] }`; `fight::run_many(&Scenario, &Tuning, first_seed: u64, count: u32) -> Summary { wins: [u32; 2], draws: u32, median_seconds: f32 }`
- Scenarios now: `duel` (level 1 each, skill 0.5), `duel-master` (player v skill 0.95), `champions` (level 9 each, skill 0.8)

- [ ] **Step 1: Write the failing tests** in `crates/sim/tests/balance.rs`, 400 fights each

```rust
#[test] fn mirrored_duel_is_fair()               // each side wins 43% to 57%
#[test] fn better_duelist_usually_wins()         // skill 0.9 v 0.3: at least 75%
#[test] fn duels_are_neither_instant_nor_a_slog() // median 6 to 40 seconds, for duel and champions
#[test] fn no_single_habit_wins()                 // see below
```

`no_single_habit_wins` uses four scripted fighters, kept in the test file, who send `Command`s and see others 15 steps late: **quicks** (only quick attacks), **heavies** (only heavy attacks), **waits** (holds guard, answers with a quick once it sees the enemy recovering or broken) and **breaks guard** (heavies while the enemy guards, quicks when it sees them broken, otherwise guards). All walk into reach. Starting distance varies with the seed. Expected, each at least 60% of fights that have a winner, with a winner in at least half: quicks beat heavies, waits beats quicks, breaks guard beats waits, and the AI at skill 0.5 beats quicks, heavies and waits. A rough model with no movement or dodging supports the first two. In it, breaking guard went from never winning to winning or drawing, depending on its timing, so the third is the one to watch. If they do not hold in the real rules, stop and report the measurements: the fix is a rule or a number, and that is Mitchell's.

- [ ] **Step 2:** Run `cargo test -p sim --profile sim-test --test balance`. Expected: FAIL.
- [ ] **Step 3: Implement,** then adjust AI behavior (not the assertions) until they pass. If tuning numbers must change, change the defaults and file together and list them in the commit message.
- [ ] **Step 4: Add the command:** `batch --scenario <name> --fights <n> --seed <n> [--tuning <path>] [--compare <path>]`. It prints wins, draws, median length and fights per second. `--compare` prints both tunings side by side. An unknown scenario lists the valid names and exits with code 2.
- [ ] **Step 5:** Run `cargo run --release -p batch -- --scenario duel --fights 1000 --seed 1` twice. Expected: identical results apart from fights per second.
- [ ] **Step 6: Commit** `feat: scenarios and batch runner`

### Task 8: See it and control it

**Files:** Create `crates/view/src/{figure,draw,input,bars,feel,report}.rs`, `apps/sandbox/src/session.rs`; modify `crates/view/src/lib.rs`, `apps/sandbox/src/main.rs`, and the `Cargo.toml` files. Add Bevy's `bevy_audio` and `wav` features here, for Task 10, so Bevy is rebuilt once and not twice.

**Interfaces:**
- Consumes: `World`, `Driver`, `Command`, `Event`
- Produces:

```rust
pub enum Pose { Stand, Walk, Lunge, Guard, Dodge, Staggered, Broken, Down }
pub struct Look { pub side: Side, pub champion: bool }
pub fn body(look: Look, pose: Pose) -> Vec<u8>;    // 24x24 RGBA, always upright; mirrored when facing left
pub fn weapon(look: Look, turn: u8, tip_flash: bool) -> Vec<u8>; // 64x64 RGBA, painted at one of 32 turns so its pixels stay square
pub fn shield(look: Look) -> Vec<u8>;
pub struct Hold { pub weapon_angle: f32, pub weapon_reach: f32, pub shield_out: f32, pub tip_flash: bool } // angle from facing; meters
pub fn hold(stance: &Stance, tuning: &Tuning) -> Hold;
pub fn reaction(event: &Event, player: Option<FighterId>) -> Reaction; // feel.rs; only `flash` for now
pub fn fall_line(kind: AttackKind, caught: Caught) -> String;          // report.rs
pub struct RawInput { pub mv: Vec2, pub aim: Vec2, pub attack_down: bool, pub guard_down: bool, pub dodge_down: bool, pub focused: bool, pub over_panel: bool }
impl InputLatch {
    pub fn frame(&mut self, raw: RawInput);        // once per drawn frame
    pub fn take(&mut self) -> Command;             // once per simulation step
}
pub struct SimState { pub world: World, pub driver: Driver, pub events: Vec<Event> }  // Bevy resource
pub struct ViewPlugin;
```

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn click_between_steps_is_kept()       // down and up across two frames, then take(): attack_pressed
#[test] fn a_press_is_delivered_once()         // two takes after one press: only the first is pressed
#[test] fn holding_reports_held_every_step()
#[test] fn losing_focus_releases_everything()  // guard held, focused false: guard false, attack_held false
#[test] fn clicks_on_the_panel_do_not_attack()
#[test] fn poses_are_distinct()                // every pair of poses differs by at least 12 pixels
#[test] fn a_heavy_looks_different_from_its_tell() // hold() at wind-up step 13 and 14: tip_flash off, then on; the weapon goes further back
#[test] fn the_swing_reaches_as_far_as_it_hits()   // weapon_reach while Active equals the attack's reach
#[test] fn fall_line_covers_every_cause()      // every kind and Caught gives a different, non-empty line
// in session.rs
#[test] fn restart_repeats_exactly()           // equal state_hash
#[test] fn fallen_player_becomes_a_watcher()   // after_step: possessed is None
#[test] fn restart_gives_control_back()
```

- [ ] **Step 2:** Run `cargo test -p view -p sandbox`. Expected: FAIL.
- [ ] **Step 3: Implement the latch, figures, bars, fall line and session.** The reference for look and motion is `docs/specs/assets/2026-12-29-duel-mockup.html`, with figures from `2026-12-29-art-style-mockup.html`, size 16. Where the mockup's timing differs from this plan, the plan wins. The body stays upright. Weapon and shield are separate sprites that turn with the fighter's facing. A quick wind-up pulls the weapon back; a heavy's tell pulls it right back and flashes its tip.
- [ ] **Step 4:** Run `cargo test -p view -p sandbox`. Expected: PASS.
- [ ] **Step 5: Connect it.** Simulation steps run on Bevy's fixed schedule at 60 per second. Positions are blended between `prev_pos` and `pos` for drawing. Sprite Z comes from vertical position. Draw at a whole-number scale (4x at first), 16 pixels to a meter. The camera follows the player, leaning a little toward the cursor. The ground is flat grass with tufts. Three thin bars, health, guard and stamina, are always under each fighter. Whoever is hurt flashes white, a shield that blocks flashes yellow, and the stamina bar flashes on `TooTired`. When the player falls, the fall line and "R: fight again" show at the top.
- [ ] **Step 6: Check by hand.** Run `cargo run -p sandbox`; `cargo run -p sandbox -- <scenario>` starts another. Expected: a duel starts. WASD moves, the mouse aims, left click attacks, holding it gives a heavy, right click guards, and space dodges. R restarts.
- [ ] **Step 7: Commit** `feat: playable duel`
- [ ] **Step 8: Mitchell plays it** once the part is reviewed, for about ten minutes, with the first half of `docs/playtests/01-duel.md`. Part 6 waits for the answers.

### Task 9: Sandbox tools

**Files:** Create `crates/view/src/overlay.rs`; modify `apps/sandbox/src/session.rs`, `apps/sandbox/src/main.rs`, `crates/view/src/lib.rs`

**Interfaces:**
- `restart` and `after_step` exist from Task 8. Produces the rest of: `Session { scenario: Scenario, tuning: Tuning, seed: u64, speed: f32, paused: bool, message: Option<String> }` with `restart(&self) -> (World, Driver)`, `possess_next(&self, &World, &mut Driver)`, `after_step(&self, &World, &mut Driver)`, `reload_tuning(&mut self, text: &str)`, `steps_this_tick(&mut self) -> u32`

| Key | Action | Key | Action |
|---|---|---|---|
| R | Restart, same seed | T | Restart, new seed |
| P | Pause | N | One step while paused |
| - / = | Speed: 0.1, 0.25, 0.5, 1 | Tab | Control next fighter |
| V | Watch only | O | Overlays |

- [ ] **Step 1: Write the failing tests** in `session.rs`

```rust
#[test] fn possess_next_skips_the_fallen_and_crosses_sides()
#[test] fn bad_tuning_keeps_old_values_and_explains()   // tuning unchanged, message is Some
#[test] fn quarter_speed_steps_once_in_four()
```

- [ ] **Step 2:** Run `cargo test -p sandbox`. Expected: FAIL.
- [ ] **Step 3: Implement the session.** Expected afterwards: PASS.
- [ ] **Step 4: Build the panel:** scenario list, seed, a slider for every `Tuning::fields()` entry grouped by prefix, and Save, Reload and Reset buttons for `content/tuning.ron`. Slider changes apply to the running fight immediately, except `max_health`, which applies on restart (the panel says so). `message` shows in red.
- [ ] **Step 5: Build the overlays:** attack reach and arc; guard arc; AI intent as text.
- [ ] **Step 6: Check by hand.** Change `quick.windup`, save, restart the program. Expected: the value persists. Break the file by hand and press Reload. Expected: a red message, and the fight continues.
- [ ] **Step 7: Commit** `feat: sandbox controls, tuning panel and overlays`

### Task 10: Make hits feel right

**Files:** Create `crates/view/src/sound.rs`; modify `crates/view/src/feel.rs`, `crates/view/src/lib.rs`, `apps/sandbox/src/main.rs`

**Interfaces:**
- `reaction` and its flashes exist from Task 8. Produces the rest of: `feel::reaction(event: &Event, player: Option<FighterId>) -> Reaction { flash: Option<Flash>, pause_frames: u8, shake: f32, sound: Option<Sound> }`; `sound::synth(sound: Sound) -> Vec<u8>` (WAV bytes)

| Event | Flash | Pause (frames) | Shake | Sound |
|---|---|---|---|---|
| WindUpStarted, heavy, near player | none (the pose flashes the tip) | 0 | 0 | rising creak |
| Hurt | target, white | 3 | 0.15 | thud |
| Blocked | shield, yellow | 2 | 0.05 | clang |
| GuardBroke | target, red | 6 | 0.35 | crack |
| Fell | none | 5 | 0.2 | low thud |
| Dodged | none | 0 | 0 | whoosh |
| TooTired, player | stamina bar | 0 | 0 | none |

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn guard_break_is_the_strongest_reaction()
#[test] fn events_not_involving_the_player_never_pause_or_shake()
#[test] fn sounds_are_valid_wav_and_under_one_second()   // starts with "RIFF", contains "WAVE"
```

- [ ] **Step 2:** Run `cargo test -p view`. Expected: FAIL.
- [ ] **Step 3: Implement.** The pause only delays drawing and stepping in the sandbox; it never enters `sim`, so results do not change. Add panel switches for shake, pause and sound volume. Limit each sound to 4 at once.
- [ ] **Step 4:** Run `cargo test --workspace`. Expected: PASS.
- [ ] **Step 5: Commit** `feat: hit reactions and sound`

### Task 10A: A log of each fight

Approved 2026-12-29, after the first sitting: the owner could not tell whether quicks had turned into heavies.

- Every fight the sandbox runs writes one file in `fight-logs/` (ignored by git): scenario, seed, tuning (and each mid-fight change, with its step), the player's `Command` for every step, and the events.
- With the same build, the file replays to the same `state_hash`. A test records a fight and replays it.
- A command prints a readable account of a log: each of the player's attacks with how long the button was held (in milliseconds and steps) and whether it became a quick or a heavy, each hit given and taken with what the target was doing, and how it ended.
- A fight that is restarted or closed halfway still leaves its log. A log that cannot be written says so once and never stops the fight.

### Task 10B: A controller

Approved 2026-12-29. Mouse and keyboard keep working, and either can be used at any time. The controller produces the same `Command` as the mouse: no new rule. The button layout is in the milestone file. A trigger press is a heavy however briefly it is pulled: the input side keeps `attack_held` up until the wind-up has passed the point where it becomes a heavy.

### Task 11: Duel playtest (owner)

**Files:** Modify `docs/playtests/01-duel.md` (on part 0), `content/tuning.ron`, `crates/sim/src/tuning.rs`

- [ ] **Step 1: Bring the sheet up to date** with the build's sha and what the first try changed. Its questions, for `duel`, `duel-master` and `champions`:
  1. When you lost, did you know why?
  2. Could you see attacks coming in time to answer them?
  3. Did controls ever do something you didn't intend?
  4. Did you use guard, dodge, heavy and feint, or did one answer everything?
  5. Did you want another round?
- [ ] **Step 2: The owner plays and tunes** with the live sliders. Record the answers and saved values.
- [ ] **Step 3: Replace `shipped_file_matches_defaults`** with `shipped_file_loads_and_validates`. Rerun the balance tests against the shipped file.
- [ ] **Step 4: Decide.** Continue when the owner says the duel is fun. Otherwise list what is wrong, change it, and repeat this task.
- [ ] **Step 5: Commit** `docs: duel playtest results`

### Task 11B: An ordinary soldier

**Files:** Modify `crates/sim/src/ai.rs`, `scenario.rs`, `crates/sim/tests/ai.rs`, `balance.rs`, `apps/sandbox/src/session.rs` if a test there names `duel`

**Interfaces:**
- Produces: scenarios `duel` (Blue 0.5, Red **0.2**, both level 1) and `duel-veteran` (0.5 v 0.5, which is M1's `duel`). `duel-master` and `champions` unchanged. `ORDINARY_SKILL: f32 = 0.2` in `scenario.rs`, used by every later scenario for its recruits.

**Behavior**
- Below skill 0.5, two habits weaken, in proportion: raising guard in expectation of a quick, and taking an opening on a wind-up or recovery. At 0.2 each is taken about half as often as at 0.5.
- At 0.5 and above nothing changes. The 250 ms floor still holds for every skill.
- M1's balance tests that used `duel` use `duel-veteran`, with their assertions unchanged.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn veteran_usually_beats_an_ordinary_soldier() // balance: 0.5 v 0.2, 4000 fights: 0.5 wins at least 70% of all fights
#[test] fn ordinary_duel_is_neither_instant_nor_a_slog() // median 6 to 40 seconds
#[test] fn ordinary_guards_quicks_less_often()          // 100 seeds v an enemy that only uses quicks: Blocked count at 0.2 is at most 60% of that at 0.5
#[test] fn ordinary_misses_more_windups()              // 100 seeds v an enemy that only uses heavies: hits landed on that wind-up at 0.2 are at most 60% of those at 0.5
```

- [ ] **Step 2:** Run `cargo test -p sim --profile sim-test`. Expected: FAIL.
- [ ] **Step 3: Implement.** If 70% cannot be reached with these two habits alone, stop and report what was measured. Do not lower the number or change skill 0.5.
- [ ] **Step 4:** Run `cargo test -p sim --profile sim-test`, then `-p sandbox`. Expected: PASS.
- [ ] **Step 5: Commit** `feat: an ordinary soldier`

### Task 12: Outnumbered

**Files:** Modify `ai.rs`, `scenario.rs`, `crates/sim/tests/balance.rs`

**Interfaces:**
- Produces: scenarios `one-v-three` (all level 1; the lone fighter skill 0.5, the three `ORDINARY_SKILL`), `champion-v-twenty` (level 9 skill 0.8 v twenty level 1 at `ORDINARY_SKILL`), `still-v-three` (`one-v-three` with a lone fighter that only guards and turns; tests and batch only)

**Behavior**
- A fighter with two attackers on its guard still counters from a block. Today each new blow restarts its wait, so it may never answer (M1's review).
- Fighters prefer an open spot around a shared target, aiming for its sides and back.
- **Fear, not turn-taking:** when a target has at least 4 times a fighter's points, that fighter uses `HangBack` just outside the target's heavy reach. They commit when the target is broken, recovering, under 25% stamina or facing away, or when at least 3 allies are also within 3 meters. This is a small stand-in until full nerve arrives with the ford. Amended during the build: at most two AI soldiers attack a feared target at once, openings included (M2 milestone file).

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn three_equals_surround()                 // within 5 s, attackers span more than 180 degrees around the target
#[test] fn standing_still_against_three_loses()    // still-v-three: lone fighter wins under 3%
#[test] fn moving_beats_standing_still()           // AI in one-v-three wins at least 3 times as often as still-v-three
#[test] fn champion_beats_a_few_but_can_lose()     // v 5 recruits: at least 90%; v 20: 20% to 80%
#[test] fn recruits_hang_back_from_a_fresh_champion() // one recruit alone: HangBack
#[test] fn equals_do_not_hang_back()
#[test] fn counters_from_a_block_against_two()      // two attackers on one guard: the guard's owner starts an attack within 5 s
```

- [ ] **Step 2:** Run `cargo test -p sim --profile sim-test`. Expected: FAIL.
- [ ] **Step 3: Implement.** If the v 20 result stays outside its range, record the measured break-even count and raise it with the owner: it means the points guess in the design needs correcting.
- [ ] **Step 4:** Run `cargo test -p sim --profile sim-test`. Expected: PASS, including the earlier duel tests.
- [ ] **Step 5: Commit** `feat: outnumbered fights`

### Task 12A: The shove

**Files:** Modify `tuning.rs`, `content/tuning.ron`, `command.rs`, `fighter.rs`, `bodies.rs`, `combat.rs`, `ai.rs`, `crates/sim/tests/balance.rs`, `crates/view/src/input.rs`, `figure.rs`, `overlay.rs`, `feel.rs`

**Interfaces:**
- Produces: `AttackKind::Shove`; `Command.shove_pressed: bool`; `RawInput.shove_down: bool` (F) and `PadInput.shove_down: bool` (X, Bevy's `GamepadButton::West`); `Fighter.pinned_left: u16`, `Fighter.pin_immune_left: u16`; `Event::Pinned { who, by }`; `Event::ShoveResisted { who, by }` for a shove that connects while the target cannot be pinned again; poses for shoving and for being pinned
- **Split:** `sim` files, `sim` tests and Steps 1 to 3 are part 3. `view` and `sandbox` files (with `apps/sandbox/src/log.rs`, `main.rs` and `sound.rs`) and Steps 4 and 5 are part 4. Part 3 makes only the edits to them that a new variant or field forces, so it compiles.
- Tuning: `pin_steps` 60 (slider from 0, which switches the shove off), `knockback_distance` 1.5 m over `knockback_steps` 10 (30 and no knock until Mitchell played it on 2026-12-29), `pin_immune_steps` 90, and

| AttackTuning | windup | active | recovery | reach | arc_deg | guard_damage | health_damage | stamina | max_targets |
|---|---|---|---|---|---|---|---|---|---|
| shove | 10 | 3 | 20 | 1.0 | 70 | 0 | 0 | 15 | 1 |

Its `block_recoil` and `block_stagger` are 0.

**Rules**
- A shove that connects knocks the target straight back and pins it for `pin_steps`: it cannot walk, turn or dodge. It can still attack and guard in the direction it faces. A wind-up already started continues.
- It works from any side, through guard, and at any level difference. `stat_mult` does not change it. Dodging avoids it as it avoids a blow.
- When a pin ends, the target cannot be pinned again for `pin_immune_steps`.
- A shove that connects with a target that cannot be pinned yet does nothing but report `ShoveResisted`.
- A press is remembered for `press_memory_steps`, as an attack's is. Too little stamina flashes the bar.
- It is not a blow: no `Hurt`, `Blocked` or `Staggered`, and no block recoil. A hit that interrupts a wind-up interrupts a shove's too.
- The AI shoves when an ally is placed to strike the target's side or back. Alone against one enemy it does not. Fighters in `HangBack` also commit when the target is pinned.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn shove_pins_without_damage()              // Pinned; health and guard unchanged; target cannot walk, turn or dodge for `pin_steps`
#[test] fn shove_pins_a_guarding_champion()         // level 1 on level 9
#[test] fn pinned_fighter_can_still_strike_and_guard_forward()
#[test] fn pinned_guard_does_not_cover_the_back()   // an ally's quick from behind: Hurt, no Blocked
#[test] fn cannot_be_pinned_again_at_once()         // second shove 10 steps after the pin ends: no Pinned, one ShoveResisted
#[test] fn dodge_avoids_a_shove()
#[test] fn ai_does_not_shove_alone()                // 100 seeds of `duel`: no Pinned
#[test] fn shoving_helps_recruits()                 // champion-v-twenty, 400 seeds: recruits win more often than with pin_steps 0
```

- [ ] **Step 2:** Run `cargo test -p sim --profile sim-test`. Expected: FAIL.
- [ ] **Step 3: Implement.** Task 12's tests must still pass, including the champion's results against 5 and 20. If they do not, report by how much and ask; do not adjust them quietly.
- [ ] **Step 4:** Add the input (F, and X on a controller), the poses, a yellow ring at the feet for as long as `pinned_left` is above zero, a grey puff on `ShoveResisted` and a dull thump for `Pinned`. The ring and puff are always drawn, not an overlay that can be switched off. A press shorter than a step still shoves, as in Task 8. Red first: `f_shoves`, `x_on_the_pad_shoves`, `a_short_press_still_shoves`, `resisted_shove_has_a_puff_and_no_thump`. The fight log records the shove button and both events.
- [ ] **Step 5:** Run `cargo test -p sim -p view --profile sim-test`. Expected: PASS.
- [ ] **Step 6: Commit** `feat: the shove`

### Task 12B: Waking as an ally

**Files:** Modify `apps/sandbox/src/session.rs`, `apps/sandbox/src/main.rs`, `apps/sandbox/src/log.rs`, `crates/view/src/input.rs`, `crates/view/src/draw.rs`, `crates/view/src/figure.rs`

**Interfaces:**
- Produces: `Session.wake_as_ally: bool` (on by default, with a panel switch)

**Behavior**
- When the controlled fighter falls, the camera stays on the body for 60 steps, then moves to the nearest standing ally and the player controls them. Equal distances go to the lowest id.
- The ally is chosen when the 60 steps end, not when the player falls. Until then the AI controls everyone.
- A gold arrow with a dark outline is over the controlled soldier's head in every fight. Nobody has one while watching.
- The view slides to the new body over 20 steps (a third of a second). It does not jump. Tab slides the same way.
- If no ally stands, or the switch is off, the sandbox watches, as in Task 9.
- Anything held at the moment of death must be released and pressed again before it counts.
- This only changes who is controlled, like Tab. It adds no rule to `sim`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn falling_wakes_the_nearest_ally()             // after 60 steps, not before; same side
#[test] fn an_ally_who_falls_while_waiting_is_skipped()
#[test] fn falling_alone_still_watches()                // Task 9's fallen_player_becomes_a_watcher also still passes
#[test] fn switch_off_watches_instead()
#[test] fn held_buttons_do_not_carry_to_the_new_body()
#[test] fn restart_returns_to_the_first_body()
#[test] fn arrow_is_over_the_controlled_soldier_only()  // view: none while watching
#[test] fn view_slides_to_a_new_body()                 // view: part way after 10 steps, there after 20
```

- [ ] **Step 2:** Run `cargo test -p sandbox -p view`. Expected: FAIL.
- [ ] **Step 3: Implement.** Expected afterwards: PASS.
- [ ] **Step 4: Check by hand.** Fall as a recruit in `champion-v-twenty`. Expected: a moment on your own body, then you are the next soldier and can tell which one.
- [ ] **Step 5: Commit** `feat: wake as an ally when you fall`

### Task 13: Five hundred soldiers

**Files:** Modify `scenario.rs`, `ai.rs`, `bodies.rs`, `apps/batch/src/main.rs`, `crates/view/src/draw.rs`, `bars.rs`, `input.rs`, `apps/sandbox/src/main.rs`

**Interfaces:**
- Produces: scenario `crowd-500` (250 v 250, five ranks a side, levels 1 to 3, soldiers at `ORDINARY_SKILL`, champions at 0.8, a level 9 champion on each side, player in the front rank); `batch --timing`

- [ ] **Step 0: Fix KI-20261229-a,** red first: `lower_is_in_front_for_any_ids`, `layer(0.0, FighterId(0)) > layer(1.0, FighterId(499))`. Bars and the arrow follow the same order. Move the issue to `docs/known-issues/resolved/`.
- [ ] **Step 1: Add `--timing`,** which prints mean, 99th percentile and worst step time in milliseconds over the first 60 seconds of a fight.
- [ ] **Step 2:** Run `cargo run --release -p batch -- --scenario crowd-500 --timing`. Expected: 99th percentile at or under 8.3 ms.
- [ ] **Step 3: If it is over,** profile first, then fix the largest cost. `nearest_enemy` looks at every fighter for every fighter (0.96 ms a step at 500, measured in M1), so it is the first suspect. Allowed: reuse buffers, reduce grid queries, reconsider AI less often far from the player. Not allowed: different combat rules for distant soldiers. Results must still repeat exactly.
- [ ] **Step 4: Add a frame-time readout** to the panel and zoom at 2x, 3x and 4x on the mouse wheel and the d-pad's up and down, red first: `zoom_stays_between_two_and_four`. Pixels stay square at every zoom. Run `cargo run --release -p sandbox` with `crowd-500`. Expected: a steady 60 frames per second while fighting is under way.
- [ ] **Step 5: Record** the measurements in `docs/playtests/02-crowd.md`.
- [ ] **Step 6: Commit** `feat: 500-soldier scenario and timing`

### Task 14: Crowd playtest and the stop rule (owner)

**Files:** Modify `docs/playtests/02-crowd.md`

- [ ] **Step 1: The owner plays** the sheet in `docs/playtests/02-crowd.md`: `duel`, `duel-veteran`, `one-v-three`, `champion-v-twenty` (as the champion, then as a recruit), `champions` again, and `crowd-500`, answering:
  1. In 1 v 3, did moving well matter more than swinging well?
  2. Did plowing through recruits feel great, and could carelessness still kill you?
  3. As a recruit facing the champion, what did you do that helped, and did shoving matter?
  4. When you fell and woke as someone else, what did you want to do next?
  5. In the big fight, could you find yourself and tell what was happening?
- [ ] **Step 2: Apply the first stop rule.** Ask directly, after the duels, whether the duel is still fun next to the crowd. Continue only if the owner finds **both** fun. If not, tune and repeat, or revisit section 4 of the design together.
- [ ] **Step 3: Commit** `docs: crowd playtest results`
- [ ] **Step 4: Write the next plan** (the first three troops, `docs/specs/2026-12-29-basic-troops-design.md`) using what was learned. Relics and magic wait for First command's stop rule.

---

## Spec coverage

| Design section 9 item | Where |
|---|---|
| Scenarios: duel, 1 v 3, champion v 20, two champions, 500 | Tasks 7, 12, 13 |
| Take control of anyone, watch, pause, slow, step, restart | Tasks 8, 9 |
| Wake as the nearest ally | Task 12B |
| The shove (section 4) | Task 12A |
| Live tuning, save, reload | Tasks 2, 9 |
| Overlays: reach, guard, stamina, AI intent | Tasks 8, 9 |
| Batch fights and comparing two tunings | Task 7 |
| Placing custom soldiers, relics, classes, gear, races, content reload | Later plan (build step 5) |
| The first three troops | Next plan (build step 3) |
| First command | Later plan (build step 4) |
| Ford, orders, nerve, terrain, vision | Later plan (build step 6) |
| 40 v 40 and support roles | Later plan (build step 7) |
| Replay files, role-swap balance check | Later plan (build step 8) |
