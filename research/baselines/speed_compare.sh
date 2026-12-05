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
# As a gate (exit status, for a thread or CI to rely on):
#   REQUIRE_SAME=1  exit 2 when the two commits do not play identical games.
#   MAX_RISE=<pct>  exit 3 when instructions per game rise by more than <pct> per cent on either
#                   pool (MAX_RISE=2 for "within 2% of base"; MAX_RISE=0 for "no slower").
#   GATE=1          both: REQUIRE_SAME=1 and MAX_RISE=1 (unless MAX_RISE is set), for a change
#                   that claims to be a pure speedup or refactor.
# Without these it reports and exits 0. A measurement that fails (a build, valgrind printing
# no count, a binary that crashes) always stops the script with exit 1 and the error output.
#
# Both refs must be committed (uncommitted work isn't measured). The two builds go to
# target/speed_compare/ (set CACHE to move it) and are kept there by commit and compiler
# version, so a second run against the same base only builds the new commit. Each kept binary
# is small, but the shared build directory there is about 900 MB: delete target/speed_compare
# to get it back. Deck files and card data come from the new ref for both, so the engines are
# compared on the same decks.
#
# Settings (environment): GAMES=100 games per instruction count; HASH_GAMES=10000 games per
# pool for the identity check (the design's number: 500 league games missed a real rules
# change, and 1,500 missed another); WALL_GAMES=3000 and REPS=4 (kept even) for wall-clock; SKIP_WALL=1,
# SKIP_HASH=1 to leave a part out (SKIP_HASH with REQUIRE_SAME is refused). About 20 minutes on
# 4 cores when both commits need building, 12 when one does.
set -euo pipefail
shopt -s inherit_errexit 2>/dev/null || true
BASE=${1:?usage: speed_compare.sh <base ref> [<new ref>]}
NEW=${2:-HEAD}
GAMES=${GAMES:-100}; HASH_GAMES=${HASH_GAMES:-10000}; WALL_GAMES=${WALL_GAMES:-3000}; REPS=${REPS:-4}
if [ -n "${GATE:-}" ]; then REQUIRE_SAME=1; MAX_RISE=${MAX_RISE:-1}; fi
REQUIRE_SAME=${REQUIRE_SAME:-}; MAX_RISE=${MAX_RISE:-}
die() { echo "speed_compare: $*" >&2; exit 1; }
[ -z "$REQUIRE_SAME" ] || [ -z "${SKIP_HASH:-}" ] || die "REQUIRE_SAME (or GATE) cannot be combined with SKIP_HASH"
ROOT=$(git rev-parse --show-toplevel)
CACHE=${CACHE:-$ROOT/target/speed_compare}
mkdir -p "$CACHE"
command -v valgrind >/dev/null || die "valgrind is needed (apt-get install valgrind)"

A=$(git rev-parse --short=10 "$BASE^{commit}"); B=$(git rev-parse --short=10 "$NEW^{commit}")
SRC="$CACHE/src"

# A kept binary is only reused when it came from the same commit and the same compiler.
RUSTC=$(rustc -vV | sed -n 's/^commit-hash: \(.\{10\}\).*/\1/p')
[ -n "$RUSTC" ] || RUSTC=$(rustc -V | tr -c 'A-Za-z0-9.\n' '_')

