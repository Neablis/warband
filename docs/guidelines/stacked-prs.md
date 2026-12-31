# Stacked pull requests

Part 1 branches from `main`. Every other part branches from the last dependency in its
decomposition-map row's integration order, and its PR targets that branch, so each PR shows only its own change. Independent
parts share a base and build in parallel; they are stacked in the map's integration order as they
land, by merging each into the next and retargeting its PR. Nobody waits for a merge to keep
building.

1. **Every part is a draft.** Drafts run no CI.
2. **Taking `main` in:** merge it into part 1, then merge each part into the one above, to the top.
   Pick ADR and known-issue numbers only after this.
3. **A fix** goes on the lowest part whose code it changes, then upward the same way. A conflict is
   resolved on the upper part, and recorded as a decomposition failure for the retro: parallel parts
   with exclusive files and fixed contracts should not conflict.
4. **Merge, never rebase.** Rebasing a part breaks every part above it.
5. **Before the top is marked ready,** retarget it to `main` and check
   `git diff origin/main...HEAD --stat` holds every part and nothing else.
6. **Landing:** Mitchell merges the top with "Create a merge commit". That lands every part. Close the
   lower drafts with one line naming the merge commit, then merge part 0.
