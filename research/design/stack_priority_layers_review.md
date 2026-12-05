# Review: stack, priority and layers design (5 Dec 2026)

Reviewed: `/mnt/project-files/design/stack_priority_layers.md` as of 5 Dec 2026, against the
Comprehensive Rules effective 6 Nov 2026 (rules fetched one at a time from
api.academyruins.com) and the engine on main at 4900328. Read only.

## Verdict

**Go for S1 and S2 now. S3, S4 and L1 may start only after the required changes below are
written into the design.** The architecture is sound: one stack, a priority loop with a
fast path, targets on announcement, layers with a common-case path, and a migration that
separates behaviour-neutral steps from versioned ones. The rule citations I checked are
correct (117.3b, 117.3c, 117.4, 117.5, 405, 601.2, 603.3b, 605.3b, 608.2b, 608.2d, 613.4c,
613.7a, 613.7e, 613.8b, 514.3). The problems are in the speed argument, in three places
where the layer model is too thin for cards already in the pool, and in how the migration
proves "same behaviour" and handles version bumps.

## Required changes (R)

### Speed and the fast path

**R1. The priority loop as written multiplies `recalc`.** `priority_round` calls
`sba_and_triggers()` at the top of every iteration, so once per pass per player, and it runs
in about twelve steps a turn instead of today's handful of windows. `sba()` starts with
`recalc()`. The baseline profile (PR 7) has `recalc` at 41% of instructions with 31%
arriving through `sba`. Section 4.2 says the design calls `recalc` no more often than today;
that is only true with a "state changed since the last check" flag that lets the loop skip
the check. CR 117.5 allows it: with no change the check finds nothing. Write the flag into
the design, name every place that sets it, and add the invariant "skipped check equals full
check" to the debug build and `sim_fuzz`.

**R2. `can_respond` cannot hang off `Game::tick`.** The design says it is recomputed on "the
same events that already bump `Game::tick`". On main, `tick` is bumped only inside `recalc`
(`state.rs`, two places), not when a card is drawn or a land is tapped. The flag also
depends on things the design does not list: the graveyard, exile and command zone (cards
castable from there), other players' statics that tax or forbid spells, whose turn it is,
and abilities whose cost is not mana (tap, sacrifice). Define it as a conservative superset
(never false when a legal action exists), list its invalidation events, and add a debug
check that a player skipped by the flag has no legal instant-speed action.

**R3. The back-to-back path must be conditional on triggers.** "When no player can respond,
announce and resolve back to back" is only right if nothing went on the stack in between.
Today cast triggers already resolve before the spell (`mod.rs` around 1427). The fast path
must still run pending triggers and state-based actions between announce and resolve, and
fall into the loop if a trigger changes any player's `can_respond`.

**R4. Measure speed with a tool that can see 5%.** The design gates each step on
`sim_bench`. It defaults to 200 games on one deck, and in my runs repeated runs of one
command differ by about 4%. Use `examples/baseline.rs` (PR 7): 10,000 league games on three
seeds and 10,000 peer-field games, old and new binaries run alternately. Track a cumulative
budget against the fixed PR 7 numbers (6,030 league, 3,400 peer field, per core), not only
against the previous step: fifteen PRs at "under 5% each" compound to far more than the 15%
the design allows in total.

**R5. Measure how often games leave the layer fast path before L1.** The design assumes "the
large majority" of games have no effect outside layers 6 and 7c. The pool has 16 copy
cards, 10 that set base power and toughness, 8 "loses all abilities" Auras, 13 "becomes a
creature" cards and 3 control changes. Count, on the league and peer decks, the share of
games in which the per-game flag would be set. If it is large, make the switch per layer
(or per permanent) instead of per game. A token copy has fixed copiable values and should
not trip the general path at all.

### Rules correctness

**R6. Effects that span layers (CR 613.6).** `Effect613` has one `layer`, and section 5.2
collects effects per layer. An effect such as "loses all abilities and is a 1/1 black
Skeleton" (Eaten by Piranhas and seven like it in the pool) applies in layers 4, 5, 6 and
7b. CR 613.6 says once it starts applying it keeps applying to the same objects in later
layers even if the ability that makes it is removed on the way. Per-layer collection breaks
that. Add a group id that ties the parts of one effect together and locks its set.

**R7. Characteristic-defining abilities in layers 2 to 6 (CR 613.3).** The design places
them only at 7a. The pool has two changelings (Taurean Mauler, Three Tree Mascot), which is
a type-defining ability in layer 4 that applies before other layer 4 effects.

**R8. Locked sets for effects from resolved spells (CR 611.2c).** `Affects` is "one
permanent (locked in), or a filter re-read each time". "Creatures you control get +2/+2
until end of turn" from a resolving spell affects the set fixed at resolution. `Affects`
needs a locked list of ids as a third case; a static ability's filter is the re-read case.

**R9. Timestamps are not ids.** `StackItem.id` is "also its timestamp", and a permanent's
effects take "the timestamp of its permanent". A permanent gets a new timestamp when an
Aura or Equipment attaches (613.7e, which the design cites) without becoming a new object.
State that `Perm` carries its own timestamp field, and how objects that enter together are
ordered (deterministically; the rules give the choice to the controller).

**R10. The loop when the active player is gone (CR 800.4j).** After a resolution the loop
sets `p = self.active`. If the active player lost mid-turn, the turn continues without one
and priority goes to the next player. The pseudo-code hands priority to a dead player.

