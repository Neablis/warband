# CLAUDE.md

Read `AGENTS.md`: it is the one operating manual here, and everything in it is binding. The
session-start digest already told you the current milestone, its gate and what is open.

- Where the work is right now: `docs/STATUS.md`
- What comes next, in order: `TODO.md`; gates: `docs/milestones/`
- What the game is: `docs/specs/2026-12-29-warband-game-design.md`
- Why things are the way they are: `docs/architecture/` (ADRs)
- How to build a milestone: `docs/guidelines/building-a-milestone.md`, run by the
  `build-a-milestone` skill
- Tests, playtests, reviews, comments: `docs/guidelines/`
- Known and unfixed: `docs/known-issues/open/`

Four rules worth repeating:

1. **Nothing is built before Mitchell approves it.** Approving a direction is not approving a build.
2. **Before calling a failure flaky, `grep -ri "<symptom>" docs/known-issues/`.** In `sim` nothing is
   flaky: the same seed gives the same fight, so a test that fails sometimes found a real bug.
3. **A test is not done until you have seen it fail** for the reason it names (`write-a-test`).
4. **Verification scales to the change.** Prose runs nothing. Scoped code runs its own packages. The
   whole workspace is CI's, once, on the milestone's top part.
