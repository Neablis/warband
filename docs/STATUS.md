# Status

The resume-from-here file. Live instruction only: when a milestone closes, its story moves to the
milestone file and this keeps a pointer. A stale line here is worse than a missing one.

## Where the work is right now

**M1, the duel, is planned and not started.** Mitchell settled its decisions on 2026-12-29: they are in
`docs/milestones/M1-the-duel.md`, its six parts are in the plan, and both are on part 0, the draft PR that
merges last. M0 is closed. M0's gate, retro and spend are in
`docs/milestones/M0-a-window-that-opens.md`. Its code is on `main` (merge `2394208`), and the close merges
with PR 1.

## Next action

1. Build M1 in its own session, once Mitchell approves the build: "Build M1 with the build-a-milestone
   skill". Mitchell plays after part 4, before part 6 starts.
2. M1's first Rust PR is the first to use the shared build cache, so record what its CI run took. With no
   cache the Bevy job took 5 min 26 s (PR 4), against 34 min 5 s before that PR.

Not tried yet: a real cloud session (`docs/guidelines/cloud.md`).

## Where the history went

Nothing archived yet.
