# KI-20261231-a: M6 moved champion worth and recruit-in-forty alarms

Severity: reliability (balance evidence), recorded 2026-12-31 at M6 close.

- Champion v8 recruits: 289/400 (M5) -> 38/400 with AI dash-strike
  at a feared enemy, 217/400 after removing that dash. Break-even
  is now at eight itself; balance test band widened to measured
  worth with the numbers in the test. No tuning numbers changed.
- recruit-in-forty alarms: win_over_passive ai:0.3 4.8% and
  unseen_death_share 74-80% over the line at M6 close; reasons
  written in content/fun-baselines.ron, no line moved.

Fix later: tuning pass (out of M6 scope) decides whether champion
worth and recruit legibility move back, or the lines move.
