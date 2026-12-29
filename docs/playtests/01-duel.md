# The duel

Two sittings. The build's sha and the command to start it go here when each is ready.

**First sitting build:** `1ee8a0e` (part 4, PR 11). From the repo:

```bash
git fetch origin && git switch --detach 1ee8a0e
```

```bash
cargo run -p sandbox
```

For the second fight: `cargo run -p sandbox -- duel-master`. The first key or click only starts the fight.

| Input | Action |
|---|---|
| WASD, mouse | Move, aim |
| Left click, hold | Quick attack, heavy attack |
| Right click | Guard. Pressed during your own wind-up, it cancels it as a feint |
| Space | Dodge the way you are moving, or backwards |
| R | Fight again |

Quicks beat heavies, guard beats quicks, heavies beat guard, and a dodge beats a heavy.

## First sitting: after part 4, about ten minutes

`duel`, then `duel-master`. Not there yet: sound, shake, sliders and pause.

1. When you lost, did you know why?
2. Could you see heavies coming in time to answer them?
3. Did the controls ever do something you didn't intend, or ignore you?

## Second sitting: everything, repeated until it is fun

`duel`, `duel-master`, then `champions`.

**Second sitting build:** `c0ed003` (the whole stack, PR 15). Pair the Xbox controller over
Bluetooth first. It is already built:

```bash
cd /Users/mitchelldemarco/Claude/Projects/warband/.claude/worktrees/agent-ab159d16d3a0230fe && CARGO_TARGET_DIR=/Users/mitchelldemarco/Claude/Projects/warband/.claude/worktrees/agent-a1b2d7024866b3475/target ~/.cargo/bin/cargo run -p sandbox
```

Add `-- duel-master` or `-- champions` for the other fights. After a fight, this reads its log:

```bash
cd /Users/mitchelldemarco/Claude/Projects/warband/.claude/worktrees/agent-ab159d16d3a0230fe && CARGO_TARGET_DIR=/Users/mitchelldemarco/Claude/Projects/warband/.claude/worktrees/agent-a1b2d7024866b3475/target ~/.cargo/bin/cargo run -p sandbox -- log
```

| Controller | Action |
|---|---|
| Left stick | Move |
| Right stick | Aim. Let go to face the nearest enemy |
| RB | Quick attack |
| RT | Heavy attack |
| LB | Guard. Pressed during your own wind-up, it cancels it as a feint |
| A | Dodge |
| Menu | Fight again |

Before the first real fight, pull RT once, then read the log: it should say `heavy button`.

1. When you lost, did you know why?
2. Could you see attacks coming in time to answer them?
3. Did controls ever do something you didn't intend?
4. Did you use guard, dodge, heavy and feint, or did one answer everything?
5. Did you want another round?

## Answers

### First sitting, 2026-12-29, build `1ee8a0e`

1. Knew why: "I believe so, i got countered with quick hits when winding up. Stamina never felt like a real resource since i could just spam and circle but that strategy didnt really pay off usually and i dont think will be as relevent when theres more people around"
2. Heavies: "Yes, pretty telegraphed, but blocking could feel a little wierd, maybe getting controller controls wired up early would be good, i think it would feel better with a controller"
3. Controls: "I felt a few times i tried to do a quick attack and was locked into a heavy, but i wasnt sure. Should we have more log auditing to review after fights so you can review my sessions easier?"

Open from this sitting: whether quicks are turning into heavies (not reproduced), and stamina not feeling like a limit (no
change asked for). The fight log and the controller were approved the same day and are in the second
sitting's build.

### Second sitting, 2026-12-29, build `c0ed003`, Xbox controller

"Controller felt good."

1. Knew why: "the enemy felt more efficient than me, they were always there blocking my lights, and getting in hits when i wind up heavy. I think right now the enemy is a bit too smart for the average soldier, but it felt good for a even fight, for a newbie just starting, who might have stronger people to back them up, or when your more seasoned and your stats+stamina is better and you can outlast a bit better."
2. Attacks in time: "Yes, but it was a bit too quick to re-act"
3. Controls: "No, controller felt much better"
4. What got used: "I think i forgot to guard, partly why i lost,"
5. Another round: "yes, but lets get back to building, much to do and the sandbox is a testing ground"

No number was changed with the sliders, so `content/tuning.ron` stands as built. Nothing was asked to
change before the close. For later: the current opponent is too sharp to be the ordinary soldier.

The fight logs (two duels, both lost) replay exactly. They show stamina running out under repeated
quicks, two trigger pulls swinging as quicks for lack of stamina, and no guard at all.

Asked whether the duel is fun enough to close M1, the same day: "Yes, it's fun"
