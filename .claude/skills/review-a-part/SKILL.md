---
name: review-a-part
description: Review policy for one milestone part in warband. A new part-reviewer subagent after every push, one extra fresh pass on the riskiest part, every finding fixed or answered, and when a part and the stack are done. Use right after a push to a part's PR.
---

# Review a part

1. **After every push, a new `part-reviewer`** (Sonnet) on the PR and its own base. On a re-run give
   it the path of the last review's file and nothing else about it. The PR's `Red first` lists the
   edits to `sim` that no test caught (`scripts/mutants.mjs`): the reviewer reads that list first.
   A part that changes anything drawn gives the reviewer its picture (`make shot`, see `cloud.md`).
2. **The riskiest part gets one extra pass**, on Opus, with no earlier review's file. In this repo
   that is usually the part that changes how a step is ordered or how a hit is decided.
3. **Work every finding.** Fix it, or answer why not. A finding is a claim to check against the
   code, not an order (`docs/guidelines/working-a-review.md`).
4. **Post a short comment on the PR**: a verdict line and one line per blocking finding, about 10
   lines at most. You post it, never the reviewer, and never the review file itself.
5. **Fixes go to a new `phase-implementer`** whose brief is printed by
   `node scripts/brief.mjs <M> <part> --fix <review file>`.
6. **A part is done** when every finding is fixed or answered and the fixes have reached the top.
   **The stack is ready** when every part is done and CI is green on the top part.
