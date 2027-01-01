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

## Preparing a track

`jungle-battle.ogg` is as it was downloaded, being a loop already. Each of the others was trimmed of silence at both ends, brought to about -16 LUFS and encoded as Ogg Vorbis,
quality 3. Read the loudness with `ffmpeg -i in.wav -af ebur128 -f null -`, then, with `GAIN` the
decibels from there to -16:

```bash
TRIM='silenceremove=start_periods=1:start_threshold=-50dB'
ffmpeg -i in.wav -map 0:a -map_metadata -1 \
  -af "$TRIM,areverse,$TRIM,areverse,volume=${GAIN}dB" -ar 44100 -c:a libvorbis -q:a 3 out.ogg
```
