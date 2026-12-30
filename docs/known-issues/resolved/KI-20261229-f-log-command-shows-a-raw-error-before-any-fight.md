# KI-20261229-f: `sandbox -- log` prints a raw system error before any fight has been logged

- **Severity:** minor. Only the message is poor.
- **Where:** `apps/sandbox/src/log.rs:307` (`latest`).
- **What happens:** run `cargo run -p sandbox -- log` in a checkout with no `fight-logs` folder. It prints the folder's path and the operating system's "No such file or directory". Expected: "no fight logs yet", which is what an empty folder already says.
- **Why not fixed here:** found at the close; a code push would have restarted the full CI.
- **First seen:** 2026-12-29, M1.
- **Resolved:** 2026-12-30, M3 part 3. `latest` in `apps/sandbox/src/log.rs` says "no fight logs yet" for a missing folder too. Proven by `a_checkout_with_no_fights_says_so`, seen failing with the folder's error.
