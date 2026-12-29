# ADR-001: Rust and Bevy

Status: accepted by Mitchell, 2026-12-29

**Decision.** The game is written in Rust on the Bevy engine, with versions pinned exactly and changed
only between milestones.

**Why.** The design needs about 500 thinking soldiers on screen. Rust with Bevy is built for large
numbers of things. Godot with C# has a better editor but fits crowd simulation less well; TypeScript
in a browser is easiest to share but has the least room for performance.

**What it costs.** Bevy breaks its API with every release, about four times a year. Most tools have to
be built. Compiles are slow. ADR-002 keeps the breakage in one place.
