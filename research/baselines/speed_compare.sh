#!/usr/bin/env bash
# The speed gate: compares the simulator's speed and behaviour at two commits. From the repo root:
#
#   research/baselines/speed_compare.sh <base ref> [<new ref>]      (new ref: HEAD by default)
#
# Prints, as a Markdown table ready for a pull request:
#   1. Instructions per game (valgrind), league decks and peer field. The same binary and seeds
#      give the same count to about 0.01%, on any machine and however busy it is, so this is the
#      number to quote and to gate on: wall-clock time in a cloud container varies by 5 to 15%.
#      Per game = (instructions for GAMES games - instructions for 0 games) / GAMES, which leaves
#      out loading the card data and compiling the decks.
#   2. Whether the two commits play the same games: `baseline --log-hash` on fixed seeds (every
#      line of every game's log) and the result checksum of games played without the log.
#   3. Wall-clock games a minute, the two binaries alternating, for the record.
#
# Both refs must be committed (uncommitted work isn't measured). The two builds go to
# target/speed_compare/ (set CACHE to move it) and are kept there by commit, so a second run
# against the same base only builds the new commit. Deck files and card data come from the new
# ref for both, so the engines are compared on the same decks.
#
# Settings (environment): GAMES=100 games per instruction count; HASH_GAMES=2000 games per
# log-hash run; WALL_GAMES=3000 and REPS=3 for wall-clock; SKIP_WALL=1, SKIP_HASH=1 to leave a
# part out. About 15 minutes on 4 cores when both commits need building, 8 when one does.
set -euo pipefail
BASE=${1:?usage: speed_compare.sh <base ref> [<new ref>]}
NEW=${2:-HEAD}
GAMES=${GAMES:-100}; HASH_GAMES=${HASH_GAMES:-2000}; WALL_GAMES=${WALL_GAMES:-3000}; REPS=${REPS:-3}
ROOT=$(git rev-parse --show-toplevel)
CACHE=${CACHE:-$ROOT/target/speed_compare}
mkdir -p "$CACHE"
command -v valgrind >/dev/null || { echo "valgrind is needed (apt-get install valgrind)" >&2; exit 1; }

A=$(git rev-parse --short=10 "$BASE^{commit}"); B=$(git rev-parse --short=10 "$NEW^{commit}")
SRC="$CACHE/src"

# Builds `baseline` at commit $1 into $CACHE/bin-$1 (once per commit).
build() {
  local sha=$1
  [ -x "$CACHE/bin-$sha/baseline" ] && return
  echo "building $sha ..." >&2
  if [ -d "$SRC" ]; then git -C "$SRC" checkout -q --detach "$sha"
  else git worktree add -q --detach "$SRC" "$sha"; fi
  (cd "$SRC" && CARGO_TARGET_DIR="$CACHE/target" cargo build --release --example baseline >&2)
  mkdir -p "$CACHE/bin-$sha"
  cp "$CACHE/target/release/examples/baseline" "$CACHE/bin-$sha/baseline"
}
build "$A"; build "$B"
BIN_A="$CACHE/bin-$A/baseline"; BIN_B="$CACHE/bin-$B/baseline"

# Data and decks: the new ref's, for both.
W=$(mktemp -d); trap 'rm -rf "$W"' EXIT
mkdir "$W/data" "$W/decks"
for f in $(git ls-tree --name-only "$B" data/ research/s5_setup/); do
  git show "$B:$f" > "$W/data/$(basename "$f")"
done
git ls-tree --name-only "$B" league_data/decks/ | while read -r f; do
  git show "$B:$f" > "$W/decks/$(basename "$f")"
done
D="$W/data"; L="$W/decks"
LEAGUE=("$L/Brom - Thanos Session 5 (tested).txt" "$L/Andrew.txt" "$L/Drake.txt" "$L/JD.txt"
        "$L/Javi.txt" "$L/John.txt" "$L/Spencer.txt" "$L/Thomas.txt" "$L/Will.txt")

# Instructions executed by a run of `baseline` (callgrind's total).
instr() {
  valgrind --tool=callgrind --callgrind-out-file=/dev/null "$@" 2>&1 >/dev/null \
    | sed -n 's/.*Collected : \([0-9]*\).*/\1/p'
}
# Instructions per game for binary $1 on a pool ("league" or "peer"), seed 2.
per_game() {
  local bin=$1 pool=$2 with none
  if [ "$pool" = league ]; then
    with=$(instr "$bin" "$D" "$GAMES" --seed 2 "${LEAGUE[@]}")
    none=$(instr "$bin" "$D" 0 --seed 2 "${LEAGUE[@]}")
  else
    with=$(instr "$bin" "$D" "$GAMES" --seed 2 --peer)
    none=$(instr "$bin" "$D" 0 --seed 2 --peer)
  fi
  echo $(( (with - none) / GAMES ))
}
pct() { awk -v a="$1" -v b="$2" 'BEGIN { printf "%+.2f%%", (b - a) * 100 / a }'; }
ratio() { awk -v a="$1" -v b="$2" 'BEGIN { printf "%.3f", a / b }'; }

