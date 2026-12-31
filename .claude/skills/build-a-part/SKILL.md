---
name: build-a-part
description: The hot loop for one milestone part in warband, run by a phase-implementer subagent. Red-first test, implement, scoped local checks (never the whole workspace), self-check of its own diff, push, and a draft PR on the part below it. Use when building or fixing one part of a milestone.
---

# Build a part

One part, one owner, one branch in the stack, one **draft** PR. The branch is
`claude/m<N>-part<K>-<slug>`; the hooks know a part by that name. The brief names the base, which is
what the decomposition map says this part depends on, not always the part below it.

1. **Red first** (`write-a-test`). Write the test, run it, see it fail for the reason it names.
2. **Implement** inside the files your row owns, against the contracts it names. A doc or comment
   that your change makes untrue is in scope even when the brief does not list it. Shared files
   (`lib.rs`, `content/tuning.ron`, STATUS, the milestone file, the plan) are coordinator-sequenced:
   never edit one in parallel, report the change it needs. A contract that turns out wrong is
   reported the same way, not edited toward a neighbouring part. Move-only commits and behavior
   commits are separate.
3. **Scoped checks**, and nothing more:
   - `cargo test -p <each package you changed>`, with `--profile ci`, the profile the commit hook
     builds too. Balance tests run many fights: run `sim`'s with `--profile sim-test`, as CI does.
   - A change to a public type or function in `sim` adds `cargo check --profile ci --workspace --tests`.
   - `cargo fmt --all` and `cargo clippy --profile ci -p <package> --all-targets -- -D warnings`.
   - `node scripts/lint.mjs`.
   - A change to `sim`: `node scripts/mutants.mjs origin/<base>`, which needs `cargo-mutants`. It
     lists the edits no test catches: add the test, or say in the PR why the edit changes nothing.
     Put what it lists, or that it was not run and why, under `Red first` in the PR.
   - A rules or tuning change: the `batch` command the plan names, same seeds, before and after.
   - A change to what is drawn or played: run the sandbox once and check the terminal for errors.
     Say plainly what you could and could not see.

   A hook refuses whole-workspace tests here; CI runs them once, on the top part. The commit hook
   checks formatting and that the touched packages compile.
4. **Self-check** `git diff origin/<base>...HEAD`: scope, invariants, comments.
5. **Push, then open the PR as a draft** with `gh pr create --draft --base <base>`. Fill the
   template, including its `Part K of N` line. Never mark a part ready yourself.
   In a cloud session `gh pr create` does not work: use
   `gh api repos/{owner}/{repo}/pulls -F draft=true -f title=<title> -f head=<branch> -f base=<base> -F body=@<file>`.
6. **Report** in the `phase-implementer` format. You are then closed.

**A fix** is the same loop on the same branch, by a new agent from a brief. It goes on the lowest
part whose code it changes, then upward: check out each part above in turn, `git merge` the one
below, push, to the top. Report every part's new sha. Never rebase or force-push a part.
