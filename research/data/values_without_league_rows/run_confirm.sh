#!/bin/bash
# Parts 1 and 2 of PREREG_confirm.md, and the gate for information. Skips what is finished.
# run_confirm.sh <main data dir> <L data dir> <dir with the built examples> <out dir>   (from the repo root)
# GAMES1, GAMES2, SEEDS1, POOLS: smaller numbers for a dry run only.
set -u
M=$1 L=$2 B=$3 O=$4; here=research/data/values_without_league_rows; mkdir -p "$O/decks"
G="league_data/decks/Brom - Thanos 75-card singleton (Dec 24).txt"
sha256sum --quiet -c $here/tables.sha256 || exit 1
export REF_VALUES=$M
for v in main L; do d=$M; [ $v = L ] && d=$L
  [ -s "$O/gate_$v.done" ] || { GATE_SEEDS=${GATE_SEEDS:-1331,1332,1333,1334,1335,1336} "$B/builder_gate" "$d" "$G" ${GAMES0:-6000} > "$O/gate_$v.txt" 2>&1; echo $? > "$O/gate_$v.done"; }
  echo "Thanos, the Mad Titan" > "$O/thanos.txt"
  [ -s "$O/pools_$v.tsv" ] || BENCH_PANEL="$O/thanos.txt" BENCH_POOLS=${POOLS:-32} BENCH_SEED=1061 BENCH_DUMP="$O/pools_$v.tsv" "$B/builder_bench" "$d" 10 > "$O/pools_$v.txt" 2>&1
done
python3 $here/analyse_confirm.py decks "$O" "$G" || exit 1
play() { # out-name games seed main-deck L-deck
  for t in brom_top stress; do for f in us nobody will; do
    case $f in us) a="--focus 1.3";; nobody) a="--focus 1";; will) a="--focus 1.3 --focus-opp 0";; esac
    o="$O/$1_${t}_$f.txt"; [ -s "$o" ] && continue
    "$B/pod_compare" "$M" $2 --mix research/tools/pods/${t}_table.tsv $a --seed $3 --decks "$4" "$5" > "$o.tmp" 2>&1 && mv "$o.tmp" "$o"
  done; done; }
for k in $(seq ${POOLS:-32}); do play pool$k ${GAMES2:-2000} $((57000 + k)) "$O/decks/pool${k}_main.txt" "$O/decks/pool${k}_L.txt"; done
for s in $(seq 56921 $((56920 + ${SEEDS1:-16}))); do play brom$s ${GAMES1:-10000} $s "$O/decks/brom_main.txt" "$O/decks/brom_L.txt"; done
echo done > "$O/ALL"
