# Mulligan audit (pre-registered 13 Dec 2026, 06:10 UTC, before any result)

Why: the 13 Dec decision-quality audit (FINDINGS) never sampled mulligans, and every
single-decision type it did sample costs at most 0.4 points per 100 games.

Tool: `bot_regret` with `KINDS=mulligan` (new): only keep/mulligan questions of the
reviewed seat. Each question is played out both ways (the bot's answer and the other one)
with fresh luck that is the same for both: the review's fork reshuffles every library right
after the mulligan answer (`fork_check` in `human_mulligan`), so a mulligan draws a new
hand each play-out.

Run: main at SIM 29 + this tool change, data dir data/* + research/s5_setup/*, `GAP=0`
(no selection: every sampled question is kept, so class averages are unbiased),
`SCREEN=60` play-outs per question, 200 games per deck, the 9 league decks (Thanos 75 =
the Dec 17 list), the same opponents as the 13 Dec audit, seeds 99601-99609 (one per deck).

Analysis (fixed now):
- Classes: deck x hand number (1st, 2nd, 3rd) x lands in hand (0-1, 2, 3, 4, 5, 6-7) x the
  bot's answer.
- Per class: mean of (other answer's win% minus bot's win%) over questions, paired SE over
  questions. Classes with fewer than 10 questions are reported, not tested.
- A class is a lead only if the other answer is ahead with z >= 3.0 (about Bonferroni over
  ~60 tested classes at 5%). Pooled over decks (hand number x lands x answer) the same bar.
- Cost of mulligan mistakes per 100 games = sum over questions of max(0, gap) / games, to
  compare with the other types (targeting 0.4, attacks 0.3, ...). This sum is biased up by
  noise; also reported: the same with gaps under 2 SE set to 0.
- A lead becomes a bit-gated rule only after this; the rule then needs the usual standard
  (policy_ab one seat on 8 fresh ledger seeds, panel T75/Drake/Will/JD/Andrew/Spencer,
  every-seat check, Thanos 75 gate, independent review).

## Result (13 Dec, after the run)

See FINDINGS "13 Dec: burn reach, mulligans and commander timing". 2,476 questions; no
pooled class has the other answer ahead; one of 76 tested deck classes passed z >= 3 (JD,
5-land first hand; about 0.1 chance hits expected at that bar, so a 10% family-wise level,
not 5%: 5% needs z >= 3.2, which JD also passes). Bottom choices after a mulligan are not
covered. The fresh-seed re-test (99610, pre-registered 06:40 UTC: replicates if
mean > 0 with z >= 2) gave +0.3 ± 0.7, so it did not replicate. No rule. Data:
/mnt/project-files/pilot_ab/mulligan/.
