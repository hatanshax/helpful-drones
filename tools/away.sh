#!/usr/bin/env bash
# A target of the Makefile in a container that has every tool (workshop.Dockerfile), on another computer or on this one:
#
#     tools/away.sh HOST|localhost TARGET [VARIABLE=VALUE…]
#
# HOST is a name that ssh knows, with Docker and rsync. What `build` and `dist` make comes back. Interrupted here, it stops there
# too. DOCKER_LIMITS="--cpus 8 --memory 8g" leaves room for others there.
#
# Each checkout has a folder there, below ~/.cache/helpful-drones. A new one begins with what another has built, and once a checkout
# is gone, its folder goes to the next or goes too. What older tools have built goes as well, and so does their image.
set -euo pipefail
cd "$(dirname "$0")/.."
host=$1 target=$2
shift 2

# One connection for all that is said there: to connect takes longer than most of it.
box=$(mktemp -d)
line=(ssh -o ControlMaster=auto -o ControlPersist=60 -o "ControlPath=$box/line")
export RSYNC_RSH=${line[*]}
there() { if [ "$host" = localhost ]; then "$@"; else "${line[@]}" "$host" "$(printf '%q ' "$@")"; fi; }

# Others may have a checkout of the same name.
called() { echo "$(basename "$1" | tr -c 'a-zA-Z0-9_.\n-' -)-$(echo "$(uname -n):$1" | sha256sum | cut -c1-6)"; }
checkout=$(called "$PWD")
name=helpful-drones-$checkout
leave() {
	if [ "$host" != localhost ]; then "${line[@]}" -O exit "$host" 2> /dev/null || true; fi
	rm -rf "$box"
}
trap leave EXIT
if there docker container inspect "$name" > /dev/null 2>&1; then
	echo "$name is at work on $host already, with the same files" >&2
	exit 1
fi
trap 'there docker kill "$name" > /dev/null 2>&1 || true; leave' EXIT

shelf=${HD_CACHE:-$HOME/.cache/helpful-drones}
if [ "$host" != localhost ]; then shelf=$(there printenv HOME)/.cache/helpful-drones; fi
gone=$(there sh -c 'cd "$0" && cat /dev/null $(ls -t */from)' "$shelf" 2> /dev/null | while IFS=: read -r computer path; do
	if [ "$computer" = "$(uname -n)" ] && [ ! -e "$path" ]; then called "$path"; fi
done || true)
tools=$(sha256sum tools/workshop.Dockerfile | cut -c1-12)
# shellcheck disable=SC2086
there bash -s "$shelf" "$checkout" "$(uname -n):$PWD" "$tools" $gone <<'END'
set -eu
mkdir -p "$1" && cd "$1"
new=$2 from=$3 tools=$4
shift 4
for old in "$@"; do docker kill "helpful-drones-$old" > /dev/null 2>&1 || true; done
if [ ! -e "$new" ]; then
	last=$(ls -t */from 2> /dev/null | head -1)
	if [ $# -gt 0 ]; then
		mv "$1" "$new"
		shift
	elif [ "$last" ]; then
		rm -rf .copy
		cp --archive --reflink=auto "${last%/from}" .copy
		mv .copy "$new"
	fi
fi
mkdir -p "$new/cache"
if [ "$(cat "$new/tools" 2> /dev/null)" != "$tools" ]; then rm -rf "$new/cache/target"; fi
echo "$tools" > "$new/tools"
echo "$from" > "$new/from"
rm -rf "$@"
END
source=$PWD cache=$shelf/$checkout/cache
if [ "$host" != localhost ]; then
	source=$shelf/$checkout/source
	# By content, not by date: what comes over is then newer than anything built before, even if it was changed during the build,
	# and the rest stays as old as it is.
	rsync --archive --no-times --checksum --delete --filter=':- .gitignore' --exclude /.git ./ "$host:$source/"
fi

stage=check run=(make "$target" ON= "$@")
case $target in
check) run+=(--jobs --output-sync=target) ;;
dist) stage=dist run=(tools/dist.sh) ;;
esac
image=helpful-drones-$stage:$tools
if ! there docker image inspect "$image" > /dev/null 2>&1; then
	# With what this computer has of Godot, which need not come over the internet once more.
	mkdir "$box/image"
	cp tools/workshop.Dockerfile "$box/image/Dockerfile"
	ln -s "$(command -v "${GODOT:-godot}")" "$box/image/godot" || true
	ln -s "${XDG_DATA_HOME:-$HOME/.local/share}"/godot/export_templates/4.8.stable/{linux_release.x86_64,windows_release_x86_64.exe} "$box/image/"
	(cd "$box/image" && tar --create --gzip --dereference --ignore-failed-read ./*) | there docker build --quiet --tag "$image" --target $stage -
	there sh -c 'docker image rm $(docker images --format "{{.Repository}}:{{.Tag}}" "${0%:*}" | grep -vxF "$0")' "$image" > /dev/null 2>&1 || true
fi
# shellcheck disable=SC2086
there docker run --rm --init --name "$name" ${DOCKER_LIMITS:-} --user "$(there id -u):$(there id -g)" --volume "$source:/src" --volume "$cache:/cache" \
	--workdir /src --env CARGO_HOME=/cache/cargo --env CARGO_TARGET_DIR=/cache/target --env HD_CACHE=/cache "$image" "${run[@]}"

case $target in
build)
	made=${CARGO_TARGET_DIR:-target}/release
	mkdir -p "$made" game/bin
	if [ "$host" = localhost ]; then cp "$cache/target/release/drones" "$made/"; else
		rsync --archive --compress "$host:$cache/target/release/drones" "$made/"
		# What another checkout on this computer has got need not come over once more.
		near=$(git worktree list --porcelain 2> /dev/null | sed -n 's/^worktree //p' | while read -r other; do
			if [ "$other" != "$PWD" ] && [ -d "$other/game/.godot" ]; then echo "$other/game"; fi
		done | tail -1 || true)
		rsync --archive --compress ${near:+"--copy-dest=$near"} "$host:$source/game/bin" "$host:$source/game/.godot" game/
	fi
	;;
dist)
	if [ "$host" != localhost ]; then
		rsync --archive --mkpath --include 'helpful-drones-*' --exclude '*' "$host:$source/build/" build/
		there rm -r "$source/build"
	fi
	ls -lh build/helpful-drones-*
	;;
esac
