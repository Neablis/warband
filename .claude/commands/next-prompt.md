---
description: Write a self-contained prompt for the next session from real state (branch, PRs, checks, what is proven and what is assumed), then start or offer that session.
argument-hint: "[optional: what the next session should focus on]"
---

# Hand off to the next session

Focus (may be empty): **$ARGUMENTS**

1. **Establish the state, don't recall it.** Run `git status -sb`, `git log --oneline
   origin/main..HEAD`, `git worktree list` and `node scripts/pr-digest.mjs`. In a milestone session
   also run `node scripts/session-metrics.mjs --milestone <this session's transcript>`.
2. **Separate proven from assumed.** For each claim: did I run the command, or do I believe it? Was
   the game actually played, by whom? Put anything unverified in the prompt as unverified.
3. **Write the prompt** as one block a reader with none of this conversation can use, under about 60
   lines: the first instruction (which skill to run on which milestone); branch, PRs and shas; what is
   done and proven, with evidence; what is done but not verified; the one next step; surprises that
   would cost time to find again; where to read in. Point at files instead of repeating them. State,
   not story.
4. **Update `docs/STATUS.md`** if the hand-off changes who holds the work.
5. **Start it, or offer it.** Mid-milestone, start the next session yourself. Between planning and
   building, or between milestones, offer it and let Mitchell start it. Either way give Mitchell the
   session's link and the exact one-line prompt. Then stop.
