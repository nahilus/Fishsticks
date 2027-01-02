#!/usr/bin/env bash
# Pictures for the catalog of scenes, into crates/app/pictures. All of them, or
# only those of the scenes named: tools/pictures.sh truck slope
# Needs ImageMagick, and Xvfb where there is no screen.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release -p fishsticks
raw=$(mktemp -d)
trap 'rm -r "$raw"' EXIT
screen=()
if [ -z "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ] && command -v xvfb-run >/dev/null; then
    screen=(xvfb-run -a -s "-screen 0 1280x800x24")
fi
# An empty place for what the app remembers, such as the size of its window.
XDG_DATA_HOME="$raw/data" "${screen[@]}" target/release/fishsticks --pictures "$raw" "$@"
# Fewer colours make them a third of the size, and the app holds them all.
for f in "$raw"/*.png; do
    convert "$f" -strip -dither None -colors 128 "PNG8:crates/app/pictures/$(basename "$f")"
done
