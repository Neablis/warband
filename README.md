# Warband

**A single-player, top-down, 16-pixel warband simulator, where what you do in battle decides who you
become.**

![Blue shields, warriors and archers holding a ring against a larger red army, with the order bar for three squads along the bottom](docs/images/battle.png)

You are one body in a living chain of command. Fight in the line as a soldier, lead a squad from inside
it, or step back and command the whole army. Every soldier on the field follows the same rules you do,
and you can take control of any of them.

> **Where it stands:** the **combat sandbox** is playable today. It is the testing ground that has to
> prove fighting and commanding are fun before the game around them is built. Careers, the world and its
> wars are [designed](docs/specs/2026-12-29-warband-game-design.md), not built.
> See [what works now](#what-works-now).

**Contents:** [Quick start](#quick-start) · [Three ways to fight](#three-ways-to-fight) ·
[How combat works](#how-combat-works) · [Controls](#controls) ·
[Scenarios to try](#scenarios-to-try) · [Make your own battle](#make-your-own-battle) ·
[Run a thousand fights](#run-a-thousand-fights) · [How it is built](#how-it-is-built) ·
[Roadmap](#what-works-now)

## Quick start

You need macOS, or Debian or Ubuntu Linux, and [Node](https://nodejs.org) 24 or newer.

```sh
git clone https://github.com/Neablis/warband.git
cd warband
scripts/setup.sh     # installs what is missing, Rust included; safe to run again
make play            # one champion against ten recruits
```

The first build compiles the Bevy engine, so it takes a few minutes. Later ones are quick.

The fight waits for your first key or click. Move with `W A S D`, aim with the mouse, left click to
strike, hold `Shift` to guard. Press `R` to fight again.

## Three ways to fight

### 1. As one soldier

![A champion ringed by recruits, who hang back out of reach](docs/images/champion.png)

You control one body: its feet, its facing, its guard. Here a level 9 champion is ringed by ten recruits.
They are not politely taking turns. They hang back because they are afraid.

```sh
make play SCENARIO=champion-v-ten
```

### 2. Inside a squad

![A small squad inside a white ring, with attackers closing from several sides](docs/images/hold-the-ring.png)

Six of you hold a ring against fourteen. Time only counts while no enemy stands inside it, so chasing a
beaten enemy out of the ring can lose you the ground. An AI commander gives the other squads their
orders, and the red army has a commander of its own.

```sh
make play SCENARIO=chain-1-hold-the-ring
```

### 3. From the command seat

![The command seat: shields advancing, warriors engaged and archers firing at will](docs/images/command-seat.png)

Press `Q` to leave your soldier and command squads instead. Click a squad's card, click an order, or drag
a line on the ground to set its place, width and facing. Press `Q` again to go back into the fight.
Your orders stand while you are away.

![The order bar: order, formation and shield wall buttons above a card for each squad](docs/images/order-bar.png)

Each card shows who is still standing, the order they are following, their health (the bar) and their
morale (the square). Buttons only appear for squads that can use them: shields get a shield wall, archers
get fire at will.

```sh
make play SCENARIO=company-practice     # learn the orders; nobody attacks until you do
make play SCENARIO=company-mixed        # now it counts: 14 of yours against 26
```

### And it scales

| 46 against 81, zoomed out | 250 a side |
|---|---|
| ![A wide view of a battle line with archers behind both sides](docs/images/army-zoomed-out.png) | ![Hundreds of soldiers packed along a battle line under arrow fire](docs/images/five-hundred.png) |
| `make play SCENARIO=chain-3-the-army` | `make play SCENARIO=mixed-500` |

## How combat works

One set of rules covers a duel and a battle line. No troop type has a hidden bonus against another.

**Every attack has an answer.**

| This | Beats | Because |
|---|---|---|
| Quick attack | Heavy attack | It lands first, and a clean hit knocks the target out of step |
| Guard | Quick attack | A blocked quick leaves the attacker open |
| Heavy attack | Guard | It tears guard down, and rocks whoever blocks it |
| Dodge | Heavy attack | The long wind-up gives you time to step away |
| Shove | A standoff | It does no harm but pins their feet, so a friend can reach their side |

**Three troop types counter each other through how they work.** The last column is from 200 AI fights
of ten against ten, run while writing this page:

| Type | Beats | Why | Won |
|---|---|---|---:|
| **Shield** | Archer | Its guard stops arrows | 100% |
| **Archer** | Warrior | It hurts them before they arrive | 73% |
| **Warrior** | Shield | Heavy attacks wear down a slow wall | 100% |

Two counters at 100% is more one-sided than intended, and is
[a known tuning problem](docs/plans/2026-12-31-scenario-win-rate-audit.md).

**A few rules that change how you play:**

- **Guard covers your front only.** Against several enemies, where you stand matters more than how you
  swing.
- **Breath is the real limit.** Attacks, dodges and blocks cost stamina, and moving fast gives none back.
  It is what eventually stops a hero.
- **Running away means turning your back.** Walking backwards is half speed.
- **Nerve decides who holds.** Losses and frightening enemies make soldiers hesitate, hang back or run.
- **Arrows are real objects.** A flat shot hits the first body in its way, friend or enemy. An arcing shot
  clears your own line but scatters. Archers hold fire when a friend is at risk, unless you tell them not
  to.
- **Falling is not the end.** You wake as a nearby ally and fight on.

## Controls

The **Controls** tab in the game always shows the keys for the soldier and device you are using.
Xbox, PlayStation and Nintendo controllers are supported, though controller play is less tested.

| As a soldier | Does |
|---|---|
| `W A S D`, mouse | Move, face |
| Left click | Quick attack (archer: flat shot) |
| Right click | Heavy attack (archer: hold for an arcing shot) |
| `Shift` | Guard |
| `Space` | Dodge |
| `F` | Shove |
| `Tab` | Take the next fighter |
| `Q` | Go to the command seat |

| In the command seat | Does |
|---|---|
| Click a squad, or `E` | Select it, or the next one |
| Right click ground | Send the squad there |
| Left drag | Draw its line: place, width, facing |
| `X` `C` `B` | Advance, fall back, charge |
| `F` | Line, wedge or column |
| `G` / `H` | Archers' fire / shield wall |
| `Enter`, `Alt`+click | Step into a soldier |
| `Q` | Back to your soldier |

| Any time | Does |
|---|---|
| `P`, then `N` | Pause, then go one step at a time |
| `-` / `=` | Slower / faster |
| `R` / `T` | Same fight again / with a new seed |
| `V` | Just watch |
| `O` | Show reach, guard arcs and other debug helpers |
| Mouse wheel | Zoom |

## Scenarios to try

Play any of these with `make play SCENARIO=<name>`, or pick one from the **Scenarios** panel in the game.

| Name | What it asks of you |
|---|---|
| `duel` | Learn to strike, guard and dodge against a weak opponent |
| `duel-master` | Lose to someone better, and work out why |
| `one-v-three` | Keep moving, because standing still gets you surrounded |
| `archers-v-charge` | Five archers, eight warriors running at you |
| `shields-guard-archer` | Three shields keep one archer alive against ten |
| `company-archers-hold` | The starting line is too narrow. Widen it before they arrive |
| `company-shield-archer` | The attack comes round your flank, so turn to meet it |
| `chain-1-hold-the-ring` | Battle 1: follow orders as one soldier, six against fourteen |
| `chain-2-guard-the-archers` | Battle 2: lead the shields from inside, 18 against 36 |
| `chain-3-the-army` | Battle 3: command the army, 46 against 81 |
| `mixed-40` | A full battle line, 40 a side |

All of them are in [`content/scenarios/`](content/scenarios).

## Make your own battle

<img align="right" width="300" src="docs/images/editor.png" alt="The Editor tab, with a group of four level 5 shields open">

**In the game:** open the **Editor** tab, add groups, and set their type, level, skill, place and shape.
Save it and it joins the Scenarios list.

**As a file:** a scenario is a short text file. Save this as `content/scenarios/last-stand.ron`:

```ron
// Five hold against a wedge of recruits.
(
    version: 1,
    groups: [
        (id: "veterans", side: Blue, count: 2, class: Shield,
         levels: [5], order: Some(Hold), at: (-3.0, 0.0)),
        (id: "bows", side: Blue, count: 3, class: Archer,
         levels: [3], order: Some(Hold), at: (-7.0, 0.0),
         shape: Line(ranks: 1, spacing: 1.6)),
        (id: "recruits", side: Red, count: 5, class: Warrior,
         order: Some(Advance), at: (10.0, 0.0),
         shape: Wedge(spacing: 1.2)),
    ],
    player: Some((group: "veterans", slot: 0)),
)
```

```sh
make play SCENARIO=last-stand
```

Positions are in metres. Change the file while the game is open and it picks up the edit.

<br clear="right">

Things to try:

| Change | To |
|---|---|
| Use another formation | `Line(ranks: 2, spacing: 1.2)`, `Column(files: 5, spacing: 1.2)`, `Wedge(spacing: 1.2)`, `Ring(radius: 6.0)` or `Scatter(spacing: 2.0)` |
| Mix levels in one group | `levels: [1, 2, 3]` |
| Hide a champion in the ranks | `except: [(slot: 2, level: 9, skill: (0.8, 0.8))]` |
| Limit an archer's arrows | `arrows: Some(6)` |
| Win by holding ground | `objective: HoldGround(center: (0.0, 0.0), radius: 7.0, hold_steps: 1800)`, beside `groups` (60 steps are a second) |

Damage, stamina, speeds and the rest are in [`content/tuning.ron`](content/tuning.ron).

## Run a thousand fights

Is that battle fair? `batch` fights it without graphics and counts. Ask about the battle above:

```sh
cargo run --release -p batch -- --scenario last-stand --fights 200 --seed 1
```

```text
last-stand: 200 fights from seed 1
tuning                      content/tuning.ron
blue wins                108 (54.0%, 47 to 61)
red wins                  92 (46.0%, 39 to 53)
draws                         0 (0.0%, 0 to 2)
  no blows 20 s               0 (0.0%, 0 to 2)
  time up                     0 (0.0%, 0 to 2)
median seconds                            17.5
fights/second                              732
```

Close to even. (`fights/second` depends on your machine.) Add a sixth recruit and Blue wins only 23%.

More questions to ask it, each added after `cargo run --release -p batch --`:

| Question | Options |
|---|---|
| Who carried the battle? | `--scenario mixed-40 --fights 50 --seed 1 --battle` |
| Does a reckless player survive? | `--scenario one-v-three --fights 200 --seed 1 --player-policy reckless` |
| What did my tuning change do? | `--scenario mixed-40 --fights 50 --seed 1 --compare my-tuning.ron` |
| Can a script read the answer? | `--scenario duel --fights 100 --seed 1 --format json` |
| What can I run? | `--list-scenarios` |

<img align="right" width="300" src="docs/images/run-many.png" alt="The Run many tab, showing win rates for 400 duels and buttons to play the closest, shortest, longest or most surprising">

**The same seed gives the same fight, every time**, on the same build. So a strange result can always be
watched again.

The game's **Run many** tab does the same job with buttons. It can then play you the closest fight, the
shortest, the longest, or the biggest upset.

Every fight you play is also logged. To read an account of your last one:

```sh
cargo run --release -p sandbox -- log
```

<br clear="right">

## How it is built

Rust and [Bevy](https://bevy.org), with one firm wall: **the rules know nothing about the engine.**

```text
 content/        scenarios and tuning, as data
     |
     v
 crates/sim      every rule: combat, nerve, orders, soldier AI. Plain Rust, no Bevy
     |
     +------------------------+
     v                        v
 crates/view              apps/batch
 drawing, sound, input    thousands of fights, no graphics
     |
     v
 apps/sandbox             what you play today
```

- **Players and AI use the same commands.** Nothing is possible, or forbidden, only because a person is
  holding the controls.
- **Everything is repeatable.** Fights advance in fixed steps and draw all their luck from one seed.
- **Better fighters choose better; they do not react faster.** No AI answers what it sees in under
  250 ms, so you lose to judgement, not reflexes.
- **Content must earn its place.** It is tested, run in bulk, then played. Only what is fun goes into the
  game.

The reasons are in the [architecture decisions](docs/architecture).

## What works now

| Working in the sandbox | Designed, not built yet |
|---|---|
| Duels, crowds and battles of up to 500 | Terrain: fords, height, chokepoints |
| Shields, warriors and archers | Clerics, mages and relics |
| Squads, orders, formations, the command seat | Careers, promotion, reputation |
| AI commanders in the three chain battles | Hiring and outfitting between battles |
| Scenario editor, bulk runs, fight logs | A world whose wars run with or without you |

The chain battles are played one at a time for now: survivors do not yet carry over from one to the next.

- [Roadmap](TODO.md) and [milestones](docs/milestones/README.md)
- [Where the work is right now](docs/STATUS.md)
- [The full game design](docs/specs/2026-12-29-warband-game-design.md)
- [Known issues](docs/known-issues/README.md)

## Working on it

```sh
scripts/setup.sh --check                   # what this machine is missing; changes nothing
make                                       # list the shortcuts
make shot SCENARIO=mixed-40 STEP=500       # save a picture of one moment to target/shot.png
cargo test --profile sim-test -p sim       # test the rules
node scripts/lint.mjs                      # every check that needs no Rust
```

Start with [AGENTS.md](AGENTS.md), the operating manual for people and agents alike. To work from a cloud
session, see [docs/guidelines/cloud.md](docs/guidelines/cloud.md).
