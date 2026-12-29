# M0 — A window that opens

**Goal:** the Rust workspace, its checks and this repo's process all work, while there is almost
nothing in them to go wrong.

## Scope

In: Task 1 of `docs/plans/2026-12-29-combat-sandbox-duel-and-crowd.md`. The four packages (`sim`,
`view`, `sandbox`, `batch`), the level-to-power curve, and a sandbox window that opens. One part.

Out: anything that moves or fights.

## Decisions

- 2026-12-29: Rust and Bevy, versions pinned exactly (ADR-001).
- 2026-12-29: M0 goes through the whole process for one small part, to test the process itself.
- 2026-12-29: Mitchell approved building it as planned: one part, two draft PRs.

## Exit gate

- [ ] `cargo run -p sandbox` opens the window on Mitchell's Mac with no errors in the terminal
- [ ] The power curve matches the design: 4x points at level 5, 16x at 9, about 724x at 20 (tests, each seen failing first)
- [ ] `sim` pulls in no Bevy: the wall script and CI's `cargo tree` step pass, and each was seen failing on a deliberate breach
- [ ] CI is green on the part's PR, with the time each job took written here
- [ ] The commit hook was seen blocking a real compile error
- [ ] The builder and the reviewer each finished a real run, and whatever was wrong with their instructions is fixed
