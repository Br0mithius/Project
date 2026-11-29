# Jobs for the owner's PC

Simulation jobs to run on the owner's PC (Ryzen 5 5600), written by the cloud session.
The owner starts each one (by hand in Git Bash, or by telling the local Claude session
"pull and run the next job in research/PC_JOBS.md"). Nothing here runs by itself.

Rules: run from the repo folder; never two cargo commands or two simulation jobs at once;
jobs only read the repo and write results into new folders inside it. If `git pull` changed
`src/` or `examples/`, run `cargo build --release --examples` first. One-time setup of the
data folders (already done on 29 Nov):
`mkdir -p run && cp data/* run/ && cp research/s5_setup/* run/` and the same with
`run6` / `research/s6_setup`. After a pull that changes `data/`, repeat those two copies.

## Job 3 (open): pool values in the Session 5 list, corrected engine

Skip if `pool5/` already exists or `measure_pool` is already running.

    git pull
    ./target/release/examples/measure_pool run "league_data/decks/Brom - Thanos Session 5 (tested).txt" 6000 pool5

When finished, send the result back:

    cp pool5/sim_card_values.tsv research/data/pool_values_fixed_s5.tsv
    git add research/data/pool_values_fixed_s5.tsv
    git commit -m "Pool values, Session 5 list, corrected engine"
    git pull --no-edit
    git push

## Done
- Job 1: Session 5 slot tests (40,000 games) - list holds.
- Job 2: Session 6 slot tests (40,000 games) - list holds.
