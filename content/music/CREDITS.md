# Music credits

Every track is CC0 (public domain): no credit is owed, and it may ship in anything. Each licence was
read on the track's own page on 2027-01-01. A new track needs a row here before it is merged.

| File | Track | By | Source | Licence |
|---|---|---|---|---|
| `battle.ogg` | Medieval: Battle | RandomMind | <https://opengameart.org/content/medieval-battle> | CC0 |
| `orcs-victorious.ogg` | Orcs Victorious (2024) | bobjt | <https://opengameart.org/content/orcs-victorious> | CC0 |
| `lament.ogg` | Fantasy: Lament for a Warrior's Soul (reupload) | RandomMind | <https://opengameart.org/content/fantasy-lament-for-a-warriors-soul> | CC0 |
| `victory.ogg` | Medieval: Victory Theme | RandomMind | <https://opengameart.org/content/medieval-victory-theme> | CC0 |
| `defeat.ogg` | Medieval: Defeat Theme | RandomMind | <https://opengameart.org/content/medieval-defeat-theme> | CC0 |
| `jungle-battle.ogg` | Jungle Battle Loop | omfgdude | <https://opengameart.org/content/jungle-battle-loop> | CC0 |
| `grassland-approach.ogg` | Medieval: Exploration | RandomMind | <https://opengameart.org/content/medieval-exploration> | CC0 |
| `grassland-battle.ogg` | Call to War | Umplix | <https://opengameart.org/content/call-to-war> | CC0 |
| `forest-approach.ogg` | Forest Whisper Theme | Cleyton Kauffman | <https://opengameart.org/content/forest-whisper-theme> | CC0 |
| `forest-battle.ogg` | Dark Forest Theme | cynicmusic | <https://opengameart.org/content/dark-forest-theme> | CC0 |
| `town-approach.ogg` | Medieval: Market Day (loop) | RandomMind | <https://opengameart.org/content/medieval-market-day> | CC0 |
| `town-battle.ogg` | War Theme (version 2) | Spring Spring | <https://opengameart.org/content/war-theme> | CC0 |
| `river-battle.ogg` | Determined Pursuit | Emma_MA | <https://opengameart.org/content/determined-pursuit-epic-orchestra-loop> | CC0 |
| `mountain-battle.ogg` | Battle! (Rocky Cliffs) | Umplix | <https://opengameart.org/content/battle-rocky-cliffs> | CC0 |
| `cavern-battle.ogg` | JRPG - End Dungeon | HydroGene | <https://opengameart.org/content/jrpg-end-dungeon> | CC0 |
| `walls-battle.ogg` | To Battle! | Umplix | <https://opengameart.org/content/to-battle> | CC0 |

## Preparing a track

`jungle-battle.ogg` is as it was downloaded, being a loop already. Each of the others was trimmed of silence at both ends, brought to about -16 LUFS and encoded as Ogg Vorbis,
quality 3. Read the loudness with `ffmpeg -i in.wav -af ebur128 -f null -`, then, with `GAIN` the
decibels from there to -16:

```bash
TRIM='silenceremove=start_periods=1:start_threshold=-50dB'
ffmpeg -i in.wav -map 0:a -map_metadata -1 \
  -af "$TRIM,areverse,$TRIM,areverse,volume=${GAIN}dB" -ar 44100 -c:a libvorbis -q:a 3 out.ogg
```

`grassland-approach.ogg` is the first 72 seconds of its track and `town-battle.ogg` the first 110, each
with its last 4 seconds faded over its first, so that it goes round without a join.
