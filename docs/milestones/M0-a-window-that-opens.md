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

## Evidence gathered before the close

For the session that ticks the boxes. All of it is for part 1 (PR 2); its head is `9bfd21c`.

- **Window:** Mitchell ran `cargo run -p sandbox` on 2026-12-29: "Yes, i see a black window, with a
  dropdown with one option, ready. No errors in terminal but one warning". The warning is bevy_egui
  turning off bindless textures, which it does not support on Metal.
- **Power curve:** three tests, each seen failing first. The edits and failure texts are in the PR body.
- **No Bevy in `sim`:** with Bevy added on purpose, the wall script failed and `cargo tree` listed it.
  Both were run on the Mac. In CI, the `sim` job passed on `9bfd21c`.
- **CI:** run 52576384398. green on `9bfd21c`. `changes` took 8 s, `scripts` 20 s, `sim` 8 s,
  `workspace` 34 min 5 s (lint 5 min 53 s, tests 27 min 6 s, saving the cache 51 s) and `ci-ok` 5 s.
  That was with no cache. The job's limit is 40 minutes.
- **Commit hook:** blocked a real `git commit` of a type error (E0308), and HEAD did not move.
- **Builder and reviewer:** two builder runs and two reviews finished. The second review had no
  findings. The instruction fixes are on this branch.
