# KI-20261230-c: group tactics are not built, and groups pile onto one target

- **Severity:** major for how group fights read. Mitchell's M4 playtest,
  2026-12-30: "i dont believe the ai strategems really worked with the
  groups, like the circling many vs 1."
- **Where:** `docs/specs/2026-12-29-group-tactics-design.md` (approved, not
  built), `crates/sim/src/ai.rs`.
- **What happens:** the strategems doc is real, but its first stage was
  resequenced out of the first-three-troops milestone into the next roadmap
  step ("The first group tactics", TODO Later 1). M4's scope lists it as out.
  There is no caller, no tactic knowledge, no copying a veteran, and none of
  the eight tactics (Surround, Ring, Shield wall, Flank, Screen, Hunt the
  soft target, Wait for the opening, Fall back to friends) as called
  behaviours. What exists is M2's emergent surrounding: each soldier steps
  away from allies and toward the target's back on its own.
- **Measured 2026-12-30** (audit, 100 seeds, span = 360° minus the largest
  angular gap between attackers round the target):
  - Against a standing target given 30 s, three equals settle at ~199° mean
    span, over 180° three quarters of the time. In a live one-v-three the
    target dies in ~4.5 s and over-180° holds only 47% of the time:
    circling is real but transient, which is the gap Mitchell felt.
  - Group fights pile on: in mixed 10v10 under Advance, on average 72% of a
    side targets the same single enemy. Melee has no load-balancing, no
    screen, no flank party. Archers focus fire deliberately.
  - The champion ring works as M2 designed (ring span 314°), but only two
    recruits strike at once (the PLACES stopgap), so it reads as a waiting
    ring, not a team-up. Nobody coordinates the rush on an opening.
- **Fixed in M4's playtest pass** (orders layer, not tactics): Hold archers
  never shot (0 arrows in 20/20 trials); Advance arrived in a straight
  radial line (contact span 14° vs 68°) and repealed the fear cap (17.9 of
  20 recruits within 3 m of a champion vs 5.0 without orders); places
  against a feared enemy were not released when an order took the holder
  away. All three are fixed and tested
  (`a_held_archer_still_shoots`, `advance_does_not_repeal_fear_of_a_champion`).
- **Still open, for the group-tactics step:** the ladder, the veteran who
  calls, raggedness, the eight tactics, replacing PLACES=2 with
  fear-thinning, warrior preferring broken/pinned targets (basic-troops
  default, not built), and the shield no-chase leash being porous against a
  kiting enemy at 3.9 m.
- **First seen:** 2026-12-30, Mitchell's M4 playtest.
