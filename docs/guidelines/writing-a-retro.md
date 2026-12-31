# Writing a retro

At the end of the milestone's file, written while closing it. About a page.

1. **What was promised and what is true now**, in two sentences.
2. **What playing it taught us.** Which numbers moved, and what that says about the design.
3. **What went wrong**, each with its cause. A defect the review should have caught, a brief that left
   something out, a check that passed when it should not have. Decomposition failures by name: a
   conflict between parallel parts, a part that could not be handed over from its map row, and any
   implementation the coordinator wrote itself, with why the plan made it necessary.
4. **What changes because of it.** For each: a hook or a check, with the result it should have and how
   the next retro will know. If it can only be prose, say which file. If nothing changes, say so.
5. **What to remove.** A rule or hook that never fired, or fired wrongly twice.
6. **`## Spend`**, pasted from `node scripts/session-metrics.mjs --milestone <transcript>`, with
   `--parts` and `--lines-added`. Run it in the session that did the work.

Compare with the last milestone. One milestone's numbers mean little alone.
