# ADR-002: The simulation knows no engine

Status: accepted by Mitchell with the design, 2026-12-29

**Decision.** All rules live in `sim`, plain Rust with no Bevy, no clock and no other source of
randomness than one seeded generator. It advances in fixed steps and takes the same `Command` from
players and AI. `view` draws it; `sandbox`, `batch` and later `game` are thin programs on top.

**Why.** Engine upgrades touch only `view` and the programs. Thousands of fights can run with no
graphics to check balance. The same seed repeats the same fight, so a bug can be replayed. The player
can take over any soldier because there is no player-only path. Whatever is proven in the sandbox is
already in the game.

**What it costs.** `view` must copy state out of `sim` every frame, and Bevy's own systems cannot be
used for rules.
