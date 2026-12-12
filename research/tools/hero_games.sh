#!/usr/bin/env bash
# Seats each league deck at the league table and in the peer field (examples/policy_ab),
# on the `checked` build, so a panic in those games fails CI. From the repo root:
#   research/tools/hero_games.sh [games per deck, default 1000]
#   research/tools/hero_games.sh <games> <seed> <deck file>...   (one seed, chosen decks)
# Why this exists: research/tools/checked_games.sh plays league decks with each other
# and peer decks with each other, never one league deck seated with three peer decks.
# The SIM 23 return-from-exile panic (resolve.rs, Delayed::Return, Dec 12) happened
# only at such mixed tables, so CI and two reviews missed it. Each run has a fixed
# seed, so a failure replays exactly:
#   SEED=<seed> target/checked/examples/policy_ab <data dir> <deck> <games>
set -euo pipefail
N=${1:-1000}
W=$(mktemp -d); trap 'rm -rf "$W"' EXIT
cp data/* "$W/"; cp research/s5_setup/* "$W/"
L=league_data/decks
cargo build --profile checked --locked --features verify-recalc --example policy_ab
B=target/checked/examples/policy_ab
run() {
  local seed=$1 deck=$2
  echo "== $deck, seed $seed, $N games"
  if ! SEED=$seed "$B" "$W" "$L/$deck" "$N" > "$W/out.txt" 2>&1; then
    tail -n 30 "$W/out.txt"
    echo "FAILED: SEED=$seed target/checked/examples/policy_ab <data+s5_setup dir> \"$L/$deck\" $N"
    exit 1
  fi
  tail -n 2 "$W/out.txt"
}
if [ $# -ge 3 ]; then
  seed=$2; shift 2
  for d in "$@"; do run "$seed" "$d"; done
  echo "checked build: seed $seed, $N games per deck, no panic"
  exit 0
fi
s=81000
for d in "Will.txt" "Brom - Thanos 75-card singleton (Dec 17).txt" "Drake.txt" "Andrew.txt" \
  "JD.txt" "Javi.txt" "John.txt" "Spencer.txt" "Thomas.txt"; do
  s=$((s + 1))
  run "$s" "$d"
done
echo "checked build: 9 league decks at league and peer-field tables, $N games each, no panic"
