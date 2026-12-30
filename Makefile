# Shortcuts for building and playing. `make` alone lists them.

# rustup's own directory first, so this works where it is not on PATH.
export PATH := $(HOME)/.cargo/bin:$(PATH)
CARGO := $(or $(wildcard $(HOME)/.cargo/bin/cargo),cargo)
SCENARIO ?= champion-v-twenty
SHOT ?= target/shot.png
STEP ?= 120
PANEL ?= controls

# A cloud machine has no screen: draw into a virtual one with its software driver.
LAVAPIPE := $(wildcard /opt/lavapipe/lvp_icd.json)
HEADLESS := $(if $(LAVAPIPE),VK_DRIVER_FILES=$(LAVAPIPE) xvfb-run -a -s "-screen 0 1280x720x24")

.PHONY: help build play shot

help:
	@echo "make build                      build the sandbox (release)"
	@echo "make play                       play champion-v-twenty"
	@echo "make play SCENARIO=crowd-500    play another scenario"
	@echo "make shot SCENARIO=duel         picture of a step, in $(SHOT)"
	@echo "  STEP=120 PANEL=controls|editor|run-many SHOT=path.png"

build:
	$(CARGO) build --release -p sandbox

play:
	$(CARGO) run --release -p sandbox -- $(SCENARIO)

shot:
	$(CARGO) build --profile ci -p sandbox
	$(HEADLESS) target/ci/sandbox --shot $(SHOT) --at-step $(STEP) --panel $(PANEL) $(SCENARIO)
