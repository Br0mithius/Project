cd /home/user/Project; export REF_VALUES=/tmp/g_main; O=/tmp/L; G="league_data/decks/Brom - Thanos 75-card singleton (Dec 24).txt"
until grep -q ALL $O/log; do sleep 3; done
for v in main L; do GATE_SEEDS=1321,1322,1323,1324,1325,1326 $O/bin/builder_gate /tmp/g_$v "$G" 6000 > $O/gate_$v.txt 2>&1; echo "gate $v $? $(date +%T)" >> $O/log; done; echo GATE >> $O/log
cd /home/user/Project
for x in "56911 brom_top_table" "56912 brom_top_table" "56913 brom_top_table" "56914 brom_top_table" "56915 stress_table" "56916 stress_table" "56917 stress_table" "56918 stress_table"; do set -- $x
/tmp/L/bin/pod_compare /tmp/g_main 10000 --mix research/tools/pods/$2.tsv --seed $1 --decks /tmp/L/deck_main.txt /tmp/L/deck_L.txt "league_data/decks/Brom - Thanos 75-card singleton (Dec 24).txt" > /tmp/L/pod_$1.txt 2>&1; done; echo POD >> /tmp/L/log
