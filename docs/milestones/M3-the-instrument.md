# M3 — The instrument

**Goal:** inventing a scenario and getting a verdict is fast: scenarios as data run
identically in the sandbox ("me playing") and headless hyper-fast N times, and a
fun-evidence profile detects broken minutes (waiting, decoration, caddy, watching role,
random death) before playtest time is spent.

Design: `docs/specs/2026-12-29-fun-score-and-scenarios-design.md`. Background:
`docs/specs/2026-12-29-fun-research-and-pressure-test.md`,
`docs/specs/2026-12-29-core-loop-review.md`,
`docs/specs/2026-12-29-milestone-risk-audit.md`.

## Scope

In: scenarios as RON data with formations and player policy; fast parallel batch with
intervals and early exits; trace capture and policy panel; fun-evidence profile v1
(engagement, agency, openings, fairness subscores); anchor calibration on the M1 duel;
sandbox spawn palette and run-N panel; CI floors and committed baselines.

Out: new classes, nerve, terrain, support roles, balance conclusions about content that
does not exist yet. The profile is evidence about the minute, never a fun oracle:
Mitchell owns the word "fun" (invariant 6), and the profile can block, never approve.

## Decisions

- 2026-12-29: Mitchell chose this as the work after M2: scenarios and fast batch first
  (they were candidates to fold into M2; M2's gate passed the same day), fun-evidence
  profile immediately after, before the first three troops. Instruments before the
  content they judge.
- 2026-12-29: gear power 8 = +1 equivalent level, kit cap +3/+3; role-priced items may
  declare points below 1.0 alone and are judged by substitution in line battles
  (`docs/specs/2026-12-29-equipment-and-pricing.md`).
- 2026-12-30: Mitchell approved the plan's parts ("Approved all the existing tools", "Go ahead and build")
  and added a whole-battle report: how even it was, what each side got for what it put in, and anything odd.
- 2026-12-30: cloud and Mac speeds are never compared. Gate numbers come from the M1 Max.
- 2026-12-30: Mitchell amended the gate: "Drop the ranking". The scorer anchor box is replaced. The duel was
  only a yardstick, and the combined score was fragile.

## Parts


Ten, in `docs/plans/2026-12-30-m3-the-instrument.md`: process tools; faster fights; scenarios as data; fast
batch; trace and stand-in players; the whole-battle report; the four scores; pictures and the editor; run
many; alarms and baselines.

## Exit gate

- [ ] A scenario invented in the sandbox palette saves to RON, reloads, and runs headlessly by name with no code change
- [ ] Same file + seed: sandbox fight and headless fight (recorded commands) produce identical `state_hash`; migrated duels match pre-migration hashes
- [ ] Parallel batch output bit-identical to `--jobs 1` on the baseline suite
- [ ] Perf measured alone in `--release` on M1 Max: 4,000 duels, 400×10v10, 400×40v40 inside the design targets, or measured numbers recorded and targets amended by Mitchell
- [ ] `batch --fun` reports the raw measures for each player kind, with ranges and no combined score or ranking; the alarms read those measures
- [ ] CI floors live (dead time >40%, agency indistinguishable from zero, unseen-death majority, draws >5%, dominant verb >70%); no baseline scenario crosses a floor without a written reason
- [ ] Run-400 from the sandbox panel completes without freezing the UI and can be cancelled
- [ ] CI is green on the top part's head
- [ ] **Mitchell says inventing a scenario and getting a verdict feels fast enough that he'll actually do it.** The fun gate for a tool is whether it gets used
