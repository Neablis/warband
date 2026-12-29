# Retiring a rule

Every rule in a first-read file is paid for on every call of every session. Do this when
`node scripts/surface-size.mjs` marks a file as near its budget, and at each milestone's close.

A rule goes when a hook or check now enforces it, when nothing has broken it or needed it for two
milestones, when it repeats another file, or when the thing it guarded is gone. A hook goes when it
misfires twice.

Delete it, and say in the commit what it was and why it went. If its reason still matters, that belongs
in an ADR. Raising a budget is a decision for the commit message, not a way around this. Never retire an
invariant without Mitchell.
