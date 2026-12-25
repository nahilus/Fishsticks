#!/usr/bin/env bash
# Check that desktop and WebAssembly give bit-identical results.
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
diff <(echo "$native") <(echo "$wasm") && echo "Identical on desktop and in WebAssembly:" && echo "$native"
