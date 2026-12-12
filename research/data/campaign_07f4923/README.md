# Campaign 07f4923: card values against typical cards (SIM 21)

Same inputs as campaign_a61a571 (SIM 21, Will/Drake stand-ins of 11 Dec), same decks and
card lists. The only change is the baseline: `measure_commander --typical 5` values each card
against the average of 5 real cards of its cost from the deck's colours (picked once per deck,
seed 1; listed in each output's `# baseline:` line), instead of a colourless vanilla N/N.
Values still read as win-rate points over a 3-drop, but over an average real 3-drop, and the
cost curve is that of real cards, not of vanilla bodies.

Why (11 Dec): Brom saw Pet Avengers ({3}{G} 4/4 reach) "hugely overvalued". It was measured
12 times in Thanos S6 across 5 campaigns at about +0.9 on average: not a lucky draw. A direct
probe put it level with a vanilla 4/4 (+0.4 vs +0.1, ±0.5), and the vanilla cost curve itself
was noisy (4/4 +0.1, 5/5 +0.9, 6/6 0.0, 7/7 -0.1, each ±0.5). Local check with the new
baseline, Thanos S6, 3,000 games: Pet Avengers +0.17 ± 0.47, Rapid Rescue +1.66, Red Hulk
+0.87, Vampire Nighthawk +0.47.

Stages: 1 (500 games, seed 71, all cards), 2 (1,500, seed 72, stage2_pick picks), 3 (1,500,
seed 73, picks3 full list, side branch -s3). No lands stage: lands are measured against a basic
either way, so the a61a571 lands rows stand.

Ships only if its export beats main's values on fresh builder_bench seeds, with an independent
review.
