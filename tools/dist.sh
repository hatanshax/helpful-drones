#!/usr/bin/env bash
# The finished game for Linux and Windows, packed in build/. `make dist` runs it where all it takes is at hand: see away.sh.
set -euo pipefail
cd "$(dirname "$0")/.."

cargo build --profile dist --locked -p hd-cli -p hd-godot --target x86_64-unknown-linux-gnu --target x86_64-pc-windows-gnu

pack() { # system, target, library, suffix of programs
	local folder=build/$1/helpful-drones made=${CARGO_TARGET_DIR:-target}/$2/dist
	rm -rf "build/$1" && mkdir -p "$folder" game/bin
	cp "$made/$3" game/bin/
	make import ON=
	godot --headless --path game --export-release "$1" "$PWD/$folder/helpful-drones$4"
	cp -r "$made/drones$4" sites "$folder/"
	cp game/assets/licences/libraries.txt "$folder/licences.txt"
	cp LICENSE "$folder/LICENSE.txt"
}
pack linux x86_64-unknown-linux-gnu libhd_godot.so ""
pack windows x86_64-pc-windows-gnu hd_godot.dll .exe

# The packed game has to get through every mission and page as well.
tools/tour.sh build/linux/helpful-drones/helpful-drones

tar -C build/linux -czf build/helpful-drones-linux.tar.gz helpful-drones &
linux=$!
(cd build/windows && python3 -m zipfile -c ../helpful-drones-windows.zip helpful-drones)
wait $linux
