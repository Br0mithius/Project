# Phase 2 bot candidates (ai::exp), one seat against the standard bots on the same games,
# 12,000 paired games each (about two hours). Bits: 1048576 POWERUP_PRECOMBAT, 67108864
# DIG_DEPTH, 16777216 POWERUP_ROCK_FIRST, 1073741824 FINALE_X, 33554432 SAC_POWER, 2097152
# KICK_CHOICE, 262144 ENGINE_EARLY. Deck copies with the relevant cards in phase2_decks/.
D=league_data/decks; P=research/pc_jobs/phase2_decks
for deck in "$D/Brom - Thanos Session 5 (tested).txt" "$D/Brom - Thanos Session 6 singleton (tested).txt" "$P/field_thanos.txt"; do
  echo "== $deck" | tee -a "$OUT/result.txt"
  ./target/release/examples/policy_ab run "$deck" 12000 1048576 67108864 16777216 | grep -E "flags|base" | tee -a "$OUT/result.txt"
done
for x in "finale.txt 1073741824" "sac.txt 33554432" "kick.txt 2097152"; do set -- $x
  echo "== $1" | tee -a "$OUT/result.txt"
  ./target/release/examples/policy_ab run "$P/$1" 12000 $2 | grep flags | tee -a "$OUT/result.txt"
done
echo "== Drake (ENGINE_EARLY)" | tee -a "$OUT/result.txt"
./target/release/examples/policy_ab run "$D/Drake.txt" 12000 262144 | grep flags | tee -a "$OUT/result.txt"
