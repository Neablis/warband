# The crowd

M2's playtest and the first stop rule.

**Build:** 7d49695, the top part (PR #24), CI green (Actions run 52697023000). The game is the same as f5b9abd; 7d49695 adds a test and docs. From a checkout of that
sha, run `make play SCENARIO=champion-v-twenty`, and change the name for another scenario.

**Known to be unfinished:** a lone fighter rarely has a chance against three (KI-20261229-g), a champion
almost always falls to twenty (KI-20261229-h), and health bar rules wait for a later redesign.

## What to play, about twenty minutes

1. `duel`, the ordinary soldier, then `duel-veteran`, which is the opponent from M1
2. `one-v-three`
3. `champion-v-twenty` as the champion, then Tab to a recruit
4. `champions`
5. `crowd-500`

X on the controller or F on the keyboard shoves. The d-pad or mouse wheel zooms.

## Questions

1. In 1 v 3, did standing still lose and moving well let you win? Did moving matter more than swinging
   well? Did stamina ever stop you? (The gate's first box is your answer.)
2. Did plowing through recruits feel great, and could carelessness still kill you?
3. As a recruit facing the champion, what did you do that helped, and did shoving matter?
4. When you fell and woke as someone else, what did you want to do next?
5. In the big fight, could you find yourself and tell what was happening?

Then, asked on its own: **are both the duel and the crowd fun?**

## Answers

### First trial sitting, 2026-12-29, build 6004d0b

Builders were compiling on the machine during this sitting. Mitchell's words:

- "Getting a bit of lag in the 500 test, we might need to work on more optimizations on large battles before expanding the functionality to really hit the big battle goals"
- "No issues with changing targets i think, nothing i saw"
- "When doing champion versus 20, i can tab to an opponent, im assuming you can always tab to other team right now"
- "When changing between scenarios, corpses/healthbars stay on screen" (later: "it was just the healthbars, no bodies")
- "Shove doesnt really seem to do anything, and isnt really fun"
- "The healthbars make the 500 person simulator impossible to see anything, its more of a mess, than fun atm"
- "We should have a simple MAKE command to build the game"

### Second sitting, 2026-12-29

The build played was not written down with these answers. Mitchell typed or chose them at the close.

- Question 1, did standing still lose and could moving well win: "Yes, moving mattered"
- "Are the duel and the crowd both fun?": "Yes, both"
- Questions 2 and 4 got no answer. On counting the sheet as answered: "Count it answered"
- The 500-soldier gate boxes, measured with Chrome and other apps open: "Count them"
- The shove gate box: "Move it to next phase"
