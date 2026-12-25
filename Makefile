# Every way in. Cargo and Godot have to be on the path; `GODOT=…` and `CARGO_TARGET_DIR=…` name them elsewhere. With `ON=HOST`, another
# computer that has Docker does the work, and this one needs neither: `make check ON=HOST`. `ON=localhost` is this one's own Docker.
# A file `local.mk`, which git leaves alone, sets any of these for good; the one in the main checkout does so for all its worktrees.
-include $(patsubst %/.git,%/local.mk,$(filter %/.git,$(shell git rev-parse --path-format=absolute --git-common-dir 2> /dev/null))) local.mk
SHELL := bash
.SHELLFLAGS := --norc -eu -o pipefail -c
.DEFAULT_GOAL := help

GODOT ?= godot
CARGO_TARGET_DIR ?= $(CURDIR)/target
export CARGO_TARGET_DIR
BUILT := $(CARGO_TARGET_DIR)/release
LIBRARY := $(if $(filter Darwin,$(shell uname)),libhd_godot.dylib,libhd_godot.so)
IMPORTED := game/.godot/imported.stamp

RUNS ?= 48

.PHONY: help play serve build import check lint tests python missions sweep dist

help:
	@sed -n 's/^\([a-z]*\):.*## \(.*\)/  make \1\t\2/p' $(MAKEFILE_LIST) | expand -t 18

play: build ## the game
	$(GODOT) --path game

serve: ## the simulation for programs, without a display
	cargo run --release --locked -p hd-cli -- serve

ifdef ON
build check lint tests python missions dist:
	tools/away.sh $(ON) $@ $(if $(AGAIN),AGAIN=1)
sweep:
	tools/away.sh $(ON) $@ MISSION=$(MISSION) RUNS=$(RUNS)
else
build: ## whatever has changed: the engine, and the assets as Godot wants them
	cargo build --release --locked -p hd-cli -p hd-godot
	mkdir -p game/bin && cp -u $(BUILT)/$(LIBRARY) game/bin/
	@$(MAKE) --no-print-directory import

import:
	@# Godot's very first import sometimes gives up half-way and gets through the second time.
	if [ ! -e $(IMPORTED) ] || [ -n "$$(find game -newer $(IMPORTED) -type f -not -path 'game/.godot/*' -not -path 'game/bin/*' -print -quit)" ]; then \
		$(GODOT) --headless --quiet --path game --import || $(GODOT) --headless --quiet --path game --import; \
		touch $(IMPORTED); \
	fi

# The next three leave out what has passed already with exactly the same files (tools/passed.py); AGAIN=1 repeats it all the same.
check: lint tests python missions ## all that has to hold before anything is merged

lint: ## format, lints, licences and words
	cargo fmt --all --check
	cargo clippy --workspace --all-targets --locked -- -D warnings
	python3 tools/licences.py --check
	python3 tools/words.py

tests: ## the engine against theory and published figures, and the missions played by the coach and by novices
	python3 tools/tests.py

python: build ## the package for programs; with ARDUPILOT=FOLDER also against ArduPilot's firmware
	HD_PROGRAM=$(BUILT)/drones HD_SITES=$(CURDIR)/sites tools/passed.py python $(BUILT)/drones python sites $(ARDUPILOT) -- python3 -m unittest discover -s python/tests

missions: build ## the game itself: every mission and every page, without a display
	tools/passed.py missions "$$($(GODOT) --version)" $(BUILT)/$(LIBRARY) game sites tools/tour.sh -- tools/tour.sh $(GODOT) --path game

sweep: ## MISSION=minase/flood, or each of them, played RUNS=48 times by the coach, a novice and a novice alone: is everybody safe?
	cargo build --release --locked -p hd-cli
	$(BUILT)/drones sweep $(MISSION) $(RUNS)

dist: ## the finished game for Linux and Windows, in build/ (needs Docker)
	tools/away.sh localhost dist
endif
