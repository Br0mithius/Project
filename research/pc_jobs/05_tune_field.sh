# Re-tunes every deck of the peer field on the corrected engine, with the re-measured card
# values that ship in data/ (several hours). Result: $OUT/peer_field.txt, saved after each deck.
./target/release/examples/tune_peers run data/peer_field.txt "$OUT/peer_field.txt"
