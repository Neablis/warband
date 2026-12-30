# Status

The resume-from-here file. Live instruction only: when a milestone closes, its story moves to the
milestone file and this keeps a pointer. A stale line here is worse than a missing one.

## Where the work is right now

**M2, the crowd, is built, frozen and waiting for Mitchell's final playtest.** The six parts are one
stack of draft PRs; the top is PR #24, build 7d49695, CI green. This prose is part 0 (PR #16), which
merges last. The gate, with what is ticked and why the rest is not, is in
`docs/milestones/M2-the-crowd.md`.

## Next action

1. Mitchell plays build 7d49695 with the sheet in `docs/playtests/02-crowd.md`, and makes his calls on the
   unmet gate boxes.
2. Merging: the parts are a GitHub stack with merge commits, which GitHub's web merge refuses without a
   rebase. The plan is to Unstack PR #24, retarget it to `main`, then merge it with a merge commit.

Cloud sessions: use the **warband** environment (`docs/guidelines/cloud.md`).

## Where the history went

Nothing archived yet.
