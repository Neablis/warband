#!/usr/bin/env bash
# Gets a machine ready to build warband: macOS, a Linux cloud container or CI.
# Safe to run twice. It also runs outside a checkout, pasted in as a cloud setup
# script, where it skips the pinned toolchain (cargo fetches it on first use).
#
#   scripts/setup.sh             install what is missing
#   scripts/setup.sh --check     change nothing; say what is missing, exit 1 if any
#   scripts/setup.sh --packages  only the Linux packages (CI, the one list)
set -euo pipefail

LINUX_PACKAGES=(build-essential curl pkg-config libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev)
NODE_MAJOR=24

mode=install
case "${1:-}" in
  "") ;;
  --check) mode=check ;;
  --packages) mode=packages ;;
  *) echo "usage: setup.sh [--check|--packages]" >&2; exit 2 ;;
esac
# Without this, asking rustup about a toolchain can download it.
[ "$mode" != check ] || export RUSTUP_AUTO_INSTALL=0

root="$(cd "$(dirname "$0")/.." 2>/dev/null && pwd)"
export PATH="$HOME/.cargo/bin:$PATH"
missing=0
lack() { echo "MISSING: $*"; missing=1; }

packages() {
  case "$(uname -s)" in
    Darwin)
      xcode-select -p >/dev/null 2>&1 || lack "Apple command line tools (run: xcode-select --install)"
      return
      ;;
    Linux) ;;
    *) lack "this script knows macOS and Debian or Ubuntu only"; return ;;
  esac
  local wanted=() p
  for p in "${LINUX_PACKAGES[@]}"; do
    dpkg-query -W -f='${Status}' "$p" 2>/dev/null | grep -q "install ok installed" || wanted+=("$p")
  done
  [ "${#wanted[@]}" -eq 0 ] && return
  if [ "$mode" = check ]; then lack "Linux packages: ${wanted[*]}"; return; fi
  local sudo=()
  [ "$(id -u)" -eq 0 ] || sudo=(sudo)
  # A broken third-party source fails `update`; the install still says if it matters.
  ${sudo[@]+"${sudo[@]}"} apt-get update -q || true
  ${sudo[@]+"${sudo[@]}"} apt-get install -y -q "${wanted[@]}"
}

node_is_new() {
  local v
  v="$("$1" --version 2>/dev/null)" || return 1
  v="${v#v}"
  [ "${v%%.*}" -ge "$NODE_MAJOR" ]
}

check_node() {
  if node_is_new node; then return; fi
  # Cloud sessions ship 24 beside an older default.
  if node_is_new /opt/node24/bin/node; then
    echo "NOTE: use Node $NODE_MAJOR with: PATH=/opt/node24/bin:\$PATH"
    return
  fi
  lack "Node $NODE_MAJOR or newer, from https://nodejs.org"
}

rust() {
  if ! command -v rustup >/dev/null 2>&1; then
    if [ "$mode" = check ]; then lack "rustup, from https://rustup.rs"; return; fi
    local installer
    installer="$(mktemp)"
    curl --proto '=https' --tlsv1.2 -sSf https://static.rust-lang.org/rustup/rustup-init.sh -o "$installer"
    sh "$installer" -y --default-toolchain none
    rm -f "$installer"
  fi
  [ -f "$root/rust-toolchain.toml" ] || return 0
  if [ "$mode" = install ]; then
    (cd "$root" && rustup toolchain install --no-self-update)
    return
  fi
  # Ask rustup, not cargo: running cargo here would download the toolchain.
  local channel installed component
  channel="$(sed -n 's/^channel *= *"\(.*\)"/\1/p' "$root/rust-toolchain.toml")"
  if ! rustup toolchain list | grep -q "^$channel-"; then
    lack "Rust $channel (run scripts/setup.sh)"
    return
  fi
  installed="$(rustup component list --toolchain "$channel" --installed)"
  for component in clippy rustfmt; do
    grep -q "^$component" <<<"$installed" || lack "$component for Rust $channel"
  done
}

# A tool that scripts/mutants.mjs runs. Nothing builds or tests with it, so it
# is mentioned and never counted as missing.
mutants() {
  command -v cargo-mutants >/dev/null 2>&1 ||
    echo "NOTE: cargo-mutants is not installed (only scripts/mutants.mjs needs it): cargo install cargo-mutants --version 27.1.0 --locked"
}

if [ "$mode" = packages ]; then
  packages
else
  packages
  check_node
  rust
  mutants
fi

if [ "$missing" -ne 0 ]; then
  echo "setup: not ready"
  exit 1
fi
echo "setup: ready"
