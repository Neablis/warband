---
name: close-a-milestone
description: Test and close a warband milestone. Bring main into the stack, mark the top part ready for the one full CI run, prepare and support Mitchell's playtest, tick gate boxes only with evidence, write the retro, run milestone close, update STATUS and delete the plan. Use once every part of the stack is done.
---

# Close a milestone

Steps 4 to 6 run in a fresh session, started once CI is green on the top part.

1. **Test the stack on the top part.** One subagent: merge `origin/main` into part 1 and carry it up
   to the top; retarget the top PR to `main`; check `git diff origin/main...HEAD --stat` lists every
   part's files and nothing else; mark the top ready. A red job goes to `ci-triage`, and its fix to a
   new `phase-implementer` on the lowest part it touches. Never re-run a red job to make it green.
2. **Prepare the playtest** (`docs/guidelines/playtesting.md`). Build it first, so Mitchell does not
   wait on a compile. Give the exact command, the scenarios, the controls and the sheet in
   `docs/playtests/`.
3. **Mitchell plays.** Write down the answers in Mitchell's words. A change is a fix on the lowest
   part it touches, then play again. Numbers tuned with the sliders are committed as saved. If it is
   not fun, the gate stays open: say what is wrong and repeat. That is the milestone working.
4. **Tick gate boxes only with evidence:** a run, a commit, a file and line, or Mitchell's words. An
   unmet box stays open, or Mitchell amends it. It is never ticked as "deferred".
5. **Close on part 0.** Merge `main` in, then: the retro in the milestone file
   (`docs/guidelines/writing-a-retro.md`), with its `## Spend` block from
   `node scripts/session-metrics.mjs --milestone <transcript>`; `node scripts/milestone.mjs close <M>`,
   then again with `--confirm`; STATUS's *Where the work is right now* and *Next action*; delete the
   plan after moving anything lasting to an ADR, the milestone file or a known issue, and drop its
   entry from `scripts/check-plan-decomposition.mjs` if it was grandfathered there.
6. **Merges are Mitchell's:** the top part with "Create a merge commit", which lands every part, then
   part 0. Then close each lower draft with one line naming the merge commit, and
   `rm "$(git rev-parse --absolute-git-dir)/warband-orchestrator"`.
