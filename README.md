# Warband

**Start anywhere in the chain of command. Earn your place in it.**

Warband is a single-player, top-down, 16-pixel warband simulator set in a classic fantasy
world that keeps fighting with or without you. Begin as a raw recruit taking orders, a
mercenary leader with a company to keep alive, or a noble with money and no experience.
What you do in battle — obey, exceed, or refuse — decides who you become.

![A generated river battlefield, with two companies facing each other across a bridge](docs/media/river-bridge.png)

> **Playable today:** the combat sandbox. The full career and overworld are still being
> built, milestone by milestone, and every system is proven in real fights before it is
> allowed into the game.

## One battle, three seats

The same fight plays completely differently depending on where you stand in it:

- **As a soldier**, you receive orders. Follow them and fight stronger, ignore them and do
  something great, or fail and answer for it. Your guard, stamina, nerve, and the soldiers
  beside you are what keep you alive.
- **As a squad member**, you lead one squad from inside it: place the formation, call the
  advance or the fallback, hold the ring, guard the archers.
- **As the army commander**, you never touch a soldier. You read the ground, move squads,
  commit the reserve, and watch an adaptive enemy commander try to out-think you.

![Commanding squads in a chained battle at overwhelming odds](docs/media/command.gif)

Orders are a language, not a script. Squads hold rank, advance, fall back, charge, form a
shield wall, hold fire or loose at will — and the AI commander speaks exactly the same
language you do. Nobody gets private rules for being the player, or for being the computer.

## The ground is a weapon

Battlefields are generated from the kind of place the fight happens in — a beach
landing, a dwarf city, an elf forest, a marsh crossing, a snow pass, desert ruins, a
harbor town, a canyon, a volcanic field where demons would feel at home. Rivers do not
all run the same way, either: one may cut straight across the field, bend in at the top
and out the side, end in a forest, or open into a lake, with one bridge or two and the
armies deployed to match. Mud slows you, deep water stops you, walls and trees give
cover, high ground extends a bow's reach. Troops path around obstacles as companies, not
as a traffic jam, and the field remembers the fight: churned earth, and blood that
builds gradually — a scratch barely marks the grass, one death leaves a small pool, and
a killing ground soaks and connects into one.

![Rivers running across the field and bending out the side, armies deployed to match](docs/media/river-courses.jpg)

![Troops fighting across generated terrain](docs/media/terrain.gif)

Hand-built pieces of landscape drop into the generated fields where they fit: a
lumberjack camp at the forest edge, a walled village with a gate, a castle courtyard, a
wizard's tower, a watermill, a ruined watchtower, a drowned chapel in the marsh. They
rotate, mirror, and re-skin to the country around them, and they are seasoning, not
garnish on every plate — sometimes a forest is just a forest, and sometimes the walled
town also has a wizard's tower. A few special places are hand-authored whole. Ordinary
fields are generated, sized to the armies fighting on them, and checked before the first
soldier spawns: crossings exist, spawns are legal, the objective can be reached.

![Generated fields plain, with a walled town, and with hand-built pieces combined](docs/media/landscape-blocks.jpg)

| River ford | Forest | Town | Mountain pass |
|---|---|---|---|
| ![River ford](docs/media/river-ford.png) | ![Forest](docs/media/forest.png) | ![Town](docs/media/town.png) | ![Mountain pass](docs/media/mountain-pass.png) |

## Fighting that reads at 16 pixels

![A close fight: guard, stamina, and nerve decide it](docs/media/duel.gif)

- **Health, guard, stamina, nerve.** Guard absorbs blows from the front and breaks;
  blocking costs breath; moving fast gives none back. Nerve decides who holds, who
  hesitates, and who runs — and a rout is visible before it is total.
- **No reflex gap.** Better fighters choose better; they do not react faster than a person
  can. Quick attacks must be expected, not answered.
- **Troops counter by mechanism, not hidden bonuses.** Shields stop arrows and anchor a
  wall. Warriors break guards and cause chaos. Archers punish the exposed with flat shots
  that bodies stop, or arcing shots that scatter over the line. Friendly fire is real, so
  hold-fire is an order with teeth.
- **Champions are worth armies, until they tire.** Power doubles every two levels, but
  stamina does not grow. A famous fighter plows through recruits, then the crowd, the
  shoves, and their own breath bring them down.
- **Veterans steady the line.** Experience, leadership, and a carried banner project an
  aura: rookies nearby follow orders faster and hold their nerve longer. Lose the banner
  bearer and the line feels it.

## The troops

Three basic troops are in the sandbox today. Each is a job, not just a stat block: what
it counters, it counters by mechanism you can watch happen.

### Shield

