# Testing

A test is worth writing when it would catch a mistake nothing else would.

## 1. Which layer

| What could break | Layer | Runs |
|---|---|---|
| A formula, a rule, one step of a fight | unit test beside the code in `sim` | always |
| Who usually wins, how long fights last | many seeds, in `crates/sim/tests/balance.rs`, `--profile sim-test` | when rules or tuning change |
| The same seed repeating exactly | compare the state hash of two runs | always |
| Input, figures, reactions | unit test on the plain function in `view`, with no window | always |
| 500 soldiers fast enough | `batch --timing`, alone on the machine | by hand, recorded in the playtest file |
| Whether it looks right or feels good | nobody's test. Mitchell plays it | playtest |

If a thing in `view` can only be tested by opening a window, move the decision out of the Bevy system
into a plain function and test that.

**The alarms for a broken minute** run in CI's `sim` job: `batch --alarms content/fun-baselines.ron`, the
players ai:0.3, ai:0.5 and ai:0.8 over 400 seeds, on every scenario the file lists. The lines are in `crates/sim/src/alarm.rs`. A
new scenario is listed or left out with a reason. A line crossed needs a reason that is true of that scenario and of each player kind it
names;
never move a line or invent a reason to get a run through. None reads decisions a minute: Mitchell has not
said what counts as one.

**Verification scales to the change** (tiers in `AGENTS.md`). For gameplay tweaks during a
playtest loop, fast feedback wins: targeted tests for the rule touched, plus the win-matrix CI
subset for the matchups the tweak can move. The full matrix and full suite run at gate and
merge, not per tweak. A tweak is done when it builds, its targeted checks pass, and nothing
that would change what Mitchell is about to test regressed; CI carries the rest.

## 2. Three questions

Can you name a change that breaks this test? Would that change break no other test? Would it be a real
bug and not just a refactor? A "no" to any of them means delete it.

## 3. Red first

Break the code the test protects, run it, and read the message: it must fail for your reason. Restore
it and see green. The PR records the edit and the failure text. A test never seen red is a claim.

## 4. Fights and chance

- Fix the seed and count steps. No sleeping, no clocks.
- Never loosen a range to make a balance test pass. Either the change is wrong, or the target moved and
  Mitchell agreed to it.
- Set a range from a measurement, over enough seeds that chance alone does not cross it. Write the
  measured value beside it.
- Build the smallest scene that shows the rule. Two fighters, not twenty.
- Once Mitchell has tuned `tuning.ron` by playing, tests that need exact numbers set their own tuning
  instead of reading that file.
