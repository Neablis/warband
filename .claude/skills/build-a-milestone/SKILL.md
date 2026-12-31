---
name: build-a-milestone
description: Orchestrate the next warband milestone end to end. Plan it with Mitchell, coordinate subagents building the decomposition map's parts in parallel as one stack of draft PRs, with review and measurement alongside, run the one full CI on the top part, support Mitchell's playtest, and close the gate on a prose-only part 0 that merges last. Loads one sub-skill per stage. Use when Mitchell says "next milestone", "start M1", "build the milestone", or similar.
---

# Build a milestone

The process and its reasons are in `docs/guidelines/building-a-milestone.md`. This skill is the
orchestrator: it loads one sub-skill per stage and hands every hands-on step to a subagent.

| Stage | Load | Who does it |
|---|---|---|
| Decisions, part 0, the decomposition map, the tasks | `plan-a-milestone` | you |
| Each part, in parallel where the map's DAG allows | `build-a-part` | one fresh `phase-implementer` per part |
| Each part once as it lands, again after a serious finding | `review-a-part` | one fresh `part-reviewer` per part |
| Matrix, perf and fun measures, from the interface part | the plan's measurement row | a measurement subagent, in parallel |
| Main merged in, CI, playtest, gate boxes, retro, close | `close-a-milestone` | a subagent, then you |

**Planning and building are separate sessions.** If this session wrote the plan, hand off now
(`/next-prompt`) and stop. Before starting, check the last milestone's PRs are all merged.

## Your own rules

- **You never read or write source code.** Start with
  `touch "$(git rev-parse --absolute-git-dir)/warband-orchestrator"`: from then on a hook refuses
  this session's edits under `crates/`, `apps/` and `content/`.
- **You are the coordinator, and you never implement.** You own interfaces, integration, CI, tuning
  decisions, merge order, the decisions with Mitchell, the task list, PR state, and answering
  Mitchell. Everything else is dispatched. If you write implementation anyway, the plan failed:
  record why, and the missing row, for the retro.
- **Every wake re-reads your whole context.** Do not subscribe to PR activity. Subagent reports
  wake you. While CI runs or you wait on a merge, use one scheduled check-in (about 30 minutes for
  CI), run `node scripts/pr-digest.mjs` once, and act on everything it prints in one batch. Never
  poll or `sleep`.
- **A subagent that has reported is closed.** Every follow-up goes to a new one.
- **`node scripts/brief.mjs <M> <part>` writes the brief**, with `--fix <findings file>` for a
  follow-up, `--plan <ref>:<path>` while the plan is only on part 0's branch, and `--base <branch>`
  only to override the map's dependency base, as part 1 of a milestone stacked on an unmerged one
  needs. Add only what the plan cannot know.
  At most about 15 files. No code excerpts, no pasted diffs. A hook refuses a brief that lacks a
  field.
- **Keep your context small.** Never read job logs: send a red run to a subagent with `ci-triage`
  and ask for the cause in under 200 words.
- **Dispatch from the map, not from the stack.** The plan's decomposition map is the schedule: start
  every part whose dependencies have landed, in its named worktree slot, and never wait on a merge.
  The interface part goes first; independent parts then run in parallel. Before building, run
  `node scripts/check-plan-decomposition.mjs`: a plan with no map goes back to planning, it is not
  improvised here. Parts integrate in the map's stack order; a fix goes to the lowest part it
  touches and is merged upward (`docs/guidelines/stacked-prs.md`). A conflict between parts is a
  decomposition failure: note it for the retro instead of quietly resolving your way past it.
- **Shared files are sequenced by you, edited by one dispatched owner.** `lib.rs`, `tuning.ron`, the
  milestone file and STATUS are in no builder's scope. When integration needs one changed, dispatch
  that single edit; two builders never touch it at once.
- **Review and measurement start with the build.** Each part's reviewer is dispatched when its
  builder reports, not when the stack is done. The measurement subagent starts at the interface
  part and reports per part; timing runs go alone, never beside a compile.
- **CI runs once, on the top.** Every part is a draft and runs none, so `ci-ok not run` is normal.
- **Park what needs Mitchell.** When a part fails its gate for a reason the plan did not foresee, or
  hangs on a call that is Mitchell's, write the question and your recommendation down, stop work on that
  part, and build the parts that do not need the answer. One fix against the written design is fine; a
  second try at the same gate box is not. Ask when Mitchell is next here.
- **Reuse the map's worktree slots** (two built worktrees by default): check out the next branch in
  one that is already built. A new worktree builds Bevy from nothing, so parallel means the DAG
  allows it and a slot is free, not a fresh worktree per part.
- **Models:** Opus plans and does the riskiest part's extra review; Sonnet builds, reviews, measures, closes,
  and runs this session once the plan exists; the cheapest model triages logs. Name the model in
  the dispatch, never in a PR title, body or commit subject.
- **Merges are Mitchell's:** the top part's PR, then part 0. **Fun is Mitchell's too:** no agent
  ticks a gate box that says a fight feels good.
- Speak to Mitchell on a finding that needs a decision, a failure, something ready to play, or a
  question. Every message about a session, PR or build carries its link or its command.
- **One hand-off,** for the gate close once CI is green on the top. One more mid-build only past
  about 200k of context, and never while a subagent is running.
