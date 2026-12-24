# Builder benchmark on GitHub runners

`.github/workflows/bench.yml` runs on a work branch (never the default branch) when a push changes `RUN.tsv`, or by manual dispatch once the workflow is on the default branch:

    gh api -X POST repos/Br0mithius/Project/actions/workflows/bench.yml/dispatches -f ref=<branch>

It builds `examples/builder_bench` at the branch head (`--profile ci`) and runs one job per
row of `RUN.tsv` (at most 6 at once) on `data/*` + `research/s5_setup/*`. Each job writes
`research/data/<run>/<id>.txt` (stdout), `.log` (stderr) and `.dump.tsv` (`BENCH_DUMP`),
and the collect job commits them to the branch with `BINARY.txt`.

RUN.tsv: a `#run=<name>` line, then tab-separated rows `id`, `env` (space-separated
`NAME=value` words, e.g. `BENCH_SEED=685 BENCH_REFINE=3`), `args` (games and variants).
Take seeds that `research/tools/scoreboard.py --seeds` doesn't list, and record them in a new
file in `research/metrics/seeds/`.
