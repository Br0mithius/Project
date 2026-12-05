# Do the engine session's rules fixes move the campaign's card values? (5 Dec)

The engine session (branch claude/festive-goldberg-inhmrc) fixed about 30 rules differences
found against Forge (simultaneous wraths, trigger order, stacking doublers, cost order...).
Its merge with this branch is 6a7fb4b. Question: are the campaign's values (measured on the
old engine) still right on the fixed one?

Test: the stage-2 picks of four decks measured again with `measure_commander` built at
6a7fb4b, same seed (2), same cards and order as the campaign's stage 2 (`<deck>.tsv` here
against `campaign_6a0cd97/s2/<deck>.tsv`).

| deck | cards | corr(old, new) | level old -> new | sd of change | two unrelated runs would differ by |
|---|---|---|---|---|---|
| league_Will | 203 | 0.92 | +0.63 -> +0.94 | 0.42 | 0.83 |
| league_Drake | 183 | 0.84 | +0.65 -> +0.50 | 0.42 | 0.73 |
| owner_Thanos_S5 | 466 | 0.82 | +1.00 -> +0.52 | 1.02 | 1.43 |
| peer_Vraska_Soul_of_Stone | 266 | 0.79 | +0.93 -> +0.80 | 0.96 | 1.39 |

An engine change also reshuffles the games, so part of that change is resampling noise. The
clean yardstick is stage 1 (old engine, independent seeds): its covariance with the new values
against its covariance with the old stage 2 estimates how the true values moved, noise cancelling.

| deck | cov(s1, old s2) | cov(s1, new) | ratio |
|---|---|---|---|
| league_Will | 0.77 | 0.78 | 1.01 |
| league_Drake | 0.40 | 0.46 | 1.16 |
| owner_Thanos_S5 | 2.24 | 2.30 | 1.03 |
| peer_Vraska_Soul_of_Stone | 1.78 | 1.67 | 0.93 |

Verdict: stage 1 predicts the fixed-engine values as well as the old ones (ratio about 1 in
every deck); the signal variance is the same (0.81 / 0.81, 0.26 / 0.29, 1.85 / 1.88, 1.32 /
1.15). The fixes do not move card values in any way these 1,118 values can show, so the
campaign is kept as measured and is not re-run. Single cards tied to a fixed rule could still
differ (the largest moves, none beyond 2.4 se: Wonder Man, Boros Charm, Day of Judgment in the
Thanos list); they are within what resampling gives.
`compare.py`: the first table (run from the scratchpad layout it was written for).
