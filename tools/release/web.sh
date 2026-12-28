#!/usr/bin/env bash
# Builds the page for the browser into target/web, with the search model beside
# it. Needs Trunk. See docs/app/updates.md.
set -euo pipefail
cd "$(dirname "$0")/../.."
out=$PWD/target/web
model=https://github.com/nahilus/Fishsticks/releases/download/search-model-1
rm -rf "$out"
# Addresses that work in any folder of a site.
(cd crates/app && trunk build --release --public-url ./ --dist "$out")
mkdir "$out/mind"
get() { curl -sSfL --retry 3 -o "$out/mind/$1" "$model/$1"; }
get size
read -r bytes parts < "$out/mind/size" || true
for ((i = 0; i < parts; i++)); do get "$i"; done
get LICENSE.txt
# Better no page than one whose model is cut short.
here=$(for ((i = 0; i < parts; i++)); do cat "$out/mind/$i"; done | wc -c)
[ "$here" -eq "$bytes" ] || { echo "The model has $here bytes, not $bytes." >&2; exit 1; }
