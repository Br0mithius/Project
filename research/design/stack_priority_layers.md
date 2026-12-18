# Design: the stack, priority and a layer system

Status: reviewed on 5 Dec 2026 (`stack_priority_layers_review.md`, next to this file). The
review asked for the required changes R1 to R17 before steps S3, S4 and L1; this revision
takes them in, each marked with its number, and a second review confirmed all seventeen. So
S1 and S2 start now and S3, S4 and L1 may follow them. R16 (section 8.4) is settled by the
card-values thread's fallback (PR 10).

Scope: the three structural gaps that `research/rules/cr-map.md` ranks first: no stack (CR 405),
no priority (CR 117), no layer system (CR 613), and the gap that must move with them, targets
chosen at resolution (CR 115, 601.2c, 608.2b). Replacement effects (CR 614 to 616) are a
separate design; section 9 says where they touch this one.

Sources: the Comprehensive Rules effective 6 Nov 2026 and our own code. Forge is GPL-3 and was
not read for this design; nothing may be copied from it during the implementation either.
Rule numbers below follow `cr-map.md`; each one is checked against the current rules again when
its step is implemented.

## 1. Where the engine is today

| Area | Today | Code |
|---|---|---|
| Spells | A spell resolves inside the cast call. It is never an object that waits. | `mod.rs` `cast_inner` |
| Answers to spells | After costs are paid, opponents in turn order may play one counterspell. Nothing else can answer a spell. | `ai::respond_to_spell` |
| Activated abilities | Resolve inside `activate`. Nobody can answer them. | `mod.rs` `activate_inner` |
| Triggered abilities | Wait in `Game::pending`; `run_pending` puts them on a private last-in-first-out list in APNAP order and resolves them, with state-based actions between. | `resolve.rs` `run_pending` |
| When players act | Fixed windows: own main phases, defenders before blocks, tricks after blocks, tricks between the damage steps (PR 6), other players at the end of turn, protection in answer to removal. | `mod.rs` `take_turn`, `combat.rs`, `ai.rs` |
| Targets | Chosen when the effect resolves. | `resolve.rs` `choose` |
| Continuous effects | `recalc` rebuilds every permanent from its card in one fixed order (Aura type changes, characteristic-defining values, set base, counters, pumps). No timestamps, no dependency. | `state.rs` `recalc` |
| Human play | The same windows, through `human_window` and `ask`. | `human.rs` |

What this costs in correctness: nobody can respond to an ability or a trigger, hold priority,
act in upkeep, draw, beginning of combat or the end step of their own turn; a removal spell
cannot answer a pump (or the reverse) except through special cases; an illegal target is never
discovered at resolution because the target was only just chosen; and two continuous effects
on one permanent apply in code order, not in timestamp or dependency order.

## 2. Goals and non-goals

Goals

1. One stack shared by spells, activated abilities and triggered abilities, resolved last in,
   first out (CR 405).
2. Priority passed in APNAP order; the top of the stack resolves, or the step ends, only when
   every player has passed in succession (CR 117.3, 117.4).
3. Targets chosen on announcement and checked on resolution (CR 601.2c, 608.2b).
4. Continuous effects applied in layers 1 to 7 with sublayers 7a to 7d, timestamps and
   dependency (CR 613).
5. The bots stay at least as strong as today on every measured deck, and the speed stays above
   the 2,000 games per minute floor with a wide margin (today about 6,000 per core).
6. Every step is a small PR with its own tests, its own `SIM_VERSION` decision and a measured
   speed number.

Non-goals for this design

- A general replacement-effect framework (CR 614 to 616).
- The 148 keyword abilities that no pool card uses.
- A search-based pilot. The bots stay rule-based; priority gives them more windows, not a new
  decision method.

## 3. The stack

### 3.1 Data

```rust
/// One object on the stack (CR 405.1).
pub struct StackItem {
    pub id: u32,                 // unique among stack objects (its own counter, so the
                                 // permanents' ids that logs print do not shift)
    pub timestamp: u32,          // separate from the id (R9, section 5.1)
    pub ctrl: u8,
    pub kind: StackKind,
    pub targets: Vec<TargetRef>, // chosen on announcement (CR 601.2c, 602.2b, 603.3d)
    pub x: Option<i32>,
    pub flags: CastFlags,        // kicked, overloaded, teamwork, gift, from graveyard
}

pub enum StackKind {
    /// A card or copy being cast. The card is in no other zone while it is here.
    Spell { card: CardRef, back: bool, copy: bool, from: Src },
    /// An activated or triggered ability. `Pending` already holds what is needed.
    Ability(Pending),
}

pub enum TargetRef { Perm(u32), Player(u8), Stack(u32), Card(Zone, CardRef) }
```

`Game` gains `stack: Vec<StackItem>` (top last). `Pending` stays as the record of a trigger
that has happened but is not on the stack yet (CR 603.3); `run_pending`'s private list goes
away.

### 3.2 Casting and activating

`cast_inner` is split at the point where it calls `respond_to_spell` today:

1. `announce` does CR 601.2a to 601.2h: move the card to the stack, choose modes, X and
   targets, work out and pay the total cost. This is today's code up to the counterspell
   check, plus the target choice moved forward from `choose`.
2. `resolve_top` does CR 608: check that targets are still legal (CR 608.2b; all illegal means
   the item is removed and does nothing), then run today's resolution code with the stored
   targets, then put the card where it goes.

`activate_inner` and the trigger path are split the same way. A mana ability does not use the
stack (CR 605.3b) and stays as it is.

What the stack makes reachable (R11). Each line is a rule the step that introduces it must
implement and test, because from S4 the human can cause all of them:

- An ability on the stack is independent of its source (CR 113.7a). If the source has left, it
  resolves with last known information (CR 608.2h). `Pending::snapshot` already carries this
  for leaves-the-battlefield triggers; activated abilities get the same snapshot at
  announcement. (S2)
- A triggered ability that needs a target and has no legal one when it would go on the stack
  is removed (CR 603.3d). A spell with no legal target cannot be cast (CR 601.2c):
  `can_cast` checks `targets_exist`, which it does today only for some cards. (S3)
- Division of damage or counters among targets is chosen on announcement (CR 601.2d). (S3)
- A copy of a spell keeps the original's targets unless its effect lets the controller choose
  new ones. A countered commander spell gets the owner's command-zone choice. An Aura spell
  whose target is illegal on resolution goes to the graveyard and does not enter. (S3)
- Triggers that happen during the untap step wait until the upkeep's first priority. State
  triggers (CR 603.8) are checked whenever a player would get priority; none is compiled
  today, and the first one added uses this hook. (S4)
- The declare blockers and combat damage steps are skipped when no creature attacks
  (CR 508.8). (S4)
- A mandatory loop ends at the per-step bound (section 4.3). The audit output counts how
  often the bound fires, as it counts the 25-round cap. (S4)

### 3.3 Targets

`resolve.rs::choose` is today both the choice and the lookup. It becomes two functions:
`pick_targets(ctx, target) -> Vec<TargetRef>` (the bot's or the human's choice, called by
`announce`) and `legal_now(ctx, target, &TargetRef) -> bool` (called by `resolve_top`).
Effects that say "each", "all" or "choose" without the word "target" keep choosing on
resolution, as the rules require (CR 115.1, 608.2d).

This is the riskiest part of the migration: about 10,600 lines of `resolve.rs` call `choose`
in ways that assume the choice and the effect happen together (a second effect that reads
"that creature", the focus fields `g.focus` and `focus_card`).

The unit of migration is the whole ability, not the effect family (R13). One ability can hold
targets of two kinds ("destroy target artifact and deal 3 damage to target creature") and
later effects refer back to earlier targets, so an ability half announced and half chosen at
resolution is not a state the engine may be in. Step S3 therefore works like this: each PR
makes one more effect kind able to take its targets from `StackItem::targets`; an ability's
targets move to announcement only when every effect kind in it can; a compile-time table in
`compile.rs` marks each ability as "announced" or "at resolution", and the coverage report
prints the count so progress is visible.

Object identity is the existing invariant that makes stored targets safe, and it stays: ids
come from one place (`next_id`), a permanent that changes zones gets a new id, so a stored
target stops matching. Card targets in a graveyard get the same check through a per-card
zone-change counter.

### 3.4 Triggers set off while a spell is announced

