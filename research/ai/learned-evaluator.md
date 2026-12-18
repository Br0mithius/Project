# Learned evaluator: a permanent value fitted from what permanents are really worth

Status (18 Dec 2026, pilot thread): **null so far**. The causal data is in and two learned weights were tried as switches. Both lost clearly and were removed. Nothing in this PR changes play: baseline checksums are identical to main.

## Why

Following the opt-in deep hint wins more games: +18.0 ± 2.5 pts on SIM 39 (PR 193) and +9.5 ± 3.1 on SIM 41 (PR 196). The hint is far too slow for every game, about 20 s each. Checked choice by choice, its gain is spread thinly over many kinds of choice (PR 197), so no hand rule captures it.

What every one of those choices leans on is `ai::perm_value`, the bot's hand-set worth of a permanent. It drives removal, blink and wipe targets, odd/even, threat weights and attacks. Brom also thinks the sim overrates big plain bodies. A better `perm_value` improves every decision at once and costs no speed. Distilling the hint's lookahead into it is the cheap route.

## Gate 1: outcome regression is not enough (done)

`examples/value_fit` and `research/tools/value_fit.py` fit a conditional logit of the eventual winner on each player's summed permanent parts (`ai::perm_features_peek`). The data was 40,000 bot games on SIM 41 (seeds 4101–4104, s6 setup), 599k positions in rounds 3–30.

| model | held-out log-loss | winner named |
|---|---|---|
| today's terms (life, hand, power, lands, Σ perm_value) | 1.135 | 40.3% |
| board split into parts | 1.105 | 44.7% |

It predicts better, but the weights are confounded. For example, a commander on the battlefield early "costs" 8 perm_value points, and tokens are negative. These describe which decks and positions win, not what a permanent is worth to keep or to kill. Using them for decisions would be wrong, so this fit is a baseline only.

## The causal measurement

`examples/perm_worth` answers the question perm_value is really asked: how much more often does the controller win with this permanent than without it?

1. Record bot-against-bot games, Thanos 75 against Will, Drake and JD, with the seat rotating.
2. At sampled main-phase questions of the recorded seat, `human::inspect_at` reads every nonland permanent and its parts.
3. For a few random permanents, play the position out `REPS` times as it is, and again on the same luck with that permanent exiled by a sandbox edit. The fork is fair: libraries and the other seats' hands are reshuffled. This is the deep hint's machinery.
4. Each row holds base and gone wins for the controller (and the seat), plus the parts.

Exiling triggers leave-the-battlefield effects, as real removal does, which is the counterfactual removal decisions need.

## Result: fit (gate 2)

The data: 600 games (seeds 103438–104037), 1,200 positions and 6,015 permanents, REPS=24. The fit is `research/tools/perm_worth_fit.py`, with one game in five held out.

The mean worth of a permanent is +4.1 win-chance points to its controller. Today's value explains little of each single measurement (held-out R² 0.024): the labels are noisy, with 24 paired play-outs each.

The parts model is better, but not clearly:

| band | parts − pv held-out MSE (clustered SE) |
|---|---|
| rounds < 7 | −0.00032 ± 0.00019 |
| rounds ≥ 7 | −0.00010 ± 0.00029 |
| all | −0.00021 ± 0.00016 (1.3 SE) |

The fitted parts below are in perm_value units, with a game bootstrap SE (300 resamples, all rounds):

| part | learned | perm_value today |
|---|---|---|
| creature (base) | +1.8 ± 1.0 | 0 |
| power | +0.5 ± 0.7 | 1.0 |
| toughness | +0.4 ± 0.6 | 0.6 |
| keyword value (`kw_value`) | ×4.8 ± 1.1 | ×1 |
| evasive power | −0.2 ± 0.7 | (in kw) |
| engine | ×1.0 ± 0.3 | ×1 |
| planeswalker loyalty + 1 | +0.9 ± 0.7 | 0.6 |
| mana rock | +8.0 ± 2.0 | 1.5 |
| commander | −7.2 ± 2.1 | +2.5 |
| token | −5.7 ± 1.9 | (fixed values) |
| noncreature | +4.2 ± 1.2 | 0 |

How to read the table:
- The commander's negative worth is an artifact of the sandbox exile, not evidence that commanders are overvalued. The commander goes to the command zone and is cast again, so a commander with an arrival effect (Thanos) comes back with a fresh trigger. Tokens' negative worth may have a similar cause, with death and leaves-the-battlefield payoffs firing on the exile.
- Tokens and noncreatures shift the baseline between kinds of permanent.
- Power and toughness are consistent with today's weights. The data neither supports nor rules out "big plain bodies are overrated".

## Result: the two clear differences as switches (gate 3, failed)

Two weights differed by about 3 SE, so each was tried as an exp bit, shrunk toward today's value: keywords ×3 (LV_KW, tried as bit 76) and a mana rock at 5 (LV_ROCK, bit 77).

- **Every seat on, Thanos 75 hero** vs Will/Drake/JD, 40,000 games each, seed 9430: 17.91% → 17.36 (LV_KW) and 17.21 (LV_ROCK). Each difference is −0.55 / −0.70 ± about 0.27.
- **One seat, policy_ab**, Thanos 75, 8,000 games, seed 104100: LV_KW −5.58 ± 0.31, LV_ROCK −2.69 ± 0.24.

Caveat: perm_value is shared by every seat (it is cached per permanent, not per viewer). A one-seat flag therefore also changes how the opponents value that seat's permanents, so the one-seat number is not a clean "pilot" measure. Both readings are still negative, and the switches are removed.

Why a measured worth needn't make a better weight: perm_value is a decision heuristic. Its weights interact with every rule tuned around it (threat weights, attack holds, removal thresholds), and the measured worth includes the opponents' bots reacting to the permanent. Raising one part re-ranks many decisions at once.

## What's left

- `perm_worth` and its data stay as a measurement tool, for example to rate single cards by their measured worth, or to check a value change against data.
- A further try would need viewer-specific values (perm_value per deciding seat) and far more data, or a value learned jointly with the rules that read it. Neither is cheap. The pilot goes back on standby unless real-game observations or another thread find a bot error.

## Risks

- TARGET_FIT, a conditional logit on target features (17–18 Dec), was null. That fitted choices to noisy one-step outcomes. Here the label is a paired counterfactual on fixed luck, and the model is the value every choice reads. It is still possible the hand value is already near what the data supports.
- The worth depends on the table (the bots, Thanos vs Will/Drake/JD). Held-out checks on other decks come before adoption.
