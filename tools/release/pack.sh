#!/usr/bin/env bash
# Builds the app for the system this runs on, as people download it, into
# target/download. See docs/app/updates.md.
set -euo pipefail
cd "$(dirname "$0")/../.."
# Only a program built with this looks for updates.
export FISHSTICKS_RELEASE=1
out=target/download
rm -rf "$out"
mkdir -p "$out"
version=$(tools/release/version.sh)

case "$(uname -s)" in
  Linux)
    cargo build --release -p fishsticks
    tar -czf "$out/fishsticks-linux.tar.gz" -C target/release fishsticks
    ;;
  Darwin)
    # One app for both kinds of Mac.
    export MACOSX_DEPLOYMENT_TARGET=11.0
    both=(aarch64-apple-darwin x86_64-apple-darwin)
    rustup target add "${both[@]}"
    for t in "${both[@]}"; do cargo build --release -p fishsticks --target "$t"; done
    app=target/Fishsticks.app
    rm -rf "$app"
    mkdir -p "$app/Contents/MacOS"
    lipo -create -output "$app/Contents/MacOS/fishsticks" \
      target/aarch64-apple-darwin/release/fishsticks target/x86_64-apple-darwin/release/fishsticks
    sed "s/VERSION/$version/" tools/release/Info.plist > "$app/Contents/Info.plist"
    # Signed by nobody in particular, which Macs with Apple's own chips need.
    codesign --force --sign - "$app"
    codesign --verify --strict "$app"
    # Without the extra files a Mac likes to add.
    COPYFILE_DISABLE=1 tar -czf "$out/fishsticks-mac.tar.gz" -C target Fishsticks.app
    ;;
  *)
    cargo build --release -p fishsticks
    cp target/release/fishsticks.exe "$out/fishsticks-windows.exe"
    ;;
esac
ls -l "$out"
