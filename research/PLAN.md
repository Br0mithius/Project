> Superseded by `ROADMAP.md` (1 Dec); current state in `STATE.md`. Kept as the history of the plan.

# Plan (2026-11-28): everything on win rate

Rule for every step: a change is kept only if paired games (same opponents, seats and
shuffles on both sides) show it wins more, on games it was not selected on. Opponents: the
real table 30%, peer field 70%. Starting life 40.

Order matters: each step changes the numbers the next one uses.

1. Rules first. Card audit against printed text and Scryfall rulings: 424 in-play cards
   done (76 findings), fixes in progress; the other 842 cards after. Gate: test suite and
   the probe snapshot.
2. Bot play, by brute force. Self-review at 40 life with the fixed rules: every option at
   sampled decisions, bot plays on, libraries reshuffled before the decision, every option
   recorded (no selection). Rank kinds of choice by average gain over the bot's own; read
   logs of the largest to find why; one rule change at a time, kept only if `policy_ab`
   gains across our deck and at least three opponents' decks. Time-boxed: what is proven
   goes in, the rest waits.
3. Card power = effect on win rate. Re-measure: (a) every card in our pool precisely
   (12,000+ games, in the tested list's weakest slots); (b) the whole database coarsely
   (800 games). The builder ranks by these; hand-written scores stay only as a first guess
   for unmeasured cards.
4. Synergy and packages. For pairs: win rate with both, minus the two singles (the
   interaction). Candidates from mechanics (payoff + enabler) and from the top cards of the
   pool. Positive pairs are grown into packages of three or more and confirmed on fresh
   games. The builder takes a package as a unit only when its interaction is measured.
5. Deck types. With the new values: which plan wins for each commander at 40 life
   (lock-out control, tokens, ramp, equipment, aggro), the job quotas of each, re-tuned by
   win rate (`archetype_lab`, `quota_lab`), then the peer field rebuilt from them.
6. Lists. Swap pass on the Session 5 and Session 6 lists from the new values; Brom's list
   and Alien Invasion re-tested; gates (`builder_gate`, `builder_bench`) rerun.

Then round again from 2: better bots change values, values change decks.

## 2026-11-29: decision reviews dropped (owner's call)

No more per-decision reviews: not the Play-tab review button, not collecting other players'
games, not further bot self-review runs. Everything is judged by paired win-rate tests.
Bot rules: propose a rule, then `policy_ab` twice (one seat adopting it; every seat using
it and one seat dropping it), keep it only if both hold. Cards and lists: `slot_test`,
`measure_pool`, confirmation on fresh games. The review code stays in the repo, unused.

## 2026-11-30: where things stand

Done since the 28th: second audit round (169 findings, about 146 fixed); peer field
re-tuned twice; card values at version 6 (version 7 queued on the owner's PC); four bot
defaults adopted by paired win rate, one seat and every seat (a power-up commander waits
for its mana; own wipe losses 4x; strict two-land keeps; power-up decks draw first), about
5 points of piloting for the Thanos lists; 40-odd other candidates measured and dropped;
Play tab: 52 decisions returned to the player, human fuzz (about 150,000 games, one crash
fixed); a job runner for the owner's PC (`scripts/pc.sh --watch`, `research/pc_jobs/`).
Lists: Session 5 Thor -> Stony-Voiced Goblins; Session 6 Thor -> Goblins and Iron Man ->
Rage into the Valley. The owner's pool is close to exhausted.

Open, in order of expected gain:
1. Trade pool (`research/TRADE_TARGETS.md`): four 2-VP commons are worth 4.5 to 5.7 points,
   River's Rebuke 1 to 1.5 more. Market locked since 26 Nov: re-scan when a round opens.
2. The real table: the owner's win/loss by pod and current lists for Drake, Will and JD
   (Javi now plays Super-Skrull). Every "table" number rests on stand-ins from earlier
   sessions.
3. After version 7 values: re-run the slot tests of both lists and the trade packages.
4. Bot rules: general thresholds are flat; look for deck-aware rules (what the commander
   is, what the deck holds), each judged both ways.
5. Play tab: about fifteen single-card choices still made for the player; "sacrifice or
   pay" when the mana is affordable.
6. Audit leftovers that need subsystems (about ten cards).

## 2026-12-01: where things stand (supersedes the 30 Nov list)

Done since 30 Nov: rare/mythic test of the whole trade pool; fourth bot batch (three more
power-up defaults); engine bug fixed (bounced commander stayed a commander); Inside
Information's X sized by life; valuation scan (eleven ratings that ignored X or the board)
and a log audit (lifelink counted per thing damaged, two-pile digs, legend rule for token
copies, teamwork, protection against wipes, Nick Fury's power-up, The Mind Stone's blink),
both judged by win rate; Beorn's Hospitality's rating toned down to 0.15 after costing the
Session 5 list 0.8. Trade targets re-measured on the corrected simulator with a blank-card
baseline (`research/TRADE_TARGETS.md`): Smaug, Mazemind Tome, Plunder the Trollshaws
confirmed twice; the 30 Nov "four commons worth 3-4 points" withdrawn. The four list swaps
hold on the corrected simulator.

Open, in order:
1. The owner's pool in both lists on the corrected simulator (running here), then paired
   confirmation of any swap it suggests.
2. Confirm the single-run trade picks (Fellwar Stone, Confiscate, River's Rebuke, Finale).
3. Card values for the app (SIM_VERSION 7 is stale): a PC job, when the PC is free.
4. Bot leftovers from the audits (Finale's X, flat digs, sacrificed-power amounts, kicker
   planning); each judged by win rate if changed.
5. From the owner: current Drake/Will/JD lists, real record by pod, the four swaps made in
   Mana Mixer, and word when a trade round opens.
