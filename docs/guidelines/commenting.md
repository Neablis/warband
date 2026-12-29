# Comments

- Say **why**, never what. If the code needs a "what", rename something.
- Public items in `sim` get one `///` line when their name leaves out a unit, a range or an order:
  "metres per second", "0 to 1", "after movement, before attacks".
- Give the source of a number that came from a decision or a measurement: `// design section 3`,
  `// playtest 01`.
- No history. What the code used to do is in git.
- No commented-out code and no bare TODO. A known gap is a known issue; cite its id.
- Write "PR 12", not "#12".
