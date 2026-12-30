# Shortcuts for building and playing. `make` alone lists them.

# rustup's own directory first, so this works where it is not on PATH.
export PATH := $(HOME)/.cargo/bin:$(PATH)
CARGO := $(or $(wildcard $(HOME)/.cargo/bin/cargo),cargo)
SCENARIO ?= champion-v-twenty

.PHONY: help build play

help:
	@echo "make build                      build the sandbox (release)"
	@echo "make play                       play champion-v-twenty"
	@echo "make play SCENARIO=crowd-500    play another scenario"

build:
	$(CARGO) build --release -p sandbox

play:
	$(CARGO) run --release -p sandbox -- $(SCENARIO)
