# M2 paused: findings from the cloud session, 2026-12-30

Mitchell paused the cloud session because another worktree is working on the same branches. This note
is what that session needs to know. Nothing here is a new decision beyond those quoted.

## Two sessions were on the part 6 branch

`c902181` ("write a soldier's sprites only when they change") was pushed to
`claude/m2-part6-five-hundred` from the other worktree, on top of the cloud session's merges. The top is
now `f5b9abd`. Nothing was overwritten: the cloud session never force-pushed. **One session should own
the M2 branches from here.**

## Pushed by the cloud session

Fetch before working: every M2 branch moved.

| Branch | What changed |
|---|---|
| parts 1 to 6 | `main` at `a9bf714` merged up the stack |
| parts 3 to 6 | three shove review minors: a knock's last step no longer reads as walking, knockback is in the hash test, the design spec mentions knockback |
| `claude/clever-margulis-67c81f` (part 0) | switching and step time figures; the amended gate below; the sheet's first question |

PR 24 is a draft again. PRs 18 to 22 and 24 are a GitHub stack, so PR 24's base cannot be changed to
`main`; marking it ready starts CI without that.

## Checks

- Full CI passed on `ee88188`. It has not run on `f5b9abd`, and `c902181` has not been reviewed by the
  cloud session.
- `main` has since moved to `b79ef96` (documents only), which the stack does not have.
- The 500-soldier speed and frame rate boxes need the M1 Max with one copy of the game running.

## Balance: what Mitchell decided

The three balance tests are `#[ignore]`d, so a green CI does not show them.

| Gate box | Measured over 400 fights | Mitchell's choice | Left to do |
|---|---|---|---|
| Against three | the AI wins 0, moving or not | judge by playing | he plays `one-v-three` |
| Champion | wins 399 against five, 393 against six, 5 against twenty; about half against twelve (from KI-20261229-j, not re-run) | even match is twelve | change the test from twenty to twelve; correct the spec's level 9 points from 16 |
| Shove | recruits win 395 with it, 397 without, against twenty | smarter shoving | new AI work |

The gate text on part 0 already reads as decided. **The tests and the spec do not yet match it.**

## Smarter shoving: not done

A builder was stopped mid-experiment. It had no result to report and nothing was committed. It was
trying this in `crates/sim/src/ai.rs`: a recruit that fears its enemy, and has no opening, shoves instead
of hanging back when `shove_is_worth_it` says so. It was also varying how close an ally must be to count
as flanking and how far off the recruit may shove from. Start from KI-20261229-j and measure again.
