# ADR-003: Abilities, classes and relics are data

Status: accepted by Mitchell with the design, 2026-12-29. Built after the recruit's week, the step
that follows M2.

**Decision.** Content is RON files that combine shared primitives: action, target, effect, status,
trigger, condition. A missing idea is added to `sim` as a general primitive. No item or class gets its
own code. Each piece of content is labelled Experimental or Proven, and the game loads only Proven.

**Why.** New classes and relics can be tried in the sandbox without a rebuild and compared in bulk.
Rust code per ability is unlimited but slow to try; a scripting language is a second language to
maintain and slower in crowds.

**What it costs.** A truly new idea needs a primitive first. The primitives must not grow into an
abstract puzzle: add one only when a real skill or relic needs it.
