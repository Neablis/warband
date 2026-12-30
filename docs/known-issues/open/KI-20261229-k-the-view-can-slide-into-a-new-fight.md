# KI-20261229-k: a fight restarted before its first step is slid to, not cut to

- **Severity:** minor. The camera takes a third of a second to reach the new player.
- **Where:** `crates/view/src/draw.rs` (`camera`)
- **What happens:** before the first press, press Tab, then R or pick another scenario. The camera cuts only when the step count goes down, and it goes from 0 to 0.
- **Why not fixed here:** the program would have to tell the view that a fight is new, for a case that is hard to reach.
- **First seen:** 2026-12-29, reviewing M2 part 5.
