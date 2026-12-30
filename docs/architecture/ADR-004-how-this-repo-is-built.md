# ADR-004: How this repo is built

Status: accepted by Mitchell, 2026-12-29

**Decision.** Work goes in milestones with a written exit gate. A main session orchestrates and never
writes code; cheaper subagents build one part each from a brief, and a fresh reviewer reads each part
(every push, until Mitchell approved the change on 2026-12-30).
A milestone is one stack of draft pull requests with one full CI run and one playtest at the top.
Process rules are hooks and scripts where they can be. The scripts are plain Node with no packages.

**Why.** The same process has given Mitchell steady output from cheap subagents in another repo. What
was specific to that product was left behind, and this copy starts smaller on purpose.

**What it costs.** Overhead on small work. If a rule or hook here does not pay for itself by the end of
M2, the retro removes it (`docs/guidelines/retiring-a-rule.md`).
