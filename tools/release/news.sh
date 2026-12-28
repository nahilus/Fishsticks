#!/usr/bin/env bash
# What NEWS.md says about the version in Cargo.toml. Fails if it says nothing.
set -euo pipefail
cd "$(dirname "$0")/../.."
version=$(tools/release/version.sh)
news=$(awk -v v="## $version" '$0 == v { on = 1; next } /^## / { on = 0 } on' NEWS.md)
if [ -z "${news//[[:space:]]/}" ]; then
  echo "NEWS.md has nothing under \"## $version\"." >&2
  exit 1
fi
# Without the empty line below the title.
sed '/./,$!d' <<< "$news"
