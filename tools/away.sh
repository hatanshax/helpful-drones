#!/usr/bin/env bash
# A target of the Makefile in a container that has every tool (workshop.Dockerfile), on another computer or on this one:
#
#     tools/away.sh HOST|localhost TARGET [VARIABLE=VALUE…]
#
# HOST is a name that ssh knows, with Docker and rsync. What `build` and `dist` make comes back. Interrupted here, it stops there
# too. DOCKER_LIMITS="--cpus 8 --memory 8g" leaves room for others there.
set -euo pipefail
cd "$(dirname "$0")/.."
host=$1 target=$2
shift 2

there() { if [ "$host" = localhost ]; then "$@"; else ssh "$host" "$(printf '%q ' "$@")"; fi; }

checkout=$(basename "$PWD" | tr -c 'a-zA-Z0-9_.\n-' -)
name=helpful-drones-$checkout
if there docker container inspect "$name" > /dev/null 2>&1; then
	echo "$name is at work on $host already, with the same files" >&2
	exit 1
fi
box=
leave() {
	if [ -n "$box" ]; then rm -r "$box"; fi
	there docker kill "$name" > /dev/null 2>&1 || true
}
trap leave EXIT

if [ "$host" = localhost ]; then
	source=$PWD cache=${HD_CACHE:-$HOME/.cache/helpful-drones}/workshop
	mkdir -p "$cache"
else
	folder=$(there printenv HOME)/.cache/helpful-drones/$checkout
	source=$folder/source cache=$folder/cache
	there mkdir -p "$source" "$cache"
	rsync --archive --delete --filter=':- .gitignore' --exclude /.git ./ "$host:$source/"
fi

stage=check run=(make "$target" ON= "$@")
case $target in
check) run+=(--jobs --output-sync=target) ;;
dist) stage=dist run=(tools/dist.sh) ;;
esac
image=helpful-drones-$stage:$(sha256sum tools/workshop.Dockerfile | cut -c1-12)
if ! there docker image inspect "$image" > /dev/null 2>&1; then
	# With what this computer has of Godot, which need not come over the internet once more.
	box=$(mktemp -d)
	cp tools/workshop.Dockerfile "$box/Dockerfile"
	ln -s "$(command -v "${GODOT:-godot}")" "$box/godot" || true
	ln -s "${XDG_DATA_HOME:-$HOME/.local/share}"/godot/export_templates/4.8.stable/{linux_release.x86_64,windows_release_x86_64.exe} "$box/"
	(cd "$box" && tar --create --gzip --dereference --ignore-failed-read ./*) | there docker build --quiet --tag "$image" --target $stage -
fi
# shellcheck disable=SC2086
there docker run --rm --init --name "$name" ${DOCKER_LIMITS:-} --user "$(there id -u):$(there id -g)" --volume "$source:/src" --volume "$cache:/cache" \
	--workdir /src --env CARGO_HOME=/cache/cargo --env CARGO_TARGET_DIR=/cache/target --env HD_CACHE=/cache "$image" "${run[@]}"

case $target in
build)
	made=${CARGO_TARGET_DIR:-target}/release
	mkdir -p "$made" game/bin
	if [ "$host" = localhost ]; then cp "$cache/target/release/drones" "$made/"; else
		rsync --archive "$host:$cache/target/release/drones" "$made/"
		rsync --archive "$host:$source/game/bin" "$host:$source/game/.godot" game/
	fi
	;;
dist)
	if [ "$host" != localhost ]; then rsync --archive --mkpath --include 'helpful-drones-*' --exclude '*' "$host:$source/build/" build/; fi
	ls -lh build/helpful-drones-*
	;;
esac
