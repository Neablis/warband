# The sound of the ground

`ambience.ron` lists loops that play together, under the music. Each is as loud as there is ground of
its kind around the middle of the view, so a river swells as you come to it and a wood fades as you
leave. Adding one needs no code: put a loop here, add a line to `beds`, credit it in `CREDITS.md`.

| Field | Says |
|---|---|
| `from` | `Ground([...])`, the kinds of tile it is the sound of, or `Battle` |
| `plenty` | how much is enough for full loudness: for ground, its share of what is in earshot, 0 to 1. For `Battle`, the blows that bring it half way |
| `volume` | 0 to 1 |

## What keeps it from being too much

Three layers, each with its own slider: **music**, **surroundings** and **battle**.

- **Kinds of ground share.** River, trees and wind at once are no louder together than one alone.
- **The ground sinks under the fighting**, to `melee` of itself in the fiercest, and comes back after.
- **Only the nearest blows are heard by themselves**: three of a kind and twelve in all, with room kept
  over for your own, and each quieter the more there are. Your own are always at full loudness.
- **The rest are one roar.** Blows too far or too many feed the `Battle` loop instead. A duel has none.
- **Earshot is half as far again as the corner of the view**, so zooming out hears more.

The numbers for blows are at the top of `crates/view/src/sound/mod.rs`, and for distance at the top of
`crates/view/src/audio.rs`.

## Hear it with no speakers

```bash
cargo run --release -p view --example listen -- terrain-river-bridge 45 out.wav
```

It fights the scenario with nobody at the controls and writes what the speakers would play, and each
layer alone beside it. Measure one with `ffmpeg -i out.music.wav -af ebur128 -f null -`. It also says how
many samples were too loud for the speakers, which should be none.
