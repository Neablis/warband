# KI-20261229-b: parts of "the fight waits for a press" have no test

- **Severity:** minor, a test gap. The code is right today.
- **Where:** `apps/sandbox/src/main.rs:295-310` and `255` (start gate and restart).
- **What happens:** each of these can be broken with the tests still green: a click on the Controls panel starting the fight; R or a modifier key starting it; a button held through R reaching the new fight. Expected: a test that fails for each.
- **Why not fixed here:** as KI-20261229-a.
- **First seen:** 2026-12-29, review of PR 11 at `1ee8a0e`. The mutations were the reviewer's and were not repeated at `c0ed003`, where no test presses R or a modifier before the start.
