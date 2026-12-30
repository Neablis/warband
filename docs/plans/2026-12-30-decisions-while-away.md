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
| 7 | The roadmap puts the first group tactics in the troops step. Build them in the same milestone? | No. Get the three types right first; tactics follow as the next step | Add a part to M4 |
| 8 | Can the triangle's numbers be tuned without Mitchell? | Only the design's starting values, each change written down. A rule change waits | Restore the design's table |
| 9 | Which keys pick troops and give orders? | 1, 2, 3 for the type; Z hold, X advance, C fall back, G fire or hold fire; Q flat or arcing | Change the key table in M4 part 6 |
| 10 | Mitchell is meant to predict the matchups before seeing results. How, if they are run overnight? | Results go below the questions in the playtest sheet, and are not told in chat | Not applicable |
| 11 | Row 5 said to build in one session. It is now past the size where the process hands off. Hand off? | Yes, after part 2 was pushed; the next session was started from this one | Not applicable |
| 12 | The shared `libm` maths keeps every built-in scenario the same, but changes some fights at other slider values (turn rate 700, for one). Keep it? | Yes. The condition in row 2 was the built-in fights, and they hold | As row 2 |
| 13 | The 20 second no-blow draw turns some champion wins into draws (52 of 400 against 5 recruits), because the last recruit backs away for ever. Change the rule, or the AI? | Neither. No shipped scenario loses more than 1 fight in 400 to it. The AI is the real fault, but fixing it changes existing fights, so it waits for Mitchell (KI-20261230-a) | `stalemate_draw: false` in a scenario file |
| 14 | The four scores do not reliably put the duel first. The builder had it first (48 against 45 for ten times the health), but the review found openings counted more than once, a penalty in the design left out, and a cutoff the ranking hangs on. What now? | Fix only what is wrong against the design, measure once more, and record the result whatever it is. No score, weight or cutoff is changed to make the duel win. The gate box stays open, and the ranking is for Mitchell to judge. Later parts go on, using the raw numbers | Part 7 |
| 15 | A scripted player that only blocks and punishes openings beats the master 54.5% of the time, where the AI at skill 0.8 manages 34.5%. Weaken it? | Not weaken, but make its timing human. The lead comes from pressing on the exact step: with slightly coarser timing it wins 30.5 to 33.5%, no better than the AI. So this is not evidence that blocking is too strong, and KI-20261230-b is to say so | Not applicable |
| 16 | Row 15 expected human timing to leave the block-and-punish player no better than the AI. It still beats the master 50.8% of the time (AI at 0.8: 34.5%). Weaken it further? | No. Its timing was chosen before measuring. Most of the lead is that it hits back 150 to 250 ms after it feels its own block, where the AI takes 250 ms or more, and at the AI's delay a quick cannot land. So whether blocking is too strong is open, and is yours to judge by playing (KI-20261230-b) | Part 5 |
| 17 | The design gives the decisions band as 12 to 30 a minute and says both sides score down, but no point of zero for the upper side. Where? | At 60, the mirror of the lower side (half of 12), chosen before measuring | Part 7 |
| 18 | With the four scores corrected, the duel does not rank first: duel 25.8, ten times the health 26.2 (instant kills 18, one recruit in forty 11). "Waiting" scores 0 in both, at 114 to 137 decisions a minute. What now? | Nothing is changed. The gate box stays open. The likely fault is what counts as a decision (every guard re-raise counts, even one that cannot take effect), which is yours to define | Part 7 |
| 19 | Not a recommendation: Mitchell's own call, superseding rows 6 and 11's follow-on. Should M4 wait until guard and movement changes are designed and built? | Mitchell, 2026-12-30: "Hold M4 after M3". Finish M3 and stop. A small guard-and-movement milestone comes next, to be designed with Mitchell; it is not approved to build, and nothing in M3 anticipates it | Say otherwise |
| 20 | Not a recommendation: Mitchell's own call, closing row 18. Drop the single fun ranking from M3's gate and keep the raw measures as alarms? | Mitchell, 2026-12-30: "Drop the ranking". The gate box is replaced; the combined score goes from part 7. What counts as a decision is still undefined, so no alarm depends on decisions a minute | Say otherwise |
| 21 | Not a recommendation: Mitchell's own call. The alarms read only the 0.5 AI. Add 0.3 and 0.8, and fail when standing still beats acting? | Mitchell, 2026-12-30: "Do both alarm changes". The reckless and cautious players stay out, since they trip "one action over 70%" by how they are written | Part 10 |

## Waiting for Mitchell

| What | Why it was not done | Recommendation |
|---|---|---|
| Register `implementer-report-check.mjs` in `.claude/settings.json`, under PreToolUse for `SubagentHandback`, so an over-long builder report is refused before it is delivered | It changes the session's own hook settings, and only a builder asked for it. Until then the check runs after delivery | Yes |

## Mitchell's design input, 2026-12-30, for the guard-and-movement milestone

As relayed from the session where Mitchell gave it:

- Blocking feels strong in play, most of all in champion v 20. Suggested: a blow that overwhelms the guard
  falls through to health.
- Running away should be made a poor choice by the mechanics, not by an AI tweak (KI-20261230-a).
- Morale is needed so that a lost battle is not certain death, with retreat as a real process.
- On row 18: Mitchell asked why the duel must be the most fun and is not sure what counts as a decision.
  Settled for the ranking by row 20; what counts as a decision is open.
