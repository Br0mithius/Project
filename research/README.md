# research/

Start with `STATE.md` (what is true now), then `ROADMAP.md` (what is left).

| File | What it is |
|---|---|
| STATE.md | One page: the owner's lists, what to pick up, the simulator and bots, what the app uses |
| audit/state_2026-12-11.md | The previous STATE.md: early December numbers and the card-value campaign history |
| METHODOLOGY.md | The measurement standard: primary metric per change type, seeds, intervals, power, screening, pooling, models, calibration |
| SYNERGY_ROADMAP.md | Which cards win more together: the tests, the rules for calling a synergy real, themes, status |
| metrics/ | The metrics scoreboard (`tools/scoreboard.py`) and the ledger of used seeds |
| ROADMAP.md | Definition of done, the owner's standing decisions, how data is kept, current work and its plans |
| TRADE_TARGETS.md | Trade-pool, shop and skill-tree cards for the Thanos lists; top section is current |
| other_commanders.md | Is any other commander better than Thanos? 107 others tested on 24 Dec 2026: no |
| FINDINGS.md | Dated log of every experiment and result (older numbers may be superseded) |
| PC_JOBS.md | How the owner's PC runs queued jobs (`scripts/pc.sh --watch`) |
| ML_RESEARCH.md | Machine learning and data techniques that apply here, ranked, with sources |
| pc_jobs/ | Jobs queued for the PC (`NN_name.sh`) and their card lists |
| pc_results/ | What the PC pushed back, one folder per job (`DONE`, `log.txt`, results) |
| s5_setup/, s6_setup/ | The current league settings and table (identical since 11 Dec 2026: 75-card singleton, Session 6 on). `s5_setup` keeps its name because tools, campaigns and notes point to it; Session 5's 60-card rules live on in the frozen campaign inputs (`data/campaign_*/inputs/data/rules.json`) |
| ai/ | The look-ahead bot (`lookahead-bot.md`) and the Play tab's "What should I play?" (`play-hint.md`) |
| audit/ | Rules audits (findings_0..17), the valuation scan, the log audit of bot play |
| data/ | Raw outputs behind the findings; `MANIFEST.tsv` indexes them; `results.tsv` is the one table of results (each campaign's card and land values in `campaign_<commit>/results.tsv`, listed in `results_index.txt`; `tools/results.py` reads them as one) |
| tools/ | `results.py` (the results table and its views), `manifest.py` (the index), analysis scripts |

Tools used most (all under `examples/`, `cargo build --release --examples`):
`slot_test` (paired swap tests), `policy_ab` (bot rules, one seat or every seat),
`measure_pool` / `measure_all` (card values), `tune_peers` (field decks), `builder_gate` /
`builder_bench` (the builder), `sim_log` (one logged game), `probe_cards` (what each card
does), `human_fuzz` (Play-tab fuzzing), `life_gain` (life gained per game).
