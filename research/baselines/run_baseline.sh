#!/usr/bin/env bash
# Engine baseline (roadmap F1): test status, speed, win rates, coverage. From the repo root:
#   research/baselines/run_baseline.sh <out dir>
# Builds only what it needs. Deterministic for one commit: same seeds = same checksums.
set -euo pipefail
OUT=${1:?out dir}; mkdir -p "$OUT"
W=$(mktemp -d)                       # data folders: data/ + the session setup
for s in s5 s6; do mkdir "$W/$s"; cp data/* "$W/$s/"; cp research/${s}_setup/* "$W/$s/"; done
B=target/release/examples; L=league_data/decks
S5="$L/Brom - Thanos Session 5 (tested).txt"; S6="$L/Brom - Thanos Session 6 singleton (tested).txt"
OTHERS=("$L/Andrew.txt" "$L/Drake.txt" "$L/JD.txt" "$L/Javi.txt" "$L/John.txt" "$L/Spencer.txt" "$L/Thomas.txt" "$L/Will.txt")
TABLE=("$L/Drake.txt" "$L/JD.txt" "$L/Will.txt")   # the owner's next table
{ git rev-parse HEAD; git status --short | head; rustc --version; lscpu | grep -E 'Model name|^CPU\(s\)'; } > "$OUT/env.txt"

[ -n "${SKIP_TESTS:-}" ] || cargo test --release --lib 2>&1 | grep -E "^test result" > "$OUT/tests.txt"
cargo build --release --example baseline --example sim_bench --example deck_check --example sim_coverage --example builder_bench
$B/deck_check "$W/s5" "$L"/*.txt > "$OUT/deck_check.txt"
$B/sim_coverage "$W/s5" > "$OUT/sim_coverage.txt"

run() { local name=$1; shift; echo "\$ baseline $*" > "$OUT/$name.txt"; $B/baseline "$@" >> "$OUT/$name.txt"; }
if [ -z "${SKIP_SPEED:-}" ]; then
# Speed, one thread (nothing else running), three seeds; then four threads on the first seed
# (its checksum must equal the one-thread run's).
for seed in 20261205 2 3; do run speed_league_1t_seed$seed "$W/s5" 10000 --seed $seed "$S5" "${OTHERS[@]}"; done
run speed_league_4t_seed20261205 "$W/s5" 10000 --seed 20261205 --threads 4 "$S5" "${OTHERS[@]}"
run speed_peer_1t "$W/s5" 10000 --peer
# The older timing tool; on 2250976 it stops with an index error (no commander candidates
# under the default rules), which is recorded instead of ending the run.
$B/sim_bench "$W/s5" 2000 > "$OUT/sim_bench.txt" 2>&1 || echo "sim_bench failed (exit $?)" >> "$OUT/sim_bench.txt"
fi

T=$(nproc)
# Win rates. League round robin (four of the nine decks a game), then the peer field's.
run wr_league_roundrobin_s5 "$W/s5" 40000 --threads $T "$S5" "${OTHERS[@]}"
run wr_league_roundrobin_s6 "$W/s6" 40000 --threads $T "$S6" "${OTHERS[@]}"
run wr_peer_roundrobin "$W/s5" 40000 --threads $T --peer
# The owner's lists in every game: against the league decks, the next table, the peer field.
for seed in 20261205 2; do
  run wr_s5_vs_league_seed$seed "$W/s5" 20000 --seed $seed --threads $T --hero "$S5" "${OTHERS[@]}"
  run wr_s5_vs_table_seed$seed  "$W/s5" 20000 --seed $seed --threads $T --hero "$S5" "${TABLE[@]}"
  run wr_s5_vs_peer_seed$seed   "$W/s5" 20000 --seed $seed --threads $T --hero "$S5" --peer
  run wr_s6_vs_league_seed$seed "$W/s6" 20000 --seed $seed --threads $T --hero "$S6" "${OTHERS[@]}"
  run wr_s6_vs_table_seed$seed  "$W/s6" 20000 --seed $seed --threads $T --hero "$S6" "${TABLE[@]}"
  run wr_s6_vs_peer_seed$seed   "$W/s6" 20000 --seed $seed --threads $T --hero "$S6" --peer
done
# The deck builder's panel (about 5 minutes on 4 cores).
{ echo '$ builder_bench <s5 data> 1000'; $B/builder_bench "$W/s5" 1000; } > "$OUT/builder_bench.txt"
rm -rf "$W"
