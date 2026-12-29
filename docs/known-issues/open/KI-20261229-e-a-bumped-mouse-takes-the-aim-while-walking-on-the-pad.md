# KI-20261229-e: bumping the mouse while only walking on the controller takes the aim

- **Severity:** minor. The next controller button or right-stick push takes it back, and an attack still aims at the enemy.
- **Where:** `crates/view/src/input.rs`, `Hands::frame`.
- **What happens:** walk with the left stick, no button held, and brush the trackpad or mouse. The fighter faces the resting cursor. In that state, unplugging the controller also does not hold the fight. Expected: a small brush changes nothing.
- **Why not fixed here:** as KI-20261229-a.
- **First seen:** 2026-12-29, second review of PR 15 at `f9be84a`, from the code.
