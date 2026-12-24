# Does any commander beat Thanos? (24 Dec 2026)

**No.** Thanos and 107 others (of 25 owned and 85 in the round 5 pool) were built from Brom's cards and played at
`research/tools/pods/brom_top_table.tsv` (realistic) and `stress_table.tsv` (tougher), focus 1.3, SIM 72
(a28a99f7), before the "creatures first" bots. Rule set before the confirmation: better than Thanos means a higher mean
of the two tables and not lower on either. The author's numbers come first; the reviewer's repeat, also on newer bots, is below.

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

## Reviewer's repeat: seeds 65601-65608, 4,000 games a table kind each

Difference from the tuned Thanos, paired by seed:

| Deck | Bots | Mean | Realistic | Tougher |
|---|---|---|---|---|
| Zetalpa + Piper, 33 lands | SIM 72 | +1.60 ± 0.42 | +5.74 ± 0.51 | -2.55 ± 0.45 |
| Zetalpa + Piper, 33 lands | SIM 79 | -1.50 ± 0.23 | +0.64 ± 0.40 | -3.64 ± 0.18 |
| Zetalpa + Piper, 36 lands | SIM 72 | +4.73 ± 0.20 | +9.62 ± 0.33 | -0.16 ± 0.25 |
| Zetalpa + Piper, 36 lands | SIM 79 | +1.12 ± 0.23 | +3.75 ± 0.40 | -1.52 ± 0.19 |

The SIM 72 result repeats. With SIM 79's bots she no longer leads on the mean at 33 lands. Storm and Captain Marvel
weren't replayed, and no deck was retuned on SIM 79.

## What to know

- Zetalpa + Piper is only allowed by the house rule in `research/ROADMAP.md`. Without the Piper, Storm is next best,
  then nothing within 13 points of Thanos in the screen.
- Brom's green-white pool is nearly used up: 2 legal spells left out for Zetalpa, 1 for Storm, 65 for Thanos.
- Tuning kept adding lands past the league's limit (up to 36), because the simulator hides flood. The limit in
  `ROADMAP.md` is 26 of 60, which scales to 32 of 75; 33 was allowed here because the Dec 17 list plays 33.
- **On SIM 72 the "no" depends on that limit.** With 36 lands Zetalpa scored 62.3 / 24.5 on the author's seeds and passed
  the rule against the 33-land Thanos (mean +4.63, realistic +9.09, tougher +0.16 ± 0.23). On SIM 79 she fails even at 36.
- The tuned Thanos is a yardstick, not a proposal: it cuts Saheeli and adds Pet Avengers. `TRADE_TARGETS.md` has the list
  to use.
- Not tested: Traxos (no legal 75), Glóin the Mighty (not in the card list then).

Plan with every deviation, deck lists and raw results: project files, `commanders/`. Seeds:
`research/metrics/seeds/2026-12-24-other-commanders.tsv`.

The tool is `examples/commander_lab.rs`. The land limit in it came afterwards: here the limit was applied by keeping only
each deck's first land step.
