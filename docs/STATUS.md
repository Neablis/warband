# Status

The resume-from-here file. Live instruction only: when a milestone closes, its story moves to the
milestone file and this keeps a pointer. A stale line here is worse than a missing one.

## Where the work is right now

**M0's code is on `main`** (merge `2394208`): four packages, the power curve, and a sandbox window that
Mitchell has seen open. What is left of M0 is its close, on this branch, which is part 0 and merges
last. The evidence is in the milestone file.

## Next action

1. **Before M1, approved by Mitchell on 2026-12-29 and being built** on
   `claude/ci-cloud-rust-safeguards`: one small PR, not a milestone part.
   - *CI time:* a CI build profile without optimisation, a dependency cache saved from `main` so that
     every PR can use it, and a time budget that CI reports against. On the first run, with no cache,
     Bevy took 6 minutes to lint and 27 to test; everything else took seconds. GitHub filed that
     run's 1.6 GB cache under PR 2 alone, so no later PR can use it. Record the new times. Mitchell also asked that a change with no
     Rust in it never runs the full CI: prose already skips it, a scripts-only change does not yet.
   - *Cloud development:* one setup script for the Mac, the cloud and CI, a pinned Rust version, and a
     short guide to what works in the cloud. Seeing the window and judging feel stay on the Mac.
   - *Rust that Mitchell cannot review:* stricter lints (no `unsafe`, no careless panics, no unordered
     collections in `sim`), dependency security and licence checks, a Rust section for the reviewer and
     a short guide, and a plain-English summary on every code PR: what changed in the game, what could
     go wrong, and which test proves it.
2. A fresh session closes M0 on this branch, with evidence for each gate box. Mitchell merges it last.

## Where the history went

Nothing archived yet.
