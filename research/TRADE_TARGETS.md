# Trade targets for the Thanos lists

## Current: 24 Dec, for the 75-card Dec 17 list (SIM 72, opponents rebuilt from cards they can own)

Gains are win-rate points against the Dec 17 list, reviewer's fresh games first: 4 seeds (33127-33130), 2,000
paired games each, on the SIM 76 pull request, mean ± SE. The author's 8 pre-stated seeds (40221-40228,
3,000 games each, the same play on SIM 72) are in brackets. Focus 1.3, at the realistic table
(`tools/pods/brom_top_table.tsv`) and the stress table (`stress_table.tsv`). Every seat casts creatures
before other spells and has "draw first" off (SIM 76). The Dec 17 list itself wins 48.4% / 24.4%.

| List | Out | In | Realistic | Stress |
|---|---|---|---|---|
| Owned, five swaps, keeps more removal (A5) | Stasis Snare, Beorn's Hospitality, Red Hulk, Iron Man, Political Triumph | Ravening Warg, Patient Instructor, Thor Odinson, Kree Commandos, Vigorbloom Vanguard | +7.8 ± 0.5 (+8.2 ± 0.2) | +1.3 ± 0.5 (+1.5 ± 0.2) |
| **Owned, six swaps (R6)** | Stasis Snare, Extended Absence, Web Up, HULK SMASH!, Beorn's Hospitality, Red Hulk | the same five, Doc Samson | +9.3 ± 0.6 (+10.6 ± 0.3) | +1.9 ± 0.6 (+2.4 ± 0.4) |
| **With trades (N_all)** | the five of A5, Futurist Forge, a Plains | Ravening Warg, Patient Instructor, Thor Odinson, Fellwar Stone, Smaug, Exotic Orchard, Drogskol Reaver | +13.8 ± 0.6 (+13.2 ± 0.3) | +5.9 ± 0.6 (+7.1 ± 0.3) |
| With trades, three removal cards cut (T_full) | Stasis Snare, Web Up, HULK SMASH!, Red Hulk, Futurist Forge, a Plains | Ravening Warg, Patient Instructor, Fellwar Stone, Smaug, Exotic Orchard, Drogskol Reaver | +13.5 ± 0.6 (+13.3 ± 0.2) | +8.1 ± 0.6 (+7.8 ± 0.3) |

The four trades cost about 36 VP. Smaug and Drogskol Reaver are pool rares, so each also needs a rare traded
in during the same round.

The rule, written before the games: gain at the realistic table (Holm over 11 lists), stress mean of at
least 0 with a one-sided lower bound of at least -0.25, then the highest average, where lists within one
point tie and the one that cuts fewer removal cards wins. All 11 lists passed. The rule picks N_all with
trades: it cuts one removal card. T_full is the alternative, up to about 2 points better at the stress table for
three removal cards.

Without trades the rule picks R6, which cuts four removal cards, so the look-ahead bot was asked to check
R6 against A5 (rule added before those games: R6 only if it leads by more than one SE on the average of both
tables). R6 minus A5: reviewer -0.4 ± 0.7 (1,750 games a table, seeds 33131-33135), whole-deck search
+0.8 ± 0.5 (4,800, seeds 64401-64404), pooled by games **+0.4 ± 0.4**, 1.2 SE. R6 passes, but only just: its lead
is all at the realistic table (stress -0.6), and A5 is the choice for keeping more removal. The two runs differ
slightly in bot version. With look-ahead N_all gains +12.2 / +9.1 (reviewer) and +10.9 / +6.5 (search).

**The owner chose A5 on 24 Dec** (`league_data/decks/Brom - Thanos 75-card singleton (Dec 24).txt`). From
there N_all is four swaps: the four trades for Kree Commandos, Vigorbloom Vanguard, Futurist Forge and a
Plains.

The plan changed after earlier results: under the first rule and bot the owned pick was Ravening Warg for
Stasis Snare alone (reviewer +2.8 ± 0.3 / +1.0 ± 0.3). Each final number above comes from seeds fixed first.

### Re-check on SIM 96 (26 Dec, a second attack network)

Paired against the Dec 24 list, three focus settings per table, 8 seeds, 2,000 games per case; ± is one standard error.
The reviewer's fresh seeds (33169-33176) come first, the author's (41221-41228) in brackets. Plan, tables, decks and raw
output: project files, `trades/2026-12-26-sim96/` and `review/pr354/`. The Dec 24 list wins 76.0% / 37.3% here
(realistic / stress; author 76.6% / 37.6%).

**The list stays, and so do the four trades.** Smaug and Drogskol Reaver first (tied), then Exotic Orchard, Fellwar Stone last.

| Change to the Dec 24 list | Realistic | Stress | Average |
|---|---|---|---|
| Back to the Dec 17 list | -3.4 ± 0.4 (-3.8 ± 0.2) | +1.8 ± 0.3 (+1.6 ± 0.3) | -0.8 ± 0.2 (-1.1 ± 0.2) |
| **All four trades** | +4.3 ± 0.3 (+4.3 ± 0.1) | +6.2 ± 0.2 (+5.8 ± 0.2) | +5.2 ± 0.2 (+5.0 ± 0.1) |
| All but Fellwar Stone | +3.0 ± 0.2 (+3.0 ± 0.2) | +5.2 ± 0.2 (+5.2 ± 0.3) | +4.1 ± 0.1 (+4.1 ± 0.2) |
| Smaug alone, for Kree Commandos | +1.0 ± 0.1 (+1.3 ± 0.1) | +2.3 ± 0.2 (+2.0 ± 0.1) | +1.6 ± 0.1 (+1.6 ± 0.1) |
| Smaug alone, for Vigorbloom Vanguard | +1.1 ± 0.1 (+1.2 ± 0.2) | +1.5 ± 0.2 (+1.5 ± 0.2) | +1.3 ± 0.1 (+1.3 ± 0.2) |
| Drogskol Reaver alone, for Kree Commandos | +0.7 ± 0.1 (+0.8 ± 0.2) | +3.0 ± 0.1 (+2.5 ± 0.1) | +1.8 ± 0.1 (+1.6 ± 0.1) |
| Drogskol Reaver alone, for Vigorbloom Vanguard | +0.9 ± 0.1 (+0.9 ± 0.2) | +2.1 ± 0.1 (+1.9 ± 0.2) | +1.5 ± 0.1 (+1.4 ± 0.1) |
| Exotic Orchard alone, for a Plains | +1.2 ± 0.1 (+1.1 ± 0.1) | +1.1 ± 0.1 (+1.2 ± 0.1) | +1.1 ± 0.1 (+1.2 ± 0.1) |
| Fellwar Stone alone, for Futurist Forge | +1.1 ± 0.1 (+1.0 ± 0.2) | +0.5 ± 0.2 (+0.4 ± 0.2) | +0.8 ± 0.2 (+0.7 ± 0.1) |

