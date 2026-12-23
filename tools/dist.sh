#!/usr/bin/env bash
# The finished game for Linux and Windows, packed in build/. What is compiled is compiled in a container, so that it also runs on
# systems older than this one, and nothing for Windows has to be installed. Godot needs its export templates. On a small computer,
# DOCKER_LIMITS="--memory 7g --cpus 8" keeps the compiler in its place.
set -euo pipefail
cd "$(dirname "$0")/.."
godot=${GODOT:-godot}
cache=${HD_CACHE:-$HOME/.cache/helpful-drones}/dist
mkdir -p "$cache"/{cargo,target} game/bin

docker build --quiet --tag helpful-drones-dist - <<'END'
FROM rust:1.97.1-bookworm
RUN apt-get update && apt-get install --yes --no-install-recommends gcc-mingw-w64-x86-64 && rm -rf /var/lib/apt/lists/* \
    && rustup target add x86_64-pc-windows-gnu
END
# shellcheck disable=SC2086
docker run --rm ${DOCKER_LIMITS:-} --user "$(id -u):$(id -g)" --volume "$PWD:/src:ro" --volume "$cache:/cache" --workdir /src \
	--env CARGO_HOME=/cache/cargo --env CARGO_TARGET_DIR=/cache/target helpful-drones-dist \
	cargo build --release --locked -p hd-cli -p hd-godot --target x86_64-unknown-linux-gnu --target x86_64-pc-windows-gnu

pack() { # system, target, library, suffix of programs
	local folder=build/$1/helpful-drones made=$cache/target/$2/release
	rm -rf "build/$1" && mkdir -p "$folder"
	cp "$made/$3" game/bin/
	"$godot" --headless --path game --export-release "$1" "$PWD/$folder/helpful-drones$4"
	cp -r "$made/drones$4" sites "$folder/"
	cp game/assets/licences/libraries.txt "$folder/licences.txt"
}
pack linux x86_64-unknown-linux-gnu libhd_godot.so ""
pack windows x86_64-pc-windows-gnu hd_godot.dll .exe

# The packed game has to get through every mission and page as well.
build/linux/helpful-drones/helpful-drones --headless -- --tour

tar -C build/linux -czf build/helpful-drones-linux.tar.gz helpful-drones
(cd build/windows && python3 -m zipfile -c ../helpful-drones-windows.zip helpful-drones)
ls -lh build/helpful-drones-*
