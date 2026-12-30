# Standing rules for every builder tonight

Nobody is awake to answer a permission prompt; a prompt hangs you forever.

- Never rewrite or discard git history or shelve changes: no amending, rebasing, hard resets, stashing or
  force-pushing. A mistake gets a new commit. Commit and push early and often.
- A hook asks for permission when a Bash command merely contains the text of such a command. So write long
  commit messages, PR bodies and docs with the Write tool, then use `git commit -F <file>` or `-F body=@<file>`,
  and describe such commands in words. If you really need one, do not work around the hook: choose another way
  or report BLOCKED.
- Work only in the worktree the brief names. Do not touch /home/user/warband itself or other worktrees.
- `gh pr` and GraphQL do not work. Open the draft PR with
  `gh api repos/neablis/warband/pulls -f title=... -f head=<branch> -f base=<base> -F draft=true -F body=@<file>`,
  with the body laid out as the repo's PR template. Keep model names out of commits, PR text and code, except
  the commit trailer below. Do not subscribe to the PR.
- PR bodies end with:

      🤖 Generated with [Claude Code](https://claude.com/claude-code)

      https://claude.ai/code/session_01PDLEVVRK2Eyw3oFJQGEePD

- Commit messages end with the two attribution lines your own system reminder gives you (Co-Authored-By and
  Claude-Session), naming the model that did the work.

- Use `--profile ci` for view, sandbox and batch, `--profile sim-test` for sim. Name packages with -p.
- `node scripts/mutants.mjs <base>` on your diff before the last push, if cargo-mutants is installed. If it is
  missing, or would take past about 15 minutes, say so and skip.
- The golden hashes in crates/sim/tests/golden.rs never change. If your change moves one, your change is wrong:
  find why, or report BLOCKED.
- Other agents may be compiling: take no wall-clock timings. Count instructions (scripts/perf.mjs) instead.
- docs/STATUS.md, docs/plans/ and docs/milestones/ belong to part 0: do not edit them, report what they need.
- Final report under 3,000 characters, under the phase-implementer headings. For a design question the plan does
  not answer, take the simplest reading and list it under Judgement calls.
