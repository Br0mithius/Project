# Design: the stack, priority and a layer system

Status: proposal for review (5 Dec 2026). Nothing here is implemented. Implementation starts
only after this document is reviewed.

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
    pub id: u32,                 // unique for the game, also its timestamp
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

### 3.3 Targets

`resolve.rs::choose` is today both the choice and the lookup. It becomes two functions:
`pick_targets(ctx, target) -> Vec<TargetRef>` (the bot's or the human's choice, called by
`announce`) and `legal_now(ctx, target, &TargetRef) -> bool` (called by `resolve_top`).
Effects that say "each", "all" or "choose" without the word "target" keep choosing on
resolution, as the rules require (CR 115.1, 608.2d).

This is the riskiest part of the migration: about 10,600 lines of `resolve.rs` call `choose`
in ways that assume the choice and the effect happen together (a second effect that reads
"that creature", the focus fields `g.focus` and `focus_card`). Step S3 in section 7 moves one
effect family at a time behind a test for each.

## 4. Priority

### 4.1 The loop

```rust
/// Runs one step or phase from the moment the active player would first get priority.
fn priority_round(&mut self, step: Step) {
    let mut passes = 0;
    let mut p = self.active;
    loop {
        self.sba_and_triggers();            // CR 117.5, 704.3: until nothing changes
        if self.game_over() { return; }
        if self.act(p, step) {              // cast, activate, special action
            passes = 0;                     // the same player gets priority again (117.3c)
            continue;
        }
        passes += 1;
        if passes == self.alive_count() {   // all passed in succession (117.4)
            if self.stack.is_empty() { return; }
            self.resolve_top();
            passes = 0;
            p = self.active;                // active player gets priority (117.3b)
            continue;
        }
        p = self.next_alive(p);
    }
}
```

`sba_and_triggers` is today's `sba()` followed by putting waiting triggers on the stack in
APNAP order, each controller ordering their own (CR 603.3b), repeated until neither does
anything. `take_turn` calls `priority_round` once in every step that gives priority (upkeep,
draw, both main phases, the five combat steps, the end step; cleanup only when something
happened, CR 514.3).

### 4.2 The fast path (how the speed floor is kept)

Most priority passes in a game are empty: the player has no instant-speed play at all. Asking
each bot in each step would multiply the per-game work several times. So:

- `Player::can_respond`: a cached flag, true when the player has an untapped mana source or a
  free action and at least one card or ability usable at instant speed. It is recomputed only
  when the hand, the battlefield or the untapped state of that player changes (the same
  events that already bump `Game::tick`).
- `priority_round` asks a player only when `can_respond` is true, or the player is the active
  player in a main phase with an empty stack. Every other pass costs one branch.
- When no player `can_respond`, a spell or ability that needs no choice on resolution goes
  through `announce` and `resolve_top` back to back without entering the loop: the same work
  as today.

Expected cost: with the fast path, the extra work per game is the split of cast into two
calls, one `StackItem` per spell or ability (a small allocation that can be pooled), and the
target legality check. The target for each step of the migration is a loss of under 5%, and
under 15% for the whole design, measured with `sim_bench` on the same machine before and
after. That leaves the engine above 5,000 games per minute per core against a floor of 2,000.
The speed thread's work is independent: it optimises `recalc` and the bots' evaluators, which
this design calls no more often than today (section 5.4 explains why layers do not add
`recalc` calls). The two threads share `state.rs`; section 7 orders the steps so that the
layer work, which rewrites `recalc`, lands when the speed thread is not in that function.

### 4.3 What the bots do with priority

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

1. **Same decisions first.** In steps S1 to S4 each responder is only called where its window
   is today. The stack and the loop are in place, but no bot takes an action it could not
   take before. Seeded results change only where the rules themselves changed (section 8).
2. **New windows are bot rules.** Every new use of priority (answering an ability, acting in
   upkeep, holding removal until a trigger is on the stack) is added as an `ai::exp` flag,
   off by default, measured with `policy_ab` on the league decks, and adopted only when it is
   not negative, exactly like the existing rules in `ai::exp`. Past measurements say most
   "hold it for a better moment" rules lose (`HOLD_SPARE`, `EOT_DRAW`), so the default
   expectation is that few are adopted.
