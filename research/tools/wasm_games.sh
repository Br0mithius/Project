#!/usr/bin/env bash
# Proves the web build (wasm) of the engine plays exactly the games the native build plays:
# the league field at 75-card singleton, N games (default 500), one thread, the same seed,
# native and wasm32-wasip1 (run under Node's WASI); the checksums must be equal.
# From the repo root:  research/tools/wasm_games.sh [N]
# Needs: rustup target add wasm32-wasip1, and Node 20 or newer.
set -euo pipefail
N=${1:-500}
cargo build --profile ci --locked --example baseline
cargo build --profile ci --locked --example baseline --target wasm32-wasip1
T=${CARGO_TARGET_DIR:-target}
W=$(mktemp -d -p .); trap 'rm -rf "$W"' EXIT
cp data/* "$W/"; cp research/s5_setup/* "$W/"
L=league_data/decks
decks=("$L/Brom - Thanos 75-card singleton (Dec 17).txt" "$L/Andrew.txt" "$L/Drake.txt" "$L/JD.txt"
  "$L/Javi.txt" "$L/John.txt" "$L/Spencer.txt" "$L/Thomas.txt" "$L/Will.txt")
native=$("$T/ci/examples/baseline" "$W" "$N" --seed 20261212 "${decks[@]}" | tee /dev/stderr | grep -o 'checksum [0-9a-f]*')
wdecks=(); for d in "${decks[@]}"; do wdecks+=("/w/$d"); done
wasm=$(node --no-warnings research/tools/wasi_run.mjs "$T/wasm32-wasip1/ci/examples/baseline.wasm" \
  "/w/${W#./}" "$N" --seed 20261212 "${wdecks[@]}" | tee /dev/stderr | grep -o 'checksum [0-9a-f]*')
echo "native: $native, wasm: $wasm"
[ "$native" = "$wasm" ] || { echo "the wasm build plays different games"; exit 1; }
echo "wasm build plays the same $N games"
