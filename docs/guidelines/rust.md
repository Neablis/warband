# Rust

Mitchell does not read Rust, so nothing here waits for him to spot a problem. What a machine can
check is in `Cargo.toml` (`[workspace.lints]`), `clippy.toml`, `deny.toml` and
`scripts/check-sim-wall.mjs`. These are the rest, for whoever builds or reviews.

- **Handle the case, don't silence the lint.** An `#[allow]` or `#[expect]` needs a comment saying why
  the failure cannot happen, and the PR says so in plain English. Prefer `#[expect]`: it complains
  once it is no longer needed.
- **Tests may panic only in `#[test]` functions and `#[cfg(test)]` modules.** A helper in `tests/`
  is not covered; give it a `Result` or let the test unwrap.
- **Make wrong states unrepresentable.** An `enum` with data beats two flags and an `Option` that must
  agree. Match every variant, with no `_` arm on our own enums, so a new one fails to compile.
- **Errors are values.** Return `Result` with `?`. A program that cannot continue returns an error
  from `main` that names the file or value at fault.
- **Numbers.** `as` truncates and wraps without saying: use `From`, or `TryFrom` and handle it. Guard
  division and normalising against zero (`normalize_or_zero`), so NaN never enters a fight.
- **Order.** `sim` uses `Vec` and `BTreeMap`. Sorting by a float uses `total_cmp` and breaks ties on an
  id. A dependency that iterates a hash map inside is still a hash map.
- **Borrow before cloning.** A `.clone()` that only quiets the compiler, in code that runs per soldier
  per step, is a finding.
- **Small public surface.** `pub` only what another crate calls.
- **New dependencies are a decision.** Say in the PR what it does and why we don't write it. Engine
  versions are pinned (ADR-001); `rust-toolchain.toml` moves only between milestones.
