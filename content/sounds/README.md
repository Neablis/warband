# The sound of a blow

`sounds.ron` lists the recordings of each sound and how loud it is. Recordings of one sound take turns,
each at a slightly different speed, so the same blow twice running is never quite the same. How many are
heard at once, and how that sits with the music and the ground, is in `content/ambience/README.md`.

| Sound | Is |
|---|---|
| `Clang` | a blade stopped by a shield |
| `Parry` | a blade stopped by a blade: whoever blocks carries no shield |
| `Thud` | a blow landing in somebody |
| `Crack` | a guard giving way |
| `Fall` | somebody going down |
| `Whoosh` | a dodge, or a soldier breaking or rallying |
| `Loose` | an arrow let go |
| `Pierce`, `Stick` | an arrow landing in somebody, and in a guard |
| `Creak`, `Thump` | a heavy drawn back, and a shove that pins |

A sound can have another laid `under` one in so many of it. `Thud` has a quiet wet one under one in twelve:
Mitchell found it too much on every hit, and wanted it as a rare texture.

To change one, put short Ogg Vorbis files here that start on their first sample, name them in
`sounds.ron`, and credit them in `CREDITS.md`. A sound with no `files` is made from numbers, in
`crates/view/src/sound/synth.rs`.
