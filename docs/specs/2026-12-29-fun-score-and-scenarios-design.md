# Fun-evidence profile and flexible scenarios — design proposal

> **2026-12-30:** Mitchell dropped the combined score and the rule that the scorer must rank the duel first
> (M3's decisions). Where this page says either, it is out of date. The raw measures and alarms stand.

2026-12-29. Status: **proposal, not approved, not scheduled.** Mitchell asked for a way to
"score" fun from simulated playthroughs without a UI, as a possible gate for new
functionality, plus sandbox scenarios that run both as "me playing" and hyper-fast N times.
Background: `2026-12-29-fun-research-and-pressure-test.md` (research + pressure tests) and
`2026-12-29-core-loop-review.md` (counters, progression, classes, scale, iteration).

Process note: stop rule 1 says nothing after M2 starts until Mitchell finds duel and crowd
fun, and milestones run in TODO order. Parts 1–2 below (scenarios as data, fast batch) are
arguably required by M2 itself (1v3, champion-v-20, 500 soldiers have nowhere to live
today) and could fold into M2; the rest is the first post-M2 milestone candidate, because
run-N plus the fun profile is the gate machinery every later system passes through. Only
Mitchell amends gates and TODO order.

## Framing: evidence profile, not a fun oracle

Call it a **fun-evidence profile**, not a fun score, in code and docs.

- Mitchell owns the word "fun"; invariant 6: Proven = tested + sane in batch + Mitchell
  said it is fun. A number claiming to *be* fun will eventually tick a gate box without
  him. A profile claiming to be *evidence about the minute* cannot.
- Bots and seeded sweeps prove balance/fairness, not fun. The scorer's job is narrower:
  detect the known failure modes of the minute (waiting, decoration, caddy, watching role,
  random death, unreadable crowd) in N headless battles, before playtest time is spent.
- A single number invites Goodhart. Subscores with bands and hard floors, composite
  dominated by the worst subscore, is much harder to game.
- The gate is a **regression gate**, never an absolute "fun ≥ 70" gate. The profile can
  block ("evidence says decoration; explain or fix"); it can never approve.

## What exists to build on

- `combat::Event` is already a typed vocabulary (WindUpStarted, Swung, Hurt with `Caught`
  classification, Staggered, Fell, Blocked, GuardBroke, Dodged, Feinted, TooTired). The
  `Caught` enum is exactly the openings vocabulary to measure.
- `Driver::possessed` already separates the player slot from AI minds. Player and AI share
  `Command` (invariant 3), which makes "same scenario, me playing vs headless" honest.
- `ai_skill` parameterizes reaction/error/rashness; `tests/balance.rs` scripted habits are
  the seed of the policy zoo. Batch already does paired-seed A/B (`--compare`).
- Tuning is RON with `deny_unknown_fields` + `validate()` + shipped-file-matches-defaults
  test — the pattern scenarios copy.
- Gaps: `fight::run` discards events; `Summary` is wins/draws/median; scenarios are three
  hardcoded duels; `Spawn` is only {side, level, ai_skill, pos}.

## Scenarios as data

`content/scenarios/*.ron`. `ScenarioFile` (serde, deny-unknown, validated, human-edited)
expands deterministically to the runtime `Scenario`.

- **Groups, not spawns:** composition is the unit of design ("10 shields + 5 archers").
  Formations: Line(spacing, ranks), Column, Wedge, Ring, Scatter. Expansion math in sim
  (positions change who wins), pure, unit-tested.
- **`class: Fighter`** enum with one variant today; `gear: []`, `skills: []`,
  `terrain: Flat` present in schema and **rejected if non-empty/non-Flat until
  implemented**. No silently-ignored fields, ever: a scenario saying `terrain: Hill`
  errors until hills exist, not quietly runs flat.
- **Player slot by group id + index**, survives count edits. `player: None` for AI-vs-AI.
- **`player_policy`**: who plays "me" headlessly — `Ai(skill)` now, scripted habits
  (Passive, Reckless, Cautious) next. Policy issues ordinary Commands through the
  possessed slot, so the scorer sees a "player" in every headless run, and the agency
  tests (play normally / stand at back / recklessly, same seed) come free.
- **ai_skill as range** drawn per fighter; objectives start `Eliminate`, later
  `Survive(steps)`, rout fraction. `version: 1` in schema from day one.
- **Expansion determinism:** file order sides→groups→index; jitter/skill draws from
  `(seed, spawn_index)` sub-seeds, never the fight stream. Golden test: migrated duels
  produce byte-identical `state_hash` to today's hardcoded versions.
- **Validation:** counts, spacing ≥ body diameter, skill/level ranges, player slot
  resolves, group ids unique, unimplemented fields rejected with "not yet" errors. Every
  shipped scenario file loads in a test, so a broken file fails CI.

## Same scenario, two modes; hyper-fast N

The only difference between "me playing" and "hyper-fast N" is who fills the possessed
slot and whether anyone draws.

- Sandbox run-N uses in-memory tuning including unsaved slider changes: dream a number,
  Run 400, see effect, then decide to save. Batch CLI remains for saved files and CI.
- Any headless seed is playable: results list outlier seeds; clicking loads that exact
  seed in the sandbox with Mitchell in the player slot.
- **Parallelism:** `std::thread::scope`, no new dependency; seed chunks across cores,
  results indexed by seed offset, reduction in seed order. Parallel output bit-identical
  to sequential, asserted by test. `--jobs 1` for timing purity.
- **Early termination:** objective met; stalemate cutoff (no Hurt/Fell for ~20s ends as
  draw with reason recorded, scenario can disable); total step budget fails fast with
  partial results.
- **Allocation discipline:** commands as reused `Vec<Command>` indexed by fighter id;
  events into reused buffer with optional observer. The fun scorer is that observer:
  `run(..., observer: Option<&mut dyn FnMut(&StepView)>)`; `None` costs a branch/step.
- **Richer Summary:** wins/draws by reason, duration p10/p50/p90, points exchange,
  casualties, draw rate, fun-profile distribution. Every rate with 95% interval
  (`blue 54.2% ±3.1 (n=1000)`); A/B as paired difference. Interval crossing a gate =
  "undecided, run more," printed as such. `--swap-sides` cancels side bias (mirror
  already measures 48.4/51.3).
- **Perf honesty:** estimates, not measurements. Duel trivial; 40v40 400 fights maybe
  2–5 min on 8 cores; 500-soldier N=400 is a batch job, not a coffee break. Proposed
  targets to confirm by measurement: 4,000 duels <30s; 400×10v10 <60s; 400×40v40 <5min,
  `--release` on M1 Max, nothing else compiling. If 40v40 misses, lever is counting-sort
  grid + target caching, not rule LOD (M2 forbids different rules for distant soldiers).

CLI: `batch --list-scenarios`; `--scenario <name|path> --fights N --seed S [--jobs]
[--swap-sides] [--player-policy] [--format text|json] [--step-budget]`, existing
`--tuning/--compare` kept.

Sandbox panel: scenario picker scanning `content/scenarios/` with hot reload (bad file →
red message, old scenario keeps running); spawn palette editing groups in-panel, save-as
RON atomically, refuses to write a file that wouldn't reload; Run-N panel on background
thread with progress/cancel, results inline, outlier-seed play buttons; watch speeds
2×/4×/10×.

## The fun-evidence profile

Architecture: `crates/sim/src/trace.rs` (capture), `policy.rs` (player proxies),
`fun.rs` (pure Trace → Profile), batch `--fun`, sandbox profile panel later,
`content/fun-baselines.ron` committed baselines with named seed blocks. Scoring reads
state, never writes it; sim crate because batch and sandbox share it, deterministic,
no Bevy.

Trace: tick-stamped events, player commands per step, player samples every 6 steps,
strength curve every 30 steps (`Σ points(level) × health_frac` standing per side — the
momentum curve tension/comeback/mop-up derive from), nearby-threat samples.

**Policy panel, reported per policy, never averaged:** Passive (agency baseline), Absent
(is the slot worth a body), Ai(0.3/0.5/0.8/0.95) (skill-pays slope), Reckless (if
Reckless ≈ Ai(0.8), decisions don't matter), Cautious (turtle check), BreaksGuard
(single-habit), Replay of recorded Mitchell commands later (calibration anchor). Caveat
printed in every report: AI proxies have no attention limit or hands; they measure the
battle's decision structure, not human feel.

**Ten subscores, 0–100 via band functions** (too little and too much both score down).
Thresholds are initial hypotheses, uncalibrated, set from anchors below. Raw metrics
always beside subscores.

1. **Engagement (waiting budget):** dead-time fraction (alive, undecided, no enemy near,
   no player event recently, not closing) — >40% red. Decisions/min in contact —
   support floor <6/min red, melee band 12–30. Time-to-contact, mop-up fraction (>25%
   red), longest lull.
2. **Agency/attribution (the recruit question):** paired same-seed counterfactuals over
   N seeds: win delta Ai(0.5) − Passive with CI; agency slope Ai(0.8) − Ai(0.3);
   strength-margin delta (finer, smaller N); self-caused moments per battle (fells,
   guard breaks, staggers, ally exploits your opening, blocks/dodges a heavy) — median
   <3 red. `Ai ≈ Passive ≈ Reckless` on outcome = decoration, whatever else says. This
   subscore has veto power.
3. **Openings:** chances reachable per minute; openings created (guard break, stagger,
   feint-drawn block, later shove-pin/heal/rally — each new verb must register its
   opening type or it doesn't count, itself a design check); openings exploited;
   caddy credit (ally exploits your opening within 3s — setup-man is fine if credited);
   opening share of all kills (falsification test: if openings don't predict kills better
   than stat lines, peak-moment design is decoration).
4. **Tension/clutch/comeback:** contested fraction, lead changes, comeback rate,
   clutch moments (health <25% then survive/fell/win), close-finish rate as a band.
5. **Variety/verb health:** verb entropy; dominant verb >70% red; target switches;
   distance travelled in contact (statue archer scores down).
6. **Fairness/death quality:** unseen-damage fraction (attacker outside facing cone or
   far at wind-up) — majority-unseen deaths red; telegraph steps vs reaction floor;
   burst deaths; frustration events (TooTired, whiffs, interrupted attacks) as bands.
7. **Support activity (role-conditional, n/a never 0 for melee):** beneficial events/min,
   saves, useful-target fraction.
8. **Readability proxy (weakest, reported not gated):** simultaneous windups near,
   attackers behind, events/sec near. Cannot measure 16px comprehension; flags absurdity.
9. **Flow/challenge fit:** win rate by proxy skill vs scenario-declared bands; slope
   positive but plain not hopeless.
10. **Pacing/structure:** duration vs scenario band (battle target 3–6 min), draw rate
    <5%, climax position, phase fractions.

Composite `0.5 × min(gated) + 0.5 × weighted_mean(gated)`, weights in
`content/fun-weights.ron` frozen per milestone. Report distribution (median, p10, % of
battles below any floor), stratified scenario × role × policy. Never average recruit and
champion, never average policies.

**Goodhart defenses:** bands not maxima; min-dominated composite; floors can't be
compensated; policy panel; holdout seed block; scorer changes are separate PRs with
re-recorded baselines; golden-trace tests. Meta-defense: never tune content directly
against the composite — tune against a named subscore with a predeclared hypothesis
("shove should raise caddy credit and agency slope for recruits").

## The gate

1. **CI reduced suite:** anchor scenarios × {Passive, Ai(0.3/0.5/0.8), Reckless} × 400
   paired seeds. Fails only on egregious floors: dead time >40%, agency indistinguishable
   from zero, unseen-death majority, draws >5%, dominant verb >70%. "The minute is
   broken" alarms, not taste.
2. **Milestone gate evidence:** full suite 2,000 paired seeds, profile vs committed
   baseline. Subscore drop >5 points beyond CI or floor crossing must be explained in the
   PR or the box stays open. New functionality predeclares which subscore it moves and
   shows it moved, or says out loud why not.
3. **Mitchell plays it.** Unchanged. Profile blocks, never approves.

400 seeds screens, 2,000 gates; CIs always; interval crossing a floor is undecided.

**Calibration:** anchors now — M1 duel = fun (profile it first; its numbers define initial
bands), negative anchors constructible today (Passive anywhere, recruit in crowd, 10×
health slog, instant-kill tuning). Scorer must rank duel > slog, duel > instant-kill,
Ai > Passive on agency, or it's wrong before it's used. Ongoing: playtest sessions record
commands + behavioral labels (voluntary replay, can explain win/loss, unprompted
retelling; 1–5 gut rating secondary). Check rank correlation per subscore; subscores that
don't correlate get reweighted or cut. Blind A/B tuning variants are cleanest labels.

**Cannot score, say so in every report:** juice, audio, actual 16px readability,
attachment, story quality, commander hand-load, muster/report loop, progression
satisfaction. Profile covers the battle minute only. Green profile is permission to spend
playtest time, nothing more.

## Proposed milestone parts

| Part | Contents | Done when |
|---|---|---|
| 1 Scenarios as data | Schema + validate + expand; formations; duels migrated; sandbox+batch load by name/path; golden-hash test | Hand-written 10v10 RON plays and batches, no Rust change |
| 2 Fast batch | Scoped-thread parallelism, deterministic reduction, early exits, step budget, richer Summary with intervals, player policy headless | Parallel ≡ sequential bit-identical; perf measured |
| 3 Trace + profile v1 | run_traced, policy panel, engagement/agency/openings/fairness subscores, anchor calibration on duel | Scorer ranks duel > slog > decoration, or says why not |
| 4 Sandbox palette + Run-N | Group editor, save-as, hot reload, background run panel, outlier-seed play | Slider change to 400-fight verdict without leaving sandbox |
| 5 Gate + baselines | CI floors, committed baselines, full-suite profile table, docs | Exit gate below |

## Proposed exit gate

- [ ] Scenario invented in palette saves to RON, reloads, runs headlessly by name, no code change
- [ ] Same file+seed: sandbox and headless (recorded commands) identical `state_hash`; migrated duels match pre-migration hashes
- [ ] Parallel batch bit-identical to `--jobs 1` on baseline suite
- [ ] Perf measured alone `--release` M1 Max: 4,000 duels / 400×10v10 / 400×40v40 inside targets, or measured numbers recorded and targets amended by Mitchell
- [ ] Scorer anchor test: duel profile beats slog and decoration-recruit profiles on gated subscores
- [ ] CI floors live; no baseline scenario >5% draws or >40% dead time without written reason
- [ ] Run-400 from sandbox panel without freezing UI, cancellable
- [ ] CI green on top part's head
- [ ] **Mitchell says inventing a scenario and getting a verdict feels fast enough that he'll actually do it** — the fun gate for a tool is whether it gets used

## Risks

Schema creep (deny-unknown + reject-unimplemented keeps files honest; version field now);
formation spawn overlap vs body separation (validate spacing, test first-step
displacement); player-policy quality bounds profile validity (policy is a scenario
parameter so it's visible); parallel chunk imbalance; scorer becoming the game (cap
tooling at what the next milestone's gate needs).
