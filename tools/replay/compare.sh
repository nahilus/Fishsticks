#!/usr/bin/env bash
# Check that this machine and WebAssembly give the bits in expected.txt.
# After a deliberate change to the engine, run with --accept.
set -euo pipefail
cd "$(dirname "$0")/../.."
target=${CARGO_TARGET_DIR:-target}
cargo build --release --quiet -p replay --lib --target wasm32-unknown-unknown
native=$(cargo run --release --quiet -p replay)
wasm=$(node -e '
  const bytes = require("fs").readFileSync(process.argv[1]);
  WebAssembly.instantiate(bytes, {}).then(({ instance: { exports: e } }) => {
    for (let s = 0; s < e.scenes(); s++)
      console.log(s, BigInt.asUintN(64, e.digest(s)).toString(16).padStart(16, "0"));
  });
' "$target/wasm32-unknown-unknown/release/replay.wasm")
expected=tools/replay/expected.txt
if [ "${1:-}" = "--accept" ]; then echo "$native" >"$expected"; fi
diff --strip-trailing-cr "$expected" <(echo "$native") || { echo "This machine differs from expected.txt"; exit 1; }
diff --strip-trailing-cr "$expected" <(echo "$wasm") || { echo "WebAssembly differs from expected.txt"; exit 1; }
echo "Identical on this machine and in WebAssembly."
