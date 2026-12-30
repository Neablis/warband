# Status

The resume-from-here file. Live instruction only: when a milestone closes, its story moves to the
milestone file and this keeps a pointer. A stale line here is worse than a missing one.

## Where the work is right now

**M2, the crowd, has passed its gate and has its retro.** Its code is on `main` (PR #24, merge ae384a0).
Mitchell says both the duel and the crowd are fun, so stop rule 1 is met. The record is in
`docs/milestones/M2-the-crowd.md`. `TODO.md` still marks M2 current: `milestone.mjs close M2` refuses while
no unticked milestone row follows it.

## Next action

1. Mitchell merges part 0 (PR #16).
2. Mitchell picks what is planned next: item 1 under "Later" in `TODO.md`, or an idea in
   `docs/candidates.md`. Nothing is built before Mitchell approves it.
3. Once that milestone has its row in `TODO.md` and its file, run `node scripts/milestone.mjs close M2`,
   then again with `--confirm`.

Cloud sessions: use the **warband** environment (`docs/guidelines/cloud.md`).

## Where the history went

Nothing archived yet.
