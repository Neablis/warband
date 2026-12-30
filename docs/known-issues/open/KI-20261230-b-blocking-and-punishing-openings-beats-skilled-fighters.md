# KI-20261230-b: blocking and punishing openings beats skilled fighters

- **Severity:** minor for the stand-in, open for the game: a question for Mitchell, since it is what the "turtle check" exists to find.
- **Where:** `crates/sim/src/policy.rs` (`Player::Cautious`), measured against `crates/sim/src/ai.rs`.
- **What happens:** default tuning, seeds 1 to 400, `batch --scenario <name> --fights 400 --seed 1 --player-policy <who>`. Blue wins. The AI in the slot is at 0.5 skill in all but `champions`.

  | scenario (enemy skill) | ai:0.5 | ai:0.8 | reckless | cautious |
  |---|---|---|---|---|
  | duel (0.2) | 79.8% | 92.5% | 91.8% | 92.8% |
  | duel-veteran (0.5) | 49.0% | 66.8% | 24.5% | 63.5% |
  | duel-master (0.95) | 20.5% | 34.5% | 7.5% | 54.5% |
  | champions (0.8) | 31.8% | 47.2% | 14.0% | 35.5% |

  A stand-in that only holds its guard up and swings at an enemy that cannot answer wins more than half its duels against the master, far above either AI. It does not cheat: it sees others its slot's reaction time late and sends ordinary commands. It has none of the AI's handicaps: no think interval, no wrong choice, no habit lapse, no rash attack. KI-20261229-i is a different thing (quicks against the ordinary soldier).
- **Why not fixed here:** the stand-in is meant to show this. What to do about the combat or the AI is Mitchell's call.
- **First seen:** 2026-12-30, review of M3 part 5.
