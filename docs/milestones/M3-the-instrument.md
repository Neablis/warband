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

## Proposed parts

Confirmed when M3 is planned.

| Part | Contents | Done when |
|---|---|---|
| 1 Scenarios as data | Schema + validate + expand; formations; duels migrated to `content/scenarios/`; sandbox + batch load by name/path; golden-hash equivalence | Hand-written 10v10 RON plays and batches with no Rust change |
| 2 Fast batch | Scoped-thread parallelism, deterministic indexed reduction, stalemate/objective early exit, step budget, richer Summary with intervals, player policy headless | Parallel output bit-identical to `--jobs 1`; perf measured |
| 3 Trace + profile v1 | run_traced, policy panel (Passive/Absent/Ai tiers/Reckless/Cautious), engagement/agency/openings/fairness subscores, anchor calibration | Scorer ranks duel above slog and decoration-recruit, or says why not |
| 4 Sandbox palette + run-N | Group editor, save-as RON, hot reload, background run panel with progress/cancel, outlier-seed play buttons | Slider change to 400-fight verdict without leaving the sandbox |
| 5 Gate + baselines | CI floors, committed baselines with named seed blocks, docs | Exit gate below |

## Exit gate

- [ ] A scenario invented in the sandbox palette saves to RON, reloads, and runs headlessly by name with no code change
- [ ] Same file + seed: sandbox fight and headless fight (recorded commands) produce identical `state_hash`; migrated duels match pre-migration hashes
- [ ] Parallel batch output bit-identical to `--jobs 1` on the baseline suite
- [ ] Perf measured alone in `--release` on M1 Max: 4,000 duels, 400×10v10, 400×40v40 inside the design targets, or measured numbers recorded and targets amended by Mitchell
- [ ] Scorer anchor test: M1 duel profile beats slog and decoration-recruit profiles on gated subscores
- [ ] CI floors live (dead time >40%, agency indistinguishable from zero, unseen-death majority, draws >5%, dominant verb >70%); no baseline scenario crosses a floor without a written reason
- [ ] Run-400 from the sandbox panel completes without freezing the UI and can be cancelled
- [ ] CI is green on the top part's head
- [ ] **Mitchell says inventing a scenario and getting a verdict feels fast enough that he'll actually do it.** The fun gate for a tool is whether it gets used
