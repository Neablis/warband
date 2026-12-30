# Warband

A single-player, top-down, 16-pixel warband simulator in a classic fantasy world. You start anywhere
in a chain of command: a raw recruit, a mercenary leader, a noble with money and no experience. The
world and its wars run with or without you.

**Playable today: the combat sandbox**, a testing ground for fights.

- [Design](docs/specs/2026-12-29-warband-game-design.md)
- [Roadmap](TODO.md) and [milestones](docs/milestones/README.md)
- [Where the work is](docs/STATUS.md)
- [How we work here](AGENTS.md)

## Setup

Install Node 24 or newer, then:

```sh
scripts/setup.sh           # installs what is missing, Rust included; safe to run again
scripts/setup.sh --check   # changes nothing, says what is missing
```

The Rust version is pinned in `rust-toolchain.toml`. From a cloud session:
[docs/guidelines/cloud.md](docs/guidelines/cloud.md).

## Play

```sh
make build                      # builds the sandbox (release)
make play                       # champion against twenty
make play SCENARIO=crowd-500    # any other scenario
```

`make` alone lists these.