Each swap undone, author's seeds only (41221-41228):

| Undo | Realistic | Stress | Average |
|---|---|---|---|
| Ravening Warg (Stasis Snare back) | -1.0 ± 0.1 | +0.7 ± 0.2 | -0.2 ± 0.1 |
| Patient Instructor (Beorn's Hospitality) | -0.8 ± 0.1 | +0.3 ± 0.2 | -0.2 ± 0.1 |
| Thor Odinson (Red Hulk) | -0.5 ± 0.1 | +0.5 ± 0.1 | 0.0 ± 0.1 |
| Kree Commandos (Iron Man) | -0.6 ± 0.1 | +0.1 ± 0.1 | -0.3 ± 0.1 |
| Vigorbloom Vanguard (Political Triumph) | -0.1 ± 0.1 | +0.8 ± 0.1 | +0.4 ± 0.1 |

- **Against the Dec 17 list**, over all 16 seeds, the lead at the realistic table is 3.6 ± 0.2, up from 1.7 on SIM 94; the
  list is still 1.7 ± 0.2 behind at the stress table, so it still fails the stress rule.
- **Trades:** Fellwar Stone adds +1.0 ± 0.1 to the other three over 16 seeds; Reaver adds +1.7, Smaug +1.5 and Orchard +0.9 (± 0.2 or
  less, author). Alone, Orchard leads Fellwar Stone by 0.4 ± 0.1.
- **If only one is bought:** Smaug and Reaver, each for Kree Commandos, tie on the average (Reaver +0.1 ± 0.1, 16 seeds). Smaug
  is about 0.3 better at the realistic table, Reaver about 0.6 better at the stress table. SIM 94 had Reaver ahead by half a point.
- **Vigorbloom Vanguard** is again the only swap that looks slightly wrong, and again too little to act on.
- **Spares:** the lead over the Dec 17 list moved by more than the point set beforehand, so the screen of SIM 94 was run again (seeds
  41241-41243, 3,000 games, focus on the owner). Five lists from it went to fresh seeds (41261-41268), next to the two best of
  SIM 94 (41221-41228). None clearly gains at the realistic table (Holm), and none reaches one point on average, so none passes.
  The first row has the reviewer's seeds first; the rest, and the screen, are the author's alone:

| Out | In | Realistic | Stress | Average |
|---|---|---|---|---|
| Kree Commandos, Vigorbloom Vanguard | Infinite Coursework, Political Triumph | -0.2 ± 0.3 (-0.2 ± 0.2) | +2.0 ± 0.1 (+2.1 ± 0.1) | +0.9 ± 0.1 (+1.0 ± 0.1) |
| Kree Commandos, Vigorbloom Vanguard | Unsummon, Political Triumph | -0.1 ± 0.2 | +1.9 ± 0.1 | +0.9 ± 0.1 |
| Kree Commandos, Vigorbloom Vanguard | Serpent Specialist, Political Triumph | +0.2 ± 0.3 | +1.1 ± 0.2 | +0.7 ± 0.1 |
| Kree Commandos, Vigorbloom Vanguard | a Swamp, Political Triumph | -0.2 ± 0.2 | +1.4 ± 0.3 | +0.6 ± 0.1 |
| Kree Commandos | Unsummon | -0.2 ± 0.1 | +1.3 ± 0.2 | +0.5 ± 0.1 |
| Kree Commandos | Serpent Specialist | +0.3 ± 0.1 | +0.6 ± 0.2 | +0.5 ± 0.1 |
| Kree Commandos, Artifist Acumen | Serpent Specialist, Unsummon | +0.1 ± 0.2 | +0.6 ± 0.2 | +0.4 ± 0.1 |

### Re-check on SIM 94 (25 Dec, a network picks the bots' attacks)

Paired against the Dec 24 list, three focus settings per table, 8 seeds, 2,000 games per case; ± is one standard error.
The reviewer's fresh seeds (33161-33168) come first, the author's (41161-41168; swap lists 41201-41208) in brackets. Plan,
tables, decks and raw output: project files, `trades/2026-12-25-sim94/` and `review/pr341/`. The Dec 24 list wins
77.9% / 36.5% here (realistic / stress; author 78.1% / 35.9%).

**The list stays, and so do the four trades.** Buy Drogskol Reaver and Smaug first, then Exotic Orchard, Fellwar Stone last.

| Change to the Dec 24 list | Realistic | Stress | Average |
|---|---|---|---|
| Back to the Dec 17 list | -1.6 ± 0.2 (-1.8 ± 0.1) | +2.1 ± 0.3 (+1.7 ± 0.4) | +0.3 ± 0.1 (0.0 ± 0.2) |
| **All four trades** | +4.0 ± 0.1 (+4.0 ± 0.1) | +5.4 ± 0.2 (+5.2 ± 0.3) | +4.7 ± 0.1 (+4.6 ± 0.2) |
| All but Fellwar Stone | +3.0 ± 0.2 (+3.2 ± 0.2) | +4.9 ± 0.2 (+5.4 ± 0.3) | +3.9 ± 0.1 (+4.3 ± 0.2) |
| Drogskol Reaver alone, for Vigorbloom Vanguard | +1.0 ± 0.2 (+1.1 ± 0.1) | +1.9 ± 0.2 (+2.4 ± 0.1) | +1.5 ± 0.1 (+1.7 ± 0.1) |
| Drogskol Reaver alone, for Kree Commandos | +1.4 ± 0.2 | +2.6 ± 0.2 | +2.0 ± 0.1 |
| Smaug alone, for Kree Commandos | +1.1 ± 0.2 (+0.9 ± 0.1) | +1.9 ± 0.2 (+2.0 ± 0.2) | +1.5 ± 0.1 (+1.4 ± 0.1) |
| Smaug alone, for Vigorbloom Vanguard | +0.8 ± 0.1 | +1.2 ± 0.2 | +1.0 ± 0.1 |
| Exotic Orchard alone, for a Plains | +1.0 ± 0.1 (+1.0 ± 0.1) | +0.9 ± 0.2 (+0.9 ± 0.2) | +0.9 ± 0.1 (+0.9 ± 0.1) |
| Fellwar Stone alone, for Futurist Forge | +0.8 ± 0.2 (+0.7 ± 0.2) | +0.7 ± 0.2 (+0.1 ± 0.2) | +0.7 ± 0.1 (+0.4 ± 0.1) |

- **Against the Dec 17 list** the lead at the realistic table fell from about 4 points (SIM 89) to 1.7 over all 16 seeds, and the
  list is 1.9 behind at the stress table: level on the average of the two. It still fails the stress rule.
- **Trades:** Reaver, Smaug and Orchard each add to the other three (+1.8, +1.2, +0.6 on average, author). Fellwar Stone
  adds about half a point (+0.55 ± 0.12 over 16 seeds; the two sets, +0.8 and +0.3, differ by about 2 SE). It comes last,
  0.4 ± 0.1 behind Orchard, so skipping it to save its 9 to 11 VP costs about half a point.
- **Reaver or Smaug first:** in the slots above they tie (0.1 ± 0.1). In the same slot Reaver leads by 0.5 ± 0.1, for either
  card (reviewer; the Kree Commandos list was added after seeing results, on the same seeds). So if only one is bought,
  take **Reaver, for Kree Commandos**.
- **Spares** (screen, seeds 41181-41183, 3,000 games, focus on the owner): every spare for Kree Commandos and every nonland card
  out for Undercover Skrull, with the same exceptions as on SIM 89. A job limit stopped it before the last stress run, so stress
  numbers there rest on two seeds. Attack-minded creatures did not move up; the best spares are answers to
  attackers (Infinite Coursework, Stasis Snare, Political Triumph).
- **Eight lists from the screen.** None clearly gains at the realistic table, so none passes:

| Out | In | Realistic | Stress | Average |
|---|---|---|---|---|
| Kree Commandos, Vigorbloom Vanguard | Infinite Coursework, Political Triumph | +0.5 ± 0.3 (+0.1 ± 0.2) | +1.6 ± 0.1 (+1.8 ± 0.2) | +1.1 ± 0.2 (+0.9 ± 0.2) |
| Kree Commandos, Vigorbloom Vanguard | a Swamp, Political Triumph | +0.3 ± 0.2 (+0.1 ± 0.3) | +1.6 ± 0.2 (+2.0 ± 0.2) | +0.9 ± 0.2 (+1.1 ± 0.2) |
| Vigorbloom Vanguard | Political Triumph | +0.2 ± 0.1 (-0.1 ± 0.2) | +0.7 ± 0.2 (+0.8 ± 0.3) | +0.4 ± 0.1 (+0.3 ± 0.2) |
| Kree Commandos, Vigorbloom Vanguard, Thor Odinson | Infinite Coursework, Political Triumph, Stasis Snare | (-0.3 ± 0.3) | (+2.6 ± 0.3) | (+1.2 ± 0.2) |
| Kree Commandos, Vigorbloom Vanguard, Ninja of the Hand | Infinite Coursework, Political Triumph, Stasis Snare | (-0.1 ± 0.3) | (+2.0 ± 0.1) | (+1.0 ± 0.1) |
| Kree Commandos | Infinite Coursework | (+0.2 ± 0.2) | (+0.8 ± 0.1) | (+0.5 ± 0.1) |
| Kree Commandos, Vigorbloom Vanguard | Stasis Snare, Political Triumph | (-0.3 ± 0.3) | (+1.3 ± 0.3) | (+0.5 ± 0.2) |
| Kree Commandos | Stasis Snare | (+0.1 ± 0.3) | (+0.7 ± 0.1) | (+0.4 ± 0.2) |

  Swapping Kree Commandos and Vigorbloom Vanguard for Political Triumph and a Swamp or Infinite Coursework costs nothing at the
  realistic table and gains about 1.8 at the stress table. It is an option if the real table turns out tougher. Those are also the
  two slots Smaug and Reaver take, so with the trades it falls away.

Each swap undone, author's seeds only (41161-41168):

| Undo | Realistic | Stress | Average |
|---|---|---|---|
| Ravening Warg (Stasis Snare back) | -0.5 ± 0.1 | +0.5 ± 0.2 | 0.0 ± 0.1 |
| Patient Instructor (Beorn's Hospitality) | -0.3 ± 0.1 | +0.5 ± 0.2 | +0.1 ± 0.1 |
| Thor Odinson (Red Hulk) | -0.4 ± 0.2 | +0.7 ± 0.2 | +0.1 ± 0.2 |
| Kree Commandos (Iron Man) | -0.1 ± 0.1 | +0.2 ± 0.2 | 0.0 ± 0.1 |
| Vigorbloom Vanguard (Political Triumph) | +0.3 ± 0.1 | +0.7 ± 0.1 | +0.5 ± 0.1 |

Vigorbloom Vanguard is the only swap that looks slightly wrong. The fresh seeds of both agree (+0.4 and +0.3, the table
above), but it is too little to act on.

### Re-check under the league's own opening draw (24 Dec, SIM 89)

SIM 89 plays the owner's rule: everyone draws ten once, puts any number on the bottom and goes back up to seven.
Every other test in this file used standard mulligans. Paired against the Dec 24 list, three focus settings per table,
2,000 games per case; ± is one standard error. The reviewer's 8 fresh seeds (33153-33160) come first, the author's 8
(41101-41108; Political Triumph 41141-41148) in brackets. Plan, tables, decks and raw output: project files,
`trades/2026-12-24-sim89/` and `review/pr328/`.

**The list stays as it is, and so does the trade plan.** The Dec 24 list wins 70.2% / 34.4% here
(realistic / stress; author 69.7% / 34.5%).

| Change to the Dec 24 list | Realistic | Stress | Average |
|---|---|---|---|
| Back to the Dec 17 list | -4.6 ± 0.3 (-3.7 ± 0.2) | +1.3 ± 0.3 (+1.3 ± 0.4) | -1.7 ± 0.3 (-1.2 ± 0.1) |
| **All four trades** | +4.8 ± 0.3 (+5.8 ± 0.3) | +7.5 ± 0.2 (+7.8 ± 0.4) | +6.1 ± 0.2 (+6.8 ± 0.2) |
| Smaug alone | +1.4 ± 0.2 (+1.8 ± 0.2) | +2.4 ± 0.2 (+2.4 ± 0.2) | +1.9 ± 0.2 (+2.1 ± 0.1) |
| Drogskol Reaver alone | +1.0 ± 0.2 (+1.0 ± 0.1) | +2.8 ± 0.1 (+2.8 ± 0.2) | +1.9 ± 0.1 (+1.9 ± 0.1) |
| Fellwar Stone alone | +1.8 ± 0.2 (+1.9 ± 0.3) | +1.0 ± 0.3 (+1.1 ± 0.2) | +1.4 ± 0.2 (+1.5 ± 0.2) |
| Exotic Orchard alone | +1.2 ± 0.2 (+1.5 ± 0.1) | +1.2 ± 0.2 (+1.1 ± 0.2) | +1.2 ± 0.2 (+1.3 ± 0.1) |
| Political Triumph for Ninja of the Hand | +0.2 ± 0.1 (0.0 ± 0.1) | +1.1 ± 0.2 (+1.4 ± 0.1) | +0.7 ± 0.1 (+0.7 ± 0.1) |

Each swap undone, author's seeds only:

| Undo | Realistic | Stress | Average |
|---|---|---|---|
| Ravening Warg (Stasis Snare back) | -1.0 ± 0.1 | +0.2 ± 0.2 | -0.4 ± 0.1 |
| Patient Instructor (Beorn's Hospitality) | -0.8 ± 0.2 | +0.4 ± 0.1 | -0.2 ± 0.1 |
| Thor Odinson (Red Hulk) | -0.8 ± 0.1 | -0.1 ± 0.1 | -0.4 ± 0.1 |
| Kree Commandos (Iron Man) | -0.2 ± 0.2 | +0.4 ± 0.2 | +0.1 ± 0.1 |
| Vigorbloom Vanguard (Political Triumph) | -0.3 ± 0.1 | +0.7 ± 0.2 | +0.2 ± 0.2 |

- **Against the Dec 17 list**, over all 16 seeds, the list leads by 4.2 at the realistic table, a little less than on SIM 87
  (4.9), and is behind by 1.3 at the stress table, so it still fails the stress rule. No single swap looks wrong: Kree
  Commandos and Vigorbloom Vanguard are level with what they replaced, Patient Instructor is slightly ahead (1.5 SE),
  and the other two are clearly ahead.
- **Trades:** over 16 seeds all four add about 5.5 / 7.5 points, and each also adds to the other three (+1.1 to +2.5 on
  average, author). The order holds: Smaug and Drogskol Reaver first (tied, 0.1 ± 0.1), then Fellwar Stone and Exotic
  Orchard (tied, 0.2 ± 0.1). If only one, Smaug.
- The two sets differ by 2.3 and 2.6 SE at the realistic table for the Dec 17 list and for all four trades, so eight
  seeds understate the error a little: read these numbers to half a point.
- **Lands and mana rocks** (screen, seeds 41121-41123, 3,000 games, focus on the owner): 33 lands is right. 32 to 34
  tie (32 only with the better fillers), two or more fewer lose 0.4 to 1.5 on average, three more lose 0.9 at the realistic table and gain 1.1 at the stress
  table. Arcane Signet (-2.3), The Mind Stone (-1.2), Dependable Quinjet (-0.8) and Thought Vessel (-0.4) should all
  stay; Futurist Forge is level with a land.
- **Spares and cuts** (same screen): every spare for Kree Commandos, except Kree Sentinel, Pet Avengers and Necrodominance;
  every nonland card out for Undercover Skrull, except Saheeli, Sol Ring and Arcane Signet. Eight lists built from the best of it went to
  fresh seeds (41141-41148). None gains at the realistic table (-0.4 to +0.2), so none passes. The nearest is Political
  Triumph for Ninja of the Hand, below the one point on average asked for on both sets of seeds.

### Re-check on SIM 87 (24 Dec, learned bots at every seat)

Paired against the Dec 24 list: 8 pre-stated seeds (41001-41008), 2,000 games per case, each table averaged over
the table's focus on the owner, on Will and on nobody; ± is one standard error. The reviewer replicated the first
row (seeds 33137-33144); the other rows are the author's alone. Tables and plan: project files,
`trades/2026-12-24-sim87/`.

| Change to the Dec 24 list | Realistic | Stress |
|---|---|---|
| Back to the Dec 17 list, reviewer | -4.8 ± 0.2 | +0.9 ± 0.2 |
| Back to the Dec 17 list, author | -5.0 ± 0.1 | +0.8 ± 0.4 |
| Undo Ravening Warg (Stasis Snare back) | -0.9 ± 0.2 | +0.3 ± 0.1 |
| Undo Patient Instructor (Beorn's Hospitality) | -1.2 ± 0.1 | +0.4 ± 0.1 |
| Undo Thor Odinson (Red Hulk) | -1.1 ± 0.2 | 0.0 ± 0.1 |
| Undo Kree Commandos (Iron Man) | -0.2 ± 0.1 | +0.3 ± 0.2 |
| Undo Vigorbloom Vanguard (Political Triumph) | -0.6 ± 0.2 | +0.4 ± 0.2 |
| Three more Forests (for Island, Mountain, a Plains) | -0.4 ± 0.2 | +0.4 ± 0.2 |
| Card-value draft (`deck_N30.txt`, PR 306) | +1.1 ± 0.4 | -0.2 ± 0.2 |
| The same draft with Saheeli for Infinite Coursework | +0.4 ± 0.3 | -1.2 ± 0.3 |

The five swaps still gain about 5 points at the realistic table. At the stress table they are now slightly behind the
Dec 17 list, so they no longer pass the stress rule above. The older numbers had the focus on the owner only. Like
for like, the gain fell from about 8 to 6 at the realistic table and from 1.4 to 0 at the stress table. The stress loss
comes only when that table focuses on Will (-1.2, reviewer -1.7) or on nobody (-1.1, reviewer -0.9). No swap looks wrong:
undoing any of them loses or ties on the average of the two tables. The draft misses the stress rule (lower
bound -0.5). In a three-seed screen of its cards (41021-41023), cutting Saheeli gave most of its gain
(+1.2 / +0.2), and the owner has chosen to keep her. So the list stays as it is.

### Trade plan on SIM 87, from the Dec 24 list

16 fresh seeds, 2,000 games per case, three focus settings per table: the author's 8 (41041-41048) and the reviewer's
8 (33145-33152), which agree. ± is one standard error. The last column is the author's alone.

| Trade | For | Cost | Alone, realistic / stress | Added to the other three |
|---|---|---|---|---|
| Smaug, Wicked Worm | Kree Commandos | 8 VP and a rare | +1.3 ± 0.1 / +1.7 ± 0.1 | +1.2 ± 0.2 / +1.3 ± 0.3 |
| Drogskol Reaver | Vigorbloom Vanguard | 8 VP and a rare | +0.8 ± 0.1 / +2.7 ± 0.1 | +1.2 ± 0.3 / +3.2 ± 0.3 |
| Exotic Orchard | a Plains | 9 VP, about 11 as the second node | +1.1 ± 0.1 / +1.2 ± 0.1 | +1.0 ± 0.3 / +1.0 ± 0.2 |
| Fellwar Stone | Futurist Forge | 9 VP, about 11 as the second node | +1.4 ± 0.1 / +0.8 ± 0.1 | +1.7 ± 0.2 / +0.8 ± 0.3 |
| **All four** | the four above | about 36 VP | **+4.5 ± 0.2 / +6.1 ± 0.2** | |

With the focus on the owner, as in the older tests, all four together gain +5.8 / +6.3 (author). The older bots gave
about +5 / +6 for the same step, so the trade plan did not lose value.

Every trade earns its place, both alone and on top of the other three. **Buy Smaug and Drogskol Reaver first, then
Exotic Orchard and Fellwar Stone.** This replaces the older order, which put Fellwar Stone first. By the rule set before
the games (gain alone per VP, average of the two tables) Reaver is a little ahead of Smaug, but that is not settled:
+0.25 ± 0.14. Reaver's lead comes from the stress table, whose Will and Drake hold cards they don't own. At the realistic table
it gains least of the four alone, so **if only one trade is possible, take Smaug**. Orchard and Fellwar Stone tie
(+0.02 ± 0.10).

Any three of the four gain +3.0 to +3.6 realistic and +2.9 to +5.2 stress, the least at the stress table without Reaver (author).
Fallbacks, alone (author): Path of Ancestry for a Plains +0.9 ± 0.2 / +0.6 ± 0.1; Long-Bodied Grey Dog (2 VP) for
Kree Commandos +0.6 ± 0.1 / +0.1 ± 0.2, which misses the stress rule.

### Each trade on the older bots

Each trade alone, on a list with Ravening Warg and Patient Instructor (seeds 40121-40128, standard bot,
mean of three realistic cases / stress):

| Card | Where, cost | For | Gain |
|---|---|---|---|
| Fellwar Stone | skill tree, 9 VP | Red Hulk | +2.1 / +2.1 |
| Smaug, Wicked Worm | pool rare, 8 VP | Red Hulk | +2.4 / +1.4 |
| Exotic Orchard | skill tree, 9 VP (about 11 as the second node) | a Plains | +1.6 / +1.8 |
| Drogskol Reaver | pool rare, 8 VP | Red Hulk | +0.9 / +1.7 |
| Path of Ancestry | skill tree | a Plains | +1.2 / +1.3 |
| Long-Bodied Grey Dog | pool common, 2 VP | Red Hulk | +1.8 / +0.6 |

The shop cards screened (30 VP each: Austere Command, Phyrexian Arena, Swords to Plowshares, Cultivate,
Beast Within) added at most 1.4 points at the realistic table and 0.3 at the stress table, so none is
worth its price.

Read these with care:

- **The bot gets too little from removal.** The whole-deck search found that forbidding instant and sorcery spot
  removal costs the standard bot nothing and the look-ahead bot about 3 points. A list that cuts removal
  is therefore flattered by these numbers.
- The lists were chosen after many screens on other seeds; only the runs above are confirmations.
- A full rebuild from owned cards (12 or more swaps) gained 12 to 20 points at the realistic table in a
  two-seed screen, and about nothing at the stress table, so it is not recommended.

## 14 Dec, for the same list, against the older opponent decks (SIM 32)

Each card in place of Ninja of the Hand, 8 seeds (35101-35108), win-rate points averaged over the
targeting cases; the reviewer replicated the first three on fresh seeds (+1.70, +1.56, +1.49).

| Card | Gain |
|---|---|
| Smaug, Wicked Worm | +1.62 |
| Drogskol Reaver | +1.51 |
| Fellwar Stone (skill tree) | +1.49 |
| Austere Command (shop) | +1.19 |
| Phyrexian Arena (shop) | +1.00 |
| Head of the Hunt | +0.92 |
| Confiscate | +0.57 |

Together: Smaug and Fellwar Stone for Ninja of the Hand and Avengers Tower +2.7; with Drogskol
Reaver for Iron Man, Master of Machines as well +4.4 (seeds 35111-35118). Seeds and reviewer runs:
`metrics/seed_ledger.tsv`.

## 1 Dec, 60-card lists, on the corrected simulator

Supersedes everything below (kept for the record). Measured after the two bot audits of
1 Dec (rule errors and misplays fixed, the owner's table now answers wipes and JD uses his
commander), with a blank Plains in the same slot as a baseline. 12,000 paired games each,
about +/- 0.3; one set of games, so the top picks still need a confirmation run. Data:
`research/data/trade_targets_corrected_2026-12-01.txt`. The trade market has been locked
since 26 Nov; re-scan the pool when a round opens.

| Card | Cost | Session 5 (for Thought Vessel) | Session 6 (for HULK SMASH!) |
|---|---|---|---|
| Propaganda | shop, 30 VP | +5.43 (table +3.74) | +6.23 (table +4.72) |
| Smaug, Wicked Worm | 8 VP | +1.28 (table +1.26) | +0.88 (table +1.95) |
| Plunder the Trollshaws | 2 VP | +0.76 (table +0.25) | +1.58 (table +1.80) |
| Mazemind Tome | 8 VP | +0.63 (table +0.87) | +1.68 (table +1.84) |
| Fellwar Stone | skill tree, 5 VP | +0.73 (table +1.44) | +0.94 (table +1.79) |
| Finale of Revelation | 16 VP | +0.56 | +1.34 (table +1.21) |
| Confiscate | 4 VP | +0.64 (table -0.35) | +0.95 |
| River's Rebuke | 8 VP | +0.68 (table -0.62) | +0.89 |
| Self-Reflection | 4 VP | +0.28 | +0.89 |
| Too Evil to Stay Dead | 4 VP | 0.00 | +0.87 |
| Call Damage Control | 2 VP | +0.12 (table -0.94) | +0.71 |
| Sanguine Indulgence | 2 VP | +0.35 (table -0.44) | +0.60 |
| Think Twice | 2 VP | +0.38 | +0.54 (table +1.07) |
| Riddles in the Dark | 8 VP | -0.17 | +0.52 (table +1.23) |
| Head of the Hunt | 8 VP | +0.17 | +0.51 |
| Drogskol Reaver | 8 VP | -0.82 | +0.51 (table +1.66) |
| Inside Information | 16 VP | -0.02 | +0.26 |
| Decoy Ploy | 2 VP | -0.30 | +0.25 |
| Plains (blank) | - | -0.11 | +0.01 |

### Full re-test on the owner's PC (1 Dec, job 15)

Every trade-pool rare and mythic, the screened commons and uncommons, the shop and the skill
tree: 166 cards in both lists, 6,000 paired games (about +/- 0.4), corrected simulator,
`research/data/trade_all_corrected_s5_2026-12-01.txt` / `..._s6_...`. Baseline: a Plains
scored -0.32 in Session 5 and +0.54 in Session 6 (HULK SMASH! is worth about a blank land),
so read Session 6 numbers about half a point lower. Top of the table (S5 / S6, table in
brackets): Propaganda +5.91 / +6.41; Smaug +1.63 (+1.75) / +2.09 (+2.27); River's Rebuke
+1.36 / +1.86; Confiscate +1.24 / +1.96; Mazemind Tome +0.76 (+1.55) / +2.13; Austere
Command (shop) +1.36 / +1.35; Plunder the Trollshaws +1.29 / +1.33; Exotic Orchard (skill
tree, for a Plains) +0.92 / +1.43 (table +2.00); Monologue Tax +0.86 / +1.43; Self-Reflection
+0.76 / +1.42; Finale of Revelation +0.02 / +2.05; Fellwar Stone +1.00 (+1.98) / +1.06. It
agrees with the corrected table above.

Job 15's new names, confirmed on fresh games (16,000 paired games each, about +/- 0.25,
`research/data/trade_confirm_new_2026-12-01.txt`). Blank Plains in the same slot: -0.39
(S5) and -0.10 (S6).

| Card | Cost | Session 5 (for Thought Vessel) | Session 6 (for HULK SMASH!) |
|---|---|---|---|
| Exotic Orchard (for a Plains) | skill tree, 5 VP | +1.15 (table +1.74) | +1.36 (table +2.36) |
| Path of Ancestry (for a Plains) | skill tree | +1.28 (table +1.25) | +1.25 (table +1.73) |
| Austere Command | shop, 30 VP | +1.11 (table +1.04) | +1.18 (table +2.03) |
| Confiscate | 4 VP | - | +1.29 (table +0.92) |
| River's Rebuke | 8 VP | - | +1.03 (table +0.66) |
| Monologue Tax | trade pool | +0.42 (table +0.04) | +0.90 (table +1.32) |
| Helpful Hunter | trade pool | -0.03 (not confirmed) | +0.66 (table +1.02) |

Reading: the two lands are confirmed twice and are the cheapest gains on offer (they
replace a Plains, so no spell is cut). Austere Command is the best shop item actually
available (Propaganda is not), worth about a Smaug for 30 VP, so it is a shop pick only
once the cheap ones are taken. Monologue Tax holds in Session 6 and is marginal in Session
5; Helpful Hunter is not worth a slot in Session 5.

Confirmed on a second set of games (20,000, Session 5, for Thought Vessel): Fellwar Stone
+1.14 ± 0.18 (table +1.73), Confiscate +0.66 (table -0.55), River's Rebuke +0.56 (table
-0.38). So for Session 5: Smaug and Fellwar Stone are the two picks that help against the
owner's table; Confiscate and River's Rebuke help only against the wider field.

Reading: good in both lists - Smaug, Plunder the Trollshaws, Mazemind Tome, Fellwar Stone;
Session 6 also Finale of Revelation. Against the owner's table the best are Smaug, the
Tome, Fellwar Stone and Plunder. Decoy Ploy, Inside Information and (for Session 5)
Drogskol Reaver are no better than a blank. The 30 Nov figures were higher because the
card cut then (Panther Pounce) was the list's weakest, the table did not defend itself,
and several cards were scored or played wrongly (Drogskol Reaver's lifelink draws, Decoy
Ploy against a weak slot).

### Bought together (job 18, 1 Dec, v8 simulator, 10,000 paired games, about +/- 0.4)

The gains add up. Each line includes the ones above it (`research/data/packages_s*_2026-12-01.txt`).

| Package | Session 5 | Session 6 |
|---|---|---|
| Exotic Orchard + Path of Ancestry for two Plains (skill tree) | +2.55 (table +3.21) | +2.22 (table +3.42) |
| + Smaug for Thought Vessel (S5) / Mazemind Tome for HULK SMASH! (S6), 8 VP | +3.50 (table +4.22) | +4.12 (table +5.21) |
| + Plunder the Trollshaws for Web Up (S5) / for Thought Vessel (S6), 2 VP | +4.05 (table +4.97) | +4.34 (table +4.90) |

Buying order: the two lands first (the biggest gain for the VP), then Smaug (S5) or the
Tome (S6), then Plunder. About +4 points of win rate in all, about +5 against the table.

### Not obtainable now: best unowned cards (Session 6, job 16)

Every unowned league card in place of HULK SMASH! (6,000 games, about +/- 0.4, one set of
games; `research/data/unowned_scan_s6_corrected_2026-12-01.txt`). None of these is in the
trade pool, a shop or a skill tree today (checked 1 Dec), so they matter only if they show
up in packs or a later pool. Worth watching for: The Sentry, Golden Guardian +5.23 (table
+4.37), Return to the Light Realms +5.08, The Theorist, Jace Beleren +4.75 (table +4.00),
Super-Adaptoid +4.29, Overwrite the Multiverse +4.22, Rise of the Dark Realms +3.85,
Garruk, Veiled Butcher +3.08, Cosmic Cube +2.97, Sire of Seven Deaths +2.91, Kwia
Vigorbloom +2.67 (table +3.58), The Arkenstone +2.62 (table +3.45).

---

# Earlier measurements (30 Nov, superseded)

## Scan of 30 Nov

The trade market's four rounds were locked and finalised on 26 Nov, so nothing here can be
picked until a new round opens; the pool may have changed by then (re-scan first). Every
number is win-rate points for the list (30% the owner's table, 70% the peer field), on the
audited engine and the bots of 30 Nov. Data: `research/data/trade_pool_scan_2026-11-30.txt`.

## What a VP budget buys (20,000 fresh games, both swaps lists tested exactly as written)

| Budget | Picks | Session 5 | Session 6 |
|---|---|---|---|
| 8 VP | Sanguine Indulgence, Plunder the Trollshaws, Decoy Ploy, Call Damage Control | +4.45 ± 0.31 | +5.71 ± 0.29 |
| 16 VP | those four + River's Rebuke | +6.01 ± 0.32 | +6.78 ± 0.31 |
| 24 VP | those five + Mazemind Tome | +6.04 ± 0.33 | +7.87 ± 0.31 |

Cuts tested. Session 5: Panther Pounce, Thought Vessel, Stasis Snare, one Web Up (then
Vampire Nighthawk, Avengers: Under Siege). Session 6: Iron Man, Master of Machines, HULK
SMASH!, Vampire Nighthawk, Thought Vessel (then Attercop, Beorn's Hospitality).

### Re-tested on the lists and bots as of 30 Nov, afternoon (20,000 fresh games)

After Goblins and Rage into the Valley went into the lists and the fourth bot default:

| Budget | Picks | Session 5 | Session 6 |
|---|---|---|---|
| 8 VP | the four commons | +3.16 ± 0.31 (table +0.91, field +4.12) | +4.34 ± 0.30 (table +0.99, field +5.78) |
| 16 VP | + River's Rebuke | +4.69 ± 0.32 (table +1.16, field +6.20) | +5.79 ± 0.31 (table +1.50, field +7.62) |

Cuts: Session 5 Thought Vessel, Stasis Snare, one Web Up, Vampire Nighthawk (then Avengers:
Under Siege); Session 6 HULK SMASH!, Vampire Nighthawk, Thought Vessel, Attercop (then
Beorn's Hospitality). Most of the gain is against the wider field; against the owner's
table of Drake, Will and JD it is about one point.

### Packages aimed at the owner's table (20,000 fresh games, one run)

| Budget | Picks | Session 5 | Session 6 |
|---|---|---|---|
| 10 VP | Plunder the Trollshaws, Mazemind Tome | +2.65 ± 0.28 (table +1.78, field +3.03) | +2.92 ± 0.26 (table +3.12, field +2.84) |
| 26 VP | + Drogskol Reaver, Smaug | +1.74 ± 0.31 (table +3.62, field +0.94) | +2.96 ± 0.30 (table +4.28, field +2.40) |

Mixed (same games set-up): the four commons + Mazemind Tome (16 VP) Session 5 +3.57 ±
0.32 (table +1.49, field +4.47), Session 6 +5.36 ± 0.31 (table +2.19, field +6.71); with
River's Rebuke too (24 VP) +4.59 (table +1.46, field +5.93) and +6.68 (table +2.28, field
+8.56). For 16 VP the commons with River's Rebuke are better for Session 5 (+4.69) and
the commons with the Tome about as good for Session 6 (+5.36 against +5.79).

Against Drake, Will and JD the 26 VP package is the best measured (+3.6 and +4.3), but it
gives up most of the gain against the wider field. Which package to buy depends on who is
actually at the table; the stand-ins for the three are from earlier sessions.

## Each card alone in the weakest slot (two sets of games each)

| Card | VP | Session 5 | Session 6 |
|---|---|---|---|
| Sanguine Indulgence | 2 | +1.62 / +2.12 | +1.54 / +1.17 |
| Plunder the Trollshaws | 2 | +0.94 / +1.23 | +1.84 / +1.57 |
| Decoy Ploy | 2 | +0.96 / +1.64 | +1.26 / +1.21 |
| Call Damage Control | 2 | +1.35 / +1.26 | +1.28 |
| River's Rebuke | 8 | +1.75 / +2.06 | +1.79 / +1.59 |
| Mazemind Tome | 8 | +0.89 / +1.39 | +2.17 |
| Smaug, Wicked Worm | 8 | +1.63 / +1.63 | +1.42 |
| Drogskol Reaver | 8 | +0.65 / +0.93 | +1.87 |
| Finale of Revelation | 16 | +1.19 / +1.44 | +2.35 |
| Head of the Hunt | 8 | +1.02 / +1.19 | +0.77 |
| Lyra Dawnbringer | 16 | +0.25 | +1.04 |

Not worth their cost here: Swords to Plowshares (shop, 30 VP) -0.46, Swiftfoot Boots
-0.89, Cultivate -0.19, Mind Stone (skill tree, 5 VP) +0.47, My Precious -1.03, Mystical
Teachings, Nullpriest of Oblivion, Desecration Demon, Myojin of Night's Reach about zero.

## Shop (30 VP an item, one per session) and skill tree (5 VP)

Session 5 list, 12,000 games, one set of games each (not yet confirmed):
Propaganda (shop) +6.87 ± 0.29, +5.40 ± 0.28 on the final bots - by far the largest
number measured for any card. Checked against how willingly the bots pay the attack tax
(`MSH_TAX_PRICE`): +5.51 when they price the tax at a third of the default, +3.43 ± 0.27
when they ignore its cost altogether. So it is worth at least 3.4 points and probably
about 5: real, not an artefact. Austere Command (shop) +1.46. Skill tree: Fellwar Stone
+1.20, Exotic Orchard (for a Plains) +0.88, Path of Ancestry +0.70. Monologue Tax +0.82.
About zero: Blasphemous Act, Worn Powerstone, Bojuka Bog, Chromatic Lantern, Command
Beacon. Negative: Counterspell -0.64, Pongify -0.71, Phyrexian Arena -0.97, Beast Within
-1.00, Chaos Warp -1.28, Feed the Swarm -2.10, Crux of Fate -0.35, Rogue's Passage -0.42.

## Every rare and mythic in the trade pool (30 Nov)

All 14 mythics and 95 rares, in both lists: `research/data/trade_rares_mythics_2026-11-30.txt`
(Lord of Atlantis and Glamdring are not in the card list and were not tested). Session 5
numbers are against Thought Vessel (a card the deck uses), Session 6 against HULK SMASH!,
so Session 5 runs about a point lower.
- Good in both: Smaug, Wicked Worm (S5 +1.02, S6 +1.79), River's Rebuke (+0.94, +1.95),
  Mazemind Tome (+0.74, +1.97).
- Good in Session 6 only: Finale of Revelation (+0.12, +1.62), Drogskol Reaver (-0.52,
  +1.43; +1.0 and +2.3 against the owner's table), Riddles in the Dark (+0.06, +1.24).
- Lands for a Plains: Temple of Malady (+0.88, +0.63), Temple of Malice (+0.62, +0.72),
  Temple of Deceit, Temple of Silence, Temple of Mystery about +0.5.
- Mythics: Finale of Revelation earns 16 VP in Session 6 only. Inside Information measured
  about zero (-0.12, -0.63, +0.41) while the bot cast it with X of 1 or 2; with X sized by
  the life the deck can pay (bot fix of 30 Nov, 20,000 games): Session 5 +0.16 ± 0.22
  (table -1.15, field +0.73), Session 6 +1.46 ± 0.21 (table +0.54, field +1.85). Same
  runs: Finale of Revelation +0.03 / +1.78, Smaug +0.86 / +1.89. So in Session 6 it is in
  the same class as Finale; in Session 5 neither mythic is worth the slot.
- Most rares and mythics make the deck worse (Uncover the Moon-Letters -4.4, Scientist
  Supreme of A.I.M. -3.9, Tom, Bert, and William -3.8).
