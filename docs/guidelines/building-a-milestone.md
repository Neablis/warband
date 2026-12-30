# Building a milestone

Run by the `build-a-milestone` skill. This is the shape and the reasons.

```
design ──► plan session ──► build session ──────────────► close session
           decisions        part 1 ► part 2 ► … ► top     gate, retro, STATUS
           part 0 (prose)   build, review, fix each        part 0 merges last
                            one CI run on the top
                            Mitchell plays it
```

## 1. Plan

Every decision is settled with Mitchell before part 1, because the build then runs without them.
Decisions about how something looks or controls are shown, not described. The answers go in the
milestone file and the plan, on **part 0**: a prose-only draft PR that also tracks the gate and merges
last. The planning session ends with a hand-off.

## 2. Build

One theme per part, one branch, one draft PR on the part below. The builder starts with a failing test
and runs only checks for the packages it touched. A new reviewer reads each part once, and again only
after a serious finding; a new builder fixes what it finds. Minor findings are fixed together at the end,
because every fix is merged up through each part above it. The next part starts as soon as the one below it is pushed, so at most two are in
flight. See `stacked-prs.md`.

Builders share this machine. Two Bevy builds at once are slower than one after the other, and any
timing taken meanwhile is worthless. A new worktree also starts with nothing built: on a cloud machine
with 4 cores, alone, on 2026-12-30, the tests outside `sim` took 134 seconds to build from nothing and 51
with the dependencies already there. So a milestone keeps two worktrees and reuses them.

A part that waits on Mitchell is parked, and the others go on. In M3 the fun score was fixed, reviewed
and finally removed over an afternoon, when it was already known to miss a gate box only Mitchell could
change.

Builders run unattended, so a hook refuses them a history rewrite instead of asking. In M3 one waited 80
minutes at that question overnight.

## 3. Test and play

When every part is done, `main` is merged in from the bottom, the top PR is retargeted to `main` and
marked ready, and CI runs once. Then Mitchell plays (`playtesting.md`). Fixes go to the lowest part they
touch. For M1 and M2 this loop is the milestone: expect several rounds.

## 4. Close

A fresh session ticks the boxes with evidence, writes the retro and runs the close script. Mitchell
merges the top part, then part 0.

## Models

| Role | Model |
|---|---|
| Planning, the riskiest part's extra review, a decision the plan missed | Opus |
| Orchestrating once the plan exists, building, reviewing, closing | Sonnet |
| Reading CI logs | the cheapest |

On a rate limit, drop one tier and note it. Never retry in a loop.

## Hand-off

`/next-prompt` writes it. Hand off after planning, before the close, and mid-build only past about
200k of context and never while a subagent is running. A fresh session is cheaper than carrying a long
one, because every call re-reads everything before it.
