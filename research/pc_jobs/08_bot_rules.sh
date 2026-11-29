# Twenty candidate bot rules (ai::exp flags 128 .. 2^26), each tried on one seat against the
# standard bots on the same games: six decks, 12,000 paired games each (several hours).
F="128 256 512 1024 2048 4096 8192 16384 32768 65536 131072 262144 524288 1048576 2097152 4194304 8388608 16777216 33554432 67108864"
D=league_data/decks
i=0
for deck in "$D/Brom - Thanos Session 5 (tested).txt" "$D/Brom - Thanos Session 6 singleton (tested).txt" "$D/Drake.txt" "$D/Will.txt" "$D/JD.txt" "$D/Andrew.txt"; do
  i=$((i + 1))
  echo "== $deck" | tee -a "$OUT/result.txt"
  ./target/release/examples/policy_ab run "$deck" 12000 $F | tee -a "$OUT/result.txt"
done
