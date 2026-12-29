# KI-20261229-d: the fight log can say "you were busy" when stamina was the reason

- **Severity:** minor. The fight is unchanged; only the account of it is wrong.
- **Where:** `apps/sandbox/src/log.rs`, `nothing_because` and `attack`.
- **What happens:** press RB, then pull RT during the quick's wind-up with under 13 stamina left after the quick. The quick is not upgraded, and the trigger's line reads "started nothing, you were busy". Expected: the trigger's line says stamina was too low for a heavy.
- **Why not fixed here:** as KI-20261229-a.
- **First seen:** 2026-12-29, second review of PR 15 at `f9be84a`, traced in the code and not run.
