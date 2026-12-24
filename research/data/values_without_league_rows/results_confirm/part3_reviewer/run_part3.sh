#!/bin/bash
# Part 3 of PREREG_confirm.md at 73c89081; skips finished runs. run.sh <seed>...
P=/tmp/w172m/research/data/values_without_league_rows; O=/mnt/project-files/review/pr320; export REF_VALUES=/tmp/r3/g_main
for s in "$@"; do for v in main L; do f=$O/outside_${v}_$s; [ -s $f.tsv ] && continue
 BENCH_SEED=$s BENCH_DUMP=/tmp/r3/o_$v_$s.tsv BENCH_PANEL=$P/commanders_$((s-1070)).txt /tmp/r3/bin/builder_bench /tmp/r3/g_$v 1000 > /tmp/r3/o.txt 2>&1 && cp /tmp/r3/o.txt $f.txt && cp /tmp/r3/o_$v_$s.tsv $f.tsv; echo "$s $v $? $(date +%T)"; done; done
