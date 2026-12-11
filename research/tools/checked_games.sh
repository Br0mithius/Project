#!/usr/bin/env bash
# Plays real games on the `checked` build (Cargo.toml: optimized, with debug assertions
# and integer overflow checks), so a `debug_assert!` that fails or an integer that
# overflows during play stops CI. From the repo root:
#   research/tools/checked_games.sh [games per field, default 3000]
# Two fields, as in research/baselines/run_baseline.sh: the league decks and the peer field.
set -euo pipefail
N=${1:-3000}
W=$(mktemp -d); trap 'rm -rf "$W"' EXIT
cp data/* "$W/"; cp research/s5_setup/* "$W/"
L=league_data/decks
# (verify-recalc: every recalc the engine skips still does the work and panics if the
# board would have changed.)
cargo build --profile checked --locked --features verify-recalc --example baseline
B=target/checked/examples/baseline
T=$(nproc)
"$B" "$W" "$N" --threads "$T" "$L/Brom - Thanos 75-card singleton (Dec 17).txt" \
  "$L/Andrew.txt" "$L/Drake.txt" "$L/JD.txt" "$L/Javi.txt" "$L/John.txt" \
  "$L/Spencer.txt" "$L/Thomas.txt" "$L/Will.txt" | tail -n 12
"$B" "$W" "$N" --threads "$T" --peer | tail -n 15
echo "checked build: $N league games and $N peer-field games, no assertion failed, no overflow"
