# Attribution and long-battle perf tools (2027-01-01)

Mitchell asked for two tools:

1. Decide when to tune a troop vs a scenario. A shield can look weak as a
   soldier and overperform blocking a bridge. The tool must say confidently
   whether a troop was countered by skill, terrain, scenario setup, or
   matchup, and why.
2. Catch gradual performance leaks. A big slowdown built up as battles
   continued and no measurement saw it, because every scenario was decided
   too quickly. A long battle must be measurable against a short one.

## Decomposition

| Part | Owner | Files | Exit goal |
|---|---|---|---|
| Attribution ablations | subagent | `apps/batch/src/attribute.rs` | Paired-seed arms + verdict, unit tests |
| Long-battle perf | subagent | `apps/batch/src/long_perf.rs` | 30s buckets, slope/ratio verdict, unit tests |
| Integration, CI, docs, measurement | coordinator | `main.rs`, `ci.yml`, this doc | Flags wired, CI gate, real runs reported |

Contracts fixed before building: `attribute_report(file, tuning, seed,
fights, jobs, format)` and `long_perf_report(file, tuning, seed, minutes,
format)`, both returning the report text, with a machine-readable
`VERDICT:` line.

## Attribution: `--attribute`

```
cargo run --release -p batch -- --scenario terrain-river-bridge \
  --attribute --fights 200 --seed 1
```

Same seeds in every arm (paired), so each delta carries a paired 95% CI;
a factor is only named when its CI excludes zero and it moves the score at
least 10 points toward even.

| Arm | What changes | What it isolates |
|---|---|---|
| baseline | as written | the observed result |
| skill-equal | every `ai_skill` = ordinary | skill gap |
| terrain-flat | battlefield removed | terrain (bridge, tunnel, cover) |
| setup-neutral | objective off, orders Advance | scenario setup |
| matchup-mirror | red kinds = blue kind multiset | counter/matchup |
| all-neutral | all four | intrinsic troop/composition strength |
| sides-swapped | sides + mirror x | side/geometry bias |
| focus-swap | blue's main class -> another class | the troop itself |

Verdict rules: baseline inside 40-60% is no tuning signal. Otherwise the
ablation that moves the score most toward even (CI excluding zero, >=10
points) names the cause: skill, terrain, or setup means tune the scenario
(or the AI), not the troop; matchup means the counter is doing its job and
any change is a matchup decision; all-neutral still off even, or focus-swap
explaining the gap, means tune the troop. If no ablation qualifies, the
verdict is inconclusive and says to run more fights rather than guessing.

## Long-battle perf: `--long-perf <minutes>`

```
cargo run --release -p batch -- --scenario mixed-500 --long-perf 10
```

Steps the fight and reports every 30 seconds of sim time: mean/p99/worst
step ms, standing/down, projectiles, field arrows, overlay entries, and
ms per 100 standing (so army shrinkage does not hide buildup). Verdict
from the slope of step cost over time and the last-third/first-third
ratio, on the per-standing cost: `VERDICT: leak` when late cost is >25%
above early with a positive slope, `no leak` when flat, `inconclusive`
when the battle ends before two minutes (itself the old blind spot: pick
a bigger scenario). Timing is only meaningful alone, in `--release`, on a
quiet machine; entity counts are deterministic and comparable anywhere.

CI runs a short long-perf smoke in the `sim` job and fails on
`VERDICT: leak`. The threshold is deliberately coarse: CI timing is noisy,
so the gate catches gross buildup, and the local `--release` run is the
measurement of record.

## First measurements (2027-01-01, shared VM, release)

- `terrain-river-bridge --attribute --fights 60`: baseline blue 78.3%,
  terrain-flat 10.8% (-67.5 pts, CI [-79.3, -55.7]), all-neutral 51.7%,
  focus-swap no explanation, sides-swapped 76.7% (result stays with the
  colour/end). VERDICT: tune-scenario. The bridge field itself, and
  possibly a blue-end advantage, carries the result; no troop tuning is
  indicated. This run also caught the tool's first bug: line fights need
  AI commanders on both sides or Hold orders draw every arm at 20s, and
  a draw-built 50% now verdicts inconclusive, not no-signal.
- `shield-v-archer --attribute --fights 100`: baseline 100%,
  matchup-mirror 53%, focus shield->warrior 51%, sides-swapped 0%.
  VERDICT: tune-troop. The shield/archer counter itself carries it.
- `long-battle-500 --long-perf 6` (new sustained scenario, level 6,
  river bridge): ran the full 360s, overlay 156 -> 418 entries, field
  arrows and down count building throughout. Raw step cost fell
  (ratio 0.31x first-to-last third), per-100-standing 0.43x,
  short-vs-long per-100 ratio 0.93. VERDICT: no leak. Absolute ms on
  the contended VM are inflated; the trend is the reading.
- `mixed-500` / `terrain-mixed-500` end at 87s / 114s and verdict
  inconclusive, which is the blind spot Mitchell named: decided too
  quickly to show buildup. Hence the sustained scenario in CI.
