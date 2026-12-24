# Every way in. Cargo and Godot have to be on the path; `GODOT=…` and `CARGO_TARGET_DIR=…` name them elsewhere.
SHELL := bash
.SHELLFLAGS := -eu -o pipefail -c
.DEFAULT_GOAL := help

GODOT ?= godot
CARGO_TARGET_DIR ?= $(CURDIR)/target
export CARGO_TARGET_DIR
BUILT := $(CARGO_TARGET_DIR)/release
LIBRARY := $(if $(filter Darwin,$(shell uname)),libhd_godot.dylib,libhd_godot.so)
IMPORTED := game/.godot/imported.stamp

.PHONY: help play serve build check rust python missions dist

help:
	@sed -n 's/^\([a-z]*\):.*## \(.*\)/  make \1\t\2/p' $(MAKEFILE_LIST) | expand -t 18

play: build ## the game
	$(GODOT) --path game

serve: ## the simulation for programs, without a display
	cargo run --release --locked -p hd-cli -- serve

build: ## whatever has changed: the engine, and the assets as Godot wants them
	cargo build --release --locked -p hd-cli -p hd-godot
	mkdir -p game/bin && cp -u $(BUILT)/$(LIBRARY) game/bin/
	@# Godot's very first import sometimes gives up half-way and gets through the second time.
	if [ ! -e $(IMPORTED) ] || [ -n "$$(find game -newer $(IMPORTED) -type f -not -path 'game/.godot/*' -not -path 'game/bin/*' -print -quit)" ]; then \
		$(GODOT) --headless --path game --import || $(GODOT) --headless --path game --import; \
		touch $(IMPORTED); \
	fi

check: rust python missions ## all that has to hold before anything is merged

rust: ## format, lints, licences, words, and the engine against theory and published figures
	cargo fmt --all --check
	cargo clippy --workspace --all-targets --locked -- -D warnings
	cargo test --release --workspace --locked
	python3 tools/licences.py --check
	python3 tools/words.py

python: build ## the package for programs; with ARDUPILOT=FOLDER also against ArduPilot's firmware
	HD_PROGRAM=$(BUILT)/drones HD_SITES=$(CURDIR)/sites python3 -m unittest discover -s python/tests

missions: build ## the game itself: every mission and every page, without a display
	$(GODOT) --headless --path game -- --tour

dist: ## the finished game for Linux and Windows, in build/ (needs Docker)
	tools/dist.sh
