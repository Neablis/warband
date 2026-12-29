---
name: ci-triage
description: Find the root cause of a failing GitHub Actions check in warband and reproduce it locally with the narrowest command, without filling the caller's context with logs. Use when a PR check is red or a CI run failed.
---

# Triage a red check

1. **Name the job.** `gh pr checks <n>`; `ci-ok` only reports the others, so look past it. Confirm the
   run is for the PR's current head.
2. **Read only the failure:** `gh run view <run> --log-failed | tail -150`.
3. **Search the known issues:** `grep -ri "<symptom>" docs/known-issues/` before calling anything
   flaky. A failure that moves between runs is a timing or ordering bug. In `sim` there is no such
   thing as flaky: the same seed must give the same fight, so a test that fails sometimes has found
   a real defect.
4. **Reproduce narrowly.** `scripts`: `node scripts/lint.mjs`, `node --test <file>`. `sim`:
   `cargo test -p sim --profile sim-test <test>`. `workspace`: `cargo clippy --profile ci -p <package>
   --all-targets -- -D warnings`, `cargo test --profile ci -p <package> <test>`. `deny`: `cargo deny
   check advisories licenses sources`, if installed. Passes on the Mac and fails in CI: suspect a
   system library, a missing display or sound device, or floating-point differences between machines.
5. **Report in under 200 words:** the job, the cause with file:line, whether it reproduced, the
   lowest part it belongs to, and the fix you would make. Do not fix it, and never re-run it.