Found in the review of PR 33. "Whenever you cast a spell that targets ..." abilities, and
"becomes the target" abilities in general, are set off as targets are chosen.
`Game::spell_target_chosen` (`state.rs`) drains them from `pending` and resolves them on the
spot. That predates the stack: when targets were chosen on resolution there was nowhere else
for them to go. By the rules they trigger during casting and wait (CR 603.3); "whenever
you cast" abilities trigger when the spell has become cast (CR 601.2i); all of them are put
on the stack the next time a player would receive priority (ordered by CR 603.3b), above
the spell.

With one target the inline order shows the same sequence the rules give (target chosen,
trigger resolves, spell resolves), which is why PRs 24 to 33 could leave it. It is wrong in
three ways that matter later:

1. Two targets. A trigger set off by the first target resolves before the second target is
   chosen, so the second choice sees a board the rules say it cannot see yet.
2. Order with other cast triggers. The inline trigger always resolves before `on_cast`'s
   triggers (prowess, extort, "whenever you cast"), whatever their controllers and APNAP
   order say.
3. No responses. These triggers never become stack objects, so the priority loop of S4
   would not see them.

Step S3t fixes it, behind `ANNOUNCE_TARGETS` like the rest of S3a:

- While `ext.announcing` is set, `spell_target_chosen` still raises the event with
  `cast_target`, still records each trigger in `CastWatch::fired` (so it does not fire a
  second time) and still sets `Pending::subject` to the target, but leaves the triggers in
  `pending`. It resolves nothing and saves nothing.
- `cast_inner` already calls `run_pending` after `announce_spell`. That call puts them on
  the stack above the spell together with `on_cast`'s triggers, which are already in
  `pending` at that point, in one APNAP ordering.
- With the switch off, and for abilities not yet announced, nothing changes: targets are
  chosen on resolution and the inline path stays until S3b deletes it with the rest of the
  at-resolution path. Old against new hashes are equal with the switch off.
- The nested-`announcing` save and restore that PR 33 added to `resolve_pending` stays as a
  guard; the assertion in `hurt` and `hurt_player` stays.
- A trigger with several targets of its own ("those creatures gain flying") gets one
  `Pending` per chosen target today. That is kept; merging them into one stack object with
  a subject list goes with the first multi-target ability.

Ward is the same shape and is deliberately not part of S3t. Ward is a triggered ability
(CR 702.21a); the engine pays it or marks the spell countered while the target is chosen.
Until a player can respond, paying on announcement and paying when the trigger resolves
give the same result, except that the mana is committed a moment earlier. Ward moves to a
stack trigger in S4, in the PR that adds `may_respond`, and is listed there.

Tests owed with S3t: a trigger set off by an announced target is on the stack above the
spell (log order); with the caster as the active player, an opponent's "becomes the
target" trigger resolves before the caster's own cast triggers, and the reverse when the
opponent is the active player (the active player's triggers go on the stack first and so
resolve last; a player orders their own); and, with the first multi-target ability, a
second target is chosen against the board as it was before the first target's trigger
resolved.

Not modelled: the second pass of CR 603.3b for abilities that trigger on another ability
triggering. Nothing in the pool needs it.

### 3.5 Before S3b flips the switch

Where S3a stands (parts 1 to 11): instants and sorceries with one or two plain targets
(destroy, exile, damage, pump, grant, -N/-N, +1/+1 counters, with "it gains" and a life gain
after), Aura spells, and triggered, activated, loyalty and chapter abilities of the same
shapes choose their targets as they are cast or put on the stack. `sim_coverage` prints the
count. Switch-on runs move league and peer win rates by well under a tenth of a point.

What the switch-on games show that S3b must settle first, each as an `ai::exp` flag with
policy_ab numbers where it is a bot rule:

1. Two triggers put on the stack together now choose independently, so both can aim at
   one creature and the second does nothing. Today the second chooses after the first has
   resolved. The bot needs to see what is already targeted on the stack (a "spoken for"
   set read by `choose_new`).
2. A helpful spell is cast when the only legal target is an opponent's (review of PR 41:
   Take Up the Shield with no creature of its own). That is legal (CR 601.2c holds), so it
   is a bot rule: don't cast a helpful targeted spell with no friendly target.
3. Fights stay on resolution: the bot picks a fight it wins on the board after the pump,
   so announcing them needs a projected board.
4. Counterspells already choose the spell they answer as they are cast
   (`ai::respond_to_spell`); what is missing is the check on resolution that the spell is
   still on the stack, which S4 brings with responses.
5. The owner's answer to an Aura's target (protection, redirect) happens for other spells
   on resolution through `stored_now` and not for Auras; it goes with S4's responses.

S3b then: flip `ANNOUNCE_TARGETS`, delete the at-resolution path for the abilities that
announce, bump `SIM_VERSION` once, and re-measure what the version table asks for.

### 3.6 S3b and S4 as shipped (SIM_VERSION 16)

`ANNOUNCE_TARGETS` is on in play. Shipped with it, in one bump:

- Ward is a triggered ability on the stack (CR 702.21a): `Game::ward_target` queues it
  while a target is announced (a `Pending` with `WARD_TRIGGER`), it goes on the stack with
  the other triggers in APNAP order, and `Game::resolve_ward` makes the controller of the
  spell or ability pay or marks it countered (`Announced::warded`). A countered spell or
  ability does nothing at all. With targets chosen on resolution (abilities that don't
  announce yet) ward is still paid inline.
- Triggers set off while abilities are put on the stack ("becomes the target", ward) go on
  the stack before anyone gets priority, above them.
- An activated ability goes on the stack below the triggers its costs set off, whoever
  controls them (CR 602.2a, 602.2i).
- S4c part 1: waiting triggers resolve before a player gets priority (CR 117.5), checked in
  `priority_window` only when something is pending (a full state-based check at every
  window costs 5.6% instructions; it waits for the dirty flag).
- Sneak is cast in the declare blockers step, returning an unblocked attacker (CR 702.190).
- The bots' three targeting guards (items 1 and 2 of 3.5, and DESTROY_NEEDS_VICTIM) are
  adopted.

