---
name: plan-a-milestone
description: Plan a warband milestone before any code. Find it, settle its open decisions with Mitchell (showing how anything on screen looks and controls), open the prose-only part 0, split the work into one stack of parts, and list the tasks. Loaded by build-a-milestone; ends with a hand-off, not with code.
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
4. **Split the parts into one stack.** One theme each, small enough to review in one sitting. Branch
   `claude/m<N>-part<K>-<slug>`, K from 1. Part 1 branches from `main`; part K+1 from part K's head,
   its PR on part K's branch. Put rules (`sim`) below what draws them (`view`, `sandbox`), so the
   rules are tested before anyone looks at them.
5. **For each part, name** its files with entry points and test files, the tests that must go red
   first, and what can be seen or played when it is done. If that is over about 15 files, split it.
6. **Create the tasks:** one per part, one for the stack's CI, one for the playtest, one for the
   close.

Done when part 0 is open and the plan names every part. Then hand off with `/next-prompt`: a fresh
session builds.
