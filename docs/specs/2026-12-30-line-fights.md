# Line fights: engagement, nerve, ground (built 2026-12-30, PR #42)

Big fights were blind charges because position had no cost, battles ended
only by annihilation, and ground did not matter. Three keystones, only in
scenarios marked `line_fight: true` (duels/M1-M3 untouched, hashes held):

- **Engagement:** enemy within 2.3 m pins you to the fight. Giving ground
  in contact is slow (0.42x) and invites an opportunity hit on a cooldown.
  Commitment, flanks and reserves gain meaning.
- **Nerve-lite:** morale from nearby deaths, local odds, flank pressure,
  wounds; recovery behind friends. Break at 18 (rout home, rally at 55),
  a side mostly routed loses. Purple nerve bar, orange wavering, red routed.
- **Hold ground:** `objective: HoldGround(center, radius, hold_steps)`;
  uncontested presence banks time. Shields plant on the ring.
- **Orders:** Reserve (hold behind line until contact, line break, or
  Commit) and Commit join Hold/Advance/FallBack, same commands player/AI.

Measured in the M4 milestone file. Open: terrain, squads/officers, full
nerve, commander UI beyond per-type orders.
