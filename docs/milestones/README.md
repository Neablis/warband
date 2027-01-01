# Milestones

One file each. A milestone is a promise about what will be true, and its **exit gate** is the only
definition of done.

| # | Name | What it proves | Plan tasks |
|---|---|---|---|
| M0 | A window that opens | The tools, the checks and the process work, before anything depends on them | 1 |
| M1 | The duel | One fight, one against one, is worth another round | 2 to 11 |
| M2 | The crowd | The same rules are fun outnumbered, and hold up at 500 soldiers | 12 to 14 |
| M3 | The instrument | Inventing a scenario and getting a verdict on it is fast | its own plan |
| M4 | The first three troops | Shield, warrior and archer counter each other by how they work | its own plan |
| M5 | Ground rules | Guard and movement rules everyone fights by, stats and nerve as data | its own plan |
| M6 | The company | One order language for player and AI; command a squad and inhabit a soldier | its own plan |
| M7 | First command | The loop around three linked battles is worth repeating, as commander and as soldier | its own plan |
| M8 | Terrain | Where a battle happens matters, and looks like it matters | its own plan |
| M9 | Abilities, stats and leveling | Growing a soldier is worth doing | its own plan |

What comes after is listed in `TODO.md` and gets a file when it is planned.

## What a milestone file holds

Its goal, what is in and out of scope, its decisions with dates, its parts, `## Exit gate` with
checkboxes, and at close its retro and `## Spend` block. The scripts find the gate by that heading and
the current milestone by the last line of this file, so keep both as they are.

## Closing a gate

1. Every box is ticked with evidence beside it. An unmet box keeps the gate open; Mitchell may amend
   it, and the amendment is recorded.
2. Write the retro and paste the `## Spend` block into the milestone file.
3. Run `node scripts/milestone.mjs close <M>`, read the preview, then add `--confirm`. It ticks the
   TODO row, moves the marker and the line below, and prunes candidates this milestone absorbed.
4. Rewrite STATUS's *Where the work is right now* and *Next action*.
5. Delete the finished plan, after moving anything lasting to an ADR or a known issue.
6. If the script lists a file near its size budget, retire a rule from it.

All of it lands in part 0, in one go.

Current milestone: M4 — The first troops
