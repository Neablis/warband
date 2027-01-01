# KI-20270101-b: the drag preview shows a looser line than a shield wall takes

- **Severity:** minor. The soldiers go to the right places; the preview is wider than they end up.
- **Where:** `slot_positions` in `crates/view/src/overlay/placement.rs`.
- **What happens:** dragging out a line for shields previews it 1.2 m a man. They then stand as a wall
  at 0.9 m (`shield_wall_spacing`). Once the order lands, the marks are right.
- **Why not fixed here:** a wall's places are worked out in `sim` only for a squad already under the
  order, so the preview needs them for an order not yet given.
- **First seen:** 2027-01-01, reading the code while building the shield wall.
- **Resolved:** 2027-01-01. The preview asks `World::planned_line`, which uses the wall's own places, and
  draws a bar where the wall is closed. Proven by `crates/sim/tests/planned_line.rs`. It also showed that a
  shield who did not fit in a pass was sent beyond the rocks; he now stands in the rank behind.
