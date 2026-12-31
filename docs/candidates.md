# Candidate ideas

Captured so they are not lost, and not committed to. One `- **Title** (date)` entry each, with a line
or two under it. `node scripts/candidates.mjs` lists them. When a milestone absorbs one, add the
sentence "M<n>'s gate deletes this entry" and closing that milestone removes it.

- **The career table** (2026-12-29)
  A small program that plays a whole career in about 45 minutes: hire, outfit, upgrade, then a battle
  settled in seconds instead of fought. Start at any point in a career, replay a seed, and run thousands
  of careers with simple bots. It should show whether one troop build always wins, whether money stops
  mattering, and whether commander or soldier is always richer, safer or faster. Real fights could
  replace the quick ones later. It needs its own design, approved by Mitchell, before anything is built.
- **A minimum supported computer** (2026-12-29)
  The speed target is Mitchell's M1 Max. Pick the weakest machine worth supporting before the game,
  not the sandbox, sets its zone sizes.
- **Licence texts in a released game** (2026-12-29)
  A release must ship the licence texts of what it bundles, starting with egui's two font licences:
  OFL-1.1 and Ubuntu-font-1.0.
- **Fun-evidence profile and flexible scenarios** (2026-12-29)
  Scenarios as RON data runnable identically in the sandbox ("me playing") and headless
  hyper-fast N times, with a fun-evidence profile (engagement, agency, openings, fairness
  subscores from the event stream) as a regression gate for new functionality. Design:
  `docs/specs/2026-12-29-fun-score-and-scenarios-design.md`; research and pressure tests:
  `docs/specs/2026-12-29-fun-research-and-pressure-test.md` and
  `docs/specs/2026-12-29-core-loop-review.md`. Absorbed into M3 The instrument by Mitchell's choice 2026-12-29.
  M3's gate deletes this entry.
- **Smarter shoving** (2026-12-29)
  Moved out of M2, not approved work. Recruits in front open the champion up for friends behind. Its
  requirement, once M2's gate box: recruits beat a champion more often with the shove than without it
  (`shoving_helps_recruits`, ignored today). See KI-20261229-j.
- **Health and stamina without bars** (2026-12-29)
  Show both some other way, by one rule that always works. Opponents show none.
- **Optimise large battles before expanding features** (2026-12-29)
  Mitchell, on lag at 500: "we might need to work on more optimizations on large battles before expanding
  the functionality to really hit the big battle goals".
- **Morale and retreat** (2026-12-30)
  Mitchell: "at some point we will need moral system, because otherwise the player is always doomed to
  die in failed battles, retreating should not only be viable, but a real process to fight another day".
  Its own design session, before First command. It builds on nerve in the game design, section 4. The
  guard and movement design (`docs/specs/2026-12-30-guard-and-movement-design.md`) must leave room for
  it: breaking away is costly alone and possible with cover.
- **AI iteration: commands, assignment, veterans** (2026-12-30)
  Mitchell: stop tweaking shield AI in M4 ("they hover in a pile near the archer"); plan how
  commands, local AI, and veteran logic compose and iterate in a future milestone instead.
  Strategy: `docs/specs/2026-12-30-ai-iteration-strategy.md`. Proposed milestone "The company",
  unnumbered and unscheduled; Mitchell schedules it.
