# Forge's AI compared with our bots, and a pilot plan (5 Dec 2026)

Handoff item 6, AI half. Scope: how Forge's computer player decides, how our bots
(`src/playtest/ai.rs`, main at e1ce5a3) decide, where each is stronger, and what to build so
one pilot keeps getting stronger while bulk runs still reach 2,000 games a minute. No engine
or bot code changes come with this report.

**Licence note.** Forge is GPL-3. Everything below about Forge is a description of ideas in
our own words, taken from its public wiki, its forum threads and a reading of its source.
No Forge code, table or constant set is copied here, and none may be copied into this
repository. Where a proposal is inspired by a Forge idea, it must be implemented from the
description and the Comprehensive Rules, not from Forge's source.

**How sure each part is.** Our side was read directly in the code. The Forge side was read
through page summaries of its source files, several of which were cut off before the end of
the file (attack controller, main controller, the two utility files), so details there are
"as far as read". Gains quoted for proposals are my estimates until measured; every number
labelled "measured" comes from `research/FINDINGS.md` or the comments in `ai::exp`.

## 1. Summary

1. Forge's default AI is a large set of hand-written rules with random rolls and per-profile
   switches. Our bots are also rule-based, but they score options on one value scale, have a
   fitted win predictor for threat assessment, and every rule was adopted or dropped on
   paired games. On most decisions ours is already the more principled of the two. Forge's
   own wiki says its AI is good with aggro and midrange, mediocre with control and weak with
   combo.
2. Forge is ahead in four places that matter to us: it reasons about the damage race when
   deciding how hard to attack (we use a fixed round window), it fires removal to open an
   attack, its mulligan looks at the deck (ours looks only at the hand), and it has a
   search layer that plays candidate lines forward on a copy of the game before choosing.
3. Forge's search costs far more time than we can spend in bulk runs. Its newest profile
   budgets about 450 ms per decision; at 2,000 games a minute we have roughly 0.1 to 0.25
   seconds of processor time for a whole four-player game (section 5).
4. Recommendation: one pilot in two parts. A fast policy plays every game, as today. A slow
   "teacher" (play-outs from sampled decisions, which `bot_regret` already does) runs
   offline, finds where the fast policy loses, and its findings are turned into rules or
   small fitted models in the fast policy. Each change is adopted only through `policy_ab`.
   Search is spent where time is free, and its results are kept where time is scarce.
5. Eight proposals are ranked in section 6, each with a flag name and a test recipe.

## 2. How Forge's AI decides

### 2.1 Structure

- Rule-based, not trained. One controller picks what to play; separate controllers handle
  attacks and blocks; each kind of effect (destroy, counter, pump, draw, and so on) has its
  own small decision class that answers "should I play this now, and at what?".