Measured on 20,000 games each (seed 16) against main 11f7c50, guards included: in the
league field, with Thanos Session 5 and with Thanos Session 6 as hero, no deck moves by
more than 0.11 points (all inside one standard error; the heroes 65.75 to 65.73 and 61.77
to 61.74). Instructions per game +1% (callgrind, 150 league and 150 peer games). The
command, from league_data/decks, with /tmp/dd = data/* + research/s5_setup/*, the pool the
nine league deck files (Thanos Session 5 and the eight others, so a Thanos hero also meets
a Thanos Session 5 seat): `baseline /tmp/dd 20000 --threads 4 --seed 16 [--hero <file>]
"Brom - Thanos Session 5 (tested).txt" Andrew.txt Drake.txt JD.txt Javi.txt John.txt
Spencer.txt Thomas.txt Will.txt`. The review of PR 69 reproduced the deltas with other
pools (heroes 75.22 to 75.21 and 73.63 to 73.63; against the peer field 37.28 both ways).

Owed from that review, for the next step (all since done: `resolve_ward` reads the
snapshot, sneak joins `attack_def`, `Game::before_priority` repeats CR 117.5 until nothing
happens, and an unpaid ward counters as of SIM 17): the ward trigger should keep the ward it had when
it triggered (CR 113.7a), not read the permanent again; a creature that enters attacking
through sneak should join `attack_def` ("defending player"); CR 117.5 is checked once per
window, so triggers set off by those state-based actions wait for the next one; and an
unpaid ward marks the spell as doing nothing rather than countering it (only Ruric Thar in
the pool can't be countered).

Not done yet, and known:

- (PR 90, no game change.) The switch is gone: `compile::ANNOUNCE_TARGETS`,
  `GameExtra::announce_targets` and baseline's `--announce-targets` were removed, and every
  ability `announce_slots` covers always announces. Log hashes equal main on 10,000 league
  (seed 7001) and 10,000 peer (seed 7002) games. The tests that compared the switch off
  now check the announced play only; the sacrifice-ward exile test uses a wording that
  doesn't announce yet. The choice on resolution stays only for the shapes `announce_slots`
  doesn't cover (`sim_coverage --gaps` lists them; fights announce since S5,
  `SlotKind::Fight`); it goes when the last of them announces.
- (Done after PR 71.) A human who casts a spell for its sneak cost chooses the attacker it
  returns (`Game::h_sneak_returns`); the bots keep `ai::sneak_returns`.
- A ward trigger whose permanent has left uses the ward the permanent last had.
- (Held for the next bump.) An unpaid ward counters: the spell leaves the stack as a
  countered spell (graveyard, or where a countered spell goes) and an ability is removed
  (CR 702.21a, 701.6); a spell that can't be countered stays and resolves (CR 101.2).
  Before, the spell stayed and did nothing. Changes 28 of 10,000 league and 4 of 10,000
  peer games.
- (Held for the next bump.) Shape part 1: optional abilities ("when ~ enters, you may
  destroy target artifact or enchantment") choose their target as they go on the stack
  (CR 603.3d), and whether to do it as they resolve (a bot declines when the target it
  had to choose, a harmful one, is its own: `Game::may_harms_own`); not yet when the "may" is a reflexive
  "when you do", new targets for copies, or a cast permission (`OPTIONAL_NOT_YET`). The
  census of what still chooses on resolution in the league decks is `sim_coverage --gaps
  <deck files>`. Win rates on 20,000 league games (seed 16) move at most 0.02 points.
- (Held for the next bump.) Shape part 2: a target of a creature type ("put two +1/+1
  counters on target Elf you control": the Lord of the Rings lands, Villainous Hideout's
  kin) is a plain target (`Kind::Other` with a subtype). Win rates unchanged. (Review low,
  checked: no card in the database targets a noncreature subtype as `Kind::Other`; "target
  Equipment" compiles as an artifact with the Equipment subtype, so nothing is owed.)
- (Held for the next bump.) Shape part 3: damage "equal to" an amount (Thor, God of
  Thunder: the cast spell's mana value; Heartfire Immolator: its power; Smaug) chooses its
  target as it goes on the stack, with the amount as it is then for the bot's choice and
  as it is on resolution for the damage (CR 601.2c, 608.2h). Not yet when the source is a
  creature the controller picks ("target creature you control deals damage": bite spells,
  which need two slots like fights). Win rates on 20,000 league games (seed 16) unchanged;
  4,363 of 10,000 league logs change, all sampled ones (40) only in where the target line
  is written.
- (Held for the next bump.) Shape part 4: "exile target ... until ~ leaves the
  battlefield" (Stasis Snare, Web Up) chooses its target as it goes on the stack. If ~ has
  left before the ability resolves, nothing is exiled (CR 610.3a, 610.3b); before, the card
  was exiled for good. A bot paying a sacrifice ward (Emrakul, the Exigent Doom) for such
  an ability now keeps the ability's source when it has something else to give. Win rates
  on 20,000 league games (seed 16): Thanos S5 hero 75.21 to 75.00 (se 0.31), others within
  0.4 points; 3,994 of 10,000 league logs change, 14 of 250 replayed ones in play (Emrakul's
  ward, mostly), the rest in log order. (Review: the source is kept only for "until ~
  leaves the battlefield", and the source-gone check reads that wording.) Owed, older: an
  Aura coming back from exile with nothing to enchant should stay in exile (CR 303.4g);
  it enters, triggers, and is put into the graveyard (Secret Invasion). Done (held):
  `Game::return_from_exile` (until ~ leaves, delayed returns, blinks) attaches a returning
  Aura to something it can enchant, chosen as it enters (CR 303.4f), or leaves it in
  exile. Before, it entered on nothing and died to state-based actions. Thanos S5 hero
  74.63 to 74.61 on 20,000 league games. (Review: the host is chosen among what it can
  legally enchant, its enchant type and no protection (CR 303.4d), hexproof and shroud
  included since this isn't targeting; the bot's pick if legal, else any legal one. The
  enchant line's "you control" and "non-Aura" are read for it (`SimCard::enchant_own`,
  `enchant_non_aura`). League logs identical to the first version on 10,000 games.) Since
  done: the state-based check (`can_enchant`, SIM 19), the human asked among exactly the
  legal hosts (PR 85), and the human's host list when casting (no game change).
- (Held for the next bump.) Shape part 5: one target per opponent ("for each opponent,
  exile up to one target nonland permanent that player controls": Celebrate the
  Mountain-king, in 6 of the 11 league decks) is chosen as the trigger goes on the stack,
  and each target's ward is paid (before, at resolution, none was: CR 702.21a). Nothing
  redirects it (it is not a single target). Win rates on 20,000 league games (seed 16):
  Thanos S5 hero 75.00 to 74.63, S6 hero 73.52 to 73.14 (se 0.31): what Celebrate's
  wards now cost (Sire of Seven Deaths' 7 life, mana wards). Bots don't weigh a ward's cost
  when they pick a target, only whether they can pay it: a pilot question. (Review: a
  single target chosen in all is a "single target", so Bolt Bend may change it, to a
  permanent the same player controls; the bot moves it to one it values less. 19 of 10,000
  league games change, all such redirects.)
- (Held for the next bump.) Shape part 7: a card in a graveyard as the target ("return
  target creature card from your graveyard to the battlefield": Zombify; "... to your
  hand": Elvish Regrower, Marwyn) is chosen on announcement (`SlotKind::Card`, kept as
  `state::card_subject`) and must still be in that graveyard on resolution, or the ability
  doesn't resolve (CR 608.2b). A card that left the graveyard and came back is a new
  object (CR 400.7) and no longer the target: `Player::grave_push` counts each entry and
  `card_subject` carries the count (PR 85). Not yet: other wordings with "return" (blinks, "return it", two targets, Thor's
  cast-from-graveyard). Results identical on 10,000 league games; 2,846 logs change.
- (Held for the next bump.) Shape part 8: a blink of one target of ours ("exile up to one
  target creature or land you control. If you do, return it to the battlefield ...":
  Roll-Roll-Roll-Roll's chapters) chooses as it goes on the stack (`SlotKind::Blink`,
  `Game::blink_target`), and the permanent becomes a target then (it never did on
  resolution); gone or no longer ours on resolution, the ability doesn't resolve. Not yet
  two targets (Elrond) or blinks with a condition (The Mind Stone). Results identical on
  10,000 league games; 1,762 logs change.
- (Held for the next bump.) Shape part 6: "target villain you control connives"
  (Villainous Hideout, in 8 league deck slots) chooses its target on activation; the draw
  and discard take no target, and the +1/+1 counter goes on the target. With the target
  gone the ability doesn't resolve, the draw included (CR 608.2b). Not yet "then up to one
  target creature connives". Results identical on 10,000 league games (seed 7001) and win
  rates unchanged; 3,107 logs change in order only.
- (Long tail, held for the next bump.) Thor, God of Thunder's "exile target Equipment,
  instant, or sorcery card from your graveyard. Until the end of your next turn, you may
  play that card" (in 4 league deck slots, both Thanos lists) chooses its card as the
  trigger goes on the stack (`SlotKind::Card` on `Effect::Dig`, `Game::grave_target`); the
  "you may" is the later play, not whether to exile. Several Thors entering at once target
  different cards while there are enough (`ai::exp::SPOKEN_FOR`, as for permanents);
  otherwise the later triggers find their target gone and don't resolve, as before they
  found nothing. Results identical on 10,000 league (seed 7001) and 10,000 peer (seed 7002)
  games; logs change by the target line.
- (Long tail, held for the next bump.) A triggered or activated ability with a condition
  of the game's state (an intervening "if", CR 603.4: Roiling Canopy's "if you control at
  least five other Forests"; an Infinity Stone's "∞" ability, which exists only once
  harnessed) chooses its targets as it goes on the stack, and only if the condition holds
  then (`compile::cond_of_state`, checked in `Game::announce_on_stack`); otherwise nothing
  is targeted and the resolution checks it as before. Conditions on what the ability itself
  carries (kicker, X, the triggering creature, a resolution count) still choose on
  resolution. With it, The Mind Stone's "exile up to one other target nonland permanent
  you control, then return that card" (3 league slots, both Thanos lists) is a blink of
  one target (`blinks_one_target` reads "other"/"another" and the end step lead). 10 more
  abilities announce. League results identical on 10,000 games (seed 7001); peer results
  change (seed 7002: Roiling Canopy's +1/+1 counters now aim as the trigger goes on the
  stack).
- (Long tail, held for the next bump.) A destroy or exile followed only by what reads its
  target (the permanent's controller gets a token or gains life: Beast Within, Pongify,
  Stroke of Midnight, Swords to Plowshares) or by a +1/+1 counter on the source (She-Hulk,
  Jade Defender) chooses as it is cast or goes on the stack; the token or life follows the
  resolution's target (`last_targets` / `last_left`), so a target gone means no token
  either (CR 608.2b). 4 more spells and 1 more ability announce. Results change in 2 of
  10,000 league games (seed 7001): a spell still on the stack when another trigger aims
  at the same permanent (Stroke of Midnight on a warded Emrakul, then Web Up exiles it).
- (Long tail, held for the next bump.) One target player as the only effect: "target
  opponent loses N life", "~ deals N damage to target opponent" (HYDRA Assault Robot) and
  "target player mills N cards" (Master's Councillors) choose the player as they are cast
  or go on the stack (`SlotKind::Player`, `Game::player_target`, kept as
  `state::player_subject`); the player becomes a target then, and a player who has left
  the game is no legal target on resolution. 5 more abilities announce. Not yet: other
  player-targeting effects (a graveyard, "target player controls", draws, investigates,
  "target opponent creates"). Results change in 1 of 10,000 league games (Master's
  Councillors picks its opponent as the trigger goes on the stack).
- (Long tail, held for the next bump.) More single target players through
  `Game::player_target`: "target player draws N cards" (Super-Skrull: the bot names
  itself), "exile all cards from target player's graveyard" (Bojuka Bog) and "target
  opponent creates <a token>" (The Sentry). Quoted text of a token's own abilities is not
  read as this ability's ("attacks each combat if able"); "each" and "two target" keep a
  text out (Gleaming Splendor's "two target players each draw"). League results change
  (Bojuka Bog's graveyard is chosen as its trigger goes on the stack).
- (Long tail, held for the next bump; review of the removal part.) A sacrifice ward paid
  on resolution (targets chosen then) spares the source of "exile ... until ~ leaves the
  battlefield" too (`GameExtra::ward_spare`, read by `Game::pay_ward`), as `resolve_ward`
  does: Prayer of Binding no longer sacrifices itself and exiles nothing. And "you gain N
  life" after the exile no longer keeps it from announcing (Prayer of Binding). Owed,
  older: a stored player target is checked on resolution only for still being in
  the game, not for hexproof or shroud gained in response (CR 608.2b: Teferi's
  Protection). Pilot lane: `perm_value` doesn't count what an exile-until holder holds, so
  bots sacrifice Celebrate or Stasis Snare to pay wards.
- (Long tail, held for the next bump.) Bites ("target creature you control deals damage
  equal to (twice) its power to target creature ...": Bite Down, Quarrel, Punishing Punch)
  announce both targets: a `SlotKind::Fighter` slot for the creature of ours
  (`Game::bite_fighter`, the bot's best fighter) and the `Damage` slot for the victim,
  which pays its ward then. On resolution the creature of ours must still be ours and a
  creature, and the victim still legal (CR 608.2b), or no damage. Pump-then-fight ("gets
  +X/+X ... then it fights up to one target creature": Primal Might) announces like the
  counters-then-fight (Troll Negotiations), with the X paid counted in the fighter's size.
  Both used to choose on resolution and paid no ward for the fight; now they do. Results
  change in league and peer games, mostly from those ward payments. Not yet "target
  creature you control fights target creature" (no card in the league).
- (Owed lows, held for the next bump.) A stored target player who gained hexproof is no
  longer a legal target on resolution (CR 608.2b), and a player with hexproof is not chosen
  as a target to begin with (CR 702.11c): Bojuka Bog and The Sentry did target the player
  Captain America, Super-Soldier shields. The state-based check for Auras (`can_enchant`,
  CR 704.5m) and the Aura spell's target read "enchant creature you control" and "enchant
  artifact or non-Aura enchantment" (Secret Invasion, Puppet Crafting); `enchant_types`
  reads the latter's types. Reflexive triggers are in `announces_on_stack`: no league card
  has one as its own ability yet (Red Hulk, Bolg and Spider-Man keep "when you do" inside
  one ability that picks right after its cost), so splitting them into their own stack
  objects (CR 603.12) waits until bots respond (S5), the only thing it would change.
  Results change in about 1% of league games, all Bojuka Bog and The Sentry picking
  another opponent; Thanos S5 hero 74.67 on 20,000 games, unchanged. Shipped as SIM 19
  (PR 84); the zone stamp, the blink check ("nontoken") and the human's Aura host followed
  in PR 85 with no game change.
- (SIM 38, 17 Dec.) 23 more pool abilities announce: one-player effects "target opponent
  discards N" and "target opponent sacrifices" (`targets_one_player`, through
  `Game::player_target`), a player drain followed by "you gain N life"; "another" read only
  in what the ability does, not its trigger (Vengeful Bloodwitch, Massacre Girl, Mabel);
  destroy or exile followed by surveil/scry or "create a Food"; taps and stuns
  (`Effect::Lock`, `LOCK_NOT_YET` for counted, costed or per-opponent wordings); and
  "attach it to target creature you control" (`SlotKind::Attach`, with "that creature
  gains ..." after it). Pool census (`GAPS_ALL=1 sim_coverage --gaps <every card>`): about
  270 abilities still choose on resolution, biggest shapes "return", optional reflexive
  ("when you do"), "another target", "target opponent" reveals.
- (SIM 39, 17 Dec.) 13 more cards announce: "return target ... card from your graveyard
  to ..." in any wording (`returns_graveyard_card`; Rewrite Regrets, Gathering of Darkness and
  Solve for Disappointment have a second spell ability and wait for the next batch), Duress and Pilfer ("target opponent
  reveals their hand. you choose ..."), bounce triggers (`bounces_one_target`), Captain
  America's Shield's tap on the defending player's creature, "target creature becomes
  prepared" (Hexhaven Dueling Arena), and "create a token that's a copy of target creature"
  (Electroduplicate, Self-Reflection), which now skips hexproof creatures of others. The
  last two pick through `SlotKind::Perm` and `Game::perm_target` (stored target, legality
  rechecked on resolution, ward and "becomes the target" on announcement). The census now
  leaves out counterspells and abilities whose only "target" is in the trigger
  (`targets_on_its_own`).
- (SIM 40, 17 Dec.) 46 more cards announce. `compile::announced_spell_as` takes a spell
  whose first active ability targets and whose others choose nothing, by what was decided
  as it was cast (`CastAs`: kicked, gift, teamwork, from a graveyard; `spell_cond`), so
  "X. If this spell was kicked, Y instead" announces the ability that will happen. Only
  that ability takes the targets (`resolve_pending`), and if none is legal on resolution
  the spell's other abilities are skipped too (CR 608.2b). Also: gated riders (the gate
  reads what was done), "another target" through `candidates` (Pick, Destroy, Exile,
  Damage, Same, Perm slots), "if it was kicked" enter triggers (`Pending::kicked`), "untap
  target" through `perm_target`, "-N/-0", removal riders on the removed permanent, a
  sacrifice's life gain, top-or-bottom tucks, bounce and blink triggers. The census now
  reports "several spell abilities" for spells that pass `announce_slots` but don't
  announce.
- (SIM 41, 18 Dec.) 18 more cards announce: "exile (up to one) target card from a
  graveyard" (`exiles_one_graveyard_card`, through `grave_target`), Saga chapter numbers
  stripped (`after_trigger`), riders after a bounce or a graveyard return that choose
  nothing, plain mana "you may pay ... If you do" triggers (the target on the stack, CR
  603.3d; the payment on resolution), "+1/+1 counter on each of one or two target
  creatures" (one slot of two ids), Super Suit's untap. What is left in the pool (~150
  abilities) needs new machinery: several separate targets (player + creature, divided
  damage), reflexive "when you do" triggers, "becomes a copy".
- (SIM 20, PR 87, with the pilot's FREE_HELD.) Super-Adaptoid's "choose another target
  creature" is a target chosen as the trigger goes on the stack (`SlotKind::Keywords`,
  `Game::keyword_source`): its ward is paid then, and the bot skips a ward it can't pay;
  Garruk, Veiled Butcher's +2 and Demolition Field choose their targets as they are
  activated. Thanos S5 hero 74.97, S6 73.72 on SIM 20. What the census still lists (1 or 2
  deck slots each: Drakuseth, Stolen Stark Tech, Red Hulk's reflexive trigger, Panther
  Pounce, River's Rebuke) would only play differently once bots respond on the stack.
  **Deferred** (10 Dec): these census leftovers, the reflexive-trigger split (CR 603.12)
  and L3 (section 5.2) wait until bots respond on the stack or the pool grows.
- The fast path and bots acting in the new windows (S5) are still ahead; the human
  already gets priority in every step (S4c part 2).

**S5 part 1, the dirty flag (no SIM change).** `Tracked` keeps a second mark for state-based
actions, and `Game::players` is `Tracked` like the battlefield. `Game::sba` skips its checks
when neither was touched since a check that found nothing, no trigger is waiting or
resolving, and `recalc` skips its work; debug builds run the check anyway and assert that it
finds nothing (the `checked` profile: the tests and 6,000 games). With that, the check runs
at every priority window (CR 117.5), not only when a trigger waits. Both changed no game of
10,000 league (seed 7001) and 10,000 peer (seed 7002). Instructions per game (callgrind,
150 games, seed 2) against main f9dd22b: the skip alone -1.5% league and -1.6% peer; with
the check at every window +1.4% and +1.0%. Most of that is `RecalcInputs::sync`, which the
skipped check still pays to know that `recalc` would skip. The flag is coarser than 4.1
asks: any mutable access counts as a touch, so it skips less often than it could; routing
writes through setters is not done.

## 4. Priority

### 4.1 The loop

```rust
/// Runs one step or phase from the moment the active player would first get priority.
fn priority_round(&mut self, step: Step) {
    let mut passes = 0;
    let mut p = self.first_to_get_priority();   // the active player, or the next living
                                                // player in turn order if they are gone
                                                // (CR 800.4j, R10)
    loop {
        if self.dirty {                         // R1: only when something changed
            self.sba_and_triggers();            // CR 117.5, 704.3: until nothing changes
            self.dirty = false;
        }
        if self.game_over() { return; }
        if self.act(p, step) {                  // cast, activate, special action
            passes = 0;                         // the same player gets priority again (117.3c)
            continue;
        }
        passes += 1;
        if passes >= self.alive_count() {       // all passed in succession (117.4)
            if self.stack.is_empty() { return; }
            self.resolve_top();
            passes = 0;
            p = self.first_to_get_priority();   // 117.3b, 800.4j
            continue;
        }
        p = self.next_alive(p);
    }
}
```

`sba_and_triggers` is today's `sba()` followed by putting waiting triggers on the stack in
APNAP order, each controller ordering their own (CR 603.3b), repeated until neither does
anything.

**The dirty flag (R1).** `sba()` begins with `recalc()`, which is 41% of the engine's
instructions in the PR 7 profile, 31% arriving through `sba`. A loop that checked on every
pass of every player in about twelve steps a turn would multiply that. CR 117.5 only asks
that the check happen before a player gets priority; when nothing has changed since the last
check, it would find nothing, so it is skipped. `Game::dirty` is set by exactly these, and
by nothing else:

- any change to `perms` (enter, leave, tap or untap, attach, counters, damage, control,
  `temp_*` and `Game::effects`), through the functions that already own those writes
  (`new_perm`, `leave`, `damage_perm`, `counters_put`, `attach_aura`, `tap`/`untap` helpers);
- any change to a player's life, poison, commander damage, hand, library, graveyard, exile
  or command zone;
- `Game::pending` gaining an entry;
- a step or turn change (durations end, "as long as it's your turn" conditions).

Writes that bypass those functions today (tests and some resolution code poke `perms[i]`
fields directly) are routed through setters as part of S4, and `recalc` itself asserts in
debug builds that it found nothing to do when `dirty` was false. The invariant "a skipped
check equals a full check" is tested in debug builds and by `sim_fuzz`: with the debug
switch on, the loop runs the check anyway and panics if it changed anything while `dirty`
was false.

`take_turn` calls `priority_round` once in every step that gives priority (upkeep,
draw, both main phases, the combat steps that happen (CR 508.8), the end step; cleanup only
when something happened, CR 514.3).

### 4.2 The fast path (how the speed floor is kept)

Most priority passes in a game are empty: the player has no instant-speed play at all. Asking
each bot in each step would multiply the per-game work several times. So:

**`Player::may_respond` (R2).** A conservative flag: it is never false when the player has a
legal action at instant speed; it may be true when they have none. It is false only when all
of these hold, each read from a counter the engine maintains:

- no card in hand, graveyard, exile or the command zone that the player could cast now at
  instant speed (instants, flash, and cards that an effect lets them cast now), counted by
  type when cards move between zones;
- no permanent they control with an activated ability that is not a mana ability and is not
  sorcery-speed only (a per-permanent bit from `compile.rs`, summed per player), whatever
  its cost: mana, tap, sacrifice or free;
- no card in hand or graveyard with an ability that works from there (cycling, activated
  from graveyard).

It does not look at mana, at other players' taxes or prohibitions, or at whose turn it is:
those can only remove options, and a superset is what is wanted. It is recomputed for a
player when a card enters or leaves one of their zones, when a permanent enters or leaves
their control or gains or loses abilities (the layer 6 result changed), and when an effect
that grants flash or "you may cast" begins or ends. It does not hang off `Game::tick`, which
only counts `recalc` calls. Debug builds and `sim_fuzz` check it: a player skipped by the
flag is handed to the full option lister, which must return nothing.

- `priority_round` asks a player only when `may_respond` is true, or the player is the active
  player in a main phase with an empty stack. Every other pass costs one branch.
- **Back to back, with triggers (R3).** When no player `may_respond`, a spell or ability goes
  through `announce` and `resolve_top` without entering the loop, but not blindly: between
  the two, waiting triggers (cast triggers, cost triggers) go on the stack above it and
  resolve with state-based actions between them, as `cast_inner` does today, and if anything
  in that changes a player's `may_respond`, the engine falls into `priority_round` with the
  stack as it stands.

**Budget and measurement (R4).** Speed is measured with `examples/baseline.rs` (PR 7), not
`sim_bench`: 10,000 league games on each of the three baseline seeds and 10,000 peer-field
games, one thread, old and new binaries run alternately, at least three runs each. The
budget is cumulative against the fixed PR 7 numbers (6,030 games a minute per core on the
league decks, 3,400 on the peer field, on the PR 7 machine; in the cloud the same two
binaries are compared side by side and the ratio is what counts):

| After | League and peer field, at least |
|---|---|
| S1 + S2 | 98% of the PR 7 numbers |
| S3 | 95% |
| S4 | 90% |
| L1 to L3 | 85% (the whole design) |

A step that would take the running total under its line does not merge. Work by the speed
thread raises the absolute numbers but not the budget: each step is also compared with the
main it branched from, and must stay within 2% (S1, S2, S3 PRs) or 5% (S4, L1) of it. That
leaves the engine above 5,100 games a minute per core against a floor of 2,000.

**The budget is read in instructions per game** (added with the speed gate, PR 15), from
`research/baselines/speed_compare.sh <base> <head>`, not from wall-clock games a minute. The
same binary gives the same instruction count to about 0.01% on any machine, while the clock
in the cloud varies by 5 to 15% and has misread small changes both ways (PR 8: 3% slower by
the clock, 0.2% by instructions; PR 13: 1.24 times by the clock, 1.30 by instructions). So
"within 2% of the main it branched from" is `MAX_RISE=2` (5% is `MAX_RISE=5`), and "N% of the
PR 7 numbers" means instructions per game no more than 1/N of the reference below. Games a
minute stay as the plain-language floor (2,000) and are still printed for the record.

| Reference (PR 7 engine, 2db762d) | Instructions per game | 98% | 95% | 90% | 85% |
|---|---|---|---|---|---|
| League decks | 94.47 million | 96.4 | 99.4 | 105.0 | 111.1 |
| Peer field | 182.35 million | 186.1 | 191.9 | 202.6 | 214.5 |

(100 games, seed 2, today's decks and card data; the reference binary is the 2db762d engine
with PR 7's `baseline` tool. Main after S2, 7f74775, is at 72.96 and 131.83 million: the
speed thread's PR 13 took off 23% and 28%, and S1 and S2 together cost about 0.1%.)

The speed thread is optimising `recalc` and rules-text searches now. This design adds no
`recalc` calls (R1) and no text searches on hot paths: every "does this card say ..." this
design needs is a bit computed in `compile.rs`. Timing between the two threads is in
section 7.

### 4.3 What the bots do with priority

**As built (S5 hooks, no game change).** `Game::bot_priority(Window)` (priority.rs) gives the
bots priority in turn order from the active player; one that acts gets it again, and the
round ends when all pass in succession (at most 8 actions). It is called in every
`priority_window` (`Window::Step`, the stack empty, the step in `GameExtra::step`), with
each triggered ability on top of the stack before it resolves (`Window::Stack`, from
`run_pending`, only when no spell is being cast and nothing resolves), and with a spell
alone on the stack after the counterspell check and before it resolves (`Window::Stack`,
from `cast_inner`). A seat is asked only when one of `ai::exp::WINDOW_RULES` is on for it
and it `may_respond`; the bot's answer is `ai::respond(g, p, window)`: one action and true,
or false to pass. With `WINDOW_RULES` empty the call is one constant test (same games,
+0.03% instructions). `GameExtra::unresolved` lists the stack ids that left the stack this
turn without resolving (countered, every target illegal, an unpaid ward, an Aura without a
legal target, a trigger removed for want of a target). Priority starts with the active
player in a step and after something resolves (CR 117.3b), with the caster after a spell is
cast, and with the player who acted after an action (117.3c). The engine has no switch for
protection inside a removal's resolution (`ai::protect_from`, `protect_from_wipe`): a window
rule that protects in response turns those off itself, under its own bit. Not yet: a
response to a spell that is itself a response (counter wars: the spell window needs the
stack to hold one spell), and the human in the stack windows.

The bots already have one function per window. Each becomes a responder with the same
signature, and `act(p, step)` dispatches on the step and the top of the stack:

| Situation | Responder | Today |
|---|---|---|
| Own main phase, empty stack | `ai::main_phase` (one action per call) | the whole phase in one call |
| An opponent's spell on top | `ai::respond_to_spell` (counter it) | same code, called from `cast_inner` |
| Removal or a wipe aimed at ours on top | `ai::protect_from`, `ai::protect_from_wipe` (protection, regeneration, sacrifice in response) | called from inside the removal's resolution in `resolve.rs` |
| After blockers, between damage steps | `ai::combat_tricks`, `ai::second_strike_tricks` | fixed windows |
| End step of the turn before ours | `ai::end_of_turn` | fixed window |
| Anything else | pass | no window |

Three rules keep the behaviour and the strength stable:

1. **Same decisions first (R17).** In steps S1 to S4 each bot responder is called only where
   its window is today, and protection and regeneration stay where they are, inside the
   removal's resolution, until S5 (the table above is the end state, after S5). At S4 no bot
   takes an action it could not take before. What does change for bots at S4, and is the
   reason for its version bump, is only what the rules loop changes underneath them:
   triggers, spells and abilities share one stack and resolve in last-in-first-out order
   with state-based actions between; triggers from the untap step wait for upkeep; skipped
   combat steps; the turn going on when the active player has left (CR 800.4j). The human,
   not the bots, gets the new windows at S4 (the active player's end step, upkeep, responses
   to abilities).
2. **New windows are bot rules.** Every new use of priority (answering an ability, acting in
   upkeep, holding removal until a trigger is on the stack) is added as an `ai::exp` flag,
   off by default, measured with `policy_ab` on the league decks, and adopted only when it is
   not negative, exactly like the existing rules in `ai::exp`. Past measurements say most
   "hold it for a better moment" rules lose (`HOLD_SPARE`, `EOT_DRAW`), so the default
   expectation is that few are adopted. Named candidates: answering a counterspell with a
   counterspell (today each opponent may play one and nobody can answer it), protection in
   response instead of inside resolution, removal in response to an Aura, equip or pump.
3. **No loops.** A bot may take at most one action per priority, and a per-step counter (as
   `run_pending`'s guard does today) ends a step that exceeds a bound; the audit output
   counts how often. Bots do not respond to their own spells unless a rule says so.
4. **No extra option listing.** `ai::main_phase` returning after one action must not list
   the options again from scratch each time (`ai::options` is 20% of instructions in the
   PR 7 profile): the plan it makes is kept until `Game::dirty` was set by something other
   than its own last action.

The human player gets the real thing: `human_window` is called wherever the human has
priority and `may_respond` (or "stop at every window" is on), and the stack is shown. This
removes the special prompts that exist only because abilities cannot be answered (the
regeneration prompt noted in `forge_crossref.md`).

## 5. Layers

### 5.1 Data

```rust
/// One part of a continuous effect that is not just "the printed card" (CR 611).
pub struct Effect613 {
    pub group: u32,              // the parts of one effect share a group (CR 613.6, R6)
    pub layer: Layer,            // 1 copy, 2 control, 3 text, 4 type, 5 colour, 6 abilities,
                                 // 7a CDA, 7b set P/T, 7c modify P/T, 7d switch
    pub cda: bool,               // characteristic-defining: first in its layer (CR 613.3, R7)
    pub timestamp: u32,          // CR 613.7
    pub source: Option<u32>,     // the permanent whose static ability makes it, if any
    pub affects: Affects,
    pub change: Change,          // the layer's own small enum
    pub until: Until,            // end of turn, your next turn, while the source stays
}

pub enum Affects {
    One(u32),                    // "target creature", "enchanted creature"
    Locked(SmallVec<[u32; 8]>),  // the set fixed when a spell or ability resolved (CR 611.2c, R8)
    Filter(Filter),              // a static ability: re-read every time
}
```

- **Effects that span layers (R6).** "Loses all abilities and is a 1/1 black Skeleton" (Eaten
  by Piranhas and seven like it in the pool) is one effect with parts in layers 4, 5, 6 and
  7b. Its parts share a `group`. When the first part of a group applies in a `recalc`, the
  set of objects it applies to is recorded for the group, and the later parts apply to that
  set even if the ability that makes the effect is removed on the way (CR 613.6). Collection
  per layer (section 5.2) therefore skips groups that are already started.
- **Characteristic-defining abilities in every layer (R7).** A CDA applies first in its
  layer (CR 613.3), not only in 7a: changeling (Taurean Mauler, Three Tree Mascot) defines
  types in layer 4, a "is all colours" ability would define colour in layer 5, and "power
  and toughness are each equal to" defines them in 7a. `cda` sorts before everything else
  within the layer.
- **Locked sets (R8).** "Creatures you control get +2/+2 until end of turn" from a resolving
  spell affects the creatures there at resolution and no later arrivals (CR 611.2c): it is
  stored as `Locked`. The same words on a static ability are `Filter`. Today the first case
  writes `temp_p`/`temp_t` on each creature, which is the same thing; `Locked` keeps that
  meaning when the fields go.
- **Timestamps are not ids (R9).** `Perm` gets its own `timestamp` field, set when it enters
  and set again when an Aura or Equipment becomes attached to something (CR 613.7e) without
  the permanent becoming a new object. Stored effects and stack items carry their own.
  Timestamps come from one counter on `Game`. Objects that enter at the same time get
  consecutive timestamps in a fixed order: APNAP order of their controllers, then the order
  the effect lists them, then id. The rules order them by APNAP and give each player the choice among their own (CR 613.7m);
  the fixed order is one legal choice, and the human is asked only when two of their own
  simultaneous permanents have continuous effects in the same layer.

Counters stay on the permanent and apply in 7c (CR 613.4c). Static abilities are not stored:
`recalc` collects them from the permanents each time, as now, and turns each into `Effect613`
values with the timestamp of its permanent (CR 613.7a). Effects from resolved spells and
abilities ("until end of turn") are stored in `Game::effects` with the timestamp of their
creation; today they are the `temp_*` fields and the single `till` slot on `Perm`, which is
why only one "until your next turn" effect per permanent is supported.

### 5.2 Applying

`recalc` becomes: reset every permanent to its copiable values; then for each layer in order,
collect the effects of that layer that do not belong to a group already started (R6), put
characteristic-defining ones first (R7), sort the rest by dependency then timestamp (CR
613.8, 613.7), and apply. Abilities gained or lost in layer 6 decide which static abilities exist for layer 7, so
collection happens per layer, not once.

Dependency (CR 613.8) is implemented narrowly: within one layer, effect A depends on B when
applying B changes whether A exists, what A applies to, or what A does. The check is done by
applying B on a scratch copy only for pairs in the same layer where one of them changes types
or removes abilities. A dependency loop falls back to timestamps (CR 613.8b).

Dependency is a same-layer matter; a type-changing Aura against a "creatures you control get
+1/+1" filter is ordinary layer order (4 before 7c) and needs none. Same-layer pairs the
pool can produce are few: in layer 4, "becomes a creature" on a land or artifact against an
effect that changes the types of "each creature" (so whether the second applies depends on
the first); in layer 6, a "loses all abilities" Aura on a permanent whose own static ability
grants abilities to others (the grant's existence depends on the removal). Before L3 starts,
a scan of the pool lists the actual pairs. If it finds none that timestamps get wrong, L3 is
deferred until the pool grows, and the document will say so.

**Scan (6 Dec, 1,277 cards in the pool).** Layer 4: no card changes the types of "each
creature" or "creatures you control", so the 12 "becomes a creature" cards (Crawling
Barrens, Cultivator's Caravan, Iron Man Armor and others) have nothing in their layer to
depend on. Layer 6: 8 cards take all abilities away (Eaten by Piranhas, Enchanted River's
Grasp, Flourishing Grapple, Frozen in Ice, Hellcat, Infinite Coursework, The Wondrous Wasp,
Witness Protection) and 11 creatures grant abilities to others (Aggressive Mammoth, Ghalta,
Surrak, Thorin Oakenshield and others). Such a grant depends on the removal (CR 613.8a), so
the removal applies first whatever the timestamps. `recalc` already works out lost
abilities before it collects static grants, which gives the dependency's result (test
`losing_all_abilities_also_ends_what_the_creature_grants_others`). **L3 is deferred**
until the pool holds a pair that this order gets wrong. What remains in layer 6 is
timestamp order (L2): a removal against grants older and newer than it.

**Re-scan (12 Dec, 1,279 cards incl. the Reality Fracture packs).** Same result: no card
changes the types of "each creature" or "creatures you control" (the hits are crew costs and
pumps), and the same 8 cards take all abilities away. L3 stays deferred.

### 5.3 What moves

| Today in `recalc` | Layer |
|---|---|
| Token copies and "becomes a copy" | 1 |
| Control changes (`ctrl`, `threaten_from`) | 2 |
| Auras that make their permanent something else, animated Equipment and lands | 4 |
| Colour changes (Witness Protection) | 5 |
| "Loses all abilities", keyword grants, `temp_kw` | 6 |
| "Power and toughness are each equal to" | 7a |
| Set base P/T from Auras and effects | 7b |
| Counters, anthems, Equipment and Aura bonuses, `temp_p`, `temp_t` | 7c |
| Switch (none in the pool) | 7d |

### 5.4 Speed

`recalc` is the hottest function in the engine and the speed thread's main target, so the
layer design must not make it slower in the common case:

- The number of calls does not change. Layers change what one call does, not when it runs.
- A permanent with no effect outside layers 6 and 7c (anthems, counters, Equipment, pumps)
  takes a path with no sorting and no scratch copies: effects in 7c commute, so timestamp
  order is irrelevant there, and keyword grants in 6 commute unless a "loses all abilities"
  effect is present.
- **How wide the switch is, is decided by measurement before L1 (R5).** The pool has 16 copy
  cards, 10 that set base power and toughness, 8 "loses all abilities" Auras, 13 "becomes a
  creature" cards and 3 control changes, so "almost no game leaves the fast path" is an
  assumption, not a fact. The first L1 PR is a counter only: on the league and peer decks
  (the baseline's 10,000 games each), the share of games, of `recalc` calls and of
  permanents per call that have an effect in layers 1 to 5, a removal of abilities, or a 7b
  effect. If the share of `recalc` calls is under 5%, a per-game flag is enough. Otherwise
  the general path is taken per permanent: only permanents touched by such an effect (and
  those their filters reach) are sorted, the rest stay on the fast path. A token copy has
  fixed copiable values, set when it is created; it does not count as a layer 1 effect and
  never trips the general path.
- **Measured (L0, 5 Dec, `baseline <data> 10000 --layer-count`).** Share of games, of
  `recalc` calls and of permanents per call off the fast path: league decks 29.5%, 3.7%,
  0.10% (all from Auras that change type, colour, abilities and base power and toughness
  together); peer field 48.6%, 5.8%, 0.17% (control changes 3.6% of calls, lost abilities
  2.3%). The share of calls sits at the 5% line rather than clearly on one side of it (a
  review run with the Session 5 list as hero against the league decks gave 4.0% of calls
  and 0.07% of permanents), so it does not decide. The share of games does: 30 to 49% of
  games would trip a per-game flag, against 0.07 to 0.17% of permanents that are affected.
  The layer 2 number is an upper bound: it counts every permanent whose controller is not
  its owner, which includes cards put onto the battlefield under another player's control,
  not only control-changing effects. **Decision: L1 takes the general path per
  permanent**, not per game.
- `Game::effects` is a flat vector reused across calls; `Effect613` is `Copy`-sized apart
  from the filter.

Target: within the cumulative budget of section 4.2, and no measurable change (within 2%) on
`recalc` calls that stay on the fast path.

## 6. Tests

1. **Unit tests per rule**, in the style of `audit_*_tests.rs`, one file per area
   (`stack_tests.rs`, `priority_tests.rs`, `layers_tests.rs`). Each test names its rule.
   Minimum list:
   - Stack: last in, first out across spells, abilities and triggers; a spell whose only
     target became illegal does nothing (CR 608.2b); one of two targets illegal still affects
     the other; a countered spell goes to the graveyard; copies on the stack.
   - Priority: all pass with an empty stack ends the step; a player who acts gets priority
     again; a trigger created in response resolves first; state-based actions and triggers
     are handled before each priority; nobody gets priority in untap or (normally) cleanup.
   - Layers: the standard interactions the rules use as examples: a set-P/T effect against
     counters and pumps (7b before 7c), a characteristic-defining ability against a set
     effect (7a before 7b), two set effects by timestamp, "loses all abilities" against an
     older and a newer grant, an Aura moving refreshes its timestamp, a type-changing
     dependency.
2. **Real decks**, as the project asks for every card ability: `deck_check` and `sim_fuzz`
   on the ten league decks after each step, and a scripted game per league deck that puts
   its own interaction on the stack (its counterspell against a commander, its protection
   spell against removal).
3. **Invariants** checked in debug builds and by `sim_fuzz`: the stack is empty whenever a
   step ends; a card is in exactly one zone; every stored target id names an object that
   existed when it was chosen; `recalc` twice in a row changes nothing.
4. **Old against new binaries (R15)**, for the steps that must not change behaviour (S1, S2,
   and L1 where it claims so). No in-tree switch keeps the old path alive. `baseline.rs`
   gets a `--log-hash` option (first PR of S1): per game, a hash of the full game log, and a
   file of `seed, hash` lines. The binary built from the step's base commit and the one from
   its head play the same 10,000 league games and 10,000 peer-field games; every hash must
   be equal. A few hundred games is too few (PR 6's combat window changed none of 1,500
   Thanos games). A differing game is printed with its seed so the two logs can be diffed.
   The comparison's output goes in the PR.
5. **The probe snapshot** (`data/probe_snapshot.txt`): every step must either leave it
   unchanged or list each changed card in its PR with the rule that explains it.
6. **Human play**: `human_fuzz` and the `human_tests.rs` scripts, extended with a response on
   the stack.

## 7. Migration path

Each step is one PR, reviewed independently, with CI green, its speed measured with
`examples/baseline.rs` against the cumulative budget of section 4.2, and a statement of
whether seeded results change (with the log-hash comparison of section 6 when it says they
do not). The two tracks are independent until S5.

Stack and priority

| Step | What | Behaviour | `SIM_VERSION` |
|---|---|---|---|
| S1 | `StackItem`, `Game::stack`; `run_pending`'s private list becomes the real stack; triggers are stack items. | Same. Old against new logs equal. | no |
| S2 | Split `cast_inner` and `activate_inner` into `announce` and `resolve_top`; spells and abilities pass through the stack but resolve at once. `respond_to_spell` is called between the two. | Same. | no |
| S3a | Targets on announcement, built behind one compile-time switch that is off (R14): one effect kind per PR learns to take stored targets (destroy and exile; damage; pump and grant; Auras; counterspells; the rest), whole abilities move when all their kinds can (R13). `legal_now` on resolution. | Same while the switch is off (old against new hashes equal). With the switch on in tests only, each PR's unit tests run. | no |
| S3t | Triggers set off by an announced target stay pending during announcement and go on the stack above the spell once it is cast (section 3.4). Required before any multi-target ability is announced and before S3b. | Same while the switch is off. Switch on: these triggers are ordered with the other cast triggers. | no |
| S3b | Flip the switch, delete the at-resolution path for migrated abilities. Shipped at SIM 16 with the switch on; the switch itself was removed in PR 90 (section 3.6). Shapes that don't announce yet still choose on resolution. | Changes: the bot picks targets before costs are paid, before cast triggers resolve and before a counterspell answers, so on a slightly different board; a target made illegal in between now fizzles. | yes, once |
| S4 | `priority_round` with the dirty flag and the fast path, in every step. Bots act only in today's windows; protection stays inside resolution (R17). Human gets full priority. Ward becomes a trigger on the stack (section 3.4). | Rules changes only, listed in section 4.3 rule 1. | yes |
| S5 | New bot uses of priority as `ai::exp` flags, each measured. Protection and regeneration special cases in `resolve.rs` are replaced by responses. | Bot behaviour, adopted rule by rule. | yes, per adopted batch |

Layers

| Step | What | Behaviour | `SIM_VERSION` |
|---|---|---|---|
| L0 | Counter only: how often games, `recalc` calls and permanents leave the layer fast path (R5). | Same. | no |
| L1 | `Effect613` with groups, CDA flag and locked sets (R6 to R8), `Game::effects`; `recalc` restructured into the layer order with today's effects mapped to layers; fast path as L0 decides. No timestamps yet (code order kept inside a layer). | Same, except interactions that today's order gets wrong across layers; each listed in the PR. | yes if any game hash changes |
| L2 | Timestamps; several "until" effects per permanent (removes the one-`till` limit). | Changes for two effects in one layer. | yes |
| L3 | Dependency (CR 613.8), narrow version. Deferred: the 6 Dec scan found no pair in the pool that the current order gets wrong (section 5.2). | Changes for the listed pairs. | yes |

Order and dependencies between the tracks and with other work:

- S1 and S2 first: they are mechanical, change nothing measurable and unblock everything.
- L0 can run any time. L1 is timed with the speed thread, which is optimising `recalc` and
  rules-text searches now: L1 starts only after that thread says its `recalc` work has
  merged (or agrees to go second), so that two threads never rewrite the function at once.
  S1 and S2 touch `resolve.rs` (`run_pending`) and `mod.rs` (`cast_inner`,
  `activate_inner`), not `recalc`; the speed thread is told before each of those PRs opens.
- S3 and S4 are the long part. S3 can proceed family by family without S4.
- The card-value campaign should run either before S3 ends or after S4 lands, not between:
  S3's end and S4 each move `SIM_VERSION`. L2 and L3 are small enough to share a bump with
  whatever lands next to them.
- Replacement effects (CR 614 to 616) come after S4: "instead" effects on the stack and the
  affected player's choice need the priority loop for the human prompt.

Size estimate, in reviewable PRs: S1 two (the log hash, then the stack), S2 two, S3a about
six, S3t one, S3b one, S4 three or four (setters and the dirty flag, `may_respond`, the loop, the
human windows), S5 open ended; L0 one, L1 two, L2 one, L3 one or none.

### 7.1 Replacement effects that must not regress (R12)

CR 614 to 616 stay case by case until their own design, but about 60 pool cards say
"instead", and the stack moves when some of today's cases apply. The cases the engine has,
and which step touches their timing:

| Case today | Where | Touched by |
|---|---|---|
| Enters-the-battlefield replacements: "enters tapped", "enters with counters", "as ~ enters, choose", copy on entering | `new_perm` and the cast path | S2: they now apply when the permanent spell resolves, not inside the cast call. Same order of events while spells resolve at once; a real difference from S4, when something can happen in between. |
| Token and counter doublers and "plus one" (Parallel Lives, Hardened Scales), with the affected player's order | `counters_put`, token creation | none; they apply as the event happens, on resolution as now. |
| Damage doublers, "+1", prevention, shield counters on damage | `hurt`, `damage_perm`, `damage_player` | none. |
| Regeneration and shield counters against destruction | `destroy`, `destroy_all`, `sba` | S5: the shield must already be there when the removal resolves; while bots regenerate inside resolution (through S4) nothing moves. The human's regeneration becomes a response at S4. |
| Dies or would be put into a graveyard: exile instead (Rest in Peace), commander zone choice | `leave`, `commanders_away` | S3b: a countered commander spell gets the zone choice (new); S2 keeps a spell card's destination through one function so Rest in Peace sees instants and sorceries as now. |
| Draw replacements ("draw two instead", skip draw) | draw code | none. |
| "If you would lose the game" (Herald) | `sba` | none. |

Each step that the table names carries a test for its row, and the probe snapshot covers the
rest. `resolve_top` keeps a single entry point per event kind so the later framework has one
place to hook.

## 8. Keeping seeded results comparable

A game is a pure function of its seed, the decks and the code. Three things would break
comparability, and each has a rule:

1. **Random draws.** The `Rng` must be consumed at the same points for the same game
   history. No step may add a random choice to a path that had none: the priority loop, the
   fast path, target legality and layer sorting are all deterministic (ties broken by object
   id, never by `rand`). Any new random choice a later bot rule needs draws from a second,
   separate stream seeded from the game seed, so the main stream (shuffles, coin flips) is
   untouched. This keeps opening hands and draw orders identical across versions, which is
   what makes paired comparisons (`policy_ab`, card values) low-noise. (Checked in review:
   the bots draw nothing from `g.rng` today except the mulligan shuffle.) Recommended and
   cheap, in S1: each library shuffles from its own stream derived from the game seed, so
   draw order survives any later change in when effects consume randomness.
2. **Behaviour-neutral steps prove it (R15).** S1, S2, S3a, L0 and (where it says so) L1
   claim "same behaviour". The claim is tested with the two binaries on 20,000 seeded games
   and a hash of each full game log (section 6, item 4). A difference is a bug in the step
   or a rules fix that belongs in its own PR.
3. **Behaviour-changing steps are versioned and measured (R14).** Every merged PR that
   changes behaviour bumps `SIM_VERSION` once; there is no exception for S3, which is why
   S3a stays behind a switch and only S3b changes behaviour. Each such PR lists the changed
   cards from the probe snapshot and reports the paired difference on the league decks (old
   binary against new, same seeds): win rate per deck, the share of games whose log hash
   changed and the share whose winner changed. Card values measured on an older
   version are used per card as a fallback, marked stale, when the current version has no
   value for that card (PR 10, section 8.4). Research that needs one version only runs in
   strict mode (`MSH_STRICT_VALUES=1`), where rows count only at the current version.

### 8.4 The deck builder across the version bumps (R16)

The plan has behaviour bumps at S3b, S4, each adopted S5 batch, and L1 to L3: five or more.
After each one the app counts no card value as measured until values are re-measured on the
new version. PR 7 showed what that costs: the builder panel's result fell from 25.4% to
12.3% with the values file two versions back. Two ways to live with it:

- **A. Scheduled re-measures.** Group the bumps into three points (after S3b + S4, after L1
  to L3, after the adopted S5 rules) and re-measure card values at each. Between a bump and
  its re-measure the builder runs without measured values.
- **B. Fall back to the newest older version.** When the current version has no row for a
  card, the builder uses the newest older row and marks it as stale in the panel. Values
  are then always available, slightly out of date after a bump, and re-measures can wait
  for the three points in A.

This design uses B together with A's three points: most steps change few games (the paired
differences in rule 3 say how many), so a stale value is far better than none. B is being
added by the card-values thread (PR 10: older values per card as a labelled fallback, with a
strict mode for research runs); this design depends on it and adds nothing of its own.

### 8.5 Across the migration

For results across the whole migration, `research/data/results.tsv` already records commit
and `SIM_VERSION` per row; comparisons are made within a version, and the per-step paired
differences give the chain from one version to the next.

## 9. Risks and open questions

- **Target choice moved forward (S3)** is the largest source of regressions. Mitigation: one
  effect family per PR, the probe snapshot, and old-against-new logs on real decks.
- **Bot strength under real priority.** A bot that can be responded to everywhere may play
  into more answers. Rule 1 in section 4.3 keeps S4 neutral; S5 is measured.
- **Speed.** The dirty flag and the two fast paths carry the design. The budget in section
  4.2 is cumulative and measured with `baseline.rs`; a step that breaks it does not merge.
- **Overlap with the speed thread** in `recalc` and in `Game`'s hot fields: section 7 has
  the rule (L1 after its `recalc` work, a note before every S PR).
- **Direct writes to `perms`** that bypass the functions that set `dirty`. S4's first PR
  routes them through setters; the debug check in section 4.1 finds the ones missed.
- **Replacement effects** stay case by case until their own design. Two places in this
  design must not make that harder: `resolve_top` keeps a single entry point for "this
  event is about to happen", and damage and counters keep going through `damage_perm`,
  `damage_player` and `counters_put`.
- Open: whether the bots should order their own simultaneous triggers by a rule or keep
  "newest first"; whether hidden information (cards in hand) needs enforcing once bots act
  on what is on the stack; whether mulligans, the start player and the 25-round cap (other
  non-rules behaviour listed in `cr-map.md`) are fixed alongside or separately.
- Spell copies (SIM 25, `Game::drive_copy`): a copy of an instant or sorcery is a Spell
  object on the stack (CR 707.10), but the bots get their chance to respond while the
  copying ability is still resolving, not after it finishes (CR 608.2, 117.3b). For
  counterspells the visible effect is the same; revisit if bots learn to respond with
  anything that depends on the copying ability having finished.
