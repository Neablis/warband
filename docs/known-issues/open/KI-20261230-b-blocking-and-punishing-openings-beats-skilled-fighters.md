# KI-20261230-b: blocking and punishing does better against the master than the AI does

- **Severity:** minor for the stand-in, open for the game: a question for Mitchell, since it is what the "turtle check" exists to find.
- **Where:** `crates/sim/src/policy.rs` (`Player::Cautious`), measured against `crates/sim/src/ai.rs`.
- **What happens:** default tuning, seeds 1 to 400, `batch --scenario <name> --fights 400 --seed 1 --player-policy <who>`. Blue wins. The AI in the slot is at 0.5 skill in all but `champions`.

  | scenario (enemy skill) | ai:0.5 | ai:0.8 | reckless | cautious |
  |---|---|---|---|---|
  | duel (0.2) | 79.8% | 92.5% | 89.5% | 89.2% |
  | duel-veteran (0.5) | 49.0% | 66.8% | 23.8% | 66.5% |
  | duel-master (0.95) | 20.5% | 34.5% | 6.2% | 50.8% |
  | champions (0.8) | 31.8% | 47.2% | 13.5% | 41.0% |

  The scripted players press as a hand can: taps about five a second with a tenth of a second of spread, and one answer 150 to 250 ms after a blow on the guard. Cautious wins about half its duels against the master, above either AI.
- **An earlier headline was wrong.** It said Cautious beat the master 54.5% of the time by blocking and punishing what it saw. That held only for step-exact pressing: it pressed on the very step an opening appeared and again on the last step the game remembered the press, which no hand does.
- **Where the 50.8% comes from:** the same timing with the answer to a felt block taken out wins 86.0%, 64.0%, 40.8% and 22.8% of the four rows. So against the master most of the lead over ai:0.8 comes from that answer.
- **Not a cheat, but not the AI either:** it sees others its slot's reaction time late and sends ordinary commands. It answers a felt block sooner than the AI does (the AI waits its full reaction time, 250 ms or more, which against a quick is too late to land before the enemy recovers), and it has none of the AI's handicaps: no think interval, no wrong choice, no habit lapse, no rash attack. KI-20261229-i is a different thing (quicks against the ordinary soldier).
- **Why not fixed here:** the stand-in is meant to show this. What to do about the combat or the AI is Mitchell's call.
- **First seen:** 2026-12-30, review of M3 part 5.
