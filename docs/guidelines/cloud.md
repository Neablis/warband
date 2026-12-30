# Working from a cloud session

Claude Code on the web runs on a fresh Ubuntu machine with this repo cloned. Settings here are from
[Configure cloud environments](https://code.claude.com/docs/en/cloud-environments), read 2026-12-29;
check it if a screen looks different.

## Start one

Open [claude.ai/code](https://claude.ai/code), pick this repo and branch, choose the **warband**
environment in the selector under the message box, then send your prompt. The tools are installed
before the session starts.

`bash scripts/setup.sh --check` says what is missing. In a session on another environment, run
`bash scripts/setup.sh`. Node 22 is the default there and runs every script here; for 24, put
`/opt/node24/bin` first on `PATH`.

## The environment

**warband** is a personal environment, made on 2026-12-30. To make it again, use these settings:

- **Network access:** **Limited** with **Allow package managers** checked and no extra hosts. That
  covers crates.io, Ubuntu's packages and the Rust toolchain.
- **Setup script:**

```bash
#!/usr/bin/env bash
set -euo pipefail
if [ -f warband/scripts/setup.sh ]; then
  bash warband/scripts/setup.sh
  apt-get install -y -q libxkbcommon-x11-0 xdotool
fi
```

It runs the checkout's own `scripts/setup.sh`, so a change there needs no change to the environment.
The last line is only for screenshots of the sandbox. A script that fails stops the session from
starting.

## What works

| Works | Does not |
|---|---|
| `sim` and `batch`: build, run, test | Playing the sandbox yourself: there is no screen or sound |
| Tests and clippy for any package, `node scripts/lint.mjs` | Judging feel or looks: that is a playtest on your machine |
| Screenshots of the sandbox, for checking that it draws (below) | Speed measurements: a shared VM proves nothing |
| Pushing branches; PRs through `gh api` | `gh pr` and `gh issue` |

## A screenshot of the sandbox

The cloud image has a software graphics driver. After `cargo build --profile ci -p sandbox`:

```bash
VK_DRIVER_FILES=/opt/lavapipe/lvp_icd.json xvfb-run -a -s "-screen 0 1280x720x24" bash -c '
  timeout 12 target/ci/sandbox & sleep 6
  xdotool search --name "Warband Sandbox" windowfocus --sync; sleep 1
  xdotool keydown d; sleep 0.3; xdotool keyup d; sleep 2
  import -window root target/shot.png; wait'
```

That starts the duel and catches it 2 seconds in. Without `windowfocus`, or with a key pressed the
moment it returns, the press is lost. It shows whether things draw, not how they feel.

## Mutation testing

`node scripts/mutants.mjs <base>` needs `cargo-mutants`, which `setup.sh` does not install:
`cargo install cargo-mutants --version 27.1.0 --locked`.

## The first build

A new session starts with nothing built, and GitHub's CI cache does not reach it. Measured on a cloud
machine with 4 cores on 2026-12-30, from nothing: clippy for the whole workspace with the `ci` profile
took 50 seconds, then the tests outside `sim` 82 seconds and `sim`'s 13.

To keep it short:

- Name the package: `cargo test -p sim --profile sim-test`.
- For anything with Bevy, add `--profile ci`: `cargo clippy --profile ci -p view --all-targets`.
- Run a long build in the background.
- A commit that touches `crates/sim` or the root manifest makes a hook check the whole workspace
  with the `ci` profile, so it shares what clippy built. It does not share what the tests built.

The setup script installs tools only, in about 15 seconds. A Bevy build does not belong in it.
