# Playtesting

Fun is a gate here, and only Mitchell can tick it. The job of an agent is to make a playtest cheap and to
lose nothing Mitchell says.

**Before**
- Build it first (`cargo build --release -p sandbox`), then give one command that starts it.
- One line on the controls. The scenarios to try, in order, and about how long it takes.
- A sheet in `docs/playtests/` with at most five questions. Ask what happened, not whether it is good:
  "when you lost, did you know why?" beats "is the combat fair?".
- Say what is known to be unfinished, so nobody reports it.

**During**
- Sliders are for finding numbers. Mitchell saves; the saved file is the answer.

**After**
- Write the answers in Mitchell's words. Do not soften them.
- Sort each one: a bug (known issue or a fix now), a number (commit it), a missing reaction (often why a
  fair hit feels unfair), or a design problem, which goes back to the spec with Mitchell.
- Change one thing at a time where you can, or the next session cannot tell what helped.
- If the balance tests now fail, do not adjust them quietly: say which, by how much, and ask.

**Not fun yet** is a normal result. Say what is wrong in one sentence, propose the smallest change that
would test the idea, and play again. After three rounds with no progress, stop tuning numbers and
question the rule.