**R11. Things the stack makes reachable that the design does not mention.** Each needs a
line and a test, because the human gets full priority at S4 and can trigger all of them:
- An ability on the stack is independent of its source (CR 113.7a) and resolves using last
  known information if the source left (CR 608.2h). Activated abilities resolve inline
  today, so this is new.
- A triggered ability with no legal target when it would go on the stack is removed
  (CR 603.3d). A spell with no legal target cannot be cast (CR 601.2c), so `can_cast` must
  check targets.
- Division of damage or counters is chosen on announcement (CR 601.2d).
- A copy of a spell may choose new targets; a countered commander's zone choice; an Aura
  spell whose target is illegal on resolution goes to the graveyard.
- Triggers that happen in the untap step wait for upkeep; state triggers (CR 603.8).
- The declare blockers and damage steps are skipped when nothing attacks (CR 508.8).
- A mandatory loop: the per-step bound is fine for a simulator, but count how often it
  fires in the audit output, as the 25-round cap is counted.

**R12. Say what replacement effects must not regress.** Leaving CR 614 to 616 for a second
design is reasonable, and "a single entry point" is the right hook. But 60 pool cards say
"instead", and the stack moves the timing of several case-by-case ones: enters-the-
battlefield replacements now happen at resolution, not at cast; regeneration and shield
counters must be in place before the removal resolves; the commander's zone choice applies
to a countered spell. List the existing replacement cases and state for each whether S2,
S3 or S4 touches its timing.

### Migration and comparability

**R13. S3 cannot split by effect family alone.** One ability can have targets from two
families ("destroy target artifact and deal 3 damage to target creature"), and later
effects refer back ("that creature", `g.focus`). Migrating one family leaves such an ability
half announced and half chosen at resolution. Move whole abilities: an ability's targets
move to announcement only when every effect kind in it has been migrated.

**R14. S3's version plan contradicts section 8.** Section 7 bumps `SIM_VERSION` once at the
end of S3's six PRs; section 8 says every behaviour-changing PR bumps. And S3 does change
behaviour before S4: the bot picks its target before costs are paid, before cast triggers
resolve and before a counterspell answer, on a different board from today. Pick one: keep
target-on-announcement behind one switch that is off until every family is in, then flip
it and bump once; or bump per PR. I recommend the switch.

**R15. Prove "same behaviour" with binaries, not an in-tree switch, and on far more games.**
Keeping the old `cast_inner` path alive behind a debug switch doubles the hardest code in
the engine for a release. Compare the old and new binaries instead: the same seeds, a hash
of the full game log per game, on at least 10,000 league and 10,000 peer-field games. A few
hundred games is too few: PR 6's new combat window changed none of 1,500 Thanos games.
`baseline.rs` already gives per-game seeds; its checksum covers only winner and rounds and
should be extended to hash the log for this use.

**R16. Decide what the deck builder does across five or more version bumps.** Each bump
makes the measured card values unreadable. PR 7 showed the effect: the builder panel fell
from 25.4% to 12.3% with the values file stamped two versions back, and I confirmed the
cause by re-stamping (12.4% against 25.6%). The plan has bumps at the end of S3, at S4, per
S5 batch, and at L1, L2 and L3. Either schedule a re-measure after named bumps, or let the
builder fall back to the newest older version when the current one has no rows. This is a
decision for Brom.

**R17. Clear up what bots do at S4.** Section 4.3 rule 1 says no bot takes an action it
could not take before; the S4 row says "the active player may act in the end step". And the
responder table lists `protect_from` as a response to removal on top of the stack, while
the S5 row says the in-resolution special cases are replaced there. State for S4 exactly:
bots act only in today's windows, and protection stays inside resolution until S5. Then
say what does change for bots at S4, since that is what the version bump is for.

## Recommended (not blocking)

- Randomness: the bots do not draw from `g.rng` at all today (the only use in `ai.rs` is
  the mulligan shuffle), so section 8 rule 1 holds. Consider giving each library its own
  stream now, so that draw order survives any later change in when effects consume
  randomness.
- Dependency (CR 613.8): the example "type-changing Auras against creatures-you-control
  filters" is ordinary layer order (4 before 7c), not dependency. Dependency is within one
  layer. Give a same-layer example the pool can produce, or say none exists and defer L3.
- Section 4.3 "one action per call" for `ai::main_phase`: re-entering it per priority must
  not re-list options more often than today. `ai::options` is 20% of instructions.
- Counter-wars: today each opponent may play one counterspell and nobody can answer it.
  Under S5 that becomes possible; list it as an explicit `ai::exp` candidate.
- Object identity: ids are allocated in one place (`state.rs` `next_id`), so a blinked
  permanent gets a new id and a stored target correctly stops matching. Keep that as a
  stated invariant, and give graveyard-card targets the same zone-change check.

## What I checked and found correct

- The priority loop's handling of acting, passing, resolving and who gets priority next
  (117.3b, 117.3c, 117.4), apart from R1 and R10.
- Targets on announcement and legality on resolution, including the partial case (608.2b),
  and that "each", "all" and "choose" stay at resolution (608.2d).
- Layer order and sublayers, counters in 7c (613.4c), loops falling back to timestamps
  (613.8b), static-ability timestamps (613.7a).
- Mana abilities and special actions staying off the stack; cleanup priority only when
  something happened (514.3).
- The description of today's engine in section 1 matches the code I read (`cast_inner`,
  `respond_to_spell`, `run_pending`, `human_window`).
- The speed floor itself: at 6,000 games a minute per core, a 15% total loss leaves about
  5,100 against a floor of 2,000. The margin is real, provided R1 to R5 hold.
