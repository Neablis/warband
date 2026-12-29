---
name: write-a-test
description: Write a test in warband that is worth its cost. Name what would break, pick the cheapest layer, reuse what exists, and prove the test can fail before calling it done. Use when adding a test, covering a case, or when a fix needs regression coverage.
---

# Write a test

`docs/guidelines/testing.md` is the reference. **Step 5 is the one that matters and the one most
likely to be skipped.**

1. **Name the failure in one sentence:** "if X changed, Y would break and nobody would notice." If
   you cannot, there is no test to write.
2. **Pick the layer** from the table in `testing.md`. Almost always a unit test in `sim`. If the
   answer is "it feels wrong", that is a playtest, not a test.
3. **Check it is not already covered:** `grep -rn "<function>" crates apps --include=*.rs`. Extend an
   existing test before adding one.
4. **Fix the seed and the step count.** Never the clock. For "usually wins", run many seeds in
   `--profile sim-test` and assert a range; measure it first and set the range around what you saw.
5. **Prove it can fail.** Break the code it protects: delete the guard, flip the comparison. Run it
   and read the message: it must fail for your reason, not because something panicked. Restore, run
   again, green. Put the edit and the real failure text in the report. If it passes with the code
   broken, it proves nothing.
6. **Run the narrowest command:** `cargo test -p sim <name>`.
