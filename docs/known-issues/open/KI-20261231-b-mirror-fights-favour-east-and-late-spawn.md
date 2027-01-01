# KI-20261231-b: mirror fights favour the east / later-spawned side

Severity: reliability (balance evidence), recorded 2026-12-31
during M8 part 7 measurement.

- Symmetric companies (4 shields, 12 warriors, 6 archers, level
  3), both sides AI-commanded, HoldGround at centre, flat
  ground: red (east, spawned second) won 5/5 seeds; blue won
  0/5. Median 48s — the objective banks, it is not a rout.
- Deploying blue east (spawn order unchanged) flipped it: blue
  won the majority on every archetype. Reversing spawn order
  (blue west, spawned last) also flipped it: blue 3/3 flat.
  East deployment and later spawn each carry an advantage;
  together (the shipped measurement's first run) blue won
  10–45% by archetype against red's 50–75%, forest blue 10%.
- One flat fight read closely: red reached the ring first
  (1 in ring at t600, blue 0), blue melee was 13 standing to
  red's 20 by t900, and red banked the objective at t2831.
  Commander orders were mirror-symmetric; the asymmetry is
  below the commander — slot dressing, separation order,
  target claims, or dice streams by fighter id. Not yet
  isolated.
- This is not terrain: flat shows it at full strength and
  terrain dilutes it. Fixing it inside M8 would move flat
  golden hashes, which the M8 regression guard forbids
  without Mitchell's amendment.

Workaround in place: `batch --terrain` alternates orientation
by seed parity (deploy zones and spawn order flip together),
so archetype win rates read the ground, not the asymmetry.

Fix later: isolate the mechanism (separation/claims/dice),
fix it as its own change with a golden rebake on Mitchell's
word, and add a flat mirror-fight fairness test.
