# Bot-rule candidates (ai::exp), each tried on one seat against the standard bots on the same
# games: six decks, 12,000 paired games each (several hours). Third batch plus the open
# ones from the second (128 finish weak, 8192 cautious attack, 2097152 ramp first,
# 131072/262144 counter picky/eager, 16777216 hold up interaction, 8388608 wipes later).
F="268435456 536870912 1073741824 256 2048 4096 16384 32768 65536 524288 33554432 67108864 128 8192 2097152 131072 262144 16777216 8388608"
D=league_data/decks
for deck in "$D/Brom - Thanos Session 5 (tested).txt" "$D/Brom - Thanos Session 6 singleton (tested).txt" "$D/Drake.txt" "$D/Will.txt" "$D/JD.txt" "$D/Andrew.txt" "$D/Spencer.txt"; do
  echo "== $deck" | tee -a "$OUT/result.txt"
  ./target/release/examples/policy_ab run "$deck" 12000 $F | tee -a "$OUT/result.txt"
  echo "-- spare commanders (256 with MSH_KILL_COMMANDERS=-3), small X (32768 with MSH_X_SHARE=33)" | tee -a "$OUT/result.txt"
  MSH_KILL_COMMANDERS=-3 MSH_X_SHARE=33 ./target/release/examples/policy_ab run "$deck" 12000 256 32768 | grep flags | tee -a "$OUT/result.txt"
done
