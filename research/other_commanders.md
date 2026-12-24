# Does any commander beat Thanos? (24 Dec 2026)

**No.** Thanos and 107 others (of 25 owned and 85 in the round 5 pool) were built from Brom's cards and played at
`research/tools/pods/brom_top_table.tsv` (realistic) and `stress_table.tsv` (tougher), focus 1.3, SIM 72
(a28a99f7), before the "creatures first" bots. Rule set before the confirmation: better than Thanos means a higher mean
of the two tables and not lower on either. Author's numbers; no independent repeat.

## Confirmation: seeds 65301-65308, 4,000 games a table kind each (± one standard error)

| Deck | Mean | Realistic | Tougher |
|---|---|---|---|
| Thanos, tuned on both tables | 38.7 ± 0.2 | 53.2 | 24.3 |
| Zetalpa + The Prismatic Piper (green) | 40.0 ± 0.2 | 58.1 | 21.9 |
| Storm, Windrider | 33.3 ± 0.2 | 47.6 | 19.0 |
| Captain Marvel + The Prismatic Piper (green) | 32.5 ± 0.1 | 50.3 | 14.7 |
| Thanos, Dec 17 list | 33.7 ± 0.2 | 44.3 | 23.1 |

Zetalpa minus tuned Thanos, paired by seed: mean +1.27 ± 0.30, realistic +4.89 ± 0.38, tougher -2.36 ± 0.32, so she
fails the rule. With the look-ahead bot in our seat (seeds 65401-65408, 240 games a table kind): mean -5.96 ± 1.19.
With each deck's first commander cast always countered (seeds 65501-65503): 21.8 against 28.2.

## What to know

- Zetalpa + Piper is only allowed by the house rule in `research/ROADMAP.md`. Without the Piper, Storm is next best,
  then nothing within 13 points of Thanos in the screen.
- Brom's green-white pool is nearly used up: 2 legal spells left out for Zetalpa, 1 for Storm, 65 for Thanos.
- Tuning kept adding lands past the league's limit (up to 36), because the simulator hides flood. All decks above play at
  most 33, as the Dec 17 list does. At 36 lands Zetalpa scored 62.3 / 24.5. A tuner needs the land limit built in.
- The tuned Thanos is a yardstick, not a proposal: it cuts Saheeli and adds Pet Avengers. `TRADE_TARGETS.md` has the list
  to use.
- Not tested: Traxos (no legal 75), Glóin the Mighty (not in the card list then).

Plan with every deviation, deck lists, raw results: project files, `commanders/`. Seeds:
`research/metrics/seeds/2026-12-24-other-commanders.tsv`.

The tool is `examples/commander_lab.rs`. The land limit in it came afterwards: here the limit was applied by keeping only
each deck's first land step.
