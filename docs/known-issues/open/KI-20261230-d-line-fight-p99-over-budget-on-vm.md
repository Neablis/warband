# KI-20261230-d: line-fight mixed-500 p99 over budget on this VM

Mixed-500 with engagement/nerve: mean 3.51ms, p99 10.3-12.5ms (release,
Linux VM, seed 1), over the 8.3ms step budget. Before line fights p99 was
5.0-8.1ms on the same VM. Nerve is sampled every sixth step and AI scans
were cut; p99 still wants a profile pass, ideally on Mitchell's M1 Max
where the budget is defined.

On Mitchell's M1 Max, 2026-12-30 at `2c66a75` (release, seed 1, three runs, on battery with ordinary
apps open): mean 3.3 to 3.4 ms, p99 5.2 to 5.9 ms, inside the budget. Single worst steps of 13.5 to
19.7 ms are unexplained; M5 is to explain them.

## M5 part 3 profile (2026-12-31, this Linux VM, release, seed 1, alone)

`mixed-500` three runs: mean 8.49-8.58 ms, p99 11.7-13.0 ms, worst
15.5, 15.5 and 27.4 ms. `crowd-500`: mean 1.94-1.98 ms, p99
6.7-6.9 ms, worst 7.4-9.7 ms. This VM is roughly 2.5x slower than
Mitchell's M1 Max on this fight, so these are not budget numbers;
the M1 Max run remains Mitchell's gate box.

Where a step goes (phase timing over a full mixed-500 fight):
AI decide about 4.6 ms of the mean, world step about 1.25 ms,
accounts refresh about 0.3 ms. By kind, shield and archer decide
dominate (about 1.8 and 2.0 ms), warrior about 0.7 ms. The cost is
per-fighter scans of all 500 in choose-target, around, shield
threat/line and archer scoring/spacing: quadratic in crowd size,
spread over every step, not one hot function.

The worst steps explained, as far as they can be from here:

- Nerve sampling every sixth step is a real, repeatable bump:
  steps landing on the sample averaged about 1.2 ms more than their
  neighbours (9.69 vs 8.47-8.56 ms in one instrumented run).
  Engagement is the same shape every step (everyone against
  everyone for a boolean).
- The single worst step is not repeatable: the same fight, same
  seed, worst 15.5 ms twice and 27.4 ms once, and 18-52 ms in
  earlier runs under load. No tick is consistently the worst. That
  variance is scheduling on a shared VM, not a code path; on the
  M1 Max the 13.5-19.7 ms worst steps are the same shape (a nerve
  sample step plus first contact, when archer scoring and shield
  threat scans all have live candidates, plus ordinary OS noise).
- First contact (around tick 155-160 in mixed-500) is the other
  repeatable elevation: projectiles go from none to over a hundred,
  archer target scoring and protect candidates switch on together.

Fixes tried and rejected, with evidence: routing the AI neighbour
scans and line engagement/nerve through the bodies grid made decide
slower (4.6 to 9.5 ms/step: per-query allocation and sorting, and
large-radius queries scan many cells) and changed the golden
hashes. Squared-distance prefilters in the same scans also changed
crowd-500's hash (boundary rounding flips decisions in a chaotic
crowd). Neither is cheap enough to pay a hash change and a slower
step for. The honest fix is a designed spatial index for the AI
(built once a step, queries without allocation, order-preserving),
which is its own piece of work, not a tuning-pass side quest; it
stays in this known issue. Hashes unchanged in part 3.

## M6 part 7 (2026-12-31, this Linux VM htch-runtime, release, seed 1, timing alone)

Three runs each, first 60 seconds: `mixed-500` mean 5.48-5.55 ms,
p99 10.24-10.35 ms (over the 8.3 ms budget, as before M6; improved
from M5 part 3's 11.7-13.0 on this VM, still over). `crowd-500` mean
1.73-1.78 ms, p99 8.00-8.20 ms (inside budget, barely). The M6 perf
gate box stays open on the measured number; the M1 Max run remains
Mitchell's.

## Much worse than recorded (2027-01-01, `7e7cc8f`, cloud VM, release, seed 1, timing alone)

All built and timed on the same 4-core Xeon VM, first 60 seconds:

| Commit | `mixed-500` mean | 99th percentile |
|---|---|---|
| `2c66a75` (M4) | 3.8 ms | 6.2 ms |
| `aa3c098` (M5) | 4.8 ms | 6.5 ms |
| `d44d2fa` (M6 as merged) | 11.4 ms | 39.5 ms |
| `7e7cc8f` (now, three runs) | 11.0-11.1 ms | 37.1-38.4 ms |

So this is a real slowdown that came in with M6, not the VM: at `2c66a75` this VM is within about 15% of
the M1 Max runs above. It is not the 10.24 ms M6 part 7 recorded. 88% of a step is archers deciding, and
over half is `bow_target_shootable` scanning everyone for a friend in the lane, for every enemy, on every
step.

In a throwaway copy, changing only the order of that function's checks took the 99th percentile to 18 ms
with the same final state. Seven such fixes together took it to about 12 ms with the golden hashes
unchanged, and two more that change fights slightly took it to 5 ms. The list, with
numbers: `docs/specs/2027-01-01-performance-opportunities.md`.

`crowd-500` now ends by rout after about 2 seconds (seeds 1 to 4), so its timing no longer says much.

## The first round of fixes built (2027-01-01, on top of `c1ca52c`, cloud VM, release, seed 1, timing alone)

`mixed-500`, three runs: mean 3.0 to 3.2 ms, 99th percentile 7.95, 7.96 and 13.85 ms (one noisy: same
fight, same final state). Before, on the same machine: mean 12.7 to 14.4, 99th 41 to 57. The fight itself is
unchanged. That is at the 8.3 ms budget on this VM, not comfortably inside it.

`terrain-mixed-500`, never timed before: mean 4.2 ms and 99th 10.7, from over 55 ms mean. Its worst steps
are those where churned ground makes every shared route out of date at once.

Then bows with no shot took up the thinking rhythm everyone else has (B1 in the list, which changes fights):
`mixed-500` mean 2.1 to 2.2 ms, 99th 4.8, two runs. Inside the budget on this VM.

Open until `mixed-500` is timed on the M1 Max.
