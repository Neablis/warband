# The soundtrack

`music.ron` lists every track and says when it is best used. The game reads the fight and picks the
track that suits best. Adding music needs no code.

## Add a track

1. Put an Ogg Vorbis file in this folder. `CREDITS.md` has the command that prepares one.
2. Add a line to `tracks` in `music.ron`.
3. Credit it in `CREDITS.md`.

```ron
(file: "forest.ogg", when: [Battle], places: ["forest"]),
```

That one line gives a whole forest fight its own music. Start the game again to hear it. In the
sandbox, **Music for** under the sound sliders plays any place's music in any fight.

## Describe it

| Field | Says | Left out |
|---|---|---|
| `when` | the moments it suits, from the list below | must be given |
| `places` | where it is for. Any names you like | anywhere |
| `volume` | 0 to 1, to bring a loud recording level | 1 |
| `fade_in` | seconds it takes to come in | 2.5 |
| `loops` | plays round and round, or once | `true` |
| `resumes` | called back in the same fight, it goes on from where it left off, or starts again | `true` |

| Moment | Is | With no track, uses |
|---|---|---|
| `Planning` | before the fight | silence |
| `Approach` | it has begun, and no blow has landed | `Battle` |
| `Battle` | blows are landing, and it is anyone's | silence |
| `Winning` | you are clearly ahead | `Battle` |
| `Losing` | you are clearly behind | `Battle` |
| `LastStand` | all but lost | `Losing`, then `Battle` |
| `Victory`, `Defeat` | it is over | silence |

## How the best is picked

1. **Where comes first.** Tracks for the place the fight is in, most telling place first, then tracks
   for anywhere. Within each, the moment itself, then what the table falls back to.
2. So a jungle with only a `Battle` track keeps it while you win or lose. Give the jungle a `Winning`
   track and it takes over when you do.
3. Tracks that suit equally take turns. One already playing stays if it suits as well as any.

## What keeps it from flitting about

A moment lasts 8 seconds before another may replace it, and a lead must fall clearly back before the
music takes it back. A new place must last 3 seconds. Victory and defeat come at once. A fade turned
round half way goes back from where it is. The numbers are at the top of
`crates/view/src/music/scene.rs`.

Loudness follows the fight on its own, without changing track: `levels` in `music.ron`.

## Say where a fight is

The ground names itself. `view::ground::places` counts the tiles of the battlefield and gives the
names it has enough of, most telling first: `cavern`, `town`, `mountain`, `river`, `walls`, `forest`,
and last always `grassland`. A river through a wood is `["river", "forest", "grassland"]`. A new name is
one line in the table at the top of `crates/view/src/ground.rs`. A name no track uses is passed over, so
new ground never needs music to work. A flat fight has no name, and gets the tracks for anywhere.

The sounds under and over the music are in `content/ambience/` and `content/sounds/`.
