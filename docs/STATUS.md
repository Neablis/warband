# Status

The resume-from-here file. Live instruction only: when a milestone closes, its story moves to the
milestone file and this keeps a pointer. A stale line here is worse than a missing one.

## Where the work is right now

**M0 is current and being built.** The design is approved (2026-12-29) and Mitchell approved this build
the same day. `main` holds the process, the docs and the checks, and no game code. M0 is one part, on
`claude/m0-part1-workspace`; this branch is part 0, prose only, and merges last.

Part 1 (PR 2) is built and reviewed with no open findings, and Mitchell has seen the window open. CI is
green on it, and it waits for Mitchell to merge. The evidence is in the milestone file.

## Next action

1. **Mitchell** merges PR 2 with "Create a merge commit".
2. **Before M1, approved by Mitchell on 2026-12-29:** one small PR, not a milestone part, from `main`
   once PR 2 is merged.
   - *CI time:* a CI build profile without optimisation, a dependency cache saved from `main` so that
     every PR can use it, and a time budget that CI reports against. On the first run, with no cache,
     Bevy took 6 minutes to lint and 27 to test; everything else took seconds. GitHub filed that
     run's 1.6 GB cache under PR 2 alone, so no later PR can use it. Record the new times.
   - *Cloud development:* one setup script for the Mac, the cloud and CI, a pinned Rust version, and a
     short guide to what works in the cloud. Seeing the window and judging feel stay on the Mac.
   - *Rust that Mitchell cannot review:* stricter lints (no `unsafe`, no careless panics, no unordered
     collections in `sim`), dependency security and licence checks, a Rust section for the reviewer and
     a short guide, and a plain-English summary on every code PR: what changed in the game, what could
     go wrong, and which test proves it.
3. A fresh session closes M0 on this branch, with evidence for each gate box. Mitchell merges it last.

## Where the history went

Nothing archived yet.
