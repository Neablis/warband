#!/bin/bash
# SessionStart: print where the work stands. Never fails a session.
cd "${CLAUDE_PROJECT_DIR:-.}" 2>/dev/null || exit 0
export PATH="$PATH:$HOME/.cargo/bin"
node scripts/state-digest.mjs || true
if command -v cargo >/dev/null 2>&1; then
  echo "RUST: $(cargo --version)"
else
  echo "RUST: not installed. Run scripts/setup.sh (cloud: docs/guidelines/cloud.md)."
fi
exit 0