3. **No loops.** A bot may take at most one action per priority, and a per-step counter (as
   `run_pending`'s guard does today) ends a step that exceeds a bound. Bots do not respond to
   their own spells unless a rule says so.

The human player gets the real thing: `human_window` is called wherever the human has
priority and `can_respond` (or "stop at every window" is on), and the stack is shown. This
removes the special prompts that exist only because abilities cannot be answered (the
regeneration prompt noted in `forge_crossref.md`).

## 5. Layers

### 5.1 Data

```rust
/// One continuous effect that is not just "the printed card" (CR 611).
pub struct Effect613 {
    pub layer: Layer,            // 1 copy, 2 control, 3 text, 4 type, 5 colour, 6 abilities,
                                 // 7a CDA, 7b set P/T, 7c modify P/T, 7d switch
    pub timestamp: u32,          // CR 613.7
    pub source: Option<u32>,     // the permanent whose static ability makes it, if any
    pub affects: Affects,        // one permanent (locked in), or a filter re-read each time
    pub change: Change,          // the layer's own small enum
    pub until: Until,            // end of turn, your next turn, while the source stays
}
```

Counters stay on the permanent and apply in 7c (CR 613.4c). Static abilities are not stored:
`recalc` collects them from the permanents each time, as now, and turns each into `Effect613`
values with the timestamp of its permanent (CR 613.7a) or of the Aura or Equipment becoming
attached (CR 613.7e). Effects from resolved spells and abilities ("until end of turn") are
stored in `Game::effects` with the timestamp of their creation; today they are the `temp_*`
fields and the single `till` slot on `Perm`, which is why only one "until your next turn"
effect per permanent is supported.

### 5.2 Applying

`recalc` becomes: reset every permanent to its copiable values; then for each layer in order,
collect the effects of that layer, sort by dependency then timestamp (CR 613.8, 613.7), and
apply. Abilities gained or lost in layer 6 decide which static abilities exist for layer 7, so
collection happens per layer, not once.

Dependency (CR 613.8) is implemented narrowly: within one layer, effect A depends on B when
applying B changes whether A exists, what A applies to, or what A does. The check is done by
applying B on a scratch copy only for pairs in the same layer where one of them changes types
or removes abilities; those are the only cases that occur with the pool (Humility-style
"loses all abilities" against an ability-granting effect, type-changing Auras against
"creatures you control" filters). A dependency loop falls back to timestamps (CR 613.8b).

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
- A game with no effect outside layers 6 and 7c (the large majority: anthems, counters,
  Equipment, pumps) takes a path with no sorting and no scratch copies: effects in 7c
  commute, so timestamp order is irrelevant there, and keyword grants in 6 commute unless a
  "loses all abilities" effect is present. A per-game flag, set when the first effect in
  layers 1 to 5, a removal of abilities, or a 7b effect appears, switches on the general
  path.
- `Game::effects` is a flat vector reused across calls; `Effect613` is `Copy`-sized apart
  from the filter.

Target: no measurable change (within 2%) on games that never leave the fast path, under 10%
on games that do.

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
4. **Old against new**, for the steps that must not change behaviour (S1, S2, L1): the old
   path stays behind a debug-only switch for one release, and a test plays a few hundred
   seeded games on both and compares the full logs. The switch and the old code are deleted
   in the step after.
5. **The probe snapshot** (`data/probe_snapshot.txt`): every step must either leave it
   unchanged or list each changed card in its PR with the rule that explains it.
6. **Human play**: `human_fuzz` and the `human_tests.rs` scripts, extended with a response on
   the stack.

## 7. Migration path

Each step is one PR, reviewed independently, with CI green, a `sim_bench` number and a
statement of whether seeded results change. The two tracks are independent until S5.

Stack and priority

| Step | What | Behaviour | `SIM_VERSION` |
|---|---|---|---|
| S1 | `StackItem`, `Game::stack`; `run_pending`'s private list becomes the real stack; triggers are stack items. | Same. Old against new logs equal. | no |
| S2 | Split `cast_inner` and `activate_inner` into `announce` and `resolve_top`; spells and abilities pass through the stack but resolve at once. `respond_to_spell` is called between the two. | Same. | no |
| S3 | Targets on announcement, one effect family per PR (destroy and exile; damage; pump and grant; Auras; counterspells; the rest). `legal_now` on resolution. | Changes only where a target becomes illegal in between, which needs S4 to happen at all, plus cases where a cast trigger changed the board before the spell resolved. | yes, once at the end of S3 |
| S4 | `priority_round` with the fast path, in every step. Bot responders called only where their windows are today. Human gets full priority. | Rules changes only: e.g. triggers and spells interleave correctly, the active player may act in the end step. | yes |
| S5 | New bot uses of priority as `ai::exp` flags, each measured. Protection and regeneration special cases in `resolve.rs` are replaced by responses. | Bot behaviour, adopted rule by rule. | yes, per adopted batch |

Layers

| Step | What | Behaviour | `SIM_VERSION` |
|---|---|---|---|
| L1 | `Effect613` and `Game::effects`; `recalc` restructured into the layer order with today's effects mapped to layers; fast path flag. No timestamps yet (code order kept inside a layer). | Same, except interactions that today's order gets wrong across layers; each listed in the PR. | yes if the snapshot changes |
| L2 | Timestamps; several "until" effects per permanent (removes the one-`till` limit). | Changes for two effects in one layer. | yes |
| L3 | Dependency (CR 613.8), narrow version. | Changes for the listed pairs. | yes |

Order and dependencies between the tracks and with other work:

- S1 and S2 first: they are mechanical, change nothing measurable and unblock everything.
- L1 next or in parallel, timed with the speed thread so that both are not rewriting
  `recalc` in the same week; whichever lands first, the other rebases.
- S3 and S4 are the long part. S3 can proceed family by family without S4.
- The card-value campaign should run either before S3 ends or after S4 lands, not between:
  S3's end and S4 each move `SIM_VERSION`. L2 and L3 are small enough to share a bump with
  whatever lands next to them.
- Replacement effects (CR 614 to 616) come after S4: "instead" effects on the stack and the
  affected player's choice need the priority loop for the human prompt.

Size estimate, in reviewable PRs: S1 one, S2 two, S3 about six, S4 two or three, S5 open
ended; L1 two, L2 one, L3 one.

## 8. Keeping seeded results comparable

A game is a pure function of its seed, the decks and the code. Three things would break
comparability, and each has a rule:

1. **Random draws.** The `Rng` must be consumed at the same points for the same game
   history. No step may add a random choice to a path that had none: the priority loop, the
   fast path, target legality and layer sorting are all deterministic (ties broken by object
   id, never by `rand`). Any new random choice a later bot rule needs draws from a second,
   separate stream seeded from the game seed, so the main stream (shuffles, coin flips) is
   untouched. This keeps opening hands and draw orders identical across versions, which is
   what makes paired comparisons (`policy_ab`, card values) low-noise.
2. **Behaviour-neutral steps prove it.** S1, S2 and L1 claim "same behaviour". The claim is
   tested: the old and new paths play the same few hundred seeded games and the logs must be
   identical (section 6, item 4). A difference is a bug in the step or a rules fix that
   belongs in its own PR.
3. **Behaviour-changing steps are versioned and measured.** Each one bumps `SIM_VERSION`
   once per merged PR, lists the changed cards from the probe snapshot, and reports the
   paired difference on the league decks (old binary against new, same seeds): win rate per
   deck and the share of games whose winner changed. Card values measured on an older
   version are not mixed with newer ones; the existing rule in `simvalues.rs` (rows count
   only at the current version) already enforces that.

For results across the whole migration, `research/data/results.tsv` already records commit
and `SIM_VERSION` per row; comparisons are made within a version, and the per-step paired
differences give the chain from one version to the next.

## 9. Risks and open questions

- **Target choice moved forward (S3)** is the largest source of regressions. Mitigation: one
  effect family per PR, the probe snapshot, and old-against-new logs on real decks.
- **Bot strength under real priority.** A bot that can be responded to everywhere may play
  into more answers. Rule 1 in section 4.3 keeps S4 neutral; S5 is measured.
- **Speed.** The fast paths carry the design. If S4 costs more than 5% on `sim_bench`, it
  does not merge until it does not.
- **Overlap with the speed thread** in `recalc` and in `Game`'s hot fields. Needs a short
  agreement on timing before L1 starts.
- **Replacement effects** stay case by case until their own design. Two places in this
  design must not make that harder: `resolve_top` keeps a single entry point for "this
  event is about to happen", and damage and counters keep going through `damage_perm`,
  `damage_player` and `counters_put`.
- Open: whether the bots should order their own simultaneous triggers by a rule or keep
  "newest first"; whether hidden information (cards in hand) needs enforcing once bots act
  on what is on the stack; whether mulligans, the start player and the 25-round cap (other
  non-rules behaviour listed in `cr-map.md`) are fixed alongside or separately.
