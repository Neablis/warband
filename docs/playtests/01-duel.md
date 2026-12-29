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

1. When you lost, did you know why?
2. Could you see attacks coming in time to answer them?
3. Did controls ever do something you didn't intend?
4. Did you use guard, dodge, heavy and feint, or did one answer everything?
5. Did you want another round?

## Answers

None yet.
