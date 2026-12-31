---
name: plan-a-milestone
description: Plan a warband milestone before any code. Find it, settle its open decisions with Mitchell (showing how anything on screen looks and controls), open the prose-only part 0 with a subagent decomposition map that splits the work into parallel parts with exclusive files and fixed contracts, and list the tasks. Loaded by build-a-milestone; ends with a hand-off, not with code.
---

# Plan a milestone

1. **Find it.** The session-start digest names it. Read the milestone file in full. If TODO, STATUS
   and the milestone file disagree about which one is current, say so first.
   If it builds a class, troop type, skill or ultimate, also read "How to use this guide" in
   `docs/specs/2026-12-29-class-roles-design.md`.
2. **Settle every open decision with Mitchell**, in plain language, with a recommendation for each.
   This is the only step that needs Mitchell in the room, so nothing may be left open.
   - **Show, don't describe.** For anything on screen, a mockup or a picture; for anything played,
     what each key and click does and what the player sees when it goes wrong.
   - Challenge weak ideas, including Mitchell's. Approval of a direction is not approval to build.
3. **Open part 0** as a draft PR on the session's own branch, after merging `main` into it. Prose
   only: the answered decisions in the milestone file, any ADR, and the plan in `docs/plans/`
   (`docs/plans/README.md` has the shape). Its branch must not look like a part's. It merges last.
4. **Decompose before splitting into a stack.** Write the plan's `## Subagent decomposition map`
   first (template and column rules: `docs/plans/README.md`; reasons:
   `docs/guidelines/building-a-milestone.md`). Fix the shared types, data schemas, commands and
   events as named contracts. If they need code before parallel work, part 1 is that interface part
   (the 0.5 role) and the parallel parts branch from it; otherwise say which existing contracts
   every part builds against. Put rules (`sim`) below what draws them (`view`, `sandbox`), so the
   rules are tested before anyone looks at them.
5. **One row per part, one owner per row.** Name its exclusively owned files with entry points and
   test files, what it depends on and what it may run parallel with (the DAG, and the critical path
   below the table), its worktree slot and branch `claude/m<N>-part<K>-<slug>`, the tests that go
   red first with their scoped, hash or matrix evidence, what can be seen or played when it is
   done, and its context in files. Over about 15 files, or needing a file another row owns, split
   or resplit it. Shared files (`lib.rs`, `content/tuning.ron`, the milestone file, STATUS) go
   under the table as coordinator-sequenced, owned by no row.
6. **Name the other roles and the integration order** under the table: coordinator (interfaces,
   integration, CI, tuning, merge order, never implementation), one fresh reviewer per part, and
   the measurement subagent running in parallel. Integration order is every part once, in stack
   order. Then run `node scripts/check-plan-decomposition.mjs` and fix what it names.
7. **Create the tasks:** one per part, one each for review, measurement, the stack's CI, the
   playtest, and the close. Mark which tasks the DAG lets run at the same time.

Done when part 0 is open, the decomposition check passes, and every part could be handed to a fresh
subagent with only its row, its contracts and its part section. Then hand off with `/next-prompt`: a
fresh session builds.
