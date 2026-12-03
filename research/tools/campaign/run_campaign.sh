#!/bin/bash
# Per-commander campaign, two stages (research/ROADMAP.md). Usage: vbc2.sh <frozen bin dir> <commit>
# Stage 1: every legal card in every deck, 500 games (seed 1). Stage 2: research/tools/stage2_pick.py,
# 1500 more games on seed 2. Resumable (measure_commander skips cards already written with the seed).
SP=/tmp/claude-0/-home-user-Project/02bd4f60-a869-57f4-8b69-0790676c5e91/scratchpad
BIN=$1; C=$2
cd /home/user/Project
OUT=$SP/vbc_$C; mkdir -p $OUT/s1 $OUT/s2 $OUT/picks
echo "start $(date '+%d %H:%M') bin $BIN" >> $OUT/status
DECKS="league_Andrew peer_Bilbo_Thief_in_the_Night league_Drake league_Javi peer_Kwia_Vigorbloom peer_Storm_Windrider peer_Black_Widow_Double_Agent peer_Elenda_Saint_of_Dusk peer_Bard_King_of_Dale peer_Bard_the_Bowman peer_King_T_Challa peer_The_Mighty_Thor_Jane_Foster league_John league_Will league_Thomas peer_Bifur_Melodic_Rider peer_Vraska_Soul_of_Stone owner_Thanos_S5 owner_Thanos_S6 league_JD league_Spencer peer_Thanos_the_Mad_Titan"
for d in $DECKS; do
  SEED=1 nice $BIN/measure_commander $SP/odata $SP/vbc/decks/$d.txt 500 $OUT/s1/$d.tsv >> $OUT/s1/$d.log 2>&1
  echo "s1 $d $(date '+%d %H:%M')" >> $OUT/status
done
python3 research/tools/stage2_pick.py $OUT/s1 $OUT/picks >> $OUT/status 2>&1
for d in $DECKS; do
  SEED=2 nice $BIN/measure_commander $SP/odata $SP/vbc/decks/$d.txt 1500 $OUT/s2/$d.tsv --only $OUT/picks/$d.txt >> $OUT/s2/$d.log 2>&1
  echo "s2 $d $(date '+%d %H:%M')" >> $OUT/status
done
echo "all done $(date '+%d %H:%M')" >> $OUT/status
