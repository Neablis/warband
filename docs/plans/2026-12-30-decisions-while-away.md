# Decisions made while Mitchell was away

Mitchell, 2026-12-30: "Go ahead with your own recommendations, and record the question and the
recommendation you sent with for future reference". Each row is a question that would have gone to
Mitchell, the recommendation, and that it was acted on. Any of them can be overturned.

| # | Question | Recommendation, acted on | To undo it |
|---|---|---|---|
| 1 | May speed targets be set after the M1 Max is measured? | Yes. The gate's old numbers stay until then, and its box stays open | Nothing was changed |
| 2 | Should fights use the same maths library on every machine, so a seed gives the same fight on the Mac and in the cloud? | Yes, with the `libm` crate, but only if no existing fight changes | Revert that commit in part 2 |
| 3 | What counts as one character dominating? | Far beyond the same scenario's other fights, not a fixed multiple: in an ordinary 10 v 10 someone always does about 2.5 times their share | Part 6 |
| 4 | The "one action over 70%" alarm fires on every scenario if counted by damage. Count it how? | By actions started, guards and dodges included | Part 10 |
| 5 | The process says a fresh session builds. Hand off, or build here? | Build here, since nobody is awake to start another session | Not applicable |
| 6 | The process says a milestone waits for the last one's merges. Wait? | No, Mitchell asked for the troops next. Stack them on M3's top; nothing is merged | Close the troops PRs |
