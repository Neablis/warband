# Status

The resume-from-here file. Live instruction only: when a milestone closes, its story moves to the
milestone file and this keeps a pointer. A stale line here is worse than a missing one.

## Where the work is right now

**M0's code is on `main`** (merge `2394208`): four packages, the power curve, and a sandbox window that
Mitchell has seen open. What is left of M0 is its close, on this branch, which is part 0 and merges
last. The evidence is in the milestone file.

## Next action

1. **Mitchell** merges PR 4 with "Create a merge commit": faster CI, a cloud setup script and the Rust
   safeguards, approved on 2026-12-29. It is reviewed and its CI is green. With no cache, the Bevy job
   took 5 min 26 s, against 34 min 5 s before it.
   - The merge starts one more cold build, on `main`, which fills the cache every PR can read. Check that
     it passed. The first Rust PR after it shows the time with a cache, which nobody has seen yet.
   - Not tried yet: a real cloud session (`docs/guidelines/cloud.md`).
2. A fresh session closes M0 on this branch, with evidence for each gate box. Mitchell merges it last.

## Where the history went

Nothing archived yet.
