#!/usr/bin/env bash
# list.sh FOLDER KEY writes update.txt, the signed list that the app reads, for
# the downloads in FOLDER. KEY is the file with the secret key.
set -euo pipefail
cd "$(dirname "$0")/../.."
folder=$1 key=$2
news=$(tools/release/news.sh)
{
  echo "fishsticks $(tools/release/version.sh)"
  for f in fishsticks-linux.tar.gz fishsticks-mac.tar.gz fishsticks-windows.exe; do
    sum=$(sha256sum < "$folder/$f")
    echo "${sum%% *} $(($(wc -c < "$folder/$f"))) $f"
  done
  printf '\n%s\n' "$news"
} > "$folder/update.txt"
rm -f "$folder/update.txt.minisig"
minisign -S -s "$key" -m "$folder/update.txt"
# The app must accept it, so the two keys have to be a pair.
minisign -V -p crates/update/key.pub -m "$folder/update.txt"
