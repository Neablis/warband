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
and runs only checks for the packages it touched. A new reviewer reads every push; a new builder fixes
what it finds. The next part starts as soon as the one below it is pushed, so at most two are in
flight. See `stacked-prs.md`.

Builders share this machine. Two Bevy builds at once are slower than one after the other, and any
timing taken meanwhile is worthless.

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
