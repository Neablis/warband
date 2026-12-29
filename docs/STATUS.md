# Status

The resume-from-here file. Live instruction only: when a milestone closes, its story moves to the
milestone file and this keeps a pointer. A stale line here is worse than a missing one.

## Where the work is right now

**M0 is current and being built.** The design is approved (2026-12-29) and Mitchell approved this build
the same day. `main` holds the process, the docs and the checks, and no game code. M0 is one part, on
`claude/m0-part1-workspace`; this branch is part 0, prose only, and merges last.

The process files were adapted from another of Mitchell's repos. Their script and hook tests pass, but
nothing has been exercised on a real milestone yet: not the builder and reviewer agents, not CI on a
pull request, not the commit hook against a real `cargo`. M0 is small on purpose, to find what is
wrong with them.

## Next action

1. Finish part 1: build, review, fix, then one full CI run (Task 1 of
   `docs/plans/2026-12-29-combat-sandbox-duel-and-crowd.md`).
2. **Mitchell:** run `cargo run -p sandbox` on part 1's branch and say what opened.
3. Close M0 on this branch, with evidence for each gate box.

## Where the history went

Nothing archived yet.