The wall. A tower shield, a long spear and the widest guard arc on the field: arrows that would kill
anyone else thud into the shield for almost nothing, and a formed shield wall anchors —
it cannot simply be shoved aside, and there are no gaps to slip through. The spear pokes over the rim, and a
heavy thrust drives a man back. Slow, and not deadly alone; a shield's job is to be the place the enemy cannot go, so the archers
behind it can work. Fight one from the front and you are fighting the shield. Flank it,
break its guard, or make it move.

### Warrior

The breaker. Fastest on the field, with the heaviest blows: a warrior cracks guards,
shoves lines apart, and turns an ordered formation into a brawl. That speed is how a
warrior closes on archers before the arrows finish the job — but light armor means one
close flat shot can end the charge, and a shield wall that holds its nerve blunts the
first impact. Warriors win fights that become chaos, and lose fights that stay orderly
against them.

### Archer

![Archers loosing an arcing volley over their shield line, then drawing flat as warriors close](docs/media/archer.gif)

The punishment. Two shots, two skills: a flat shot is fast and deadly but bodies stop
it, so it needs a lane; an arcing shot clears the line and scatters, so it needs a
crowd. Twenty arrows, then scavenging the field for spent shafts. Fragile in a melee and
slow to reload, an archer behind shields is the reason the other side has to move —
and an archer caught in the open is the reason shield walls advance.

### Coming soon: mage and cleric (M12, The lines)

The last two of the five basic troops arrive with the lines milestone, once abilities
(M9) and gear (M10) exist for them to stand on. The plan, in one line each: the **mage**
is artillery with a wind-up — devastating where it lands, helpless while it gathers, so
protecting or killing one becomes the battle's clock; the **cleric** keeps a line
fighting — restoring guard and breath to the soldiers beside them, not raising the dead
mid-melee, so a cleric extends a fight rather than erasing its cost. Both will follow
the same rule as everyone else: no private code, no hidden bonuses, counters by
mechanism.

## Built to be measured

Every fight is deterministic: the same seed gives the same battle. Scenarios are data, so
the fight you play is the fight the batch runner settles thousands of times headless.
Win-rate matrices, fun-evidence profiles, and scenario audits check that counters counter,
that no scenario is impossible, and that commanding well actually beats commanding
naively. The numbers can block a change; only playing it can approve one.

## Where it is, and where it is going

Warband is built in milestones, each polishing one aspect of the game to good before the
next begins. The early ones are done and playable in the sandbox; the rest is the road.

| Milestone | What it proves | State |
|---|---|---|
| M0 A window that opens | The tools and process work | Done |
| M1 The duel | One fight, one against one, is worth another round | Done |
| M2 The crowd | The same rules hold outnumbered, and at 500 soldiers | Done |
| M3 The instrument | Scenarios as data, fast batch verdicts, fun evidence | Done |
| M4 The first three troops | Shield, warrior, and archer counter by mechanism | Playable |
| M5 Ground rules | Guard, movement, stats, and nerve as data | Playable |
| M6 The company | One order language; command a squad, inhabit a soldier | Done |
| M7 First command | All three command levels, chained battles at overwhelming odds | Done |
| M8 Terrain | Generated battlefields where the ground matters | Playable |
| M9 Abilities, stats, and leveling | Abilities as data, XP, archetypes, fantasy races | Next |
| M10 Gear | Equipping a force, loot pools, manual shaping | Planned |
| M11 Career and the overworld | Travel, hire, equip, level, fight — the loop | Planned |
| M12 The lines | Mages and clerics arrive; 40 v 40 with all five troops | Planned |
| M13 Quick battles | Unwatched battles settled fairly in moments | Planned |
| Later | Ultimates, one war with both careers, factions and towns, legends | Vision |

The design behind the road: [the game design](docs/specs/2026-12-29-warband-game-design.md),
the [roadmap](TODO.md), and [where the work is right now](docs/STATUS.md).

## Try the sandbox

```sh
scripts/setup.sh   # installs what is missing, Rust included; safe to run again
make play          # champion against ten
make play SCENARIO=terrain-river-bridge
make play SCENARIO=chain-3-the-army
```

`make` alone lists the shortcuts. In the sandbox you can pick a scenario, generate a battle
from the same inputs the real game will use — locale, biome, river course, landscape
pieces, company sizes — or
open it with `--debug` for the fine-tuning controls.

## For developers

Architecture, invariants, how milestones are planned and reviewed, and how to run the
checks: **[DEVELOPING.md](DEVELOPING.md)**. The short version: every combat rule lives in a
plain-Rust simulation crate that never depends on the engine, players and AI use identical
commands, and content is data made of shared primitives — no class, relic, or skill gets
private code.
