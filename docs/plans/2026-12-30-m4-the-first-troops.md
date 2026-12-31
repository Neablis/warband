# Plan: M4, the first troops

Milestone: `docs/milestones/M4-first-three-troops.md`. Design, which holds every number:
`docs/specs/2026-12-29-basic-troops-design.md`. Mitchell asked on 2026-12-30 for it to be built after M3,
on Claude's recommendations. Each part branches from the one below; part 1 branches from M3's top part.

The roles and questions being built, from the class guide:

| Class | Role | The player's question | Should never |
|---|---|---|---|
| Shield | Hold ground, protect others | Where is it about to give way? | Be the best killer |
| Warrior | Break guards, cause chaos | Where can I get in, and can I get out? | Ignore being surrounded |
| Archer | Punish the exposed | Where is the angle, and who is exposed? | Win up close |

| Part | Theme | At the end |
|---|---|---|
| 1 | Types as data | Shields and warriors fight each other; old fights are unchanged |
| 2 | Arrows, the rules | Tests only: arrows fly, are stopped, dodged and blocked |
| 3 | Archers think | Archers shoot, hold fire for friends and back away |
| 4 | Orders | Hold, advance, fall back, hold fire, fire anyway |
| 5 | Seen and heard | Three types told apart at a glance; arrows with shadows |
| 6 | Played | You can be each type and give each order |
| 7 | The triangle | The grid is measured and tuned; the playtest sheet is ready |

Riskiest: part 2, which adds a step to the order of a fight. It gets the extra review.

### Part 1: types as data (`content/classes.ron`, `crates/sim/`)

- `classes.rs`: a class is health, guard, guard angle, whether its guard stops arrows, walking speed, damage
  of each attack, whether it has a heavy, an optional bow, and a default habit. Values: the design's section 8.
  The level 1 fighter of `tuning.ron` is the warrior, and anything a class leaves out comes from there.
- Scenario groups take `class`, which M3 made a field that accepts only `Fighter`. `Fighter` stays, as the
  warrior, so old files load. Habits are shared behaviors chosen by data: no `if` on a class's name.
- The Hold habit: stay in line, face the nearest threat, guard while threatened, do not chase.
- Red first: M3's golden hashes unchanged; a shield's guard takes three warrior heavies to break and more
  than six quicks; an archer has no heavy; a shield does not follow an enemy that walks away.

### Part 2: arrows, the rules (`crates/sim/src/projectile.rs`)

- One general projectile: position, height, speed, what stops it, what it does where it lands. Stored in the
  world in firing order, hashed only when there are any.
- Bow: 2.5 s a shot, half of it a visible draw; 25 health; 5 from a guard that stops arrows; flat 20 m at
  30 m/s; arcing 12 to 40 m in 1.2 s with scatter 1.2 m at 30 m; 20 arrows; no shooting while moving.
- `friendly_damage`, 0.5, in the tuning file. Melee still never hurts a friend.
- Order in a step: arrows move after bodies and land with the blows, so neither side gains by list order.
- Red first: a flat arrow stops at the first body, friend or enemy; it does not pass through a body between
  two steps; an arcing one hits only where it lands; a dodge avoids it; a shield's guard stops it from the
  front and not from behind, and a warrior's guard does not; a friendly arrow does half and does not
  stagger; the 21st shot does nothing; the same seed gives the same fight.

### Part 3: archers think (`crates/sim/src/ai.rs`)

- The Shoot habit: the most exposed enemy in range, flat when the lane is clear and arcing when not. Holds
  fire with a friend in the lane, or within two scatter widths of the aim point; then looks for another
  target, then a clear spot. Backs away behind friends when an enemy is close.
- Archers aim one or two ranks into a crowd in contact with friends, as the design's geometry check found.
- Reaction rules are the same as everyone's: it aims at what it saw. Lane checks use the grid, not everyone.
- Red first: no flat shot with a friend in the lane; an archer never shoots someone who is behind a facing
  shield when an exposed enemy is in range; an archer retreats toward friends, not away from them.

### Part 4: orders (`crates/sim/src/orders.rs`)

- Hold here, advance, fall back; for archers, hold fire or fire anyway. One goes to every soldier of one
  type on one side. An order outranks a habit. Orders are given through the command type both sides share.
- Friendly hits are counted for the whole-battle report.
- Red first: a held warrior does not chase; fall back moves toward the side's own edge, facing the enemy;
  "fire anyway" shoots with a friend in the lane and "hold fire" never shoots.

### Part 5: seen and heard (`crates/view/`)

- Silhouettes told apart at 16 pixels by shape before color: a tall shield, a two-handed weapon, a bow and a
  bare head. Side color as now. Arrows with a shadow that shows height; the draw is visible; a shot, a hit on
  a shield and a hit on a body sound different. A small mark over an archer who is holding fire.
- Pictures of every type, by M3's command, go in the PR.

### Part 6: played (`crates/view/src/input.rs`, `apps/sandbox/`)

- As an archer: hold attack to draw, let go to shoot, Q (d-pad left) switches flat and arcing. An aim line for
  flat, a landing ring for arcing. Guard during the draw cancels it, as a feint does.
- Orders: keys 1, 2, 3 pick shields, warriors or archers; then Z hold, X advance, C fall back, G hold fire or
  fire anyway. Also buttons in the panel. On the controller, panel only for now.
- The editor's groups gain a class. Tab moves between types.
- Red first: a press held through a restart does not shoot; keys do nothing while typing in a panel.

### Part 7: the triangle (`content/scenarios/`, `crates/sim/tests/balance.rs`, `docs/playtests/03-troops.md`)

- Scenario files for the design's tests 2 to 5, run with M3's batch and whole-battle report. **Tune only the
  design's starting values, one at a time, and write down each change with its before and after.** If a
  target cannot be met by numbers, stop and record it: a rule change is Mitchell's.
- The results go in a table with their ranges, and in the sheet **after** the questions that ask Mitchell to
  predict them.