echo "measuring instructions ($GAMES games per pool) ..." >&2
IA_L=$(per_game "$BIN_A" league); IB_L=$(per_game "$BIN_B" league)
IA_P=$(per_game "$BIN_A" peer);   IB_P=$(per_game "$BIN_B" peer)

echo "## Speed and behaviour: $A (base) against $B (new)"
echo
echo "Instructions per game (valgrind, $GAMES games, seed 2; deck loading subtracted):"
echo
echo "| Pool | Base $A | New $B | Change | Games per instruction, new / base |"
echo "|---|---|---|---|---|"
echo "| League decks | $IA_L | $IB_L | $(pct "$IA_L" "$IB_L") | $(ratio "$IA_L" "$IB_L") |"
echo "| Peer field | $IA_P | $IB_P | $(pct "$IA_P" "$IB_P") | $(ratio "$IA_P" "$IB_P") |"
echo

if [ -z "${SKIP_HASH:-}" ]; then
  echo "comparing play ($HASH_GAMES games per run) ..." >&2
  T=$(nproc); same=yes; detail=""
  for run in "league 11" "peer 12"; do
    set -- $run; pool=$1; seed=$2
    for side in A B; do
      bin=BIN_$side
      if [ "$pool" = league ]; then
        "${!bin}" "$D" "$HASH_GAMES" --seed "$seed" --threads "$T" --log-hash "$W/h_${pool}_$side" "${LEAGUE[@]}" > /dev/null 2>&1 || true
        "${!bin}" "$D" "$HASH_GAMES" --seed "$seed" --threads "$T" "${LEAGUE[@]}" 2>/dev/null | grep -o 'checksum [0-9a-f]*' > "$W/c_${pool}_$side"
      else
        "${!bin}" "$D" "$HASH_GAMES" --seed "$seed" --threads "$T" --peer --log-hash "$W/h_${pool}_$side" > /dev/null 2>&1 || true
        "${!bin}" "$D" "$HASH_GAMES" --seed "$seed" --threads "$T" --peer 2>/dev/null | grep -o 'checksum [0-9a-f]*' > "$W/c_${pool}_$side"
      fi
    done
    if [ ! -s "$W/h_${pool}_A" ] || [ ! -s "$W/h_${pool}_B" ]; then
      # A commit from before `--log-hash` existed: only the results can be compared.
      if cmp -s "$W/c_${pool}_A" "$W/c_${pool}_B"; then
        detail="$detail $pool: results equal ($(cat "$W/c_${pool}_B")); a commit predates --log-hash, so logs were not compared."
      else
        same=no; detail="$detail $pool: results differ (seed $seed); a commit predates --log-hash."
      fi
    elif ! cmp -s "$W/h_${pool}_A" "$W/h_${pool}_B"; then
      same=no
      first=$(diff "$W/h_${pool}_A" "$W/h_${pool}_B" | sed -n 's/^< \([0-9]*\) .*/\1/p' | head -1)
      n=$(diff "$W/h_${pool}_A" "$W/h_${pool}_B" | grep -c '^<' || true)
      detail="$detail $pool: $n of $HASH_GAMES logs differ, first game $first (seed $seed)."
    elif ! cmp -s "$W/c_${pool}_A" "$W/c_${pool}_B"; then
      same=no; detail="$detail $pool: logs equal but results without the log differ (seed $seed)."
    else
      detail="$detail $pool: $HASH_GAMES logs equal, $(cat "$W/c_${pool}_B") without the log."
    fi
  done
  if [ "$same" = yes ]; then echo "**Play is identical.**$detail"
  else echo "**Play differs** (the instruction counts then compare different games).$detail"; fi
  echo
fi

if [ -z "${SKIP_WALL:-}" ]; then
  echo "timing ($REPS alternating repeats) ..." >&2
  gpm() { sed -n 's/.*: \([0-9]*\) games\/min.*/\1/p' | head -1; }
  for r in $(seq "$REPS"); do
    for side in A B; do
      bin=BIN_$side
      "${!bin}" "$D" "$WALL_GAMES" --seed 2 "${LEAGUE[@]}" 2>/dev/null | gpm >> "$W/w_league_$side"
      "${!bin}" "$D" $((WALL_GAMES / 2)) --seed 2 --peer 2>/dev/null | gpm >> "$W/w_peer_$side"
    done
  done
  mean() { awk '{ s += $1 } END { printf "%.0f", s / NR }' "$1"; }
  span() { sort -n "$1" | sed -n '1p;$p' | paste -sd- | sed 's/-/ to /'; }
  echo "Wall-clock, one thread, games a minute ($REPS alternating repeats; this varies with the"
  echo "machine's load, so read it as a rough check of the table above):"
  echo
  echo "| Pool | Base $A | New $B | New / base |"
  echo "|---|---|---|---|"
  for pool in league peer; do
    a=$(mean "$W/w_${pool}_A"); b=$(mean "$W/w_${pool}_B")
    echo "| $pool | $a ($(span "$W/w_${pool}_A")) | $b ($(span "$W/w_${pool}_B")) | $(ratio "$b" "$a") |"
  done
fi
