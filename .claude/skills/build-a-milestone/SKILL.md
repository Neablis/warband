---
name: build-a-milestone
description: Orchestrate the next warband milestone end to end. Plan it with Mitchell, have subagents build and review the parts as one stack of draft PRs, run the one full CI on the top part, support Mitchell's playtest, and close the gate on a prose-only part 0 that merges last. Loads one sub-skill per stage. Use when Mitchell says "next milestone", "start M1", "build the milestone", or similar.
---

# Build a milestone

The process and its reasons are in `docs/guidelines/building-a-milestone.md`. This skill is the
orchestrator: it loads one sub-skill per stage and hands every hands-on step to a subagent.

| Stage | Load | Who does it |
|---|---|---|
| Decisions, part 0, the parts, the tasks | `plan-a-milestone` | you |
| Each part: red test, code, scoped checks, draft PR | `build-a-part` | `phase-implementer` |
| Each part once, and again after a serious finding | `review-a-part` | `part-reviewer` |
| Main merged in, CI, playtest, gate boxes, retro, close | `close-a-milestone` | a subagent, then you |

**Planning and building are separate sessions.** If this session wrote the plan, hand off now
(`/next-prompt`) and stop. Before starting, check the last milestone's PRs are all merged.

## Your own rules

- **You never read or write source code.** Start with
  `touch "$(git rev-parse --absolute-git-dir)/warband-orchestrator"`: from then on a hook refuses
  this session's edits under `crates/`, `apps/` and `content/`.
- **You own** the decisions with Mitchell, the task list, PR state, and answering Mitchell.
- **Every wake re-reads your whole context.** Do not subscribe to PR activity. Subagent reports
  wake you. While CI runs or you wait on a merge, use one scheduled check-in (about 30 minutes for
  CI), run `node scripts/pr-digest.mjs` once, and act on everything it prints in one batch. Never
  poll or `sleep`.
- **A subagent that has reported is closed.** Every follow-up goes to a new one.
- **`node scripts/brief.mjs <M> <part>` writes the brief**, with `--fix <findings file>` for a
  follow-up, `--plan <ref>:<path>` while the plan is only on part 0's branch, and `--base <branch>`,
  which part 1 of a milestone stacked on an unmerged one needs. Add only what the plan cannot know.
  At most about 15 files. No code excerpts, no pasted diffs. A hook refuses a brief that lacks a
  field.
- **Keep your context small.** Never read job logs: send a red run to a subagent with `ci-triage`
  and ask for the cause in under 200 words.
- **The parts are one stack, and you never wait on a merge.** Dispatch part K+1's builder as soon as
  part K's report names its push, alongside part K's reviewer: at most two parts in flight. A fix
  goes to the lowest part it touches and is merged upward (`docs/guidelines/stacked-prs.md`).
- **CI runs once, on the top.** Every part is a draft and runs none, so `ci-ok not run` is normal.
- **Park what needs Mitchell.** When a part fails its gate for a reason the plan did not foresee, or
  hangs on a call that is Mitchell's, write the question and your recommendation down, stop work on that
  part, and build the parts that do not need the answer. One fix against the written design is fine; a
  second try at the same gate box is not. Ask when Mitchell is next here.
- **Reuse two worktrees** for the whole milestone, one per part in flight: check out the next branch in
  one that is already built. A new worktree builds Bevy from nothing.
- **Models:** Opus plans and does the riskiest part's extra review; Sonnet builds, reviews, closes,
  and runs this session once the plan exists; the cheapest model triages logs. Name the model in
  the dispatch, never in a PR title, body or commit subject.
- **Merges are Mitchell's:** the top part's PR, then part 0. **Fun is Mitchell's too:** no agent
  ticks a gate box that says a fight feels good.
- Speak to Mitchell on a finding that needs a decision, a failure, something ready to play, or a
  question. Every message about a session, PR or build carries its link or its command.
- **One hand-off,** for the gate close once CI is green on the top. One more mid-build only past
  about 200k of context, and never while a subagent is running.
