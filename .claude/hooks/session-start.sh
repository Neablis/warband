#!/bin/bash
# SessionStart: print where the work stands. Never fails a session.
cd "${CLAUDE_PROJECT_DIR:-.}" 2>/dev/null || exit 0
export PATH="$PATH:$HOME/.cargo/bin"
node scripts/state-digest.mjs || true
if command -v cargo >/dev/null 2>&1; then
  echo "RUST: $(cargo --version)"
else
  echo "RUST: not installed. Nothing here compiles until Mitchell installs it from rustup.rs."
fi
exit 0
