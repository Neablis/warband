# Working from a cloud session

Claude Code on the web runs on a fresh Ubuntu machine with this repo cloned. Settings here are from
[Configure cloud environments](https://code.claude.com/docs/en/cloud-environments), read 2026-12-29;
check it if a screen looks different.

## Start one

1. Open [claude.ai/code](https://claude.ai/code) and connect GitHub if it asks.
2. In the row under the message box, open the environment selector. Add an environment, or edit yours
   with its settings icon.
3. **Network access:** leave the default, **Limited** with **Allow package managers** checked. Its
   allowlist covers crates.io, Ubuntu's packages and `static.rust-lang.org`, where the script gets
   rustup and the toolchain.
4. **Setup script:** select **Choose file** and pick `scripts/setup.sh` from your copy of this repo
   (or paste its text). Save. Upload it again when the script changes.
5. Pick this repo and branch, then send your prompt.

If you skip step 4, ask the session to run `bash scripts/setup.sh`. `bash scripts/setup.sh --check`
says what is missing. Node 22 is the default there; for 24, put `/opt/node24/bin` first on `PATH`.

## What works

| Works | Does not |
|---|---|
| `sim` and `batch`: build, run, test | Seeing the sandbox window: there is no screen |
| Tests and clippy for any package, `node scripts/lint.mjs` | Judging feel or looks: that is a playtest on your machine |
| Pushing branches, reading and opening PRs | Speed measurements: a shared VM proves nothing |
| `gh api` | `gh pr` and `gh issue`: ask Claude to use its GitHub tools |

## The first build

`sim` and `batch` need no Bevy and build in seconds. `view` and `sandbox` build all of it: with the
`ci` profile that took under 2 minutes on Mitchell's Mac; a cloud VM has not been measured and is
likely slower. A new session starts with nothing built, and GitHub's CI cache does not reach it.

To keep it short:

- Name the package: `cargo test -p sim --profile sim-test`.
- For anything with Bevy, add `--profile ci`: `cargo clippy --profile ci -p view --all-targets`.
- Run a long build in the background.
- A commit that touches `crates/sim` or the root manifest makes a hook check the whole workspace,
  which builds Bevy in the `dev` profile the first time.

The setup script installs tools only. The environment saves its result for later sessions if it
finishes in about five minutes, for about two days; a Bevy build does not belong in it.
