# Re-tunes every deck of the peer field on the corrected engine, with the re-measured card
# values (several hours). Result: $OUT/peer_field.txt, saved after each deck.
mkdir -p tune5 && cp run/* tune5/ || exit 1
gzip -dc research/data/card_values_corrected_engine_base.tsv.gz > tune5/sim_card_values_default.tsv || exit 1
./target/release/examples/tune_peers tune5 data/peer_field.txt "$OUT/peer_field.txt"
