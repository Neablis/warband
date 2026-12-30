# M4 — The first troops

**Goal:** a shield, a warrior and an archer each have one job, each counters the next because of how they
work, and each does what you expect when commanded.

Design: `docs/specs/2026-12-29-basic-troops-design.md`. Roles: `docs/specs/2026-12-29-class-roles-design.md`.

## Scope

In: the three types as data; arrows, flat and arcing; reduced friendly fire; what each type does without
orders; the smallest set of orders; playing each type; the triangle's tests, run with M3's tools.

Out: clerics, mages, rogues, ultimates, new skills, squads and officers, nerve, trust, terrain, and the
first group tactics (see Decisions).

## Decisions

Mitchell, 2026-12-30, asked for this milestone to be built after M3 without waiting: "Go ahead with your own
recommendations". The questions and the recommendations taken are in
`docs/plans/2026-12-30-decisions-while-away.md`.

## Parts

In `docs/plans/2026-12-30-m4-the-first-troops.md`.

## Exit gate

From the design's section 10. Numbers hold, or Mitchell accepts the measured ones.

- [ ] Every fight without the new types ends in the same state as before this milestone
- [ ] Favoured type wins 60 to 75% at 10 v 10 and at 40 v 40, equal levels, starting 25 m apart, 400 seeds; 1 v 1 is recorded
- [ ] Each type against itself splits evenly
- [ ] A mix of all three beats each single-type army of its size more than half the time
- [ ] Firing into the melee wins no more than 55% against holding fire
- [ ] In each class, expert play wins clearly more often than plain play (M3's scores)
- [ ] 500 soldiers with archers on both sides stay within M2's speed targets on the M1 Max
- [ ] CI is green on the top part's head
- [ ] Mitchell predicts the matchups and orders before seeing results, and each surprise is explained
- [ ] Mitchell commands the losing side at 10 v 10 and can win by position and timing
- [ ] Mitchell names every type in a still picture within two seconds
- [ ] **Mitchell says each of the three is fun to play and does what they expect when commanded**
