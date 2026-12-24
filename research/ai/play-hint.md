# "What should I play?" (24 Dec 2026)

A hint for a person's main phase in the Play tab (button, or H). No game changes unless it is
asked for, so no SIM bump. Code: `src/playtest/play_hint.rs`, shown by `src/gui/play/hint.rs`.

## How it works

1. The plays are the person's own menu: every action that can be paid for, plus "nothing more
   this phase".
2. Each is done on a copy of the game (`playtest::copy`), and the bots play on to the start of
   the person's next turn. The win predictor scores how it stands there (`search::chance`).
3. Every play meets the same deals, up to 64, for at most 4 seconds. After four deals a play
   clearly behind (two standard errors) is dropped.
4. The answer is the play with the best mean. Every other play within two standard errors of the
   best is named as "too close to call"; among those within one, the bot's own play leads. The
   reason compares with the best play that is clearly behind: more wins, fewer knock-outs, power,
   life, cards, lands.

## How much it helps

`examples/play_hint_ab.rs`: the same games twice, once with the ordinary bot in the seat and once
with a seat that follows the hint in every main phase (32 deals, no time limit; the bot does the
rest). Four-player games against Will, Drake, JD, Javi and Thomas in turn. The rule set before the
run: ship if the 95% interval of the gain with the Thanos list is above 0 and the mean of the other
decks isn't below 0. Fresh seeds 301000-301999 (author's; ± is one standard error):

| Deck in the seat | Games | Bot | With the hint | Gain |
|---|---|---|---|---|
| Thanos, five swaps (24 Dec) | 400 | 74.0% | 85.3% | +11.3 ± 2.3 |
| Drake | 150 | 30.0% | 56.7% | +26.7 ± 4.8 |
| Will | 150 | 16.7% | 31.3% | +14.7 ± 4.4 |
| Andrew | 150 | 24.0% | 46.0% | +22.0 ± 4.7 |
| Spencer | 150 | 10.0% | 23.3% | +13.3 ± 3.7 |

95% interval for Thanos: +6.6 to +15.9. Mean of the other four: +19.2 ± 2.2. The opponents don't
aim at the Thanos seat here, so 74% is no estimate of real games; the gain is the result.
Exploration before that (seeds 300000-300499): two rounds gained no more than one at twice the
time, and against the tougher (look-ahead) opponents the gain was +6.7 ± 4.0 over 60 games.

## Time

Web build, headless Chromium, one game (seed 302001), the Thanos list, round 6 with 5 plays: the workers
answered 0.4 s after the tap at desktop size on 4 cores, and 1.5 s at phone size with the whole
browser held to one core. The work runs on the web workers, so the page stays free. The 4 seconds
include replaying the game up to the question. No real phone was tested.

## What it knows

Before every try the opponents' hands are dealt again and every library is shuffled
(`Game::hide_from`). `a_play_hint_sees_no_hidden_card` swaps the real hidden cards and checks
that every try comes out the same. It does know each deck's list, and the app says so. Cards
exiled face down are not dealt again.

## Limits

- The bots play everyone after the hinted play, the person too. Against people expect less.
- The bot picks the targets, modes and X of the play it tries; the hint names only the play.
- Mana tapped by hand isn't on the copies, so there is no hint while some is floating.
- A play that only pays off after the person's next turn is judged by the win predictor alone.

