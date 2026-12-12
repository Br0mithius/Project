#!/usr/bin/env bash
# Plays a league deck into the league table and into the peer field (examples/policy_ab),
# on the `checked` build, so a panic in those games fails CI. From the repo root:
#   research/tools/hero_games.sh [games per run, default 1000]
# Why this exists: research/tools/checked_games.sh plays league decks with each other
# and peer decks with each other, never one league deck seated with three peer decks.
# The SIM 23 return-from-exile panic (resolve.rs, Delayed::Return, Dec 12) happened
# only at such mixed tables, so CI and two reviews missed it.
# Each run is a fixed seed, so a failure replays exactly:
#   SEED=<seed> target/checked/examples/policy_ab <data dir> <deck> <games> 0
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
  if ! SEED=$seed "$B" "$W" "$L/$deck" "$N" 0 > "$W/out.txt" 2>&1; then
    tail -n 30 "$W/out.txt"
    echo "FAILED: SEED=$seed policy_ab <data dir> \"$L/$deck\" $N 0"
    exit 1
  fi
  tail -n 3 "$W/out.txt"
}
run 81001 "Will.txt"
run 81002 "Brom - Thanos 75-card singleton (Dec 17).txt"
run 81003 "Drake.txt"
echo "checked build: league decks at league and peer-field tables, $N games each, no panic"
