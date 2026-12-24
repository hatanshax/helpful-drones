#!/usr/bin/env bash
# The game goes through every mission and every page by itself, without a display: tools/tour.sh PROGRAM [ARGUMENT…]
# Most of that is waiting for a mission to go on, so each of them gets a program of its own, with a folder of its own to write to.
set -euo pipefail
cd "$(dirname "$0")/.."
data=$(mktemp -d)
trap 'rm -rf "$data"' EXIT
one() {
	local name=$1 told
	shift
	mkdir "$data/$name"
	told=$(XDG_DATA_HOME=$data/$name RAYON_NUM_THREADS=2 "$@" --headless -- --tour "${name//+//}" 2>&1) && return
	printf '%s:\n%s\n' "${name//+//}" "$told"
	return 1
}
export -f one
export data
{
	echo pages
	for file in sites/*/*.json; do case $file in */site.json) ;; *) file=${file#sites/} && echo "${file//\//+}" ;; esac; done | sed 's/\.json$//'
} | xargs --max-procs "$(nproc)" --replace=% bash -c 'one "$@"' one % "$@"
echo "every mission and every page came up without a fault"