- Card scripts carry hints for the AI (preferred sacrifice, "play before combat", "don't
  play this card at all"). Cards the AI plays badly are flagged so AI decks avoid them.
- AI profiles are property files: chances and thresholds for trading, countering, holding
  tricks, mulligans and more. Many decisions roll a die against a profile chance, partly to
  be less predictable against a human.
- A memory per turn records things like "these mana sources are reserved for a trick during
  blocks" or "this creature was sent as bait".

### 2.2 Attacks

- Builds the list of its attackers and the defender's possible blockers, including
  creatures the defender could still animate.
- In multiplayer, each opponent gets a threat score from a board evaluation, raised for
  low life (deficit squared) and for monarch or initiative, lowered for players who cannot
  lose. Opponents far below the top score are dropped and the target is picked at random
  among the rest. A player it can kill this turn comes first, then planeswalkers and
  battles, then the preferred player.
- Lethal check: each blocker stops one attacker, trample overflow and affordable attack
  taxes are counted, burn in hand is added, poison is checked separately.
- Keeps home the creatures it needs to survive the counterattack: it predicts the
  opponent's next attack and reserves blockers until the predicted life loss is acceptable.
- Race arithmetic sets an aggression level from 0 (stay home) to 5 (everything attacks):
  it compares how many turns each side needs to kill the other, runs a crude attrition
  loop (my attackers against your blockers, turn after turn), and counts who has more
  creatures. Higher levels accept trades; lower ones send only evasive or safe attackers.
- Each attacker is then judged alone: can one blocker kill it, can all of them, does it
  kill what blocks it, is it worth less than what it trades with, does it have an attack
  trigger that makes a doomed attack worthwhile.
- Creatures with a valuable tap ability stay home.

### 2.3 Blocks

Ordered passes over attackers sorted by threat:

1. Safe blocks that kill, then safe blocks that just stop damage, then blocks by creatures
   that want to die anyway.
2. Trades, when the attacker is worth more than the blocker by a margin that grows with
   the AI's life (so a healthy AI trades less), or on a random roll whose chance rises as
   life falls.
3. Gang blocks: several first strikers, then double and triple blocks that kill.
4. If life is "in danger" (predicted life after combat under a profile threshold), it
   throws the plan away and rebuilds it trade-first with chump blocks; in "serious danger"
   it rebuilds again chump-first. Chump blocks stop as soon as life is safe.
5. Extra blockers are added against tramplers and to turn a block into a kill.
6. Separate, profile-driven logic chump-blocks for planeswalkers.

When predicting another player's blocks it avoids using their hidden cards.

### 2.4 What to cast and when

- Candidates are sorted by a priority evaluator; the first one whose effect class says
  "yes" is played. There is no budgeted plan for the turn.
- Timing rules decide main phase one or two: haste, attack triggers, equipment with a
  ready attacker and similar cases go before combat; the rest waits.
- Mana can be reserved for a later step (a trick during blocks, a second spell).
- Removal has a "use it now?" test. It fires at once to remove a blocker so that a bigger
  attack is possible, to save an attacker, or in response to a pump. Otherwise a tempo
  and threat score (how good the target is against what the removal costs, more if the
  target can attack next turn) is compared with thresholds, with a random roll in the
  middle band.
- Targets: the best creature by the creature evaluator, or the most expensive permanent.
  It skips targets that will die anyway, are indestructible, or can be sacrificed in
  response.
- Counterspells: by mana value with profile chances for cheap spells, plus categories that
  are always countered (removal, damage, other counters, pump, Auras). It does not weigh
  how much the spell matters in the current position.
- Combat tricks: a chance score from what the pump achieves (saves a creature, kills one,
  adds lethal damage); by default they are held until blockers are declared.
- Mulligan: a hand score from land share and how many spells the lands can cast, with
  cut-offs that depend on the deck's land ratio, down to a minimum hand size.

### 2.5 Valuation

- Creatures: a base, plus points per power and toughness and mana value, plus bonuses per
  keyword (evasion scales with power; deathtouch, indestructible and hexproof are flat),
  minus penalties for drawbacks. Tokens score a little lower. All weights hand-set.
- Other permanents are valued mostly by mana value.

### 2.6 Search

- Simulation AI (optional): copies the game, plays a candidate spell with each legal
  choice of targets and modes, and scores the result; it recurses on its own follow-up
  plays to a depth of three. It models only its own moves (no opponent replies). The
  score is material: life, cards in hand, mana (worth a lot up to what the deck needs),
  and permanents, after playing the turn's combat forward on the copy. It keeps a second
  score that ignores resources it cannot use yet, so it does not cast creatures before
  combat for nothing. A plan found this way is followed step by step and dropped if the
  position stops matching. Its author's notes list the problems: copying the game is
  slow, the copy can see hidden cards, and it slows sharply with many targets.
- The current default profile also carries settings for a "flat Monte Carlo" layer: about
  five candidate plays, a few short play-outs each, a budget near half a second per
  decision and two seconds per turn. I read the settings, not the code behind them.
- Forge's developers say plainly that the heuristic AI does not plan ahead, and that
  valuing a position was the obstacle to earlier attempts.

## 3. How our bots decide

Read from `src/playtest/ai.rs` (about 9,200 lines) at e1ce5a3.

- **Values.** `perm_value` rates each permanent in "points" (power, 0.6 per toughness,
  keyword bonuses that scale with power, what its abilities keep doing, Saga chapters
  left, commander bonus). `spell_value` and `effect_now` rate each castable option in the
  same points, reading the board (X, counts, targets). Values are cached per board change.
- **Threat.** `win_score` is a fitted model (conditional logit on who went on to win, from
  rounds 3 to 9 of simulated league games): life, hand size, creature power, lands, board
  value. `weight` turns the gap to the likeliest winner into how much we want to hurt each
  opponent, plus a grudge for who attacked us and a bonus against players at 10 life or
  less. `alarm` flags a board that can kill someone next turn or is far ahead.
- **Turn plan.** `options` lists every sorcery-speed action with value and cost;
  `plan_set` solves a small knapsack for the best set the mana pays for; `plan_turn` picks
  what goes first and which colours to keep for the rest; creatures wait for after combat
  unless needed. The loop re-plans after every action. `holdup` keeps mana for the best
  instant only when the untapped mana can really pay for it.
- **Attacks.** Lethal first (evasive attackers, attack tax, spares against a surprise
  blocker, the cheapest set that still kills). Otherwise `group_value` asks our own
  blocking code how the defender would block and scores damage (times `weight`), kills and
  losses; `crack_back` prices the damage we would take with those creatures tapped, each
  opponent weighted by the chance it picks us. A middle-rounds hold (rounds 5 to 10, up to
  three tapping attackers, no kill, not unblockable) stops small attacks. One exception
  (ai.rs:8611): in a power-up commander deck such as Thanos, or with `LIFELINK_SWING`, a
  lifelink attacker of 3 power or more still goes.
- **Blocks.** A value pass (best block per attacker, gang blocks of up to three), a
  protection pass, and a survival plan when the result would leave us dead or within the
  next round's danger. `life_cost` makes life cheap while plentiful and dear near the
  danger line. Poison and lethal commander damage count as lethal. Blocks are wary when
  the attacker has cards and two or more mana.
- **Interaction.** `respond_to_spell` counters by the spell's threat in points against a
  bar; `before_blocks` covers Fog, killing an attacker and flash blockers; tricks come
  after blocks; `protect` answers removal and wipes; `end_of_turn` spends leftover mana.
- **Mulligan.** Keep 3 to 5 lands; 2 lands only with a rock and a play by turn two; 6
  lands after a mulligan. At most two mulligans, first one free. The rule does not look
  at the deck.
- **How rules are judged.** `ai::exp` flags switch a behaviour per seat; `policy_ab` plays
  the same games with and without it. About 45 candidates were measured and dropped, 12
  adopted. `bot_regret` plays every option at sampled decisions out to the end of the
  game and reports where another choice wins more.

Two measured lessons already in the repository shape everything below:

- Moving a threshold up or down does nothing. Bolder or more cautious attacks, pickier or
  keener removal and counters, focus fire: all within noise (comments at the top of
  `ai::exp`). A rule must depend on the position or the card.
- A rule can help one seat and vanish, or reverse, when every seat uses it (the hold rule
  did, until refined). Every rule is tested one seat at a time and with all seats.

## 4. Comparison

| Decision | Forge | Ours | Who is ahead |
|---|---|---|---|
| Who to hurt | Board score, low life squared, random among the top | Fitted win predictor, grudge, low-life bonus | Ours |
| Lethal check | Blockers one each, tax, burn, poison | Same idea, plus spares and cheapest killing set; ignores commander damage and burn in hand | Even; gaps on our side |
| How hard to attack | Race arithmetic and attrition loop set an aggression level | Predicted blocks and crack-back per group; fixed round window for the hold | Forge on the race, ours on block prediction |
| Blocks | Ordered passes, random trades, rebuild when in danger | Scored plan, survival plan, life priced by danger | Ours |
| Turn planning | First candidate that passes; timing rules | Knapsack over valued options, colour reservation | Ours |
| Removal timing | Fires to open an attack or save an attacker; tempo score | Value bar, combat removal on defence, end of turn | Forge on offence |
| Counterspells | Mana value and categories | Threat of the spell in points | Ours |
| Mulligan | Hand score with deck land ratio | Fixed land counts | Forge, slightly |
| Valuation | Hand-set weights | Hand-set weights, checked by a valuation scan; fitted win score | Ours |
| Looking ahead | Optional search to depth three, own moves only; Monte Carlo layer | None in play; offline play-outs for review | Forge in play, ours in measurement |
| Tuning | Profiles set by hand | Paired A/B on league decks | Ours |

Gaps on our side found while reading (not Forge-specific):

- The attack code checks lethal against life only. Blocks know that 21 commander damage
  kills; attacks do not use it to find a kill.
- The hold rule keys on the round number, not on the race.
- `danger_before_turn` (ai.rs:7350) sums the power of the opponents who act between the
  active player and our next turn, and takes four fifths of it whoever they are likely to
  attack, while `crack_back` weights each opponent by the chance it picks us.
- Known limits already listed in `research/audit/forge_crossref.md`: one attacker per
  blocker even when a creature may block more, no infect or wither in combat evaluation,
  flat attack-tax valuation.
- Option values are fixed before the plan is made, so the knapsack cannot see that one
  play changes the worth of another (a mass pump after a token maker, removal before an
  attack). Several adopted rules are hand patches for exactly this.

## 5. The speed budget

Target: 2,000 games a minute, strength not traded away (Brom, 4 Dec).

**The figures here are placeholders until the baseline thread's measurements land.** They
are arithmetic from the target, not measurements of the simulator.

- Per game that is 30 ms of wall time. On N busy cores it is about N x 30 ms of processor
  time: 120 ms on 4 cores, 240 ms on 8. Which machine the target applies to is for the
  baseline thread to fix.
- A four-player game has hundreds of bot decisions, so the pilot can spend well under a
  millisecond on a typical one. (Estimate, not counted.)
- Playing a decision's options out to the end of the game costs a whole game per option
  per play-out. Even a one-step look ahead needs a copy of the game state, which the
  engine does not offer cheaply today.

So search cannot run at every decision of every bulk game. It can run offline at sampled
decisions, and possibly online at a handful of decisions per game if the engine later
makes copying cheap. That conclusion does not hang on the placeholder: Forge's half second
per decision is more than ten times the wall time of a whole game at the target.

## 6. Proposals, ranked

Ranking is by expected gain per unit of work and risk. Every proposal ships as an
`ai::exp` flag, off by default, with a positional test in `ai_exp_tests.rs`.

**Test recipe for each** (referred to as "the recipe"):

1. One seat: `cargo run --release --example policy_ab -- <data dir> <deck file> 12000 <flag>`
   on at least seven decks (both Thanos lists and five peer decks of different styles).
   The printed figure is what the seat gains by playing the rule.
2. Every seat: `MSH_AI_EXP=<flag>` in the environment, and `2147483648` (`exp::STANDARD`)
   as the flag given to `policy_ab`. `MSH_AI_EXP` alone would turn the rule on for the
   base seat too (`exp_on`, ai.rs:2112) and the difference would be zero. With `STANDARD`
   the base seat and the table play the rule and the compared seat plays without it, so
   the printed figure is what a seat gains by **stopping**: the sign is the other way
   round from step 1.
3. Fresh games: repeat the winners with another `SEED`.
4. Speed: `sim_bench <data dir> 5000` with `MSH_AI_EXP=<flag>` and without, five runs of
   each, alternating, on an otherwise idle machine; compare the medians. `sim_bench` plays
   the same games every run, so the spread between runs of one side is timer noise: if
   those five differ by more than 1%, raise the game count until they do not. (Its default
   of 200 games cannot show 2%. It currently panics on the research data directory, a
   known issue; use a data directory it accepts until that is fixed.)

Adoption bar:

- Step 1: the mean over decks is at least +0.3 win-rate points and two standard errors
  above zero.
- Step 2: stopping does not gain. The mean over decks is zero or negative, or within two
  standard errors of zero.
- Step 3 confirms step 1 on the fresh seed.
- Step 4: games per minute fall by less than 2%.
- Near-free changes (no measurable slowdown, a few lines, and a rules basis or the removal
  of an inconsistency: P2 and P5 here) may be adopted on a lower bar: positive and two
  standard errors above zero pooled over decks, with steps 2 to 4 unchanged.

At 12,000 paired games one deck's standard error is about 0.15 to 0.35 points, so
single-deck effects under half a point need pooling; pooled over seven decks it is about
0.1. Several proposals below have expected gains at or under the +0.3 bar (the lower end
of P3 and P4, all of P5 and P6). They may be real and still fail it. For those, plan on
24,000 games a deck or more decks before reading the result, and record a result that is
positive but under the bar as "not shown", with its numbers, not as the idea failing.

### P1. Race-aware attack hold (`RACE_HOLD`)

Replace the round window of the middle-rounds hold with a condition on the position. Hold
a small non-lethal attack when the damage we would take back, with those creatures tapped,
moves our "turns until dead" more than the attack moves the defender's. Both clocks come
from numbers the code already computes (`swings`, `crack_back`, `lethal_through`).
Why: the hold is the largest measured bot gain (+1.0 to +2.0 points a deck), yet every
round 1 to 99 measured -2.4 and token decks wanted to attack. A race condition should
keep the gain, extend it outside rounds 5 to 10 where it applies, and stop holding decks
that are winning the race. Expected: +0.3 to +1.0 on slow decks, no loss on wide decks.
The current hold lets a lifelink attacker of 3 power or more swing in power-up commander
decks (ai.rs:8611, part of the adopted Thanos behaviour). The new rule must either keep
that exception or replace it by counting the life gained in our own clock, and the Thanos
lists must not lose against today's default.
Extra check: compare against `NO_HOLD_MID` as well as against the default.

### P2. Lethal by commander damage in attacks (`CMDR_LETHAL`)

In the lethal search, a defender also dies if our commander gets enough damage through to
reach 21 with what it has already dealt. Thanos is the commander that matters most here.
Small change, judged on the near-free bar, with a clear rules basis (the 21 commander damage rule, CR 903.10a; confirm the
number against the current rules when implementing). Expected: small on average, larger for
commander-centred decks. Report how often it fires per 1,000 games as well as win rate.

### P3. Refit the win predictor (`WIN_SCORE_V2`)

`win_score` drives who gets attacked, targeted and countered. It was fitted before about
210 rules fixes and SIM_VERSION 10. Refit on current games and add terms the fit can now
support: evasive power, commander damage taken, mana rocks, card-drawing permanents,
whether the commander is out, and separate coefficients early and late. Judge the fit
first on held-out games (how often it names the eventual winner, by round), then run the
recipe. This is also the position score any later search would need, so it pays twice.
Expected: +0.2 to +0.5. The lower end is under the +0.3 bar; it ranks third on the second
use as much as on the direct gain.

### P4. Deck-aware keep rule (`MULL_DECK`)

Let the keep rule read the deck: land count, cheap ramp, commander cost and the share of
plays at mana value 2 or less. Derive the rule from data: for each deck, deal opening
hands, play each one out as "keep" and as "mulligan" a few dozen times, and fit a small
model of when keeping wins more. The same output tells the deck builder how often each
list mulligans. `MULL_OLD` showed the rule matters (worse on every deck tried), so there
is signal. Expected: +0.2 to +0.5, most in decks with unusual land counts.

### P5. Danger weighted by who attacks whom (`DANGER_WEIGHTED`)

Use `crack_back`'s per-opponent weighting inside `danger_before_turn` in place of the
flat four fifths, so blocks and the price of life stop assuming every opponent who acts
before our turn swings at us. Expected: +0.1 to +0.3, under the standard bar, so it is
judged on the near-free bar. It could be negative if the flat figure was hiding another
error, which is what the test is for.

### P6. Removal that opens an attack (`REMOVAL_OPENS`)

Before combat, if killing one blocker turns the attack into a kill or lets the best
attack through without a loss, count that gain in the removal's value so the plan casts
it first. Today removal is valued by its target alone.
Caution: the nearest thing we measured, `POWERUP_PRECOMBAT` (a power-up that destroys a
blocker goes before combat), was flat on Brom's lists (-0.01 ± 0.13, +0.09 ± 0.12) and
+0.24 ± 0.15 on the field's Thanos. That rule changed only the order; this one changes
the value, and only when the attack result really changes, but the prior is modest.
Expected: 0 to +0.3, in decks with cheap removal. At best it touches the +0.3 bar, which
is why it ranks below the keep rule and the danger weighting.

### P7. Plan with values that see each other (`PLAN_PAIRS`)

For the top few options, re-value option B as if option A had resolved, for a short list
of interactions the code can describe without copying the game: creature count and power
after a token maker, a blocker removed, mana after a rock. Feed the better order to
`plan_turn`. This replaces a growing set of one-card patches. Expected: +0.2 to +0.6
across decks; the cost is extra valuation calls, so the speed gate matters here.

### P8. Known combat limits (`MULTI_BLOCK`, `INFECT_EVAL`)

Blocks by creatures that may block several attackers, and infect or wither in combat
evaluation. Few pool cards use these now, so expect little until the card scope grows;
do them when the rules threads reach those abilities.

### Not proposed

Forge's random rolls (trading, countering cheap spells, holding land drops to bluff) aim
at human opponents and add noise to paired tests. Its mana-value counter rule and its
"first candidate that passes" casting are weaker than what we have. More threshold tuning
on attack margins, removal bars and counter bars was measured flat.

## 7. Pilot architecture

**One pilot, two speeds.**

- **Fast policy (plays every game).** Today's scored options and rules. Hand-set numbers
  are replaced over time by small fitted models: linear scores or shallow trees written
  out as plain Rust tables, constant time, no runtime library. `win_score` is the first
  example and already works this way. Rules depend on the position and on deck features
  (curve, creature count, removal count), not on deck names, so it stays one pilot.
- **Teacher (finds mistakes, runs offline).** `bot_regret` generalised: at sampled
  decisions, deal the hidden cards afresh, play each option out many times with the fast
  policy in every seat, and record every option's result together with features of the
  position. Runs on the PC job queue or overnight, never inside bulk runs.
- **The loop.**
  1. Teacher run on the current pilot over the league decks.
  2. Group decisions by kind and features; rank groups by win-rate points lost per game.
  3. Turn the top group into a flagged rule or a fitted score.
  4. The recipe in section 6. Adopt or drop, and record the numbers either way.
  5. Batch adoptions, bump `SIM_VERSION` once per batch, re-measure card values.
- **Three numbers show the pilot is improving.**
  - Mean regret per decision from the teacher (should fall batch after batch).
  - New pilot against the previous one: one seat new, three old, over the league decks
    (should stay above 25% wins).
  - Games per minute from `sim_bench` (must stay on target).
- **Online search, later and only if cheap.** If the engine gains a cheap state copy
  (speed thread), try a one-step look ahead with the refitted win score at a few decisions
  per game: board wipes, all-in attacks, the commander cast. It goes through the same
  recipe and the same speed gate. The Play tab and `decision_review` can use deeper
  play-outs freely, since a person waiting on one decision has seconds to spare.

**Why not search everywhere.** Forge's own search models no opponent replies, sees hidden
cards and takes about half a second a decision. A proper version for four players with
hidden hands (information-set Monte Carlo tree search, already noted in
`research/ML_RESEARCH.md`) is costlier still. Spending that offline and keeping the
lessons in the fast policy gets most of the strength at none of the bulk-run cost.

**Risks.**

- The teacher's play-outs use the fast policy, so it cannot see mistakes the fast policy
  makes in every line. The previous-version match and Brom's real win/loss results are the
  outside checks.
- A stronger pilot changes card values. Batching adoptions keeps re-measurement rare.
- Earlier self-reviews found no blanket alternative that beats the bot. Gains now sit in
  finer groups, so the teacher needs position features and many more decisions per group.

**Order of work.** P2 and P5 are small and independent. P1 and P3 are the two with the
largest expected effect. The teacher's feature output (step 2 of the loop) is tooling
only and can start at once; P4 reuses it. P6 is cheap to try but has the weakest prior.
P7 and online search wait for the speed work.

## 8. Sources

Forge (GPL-3; read for ideas only):

- AI wiki page: https://github.com/Card-Forge/forge/wiki/ai
- "Simulation-based AI", forum thread by its author: https://www.slightlymagic.net/forum/viewtopic.php?p=190653
- "Can devs give overview of how AI is implemented?": https://www.slightlymagic.net/forum/viewtopic.php?p=196652
- Source files read, under `forge-ai/src/main/java/forge/ai/` in
  https://github.com/Card-Forge/forge : `AiAttackController`, `AiBlockController`,
  `AiController`, `ComputerUtil`, `ComputerUtilCard`, `CreatureEvaluator`,
  `ability/CounterAi`, `ability/DestroyAi`, `simulation/GameStateEvaluator`,
  `simulation/SpellAbilityPicker`, `simulation/SimulationController`; and the default
  profile `forge-gui/res/ai/Default.ai`.

Ours: `src/playtest/ai.rs`, `examples/policy_ab.rs`, `examples/bot_regret.rs`,
`research/FINDINGS.md` (self-review and hold-rule entries of 28 Nov), `research/STATE.md`,
`research/ML_RESEARCH.md` section 5, `research/audit/forge_crossref.md`.
