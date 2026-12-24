# Test 1 and 2 of values_without_league_rows/PREREG.md; skips finished runs. Data folders must be remade from the pinned commit first.
P=/home/user/Project/research/data/values_without_league_rows; B=/tmp/L/bin/builder_bench; O=/tmp/L; mkdir -p $O; export REF_VALUES=/tmp/g_main
run(){ # name seed panel
 for v in main L; do f=$O/${1}_${v}_$2; [ -s $f.tsv ] && continue
 BENCH_SEED=$2 BENCH_DUMP=$f.tsv BENCH_PANEL=$3 $B /tmp/g_$v 1000 > $f.txt 2>&1; echo "$1 $v $2 $? $(date +%T)" >> $O/log; done; }
for k in 1 2 3 4 5 6 7 8; do run outside $((1040+k)) $P/commanders_$k.txt; done
for s in 1051 1052 1053 1054 1055 1056 1057 1058; do run panel $s /tmp/panel22.txt; done; echo ALL >> $O/log
