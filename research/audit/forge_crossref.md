# Forge cross-reference, 2026-12-04

The rules engine (`src/playtest/`) compared with Forge (github.com/Card-Forge/forge, head
`ddaa5a0`, `forge-game/.../forge/game`). Forge is GPL-3: compare behaviour only, write fixes
from the Comprehensive Rules, never copy its code.

Four areas were compared (state-based actions / zones / commander; combat; casting / costs /
turn structure; layers / replacement). Marked ✔ = re-read in our code (and, for 1.1, shown by a
test that was then removed); the rest are from the comparison reports, to confirm when fixing.

Every fix below changes simulated results: SIM_VERSION (simvalues.rs, now 7) needs a bump and
card values re-measuring once they land. The bounce fixes (d5afd5d, 3aba06a) haven't bumped it
either. The probe snapshot (`probe_snapshot`) is re-accepted only with the changed cards listed.

## 1. Wrong results in common situations

| # | Finding | Where (ours) | CR |
|---|---------|--------------|----|
| 1.1 ✔ | Mass destroy kills one at a time: deaths are announced only to what's still on the battlefield (Blood Artist + 4 Bears wrathed drains 3, not 5); "one or more die" likely per creature. Simultaneous handling exists only in `sba()`. Check other mass loops (sacrifice-all, exile-all, -X/-X all). | resolve.rs `Effect::Destroy` ~3230, state.rs `leave` ~2701 | 603.10a |
| 1.2 ✔ | Trigger order: `run_pending` resolves the active player's triggers first, then FIFO. APNAP puts AP's on the stack first, so they resolve LAST; triggers made while one resolves go on top (resolve before older waiting ones). | resolve.rs `run_pending` ~2106, mod.rs `phase_triggers` | 603.3b, 405.5 |
| 1.3 ✔ | Doublers are on/off (`doubles()`): two token/counter doublers give x2, not x4. Hardened Scales effects are one flag (two copies +1), applied after doubling (2n+1 instead of (n+1)*2). Parallel Lives doubles non-creature tokens; Divine Visitation treated as a doubler. -1/-1 counters bypass counter replacement. | resolve.rs `doubles`/`doublers` ~271, `add_counters` ~2219, `extra_counters`; state.rs ~3266-3294; abilities.rs ~2189 | 616.1, 614.5 |
| 1.4 ✔ | Cost order: reductions applied before increases (`minus_generic(less).plus_generic(tax)`); Electromancer vs Thalia: Swords costs {1}{W}, should be {W}. Kicker, offspring, "or pay {N}", Harbinger surcharge added after reductions. Convoke/improvise can't pay the tax. | mod.rs `cast_plan` ~649-783 | 601.2f |
| 1.5 ✔ | "Without paying its mana cost": X chosen > 0 (must be 0), additional costs (sacrifice/discard) skipped, commander tax dropped (early `opts.free` return). `ai::free_spell_choice` picks X spells because mv counts X as 0. | mod.rs ~581-626, `cast_inner` ~1268; ai.rs ~1399 | 107.3b, 118.9, 903.8 |
| 1.6 ✔ | Token copies get no own "when ~ dies" trigger (`tok == Tok::None` required). | state.rs `leave` ~2671 | 707.2 |
| 1.7 | Legend rule: token copies (`Tok::Other`) never compared; only checked on entering (not an SBA, so gaining control of a same-name legend doesn't apply it); always keeps the newer one, the human isn't asked. | state.rs `after_enter` ~3326, ~3419 | 704.5j |
| 1.8 ✔ | Combat damage to a player who already lost still gives commander damage, lifelink, hit flags and combat-damage triggers. | combat.rs ~942-985 | 800.4a |
| 1.9 ✔ | Regular damage step uses current keywords: who struck in the first-strike step isn't remembered (lost first strike = hits twice; gained it after = no damage; lost double strike = still hits). | combat.rs `damage_step` ~738 | 510.4, 702.7c, 702.4d |
| 1.10 ✔ | Goad is `Option<u8>`: a second goad overwrites the first (and its duration). | state.rs Perm.goad, resolve.rs ~6572, mod.rs ~3164, ai.rs `goad_ok` | 701.15b |
| 1.11 ✔ | Blinking an opponent's commander (or a delayed blink of any commander) is a no-op, and `return` drops the remaining targets. | resolve.rs ~6789 | 903.9a, 610.3 |
| 1.12 | Enters-with counters are put on after `after_enter` fires enter triggers, with a snapshot taken before `recalc` (X=5 hydra never "power 4 or greater enters"; lord-granted flying not seen). | state.rs `enter_card` ~3082-3227, `after_enter` ~3316 | 614.1c, 603.6a |

## 2. Not modelled

| # | Finding | CR |
|---|---------|----|
| 2.1 ✔ | Infect and wither (damage to creatures as -1/-1 counters, infect to players as poison). | 702.90, 702.80 |
| 2.2 ✔ | Rest in Peace / Leyline of the Void ("would be put into a graveyard ... exile it instead"; only Dryad Militant's instants/sorceries exist). Commanders still go to the command zone. | 614.1a |
| 2.3 ✔ | Regeneration (shield: tap, remove from combat, remove damage, replaces destruction). | 701.19 |
| 2.4 | Extra combats get no main phase between them (Relentless Assault, Karlach). | 505.1a, 500.8 |
| 2.5 | Attack taxes: "you or planeswalkers you control" (Sphere of Safety, Archangel of Tithes, Baird) not parsed; walkers never taxed; "{X}" variants. | 508.1d |
| 2.6 | Commander to the command zone is forced; owner's choice missing (leave it in the graveyard for reanimation / in exile under O-Ring). | 903.9a |

## 3. Minor

- 3.1 ✔ Lands that are creatures tap for mana while summoning sick (Dryad Arbor). state.rs ~1838. CR 302.6.
- 3.2 No second cleanup step when something triggers in cleanup. mod.rs `cleanup`. CR 514.3a.
- 3.3 Drawing from an empty library loses at once, not at the next SBA check. state.rs ~2452. CR 704.5b.
- 3.4 No SBA for Auras/Equipment attached illegally (equipment on a no-longer-creature). CR 704.5m-n.
- 3.5 Saga's last chapter checked only on its turn lore counter (proliferate). mod.rs ~3300. CR 715.4.
- 3.6 A creature can block only one attacker ("can block an additional creature"). combat.rs ~531. CR 509.1a.
- 3.7 Attackers/blockers never removed from combat (non-creature, control returned on a player leaving). CR 506.4.
- 3.8 Lifelink from one source split into two gain events (trample over a blocker). combat.rs ~893/973. CR 120.3f.
- 3.9 "Your opponents can't gain life" not recognised (only "players can't"). state.rs ~2500.
- 3.10 "-X/-X until your next turn" ends at end of turn. resolve.rs ~3969. CR 611.2a.
- 3.11 Temporary base P/T stacks with a characteristic-defining P/T instead of overriding; aura base P/T (Lignify) drops "until your next turn" boosts. state.rs ~1112, ~1180. CR 613.4.
- 3.12 Damage "+1" always before doubling; the affected player would choose 2n+1. resolve.rs ~2961. CR 616.1.
- 3.13 Bot mana pools not emptied between steps outside main phases. CR 500.5.
- 3.14 No priority window between first-strike and regular damage (tricks can't be cast there). CR 510.3, 510.4.

## 4. Keywords (Forge keyword/Keyword.java vs ours)

Pool: data/cards.json (1,277 cards) and league_data/decks (10 lists, 290 unique cards). Every
Forge keyword that appears in the pool is parsed and played; the ones we lack outright
(cascade, undying/persist as keywords, exalted, myriad, annihilator, ninjutsu, storm, phasing,
landwalk, madness, escape/delve/unearth, evoke/dash/blitz/foretell/bestow, melee/dethrone,
mutate/morph, monarch/initiative, populate/explore/discover, cumulative upkeep...) appear 0
times in the pool and decks, so they change no result today; implement them when the pool
grows. Partial rules in keywords we do play:

| # | Finding | Deck / pool uses | Where | CR |
|---|---------|------------------|-------|----|
| 4.1 ✔ | Noncombat damage: lifelink and deathtouch only count when the source is a creature (`s.is_creature()`), so a lifelink/deathtouch spell or noncreature permanent gives nothing. | 18/35 lifelink, 13/37 deathtouch | resolve.rs ~2962, ~3000, ~3076 | 702.15b, 702.2b |
| 4.2 | Amass finds only a token Army (`Tok::Army`), not a nontoken or changeling Army. | 12/14 | resolve.rs ~6526 | 701.47a |
| 4.3 | Protection: your own spells may target your protected creature (`&& !mine`); Auras/Equipment of that quality don't fall off or are blocked from attaching (overlaps 3.4); "gains protection from" grants not modelled. | 0/1 | resolve.rs ~1062, mod.rs attach/equip, state.rs ~1130 | 702.16b-d |
| 4.4 | Coverage report marks all KEYWORDS_PLAYED as exact (mod.rs ~3592) even where partial. | - | mod.rs | - |

## Consistent with Forge (checked)

Commander tax per commander from the command zone only; commander damage combat-only, per
owner and commander, 21 kills; countered commander to the command zone; London mulligan, free
first; first-draw skip only in 2-player; 40 life; trample lethal accounting, deathtouch,
protection, menace, evasion, walker combat, first-strike step; CR 800.4a leaving; base P/T ->
counters -> pumps; "loses all abilities"; indestructible vs 0 toughness; Platinum Angel;
damage doubling stacks; intervening-if rechecked; extra turns; loyalty once per turn.

## Not yet compared (still to do)

- forge-ai vs our bots (ai.rs): attack/block (AiAttackController, AiBlockController), creature
  evaluation (ComputerUtilCard.evaluateCreature), removal/counter targeting, mulligan, mana.
- Keyword coverage: compile.rs KEYWORDS vs Forge's keyword/Keyword.java (ward, cascade,
  storm, annihilator, exalted, myriad, melee, etc.) - which common Commander keywords we lack.
- Performance: sim throughput (games/sec) - profile `recalc`, `abilities_of`, cloning.

## Plan and division (proposed 2026-12-04)

- Engine session (session_01PdC1vg6SvTkhwojTTWvmPJ, branch claude/festive-goldberg-inhmrc):
  sections 1-3 (all rules fixes, a regression test each, in `src/playtest/audit_*_tests.rs`),
  plus the keyword-coverage comparison and fixing gaps it finds. Touches state.rs, combat.rs,
  resolve.rs, mod.rs (cast/turn paths), compile.rs. Only the 1.5 X-spell pick and 1.10
  `goad_ok` touch ai.rs, minimally.
- Project manager (session_014kcXgc9gtnVn89fcWenfSK, branch claude/optimistic-einstein-bj2n3p):
  forge-ai vs ai.rs comparison and bot fixes; performance profiling/optimisation (engine hot
  paths after the rules fixes merge, to avoid conflicts); merging the engine branch, SIM_VERSION
  bump, probe snapshot acceptance and card-value re-measuring (it owns the data pipeline).

## Status

(updated as fixes land; tests: `src/playtest/audit_{combat,zones,costs,triggers,replace}_tests.rs`)

- Merged into main's line on 5 Dec (branch claude/project-thread-f0br54): 631 tests pass,
  `cargo check --all-targets` clean, `deck_check` ok on the ten league decks, `sim_fuzz` 900
  games each on four league decks without a crash. SIM_VERSION is 10 (main was already at 8;
  9 stays reserved for the by-commander campaign's values measured at 6a0cd97). The shipped
  values file is still version 8, so the app counts no card as measured until values are
  re-measured on this code. Merge notes: the legend rule is the state-based action below, and
  keeps main's rule that a copy sacrificed at end of turn goes first (Electroduplicate);
  main's "an Equipment that is a creature unattaches" check and the save-your-best-creature
  response to a mass destroy are kept alongside the simultaneous destroy.
  `probe_snapshot` re-accepted: on the merge only New Horizons differed (Garruk's change was
  already in main's snapshot from the token-power-on-entry fix).
- Fixed, merged on claude/festive-goldberg-inhmrc: all of sections 1-3 except 3.14, plus 4.1-4.3.
  599 tests pass; two cards changed in `probe_snapshot`, both correct:
  - Garruk, Curse Breaker: his -3 Beast (4/4) now triggers his own "power 4 or greater enters"
    draw (the enter snapshot used to be taken before recalc, power 0).
  - New Horizons: the probe puts every Aura on a Bear; an "Enchant land" Aura on a creature now
    goes to the graveyard (CR 704.5m).
- Fixed after the merge (5 Dec, SIM_VERSION 11):
  - 3.14: when there is a first-strike damage step, players get a window before the regular
    one (CR 510.3, 510.4; `Game::damage_steps`). Bots cast a pump or protection trick there
    when it saves their creature, kills the other one or makes an unblocked hit lethal,
    counting only what still deals damage (`ai::second_strike_tricks`); the human gets an
    "After first-strike damage" window. The bot rule has an off-switch
    (`ai::exp::SECOND_STRIKE_TRICK`). Limits: bots don't cast removal in that window, and
    only the attacking player and the defending players get it (as in the window after
    blocks), not the other players at the table.
  - Maelstrom Pulse ("and all other permanents with the same name"): each one is destroyed
    or saved on its own; a target that survives (indestructible, a shield counter) no longer
    spares the others. Tokens count: a token shares its name with the same kind of token
    (two Treasures, two Goblin tokens - CR 111.4) and a token copy with its card
    (`Game::same_name`).
- Fixed after that (5 Dec, SIM_VERSION 12):
  - State-based actions: each pass of `sba()` checks every condition on the same state, then
    performs what it found at the same time, as one event (CR 704.3): players losing, the
    legend rule, Sagas, lethal damage, 0 toughness, 0 loyalty and loose Auras. A legend-rule
    victim and a creature with lethal damage now die together ("another creature dies" sees
    both, "one or more" triggers once). The commander's move to the command zone
    (CR 903.9a) is still done first, on its own.
  - Bots, blocking: unblocked damage from an infect attacker is counted as poison counters,
    not life (CR 702.90b); a creature that can block several attackers (CR 509.1a) also
    stops a second one when it survives them together (`Blocking::extra_blocks`).
  - Bots, attack taxes: a tax card is valued at what it asks now (`ai::attack_tax_rate`):
    Sphere of Safety's {X} is the number of its controller's enchantments, not a flat {1}.
  None of these cards is in the pool today (no infect, no multi-blockers, only Propaganda and
  Dáin tax attacks), so only the state-based-action change can move a current result.
- Known limits left: the attacking bot doesn't plan a poison kill with infect creatures, and
  no bot prices the lasting -1/-1 counters of infect/wither on a surviving creature; an extra
  block by a multi-blocker is only taken as a wall (no kill claimed for its divided damage);
  Norn's Annex {W/P} approximated as {1}; no priority window between the two cleanup steps; bots never keep a commander in the
  graveyard for a reanimation spell; "enchant creature you control" controller limits unchecked;
  proliferate and the Saga turn lore counter skip counter doublers; Divine Visitation doesn't
  turn token copies into Angels; mass "+X/+X until your next turn" isn't parsed; one `till`
  effect per permanent; humans get no regeneration prompt (they activate beforehand);
  "gains protection from" grants not modelled; keywords absent from the pool (section 4 list)
  not implemented.
