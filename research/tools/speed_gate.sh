#!/usr/bin/env bash
# CI speed gate (roadmap C4): plays the same games with the engine at two commits on the same
# machine and fails if the second is more than LIMIT percent slower, or below the 2,000
# games a minute floor. From the repo root:
#   research/tools/speed_gate.sh <base tree> <head tree>
# Each tree is a checkout; each plays with its own data and decks (the league field of
# research/tools/checked_games.sh), one thread, built with the `ci` profile. The two builds
# take turns (ROUNDS rounds of GAMES games each, the order swapped every round, after one
# warm-up run each) and the medians are compared, so a busy runner slows both alike and
# going first or second evens out. SPEED_LIMIT (percent, default 5), GAMES (default 2000),
# ROUNDS (default 6, keep it even). SPEED_REPORT_ONLY=1 prints the verdict but never fails.
# Each tree builds in its own target dir ($CARGO_TARGET_DIR/base and /head, or <tree>/target).
# Sharing one made every verdict until 23 Dec 2026 meaningless: cargo gives the same package in
# two checkouts the same fingerprint, saw the head tree (checked out before the base was built)
# as up to date, and the gate timed the base binary against itself.
set -euo pipefail
BASE=$(realpath "${1:?base tree}"); HEAD=$(realpath "${2:?head tree}")
LIMIT=${SPEED_LIMIT:-5}; GAMES=${GAMES:-2000}; ROUNDS=${ROUNDS:-6}; FLOOR=2000
W=$(mktemp -d); trap 'rm -rf "$W"' EXIT
for side in base head; do
  tree=$BASE; [ $side = head ] && tree=$HEAD
  target=${CARGO_TARGET_DIR:+$CARGO_TARGET_DIR/$side}; target=${target:-$tree/target}
  (cd "$tree" && CARGO_TARGET_DIR=$target cargo build --profile ci --locked --example baseline)
  cp "$target/ci/examples/baseline" "$W/$side-bin"
  mkdir "$W/$side-data"; cp "$tree"/data/* "$W/$side-data/"; cp "$tree"/research/s5_setup/* "$W/$side-data/"
  ln -s "$tree/league_data/decks" "$W/$side-decks"
done
play() { # side -> games a minute
  local d=$W/$1-decks
  "$W/$1-bin" "$W/$1-data" "$GAMES" --seed 20261212 "$d/Brom - Thanos 75-card singleton (Dec 17).txt" \
    "$d/Andrew.txt" "$d/Drake.txt" "$d/JD.txt" "$d/Javi.txt" "$d/John.txt" \
    "$d/Spencer.txt" "$d/Thomas.txt" "$d/Will.txt" | sed -n 's/^time .*s: \([0-9]*\) games\/min.*/\1/p'
}
median() { sort -n | awk '{a[NR]=$1} END {print int((a[int((NR+1)/2)] + a[int(NR/2)+1]) / 2)}'; }
cmp -s "$W/base-bin" "$W/head-bin" && echo "note: the two binaries are identical (no change to compiled code)"
GAMES_SET=$GAMES; GAMES=200; play base > /dev/null; play head > /dev/null; GAMES=$GAMES_SET
for r in $(seq "$ROUNDS"); do
  if [ $((r % 2)) = 1 ]; then b=$(play base); h=$(play head); else h=$(play head); b=$(play base); fi
  echo "round $r: base $b, head $h games/min"
  echo "$b" >> "$W/b"; echo "$h" >> "$W/h"
done
B=$(median < "$W/b"); H=$(median < "$W/h")
change=$(awk -v b="$B" -v h="$H" 'BEGIN {printf "%+.1f", (h - b) * 100 / b}')
echo "median: base $B, head $H games/min per thread ($change%); limit -$LIMIT%, floor $FLOOR"
fail=""
awk -v c="$change" -v l="$LIMIT" 'BEGIN {exit !(c < -l)}' && fail="slower by more than $LIMIT%"
[ "$H" -lt "$FLOOR" ] && fail="below the floor of $FLOOR games a minute"
if [ -n "$fail" ]; then
  echo "SPEED GATE: head is $fail."
  if [ -n "${SPEED_REPORT_ONLY:-}" ]; then echo "(report only: not failing)"; else exit 1; fi
else
  echo "SPEED GATE: ok"
fi
