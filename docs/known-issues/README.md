# Known issues

Defects found and not fixed yet. One file each in `open/`, moved to `resolved/` with the commit that
fixed it and how that was proven, or to `dormant/` when the code it concerns is gone.

Name it `KI-YYYYMMDD-<letter>-<slug>.md`, starting with a heading that begins with the same id:

```
# KI-20270105-a: guard stays up after the window loses focus

- **Severity:** major. The player blocks forever until they press guard again.
- **Where:** `crates/view/src/input.rs`
- **What happens:** steps, scenario and seed. What was expected.
- **Why not fixed here:**
- **First seen:** 2027-01-05, playing `duel`
```

Search here before calling anything flaky: `grep -ri "<symptom>" docs/known-issues/`.
"It isn't fun" is not a known issue. It keeps the milestone's gate open.
