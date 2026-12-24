#!/usr/bin/env bash
# CI speed gate (roadmap C4): plays the same games with the engine at two commits on the same
# machine and fails if the second is more than LIMIT percent slower, or below the 2,000
# games a minute floor. From the repo root:
#   research/tools/speed_gate.sh <base tree> <head tree> [<reference tree>]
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
#
# The reference tree (research/metrics/speed_reference.txt: a fixed older commit) catches the slow
# loss of many small slowdowns that each pass the base check: SIM 38 to 69 lost 20% that way. It
# takes its turn with the other two, on its own decks, and the head plays those same decks once more
# a round, so a change of deck lists doesn't read as a change of speed. More than DRIFT_LIMIT
# percent (default 10) slower than the reference fails a head only if it is itself clearly more than
# DRIFT_SHARE percent (default 2) slower than its base: by the median, and by the one-sided 99%
# bound over the paired rounds (needs ROUNDS=6 or more). Any other head gets a warning. Over the 195
# CI runs that timed one binary against itself, a plain 1% limit would have failed 8, this rule 1.
# SPEED_REF_BIN: where the reference binary is kept; it is built only if the file isn't there.
set -euo pipefail
BASE=$(realpath "${1:?base tree}"); HEAD=$(realpath "${2:?head tree}"); REF=${3:+$(realpath "$3")}
LIMIT=${SPEED_LIMIT:-5}; GAMES=${GAMES:-2000}; ROUNDS=${ROUNDS:-6}; FLOOR=2000
DRIFT_LIMIT=${DRIFT_LIMIT:-10}; DRIFT_SHARE=${DRIFT_SHARE:-2}
W=$(mktemp -d); trap 'rm -rf "$W"' EXIT
build() { # side tree -> $W/<side>-bin
  local target=${CARGO_TARGET_DIR:+$CARGO_TARGET_DIR/$1}; target=${target:-$2/target}
  (cd "$2" && CARGO_TARGET_DIR=$target cargo build --profile ci --locked --example baseline)
  cp "$target/ci/examples/baseline" "$W/$1-bin"
}
setup() { # side tree
  mkdir "$W/$1-data"; cp "$2"/data/* "$W/$1-data/"; cp "$2"/research/s5_setup/* "$W/$1-data/"
  ln -s "$2/league_data/decks" "$W/$1-decks"
}
build base "$BASE"; setup base "$BASE"
build head "$HEAD"; setup head "$HEAD"
if [ -n "$REF" ]; then
  setup ref "$REF"
  if [ -n "${SPEED_REF_BIN:-}" ] && [ -f "$SPEED_REF_BIN" ]; then
    cp "$SPEED_REF_BIN" "$W/ref-bin"
  else
    build ref "$REF"
    if [ -n "${SPEED_REF_BIN:-}" ]; then mkdir -p "$(dirname "$SPEED_REF_BIN")"; cp "$W/ref-bin" "$SPEED_REF_BIN"; fi
  fi
fi
play() { # side whose build plays, side whose decks -> games a minute
  local d=$W/$2-decks
  "$W/$1-bin" "$W/$1-data" "$GAMES" --seed 20261212 "$d/Brom - Thanos 75-card singleton (Dec 17).txt" \
    "$d/Andrew.txt" "$d/Drake.txt" "$d/JD.txt" "$d/Javi.txt" "$d/John.txt" \
    "$d/Spencer.txt" "$d/Thomas.txt" "$d/Will.txt" | sed -n 's/^time .*s: \([0-9]*\) games\/min.*/\1/p'
}
median() { sort -n "$1" | awk '{a[NR]=$1} END {print int((a[int((NR+1)/2)] + a[int(NR/2)+1]) / 2)}'; }
percent() { awk -v b="$1" -v h="$2" 'BEGIN {printf "%+.1f", (h - b) * 100 / b}'; }
below() { awk -v c="$1" -v l="$2" 'BEGIN {exit !(c < -l)}'; }
# The change's upper bound over the paired rounds, percent: mean log ratio + t * its standard error
# (t = 3.365, one-sided 99% with 5 degrees of freedom: 6 rounds, and on the safe side with more).
upper() {
  paste "$1" "$2" | awk '{d = log($2 / $1) * 100; n++; s += d; q += d * d}
    END {m = s / n; v = n > 1 ? (q - n * m * m) / (n - 1) : 0; if (v < 0) v = 0
         printf "%+.1f", n < 6 ? 99 : m + 3.365 * sqrt(v / n)}'
}
# Turns are <name>:<whose build>:<whose decks>.
order="base:base:base head:head:head"
[ -n "$REF" ] && order="$order ref:ref:ref headref:head:ref"
GAMES_SET=$GAMES; GAMES=200
play base base > /dev/null; play head head > /dev/null; [ -z "$REF" ] || play ref ref > /dev/null
GAMES=$GAMES_SET
for r in $(seq "$ROUNDS"); do
  turns=$order; [ $((r % 2)) = 1 ] || turns=$(tr ' ' '\n' <<< "$order" | tac)
  line="round $r:"
  for t in $turns; do
    IFS=: read -r name bin decks <<< "$t"; n=$(play "$bin" "$decks")
    echo "$n" >> "$W/$name"; line="$line $name $n"
  done
  echo "$line games/min"
done
B=$(median "$W/base"); H=$(median "$W/head"); change=$(percent "$B" "$H")
echo "median: base $B, head $H games/min per thread ($change%); limit -$LIMIT%, floor $FLOOR"
fail=""
below "$change" "$LIMIT" && fail="slower than its base by more than $LIMIT%"
if [ -n "$REF" ]; then
  R=$(median "$W/ref"); HR=$(median "$W/headref"); drift=$(percent "$R" "$HR")
  echo "drift: reference $R, head $HR games/min on the reference's decks ($drift%); limit -$DRIFT_LIMIT%"
  if below "$drift" "$DRIFT_LIMIT"; then
    most=$(upper "$W/base" "$W/head")
    if [ -z "$fail" ] && below "$change" "$DRIFT_SHARE" && below "$most" "$DRIFT_SHARE"; then
      fail="$drift% against the reference (limit -$DRIFT_LIMIT%), and this change clearly adds to it ($change%, at best $most%)"
    else
      echo "(not failing: this change is $change% against its base, at best $most%; it fails from a clear -$DRIFT_SHARE%)"
      echo "::warning title=Speed drift::The engine is $drift% against the speed reference (research/metrics/speed_reference.txt)."
    fi
  fi
fi
[ "$H" -lt "$FLOOR" ] && fail="below the floor of $FLOOR games a minute"
if [ -n "$fail" ]; then
  echo "SPEED GATE: head is $fail."
  if [ -n "${SPEED_REPORT_ONLY:-}" ]; then echo "(report only: not failing)"; else exit 1; fi
else
  echo "SPEED GATE: ok"
fi