# Builds `baseline` at commit $1 into $CACHE/bin-$1-$RUSTC (once per commit and compiler).
build() {
  local sha=$1 out="$CACHE/bin-$1-$RUSTC"
  [ -x "$out/baseline" ] && return
  echo "building $sha ..." >&2
  if [ -d "$SRC" ]; then git -C "$SRC" checkout -q -f --detach "$sha" && git -C "$SRC" clean -fdq
  else git worktree add -q --detach "$SRC" "$sha"; fi
  (cd "$SRC" && CARGO_TARGET_DIR="$CACHE/target" cargo build --release --locked --example baseline >&2) \
    || die "the build of $sha failed"
  mkdir -p "$out"
  cp "$CACHE/target/release/examples/baseline" "$out/baseline"
}
build "$A"; build "$B"
BIN_A="$CACHE/bin-$A-$RUSTC/baseline"; BIN_B="$CACHE/bin-$B-$RUSTC/baseline"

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
  local n
  if ! valgrind --tool=callgrind --callgrind-out-file=/dev/null "$@" > /dev/null 2> "$W/valgrind.err"; then
    cat "$W/valgrind.err" >&2; die "the run under valgrind failed: $*"
  fi
  n=$(sed -n 's/.*Collected : \([0-9]*\).*/\1/p' "$W/valgrind.err")
  case "$n" in
    ''|*[!0-9]*) cat "$W/valgrind.err" >&2; die "valgrind printed no instruction count for: $*" ;;
  esac
  echo "$n"
}
# Instructions per game for binary $1 on a pool ("league" or "peer"), seed 2.
per_game() {
  local bin=$1 pool=$2 with none
  if [ "$pool" = league ]; then
    with=$(instr "$bin" "$D" "$GAMES" --seed 2 "${LEAGUE[@]}") || exit 1
    none=$(instr "$bin" "$D" 0 --seed 2 "${LEAGUE[@]}") || exit 1
  else
    with=$(instr "$bin" "$D" "$GAMES" --seed 2 --peer) || exit 1
    none=$(instr "$bin" "$D" 0 --seed 2 --peer) || exit 1
  fi
  [ "$with" -gt "$none" ] || die "$GAMES games took no more instructions than none ($with, $none): $bin $pool"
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

status=0
if [ -z "${SKIP_HASH:-}" ]; then
  echo "comparing play ($HASH_GAMES games per pool) ..." >&2
  T=$(nproc); same=yes; detail=""
  # Runs `baseline`; a crash stops the script with the binary's own error output.
  play() {
    local out=$1; shift
    if ! "$@" > "$out" 2> "$W/play.err"; then
      tail -20 "$W/play.err" >&2; die "the run failed: $*"
    fi
  }
  # A commit from before `--log-hash` existed refuses the option: asked with no games to play.
  knows_hash() { "$1" "$D" 0 --seed 1 --peer --log-hash "$W/probe" > /dev/null 2>&1 && [ -e "$W/probe" ]; }
  hashes=yes
  knows_hash "$BIN_A" && knows_hash "$BIN_B" || hashes=no
  for run in "league 11" "peer 12"; do
    set -- $run; pool=$1; seed=$2
    if [ "$pool" = league ]; then decks=("${LEAGUE[@]}"); else decks=(--peer); fi
    for side in A B; do
      bin=BIN_$side
      if [ "$hashes" = yes ]; then
        play /dev/null "${!bin}" "$D" "$HASH_GAMES" --seed "$seed" --threads "$T" --log-hash "$W/h_${pool}_$side" "${decks[@]}"
        [ "$(wc -l < "$W/h_${pool}_$side")" -ge "$HASH_GAMES" ] || die "the log-hash file of $pool ($side) is short"
      fi
      play "$W/o_${pool}_$side" "${!bin}" "$D" "$HASH_GAMES" --seed "$seed" --threads "$T" "${decks[@]}"
      grep -o 'checksum [0-9a-f]*' "$W/o_${pool}_$side" > "$W/c_${pool}_$side" || die "no checksum printed for $pool ($side)"
    done
    if [ "$hashes" = no ]; then
      # A commit from before `--log-hash` existed: only the results can be compared.
      if cmp -s "$W/c_${pool}_A" "$W/c_${pool}_B"; then
        same=unproven
        detail="$detail $pool: results of $HASH_GAMES games equal ($(cat "$W/c_${pool}_B")); a commit predates --log-hash, so logs were not compared."
      else
        differs=1; detail="$detail $pool: results differ (seed $seed); a commit predates --log-hash."
      fi
    elif ! cmp -s "$W/h_${pool}_A" "$W/h_${pool}_B"; then
      differs=1
      first=$(diff "$W/h_${pool}_A" "$W/h_${pool}_B" | sed -n 's/^< \([0-9]*\) .*/\1/p' | head -1)
      n=$(diff "$W/h_${pool}_A" "$W/h_${pool}_B" | grep -c '^<' || true)
      detail="$detail $pool: $n of $HASH_GAMES logs differ, first game $first (seed $seed)."
    elif ! cmp -s "$W/c_${pool}_A" "$W/c_${pool}_B"; then
      differs=1; detail="$detail $pool: logs equal but results without the log differ (seed $seed)."
    else
      detail="$detail $pool: $HASH_GAMES logs equal, $(cat "$W/c_${pool}_B") without the log."
    fi
  done
  if [ -n "${differs:-}" ]; then
    echo "**Play differs** (the instruction counts then compare different games).$detail"
    [ -z "$REQUIRE_SAME" ] || status=2
  elif [ "$same" = unproven ]; then
    echo "**Results are equal, logs not compared** (weaker than identical play).$detail"
    [ -z "$REQUIRE_SAME" ] || status=2
  else echo "**Play is identical.**$detail"; fi
  echo
fi
if [ -n "$MAX_RISE" ]; then
  over=$(awk -v l="$MAX_RISE" -v a="$IA_L" -v b="$IB_L" -v c="$IA_P" -v d="$IB_P" \
    'BEGIN { print ((b - a) * 100 / a > l || (d - c) * 100 / c > l) ? 1 : 0 }')
  if [ "$over" = 1 ]; then
    echo "**Gate: instructions per game rose by more than $MAX_RISE%.**"
    [ "$status" != 0 ] || status=3
  else echo "Gate: instructions per game within +$MAX_RISE% of base."; fi
  echo
fi
[ "$status" != 2 ] || echo "**Gate: identical play was required and not shown.**"

if [ -z "${SKIP_WALL:-}" ]; then
  [ $((REPS % 2)) = 0 ] || { REPS=$((REPS + 1)); echo "REPS made even: $REPS" >&2; }
  echo "timing ($REPS repeats, order swapped each time) ..." >&2
  gpm() { sed -n 's/.*: \([0-9]*\) games\/min.*/\1/p' | head -1; }
  # Which binary runs first changes its time on a shared machine by more than a few per
  # cent, so the order swaps every repeat (A B, B A, A B, ...): keep REPS even.
  for r in $(seq "$REPS"); do
    if [ $((r % 2)) = 1 ]; then order="A B"; else order="B A"; fi
    for side in $order; do
      bin=BIN_$side
      "${!bin}" "$D" "$WALL_GAMES" --seed 2 "${LEAGUE[@]}" 2>/dev/null | gpm >> "$W/w_league_$side"
      "${!bin}" "$D" $((WALL_GAMES / 2)) --seed 2 --peer 2>/dev/null | gpm >> "$W/w_peer_$side"
    done
  done
  mean() { awk '{ s += $1 } END { printf "%.0f", s / NR }' "$1"; }
  span() { sort -n "$1" | sed -n '1p;$p' | paste -sd- | sed 's/-/ to /'; }
  echo "Wall-clock, one thread, games a minute ($REPS repeats, the order of the two binaries"
  echo "swapped each time; this varies with the machine's load, so read it as a range):"
  echo
  echo "| Pool | Base $A | New $B | New / base |"
  echo "|---|---|---|---|"
  for pool in league peer; do
    a=$(mean "$W/w_${pool}_A"); b=$(mean "$W/w_${pool}_B")
    echo "| $pool | $a ($(span "$W/w_${pool}_A")) | $b ($(span "$W/w_${pool}_B")) | $(ratio "$b" "$a") |"
  done
fi
exit "$status"
