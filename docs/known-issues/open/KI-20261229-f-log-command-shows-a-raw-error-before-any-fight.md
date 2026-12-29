# KI-20261229-f: `sandbox -- log` prints a raw system error before any fight has been logged

- **Severity:** minor. Only the message is poor.
- **Where:** `apps/sandbox/src/log.rs:307` (`latest`).
- **What happens:** run `cargo run -p sandbox -- log` in a checkout with no `fight-logs` folder. It prints the folder's path and the operating system's "No such file or directory". Expected: "no fight logs yet", which is what an empty folder already says.
- **Why not fixed here:** found at the close; a code push would have restarted the full CI.
- **First seen:** 2026-12-29, M1.
