# KI-20261229-c: most "why you fell" lines can be swapped with every test green

- **Severity:** minor, a test gap. The wording is right today, but a swap would tell the player the wrong reason.
- **Where:** `crates/view/src/report.rs`, tests of `fall_line`.
- **What happens:** swapping the texts of `Swinging` and `Recovering`, or `Staggered` and `DodgingLate`, leaves the tests passing: one checks two exact lines, the other only that lines differ. Expected: a table of every cause and its line.
- **Why not fixed here:** as KI-20261229-a.
- **First seen:** 2026-12-29, review of PR 11 at `1ee8a0e`.
