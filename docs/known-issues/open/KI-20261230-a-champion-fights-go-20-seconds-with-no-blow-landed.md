# KI-20261230-a: a champion's fights can go 20 seconds with no blow landed

- **Severity:** major for batch numbers. The sandbox plays these fights to the end.
- **Where:** `crates/sim/src/fight.rs` (the stalemate draw), met by the fights `scenario::champion_against` makes. The cause is in `crates/sim/src/ai.rs` (`HangBack`).
- **What happens:** `run_many` ends a fight as a draw after 20 s with no `Hurt` or `Fell`. `batch` counts these on their own line, `no blows 20 s` (`no_blows` in JSON). Seeds 1 to 400, default tuning, Blue/Red/draws:

  | Fight | draw on | draw off |
  |---|---|---|
  | champion-v-twenty (shipped) | 4/395/1 | 5/395/0 |
  | crowd-500 (shipped) | 205/194/1 | 206/194/0 |
  | champion v 12 (not a file) | 177/189/34 | 210/190/0 |
  | champion v 5 (not a file) | 347/1/52 | 399/1/0 |
  | level 9 v one ordinary | 330/0/70 | 400/0/0 |

  The other shipped files are the same either way; their draws are both sides falling. crowd-500 has one no-blow draw. Counting blocked blows and guard breaks too would still leave 43 in champion v 5 and 28 in v 12.
- **Cause:** a chase, not circling or a stuck fighter. Traced for champion v 5, v 12, v 20 and 9 v 1, not for crowd-500's one fight. In the quiet 20 s about one soldier is left standing. Its intent is `HangBack` 84 to 97% of the time: it fears an enemy of over 4x its points, sees no opening, and with one fighter the "3 allies" opening cannot happen. So it backs off whenever the champion is inside `danger_range` + 0.2, for as long as it likes. The champion follows (approaching, or walking in behind its guard), swings 4 to 7 times in 20 s and nearly always misses. Both cover 34 to 41 m in nearly a straight line, and there is no wall.
- **Not real stalemates:** fought on, the champion wins nearly all of them, about 11 s later on average. The longest quiet stretch in a drawn fight is 26 to 31 s at the median, 43 to 49 s at the 90th percentile and 62 to 73 s at most, so only a limit of about 75 s would clear all those measured.
- **Fix, waiting for Mitchell:** an AI change, so that a lone fighter commits in the end. It moves golden fights. Until then the 20 s draw stays on as the plan says, champion-against-recruits numbers need it off (`stalemate_draw: false` in the file), and `crates/sim/tests/balance.rs` turns it off so that its numbers mean what they did.
- **First seen:** 2026-12-30, M3 part 4. Numbers and trace from the review of that part.
