---
name: review-a-part
description: Review policy for one milestone part in warband. One full review per part, another only after a serious finding, one extra fresh pass on the riskiest part, every finding fixed or answered, and when a part and the stack are done. Use when a part's builder has reported, and again when a fix has.
---

# Review a part

1. **One full review per part**, by a new `part-reviewer` (Sonnet) on the PR and its own base, when its
   builder has reported. **Review again only after a fix to a blocker or major finding**, or a fix that
   changed a rule no finding named. Give it the path of the last review's file and nothing else
   about it. A push that merges, or fixes minor findings, gets no review of its own. The PR's `Red first`
   lists the edits to `sim` that no test caught (`scripts/mutants.mjs`): the reviewer reads that list
   first. The pass is adversarial on determinism and layers: iteration order, dice draws, the sim
   wall, view holding no rules, and any golden hash change justified by the rule that changed, not
   merely re-recorded. Editing a shared file, or a file another part owns, is a finding. A part that
   changes anything drawn gives the reviewer its picture (`make shot`, see `cloud.md`).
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

## Minor findings wait

Keep them in one list. When the last part is built, one builder fixes them all, each on the lowest part
it touches, and merges upward once. One reviewer then reads that batch, before CI. A minor finding goes
earlier only when a serious one in the same part is being fixed anyway.
