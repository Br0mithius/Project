//! Card power measured by playtests, kept across decks.
//!
//! Each measurement is one card in one deck: the deck playing the card against the same deck
//! with a colourless vanilla N/N for {N} in its place (N = the card's mana value), on the same
//! paired games against simulated league opponents. Like `card_calibration`, the value is put
//! on one scale - win-rate points over a vanilla 3-drop - by adding what the card's own
//! stand-in is worth over the 3-mana one, so cards of different costs compare directly.
//!
//! The measurements are stored in `<data>/sim_card_values.tsv` (one row per card and deck,
//! tagged with the simulator version) and only re-measured on request. A card's power is the
//! confidence-weighted mean over every deck it was measured in, with how many decks that is
//! and how much it varies between them: a card that does well in many decks, consistently,
//! is trusted most. The deck builder uses it as the main part of a card's score.

use super::Prepared;
use super::compile::T_LAND;
use super::compile::compile;
use super::lab::play_all;
use crate::card::Card;
use crate::db::Rules;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize};

/// Bumped whenever the simulator changes how cards play: older measurements stop counting
/// (they stay in the file, marked with their version).
// 2: Vehicles - crew stays tapped through the opponents' turns, so the AI keeps blockers.
// 3: measured against the peer field (decks about as strong as a tuned deck) instead of
//    the simulated league, whose weak decks undervalued answers; counterspell colour
//    limits and return-on-death tricks played.
// 4: 40 starting life, the card audit against official text and rulings (67 fixes), and
//    bots that hold small mid-game attacks back.
// 5: second audit round (146 more fixes across the 842 cards outside the owner's pool and
//    opponents), measured against the tuned peer field.
// 6: bots that wait for a power-up commander's mana, weigh their own losses to a mass effect
//    4x and keep two-land hands only with a rock and an early play; the field re-tuned on
//    the audited engine.
// 7: a deck whose commander has a power-up draws cards first through round 6.
// 8: re-measured after the two bot audits of 1 Dec (rule fixes, rating fixes, commanders
//    returned to hand, Beorn's lasting Bear at 0.15, Inside Information follows life).
// 9: reserved for the by-commander campaign's values, measured on the rules of commit
//    6a0cd97 (research/ROADMAP.md, `export_values.py --sim 9`); the code never ran as 9.
// 10: the rules cross-check against the Comprehensive Rules (research/audit/
//    forge_crossref.md): simultaneous mass destroy and sacrifice, APNAP trigger order,
//    stacking doublers, cost order, legend rule and attachments as state-based actions,
//    combat fixes, infect, regeneration, Rest in Peace, and commanders bounced or leaving
//    the hand uncast.
// 11: the open items of that cross-check (its Status section): a window for tricks between
//    the first-strike and the regular combat damage step (3.14), and Maelstrom Pulse
//    destroys each same-name permanent on its own.
// 12: state-based actions found by one check are performed together as one event (CR
//    704.3); bots count infect damage as poison when blocking, block several attackers
//    with a creature that may, and price an attack tax at its real rate.
//    (Rode along without a bump: the defender's window no longer wraps a double
//    striker's doubled power past 16,383; 20,000 league and peer games played the same.)
// 13: stats no longer wrap. Counters, boosts, damage, loyalty and the power and toughness
//    `recalc` works out are capped at `state::STAT_CAP` (16,383) instead of wrapping an
//    `i16` negative at 32,768 (counter doublers get there: about 1 peer-field game in
//    1,000 played differently); the bots' "biggest creature" sum is worked out wide.
// 14: bots adopt two pilot rules (`ai::exp`): an attack sees a kill by 21 commander
//    damage (CMDR_LETHAL), and a small blockable attack is held by the race in any round
//    instead of rounds 5-10 (RACE_HOLD).
// 15: layer step L2 (research/design/stack_priority_layers.md): "until your next turn"
//    effects of different players each end on their own player's turn, and in layer 6
//    "loses all abilities" takes away keyword grants older than it (static and until end of
//    turn) and keeps newer ones, by timestamp (CR 613.7). (Set base power and toughness by
//    timestamp rode along in PR 56 without a bump: no league or peer game reached it.)
// 16: stack steps S3b and S4 (research/design/stack_priority_layers.md): spells and
//    abilities choose their targets as they are cast, activated or put on the stack
//    (the S3a switch on; PR 90 removed it); ward is a trigger on the stack; an activated ability goes on
//    the stack below the triggers its costs set off; waiting triggers resolve before a
//    player gets priority (CR 117.5); sneak is cast in the declare blockers step. Bots
//    adopt the three S3b targeting guards (HELP_TARGET_FITS, DESTROY_NEEDS_VICTIM,
//    SPOKEN_FOR).
// 17: the at-resolution removal series (research/design/stack_priority_layers.md 3.6): an
//    unpaid ward counters the spell or ability (CR 702.21a); optional abilities, creature-
//    type targets, "damage equal to", exile until ~ leaves (nothing exiled once the source
//    is gone, CR 610.3b), one target per opponent (pays ward), connive, graveyard cards and
//    blink of one target choose their targets as they go on the stack; an Aura back from
//    exile enters attached to something it can legally enchant or stays in exile
//    (CR 303.4f, 303.4g).
// 18: the long tail of targets chosen on resolution (research/design/stack_priority_layers.md
//    3.6): Thor, God of Thunder's graveyard card; conditions of the game's state checked as
//    targets are announced (CR 603.4: The Mind Stone, Roiling Canopy); destroy or exile
//    followed by its controller's token or life, a counter on the source or "you gain N
//    life"; one target player (life, damage, mill, draw, a graveyard, "target opponent
//    creates"); bites and pump-then-fight, which now pay the victim's ward. A sacrifice
//    ward paid on resolution spares an exile-until's source (Prayer of Binding). The
//    adopted bot rule SPOKEN_FOR also covers graveyard cards (several Thors at once).
// 19: owed lows of the stack work (research/design/stack_priority_layers.md 3.6): a player
//    with hexproof is not chosen as a target (CR 702.11c: Bojuka Bog, The Sentry), and a
//    stored target player who gained it is no longer legal on resolution (CR 608.2b);
//    "enchant creature you control" and "enchant artifact or non-Aura enchantment" hold
//    for the state-based check and the Aura spell's target (CR 303.4d, 704.5m: Secret
//    Invasion falls off a stolen creature).
// 20: bot rule FREE_HELD adopted: removal counts the cards an opponent's exile-until
//    permanent holds of ours (Prayer of Binding, Celebrate the Mountain-king), so a modal
//    removal spell can pick the mode that frees them (Murdock's Crusade). With it, from the
//    stack work (research/design/stack_priority_layers.md 3.6): Super-Adaptoid's "choose
//    another target creature" is a target chosen as the trigger goes on the stack (its ward
//    paid, CR 702.21a); Garruk, Veiled Butcher's +2 and Demolition Field choose their
//    targets as they are activated.
// 21: the table treats our seat as its archenemy (`Rules::focus_us` 1.5 by default, was
//    1.0): every opponent weighs us 1.5x when choosing whom to attack, target and counter
//    (league session 10). Card values measured against the old, evenly spread field are
//    stale.
// 22: the league moved to 75-card singleton (11 Dec 2026, from Session 6): the league
//    setup (research/s5_setup, s6_setup), the table's and peer field's decks and the
//    stand-ins are 75-card singleton lists, so every simulated game is played with 75-card
//    decks. Card values measured with 60-card decks are stale. Same bump: Brom's
//    Reality Fracture packs - Necrodominance played (skip draw, pay life to draw, hand
//    size five, own graveyard exiled), Arc of Fortune lets each player choose, Unsummon
//    and Extended Absence choose their targets as they are cast.
// 23: rules coverage batch (research/rules/coverage-2026-12-12.md): Scavenging Ooze grows
//    and gains life only for a creature card; Confiscate's control ends when it leaves
//    (CR 611.3a); Jace's Machinations lets its Jaces act at instant speed (the bots use it
//    at an opponent's end of turn); "becomes a Bear creature" adds the creature type.
//    Control-changing effects are a layer 2 system (CR 613.1b, 613.7): the latest effect
//    in force decides, an ending one hands back to the one before it; a permanent that
//    changes control leaves combat (CR 506.4).
//    "Becomes a Dinosaur Hero / an artifact creature ... until end of turn" adds those types
//    until the cleanup; Boughside Wanderers reveals only a permanent card.
//    "Becomes a copy" copies every copiable value (CR 707.2, 707.9b exceptions) until it
//    ends (Secret Invasion, Shuri, Absorbing Man, Taskmaster).
//    Spell copies keep X, kicker and overload (CR 707.10); Nick Fury may transform the
//    double-faced Hero he finds.
//    "Remove all counters" clears stun counters too; "as ~ enters, choose a creature type"
//    keeps the type it chose (the deck's most common) even with no creature out.
// 24: rules batch 2: "activate only during your turn" waits for its controller's turn and
//    "activate only as a sorcery" for their main phase with an empty stack (CR 307.1,
//    602.5d), on the battlefield too (it was only checked for the active player, and only
//    from a graveyard or hand); improvise taps artifact creatures (CR 702.126a); "remove all
//    counters" also takes keyword and finality counters.
// 25: bots adopt WIN_REFIT (table weights read the win_score refitted at SIM 22; pilot
//    thread, PR 116), with the archenemy factor `Rules::focus_us` recalibrated 1.5 -> 1.3
//    (`db::FOCUS_US`). Copies of instants and sorceries are real spells on the stack (CR
//    707.10): a counterspell can counter them and they leave no card behind (707.10a).
// 26: bots adopt CMDR_BLOCK (block a commander about to deal lethal commander damage, even
//    at high life) and COPY_AURA_HOST (Secret Invasion goes on the cheapest creature).
// (No bump, 12 Dec: maximum hand size effects apply in timestamp order (CR 402.2, 613.7:
//    Necrodominance after a "no maximum hand size" makes it five); Echo, Perceptive Prodigy
//    and Scientist Supreme of A.I.M. copy target ability of ours on the stack when there is
//    one (CR 707.10), else the last that resolved this turn. League and peer games are
//    identical (log hashes, 10k each, seeds 7001/7002; hero Thanos S5/75 identical). A deck
//    with Necrodominance and a "no maximum hand size" effect changes in about 1% of games,
//    win rate flat (reviewer, Thanos 75 with Necrodominance, seed 7103: 28.03 vs 28.07);
//    fold into the next real bump.)
// 27: rules batch 5, folds in the timestamp-order hand size above. The Prismatic Piper
//    is the colour chosen for its deck, as its own text says (Andrew, John),
//    no longer colourless. Theorist's Proxy makes the next spell its controller casts this
//    turn uncounterable (ward too). "A deck can have any number of cards named ~"
//    (Sphinx's Approach) is exempt from singleton (the card overrides CR 903.5b, CR 101.1). League log hashes change in
//    about 39% of games, peer 36%; hero Thanos S5 31.91 -> 31.74, Thanos 75 26.52 -> 26.35
//    (20k, seed 16, both within one standard error); Andrew 3.9 -> 4.4.
// 28: rules batch 6: cards outside the league and peer decks (their values move; league and
//    peer games are identical to 27 by log hashes, 10k each, seeds 7001/7002). I Am Iron Man
//    can target a noncreature artifact; Puppet Crafting adds Construct; Sorcerous Spyglass
//    stops the named card's abilities in graveyards and hands too (cycling); a creature put
//    onto the battlefield "tapped and attacking" (Grim Reaper) attacks and can be blocked;
//    Fishing Pole's granted bait ability works (the creature's {T}); Supper for Spiders'
//    cards enter as Food artifacts with the Food ability; sneak counts as exact. Bots adopt
//    CHUMP_OPEN (pilot, PR 134: a chump-only block doesn't halve the race, +0.080 +- 0.012),
//    which does change league and peer games.
// 29: rules batch 7: cards outside the league and peer decks (their values move; league and
//    peer games are identical to 28 by log hashes, 10k each, seeds 7001/7002, and so is the
//    Thanos 75 hero run). Free casts (`cast_foreign`) go on the stack as real spells: Baron
//    Helmut Zemo and Uldaros Theorix cast their copies (cast triggers, counterable), and a
//    permanent copy resolves into a token; boast needs Zemo himself to have attacked; an
//    artifact creature fills one Uldaros type slot. Bolt Bend redirects a spell aimed at a
//    player. Thranduil, the Elvenking has the activated (and mana) abilities of Elf cards in
//    its controller's graveyard. Coverage 1,266 exact / 2 approximate (Echo, Scientist
//    Supreme: bots don't respond to their own stack items) / 0 no effect, of 1,268.
// 30: bots adopt PW_KEEP (pilot, PR 147): no minus loyalty ability that kills their own
//    non-token planeswalker unless that's worth it; +0.90 +- 0.02 one seat on the reviewer's
//    fresh seeds, mostly Drake's and JD's decks. League and peer games change. Thanos's hero
//    rate drops about 1.3 points because Drake's and JD's planeswalkers now survive: the field
//    got stronger, not a regression (the Thanos gate was not worse in review).
// 31: the bots' threat weighting (`ai::weight_from`) takes `exp` in f64 and rounds it to f32,
//    so the web build plays the same games as the desktop (the browser's f32 `expf` differed
//    in the last bit). The f32 result moves by one bit for some inputs: league games are
//    identical (10k, seed 7711), about 1 in 10k peer games plays differently (seed 7712),
//    results checksums unchanged (reviewer, PR 154).
// 32: the league table and peer field change (no engine change; bot code added behind off
//    bits 69-71): no non-token
//    planeswalkers in any opponent deck (Brom: no real deck runs one), each refilled from the
//    same pool; Drake gains World War Hulk; Will rebuilt as a burst-Voltron deck (Desert
//    Were-Worm, Dain Ironfoot, his equipment, eight Mountains) from every league card in his
//    colours, fitted toward his real record; Drake rebuilt from a smaller pool (same ramp,
//    counters and World War Hulk) toward his (both in-sample; research/burst_turns_2026-12-13.md).
//    Card values and benches measured against the old table are stale.
// 33: token copies made by one effect enter together (CR 111.1, 603.6a: one recalc, then
//    each copy's enter triggers, seeing the others; a copied "whenever another creature you
//    control enters" counts every copy made with it), the token-doubler count is made once
//    per effect, and no player gets more than 1,000 tokens (resolve::TOKEN_CAP, a safety
//    net: Homunculus Horde's self-copies hung builder bench seed 753 at 17,679 permanents).
//    40 of 10k league games (seed 7001) and 35 of 10k peer games (seed 7002) change; win
//    rates move by 0.1 point at most; hero Thanos S5 29.98 and Thanos 75 23.59, the same as
//    SIM 32 (20k, seeds 9410/9411) (PR 172).
// 34: trample lethal damage (CR 702.19b, 702.2c): counts the combat damage other creatures
//    assign to the same creature in the same step, and with deathtouch is 0, not 1, for a
//    creature that already has lethal damage marked (combat::assign_lethal; the Play tab
//    prompt uses the same amounts). 2 of 10k league (seed 7001) and 1 of 10k peer (seed
//    7002) games change; reviewer fresh seeds 7729/7730: 1 and 3 (all a deathtouch Zetalpa
//    trampling over an indestructible blocker) (PR 177).
// 35: bots adopt SAC_HOLD (ai::exp bit 73): a sacrifice counts what the permanent holds
//    exiled "until it leaves" (opponents' cards go back to them), so Celebrate the
//    Mountain-king is kept over a 1/1 token (Brom's Play tab, 15 Dec). Flat on 8 league
//    decks (seed 99701); Thanos 75 one seat +0.036 +- 0.015 over 8 seeds (99710-99717);
//    every seat -0.05 +- 0.05 (99718); reviewer +0.027 +- 0.012 (99630-99637), every
//    seat +0.003 (99638) (PR 178).
// 36: bots adopt ETB_PAYABLE (bit 72, 15 Dec, Brom's Play tab game): a blink (The Mind
//    Stone's end-step blink) or a copy of our own legend counts an enters ability's "you
//    may pay ..." part only when that cost (mana, life, a discard) can be paid now. With no
//    mana open the Mind Stone blinked Lich's Relic (its {2} removal can't happen) over
//    Stony-Voiced Goblins. 187 of 10k league games change (seed 7001), peer games are
//    identical (seed 7002); one seat Thanos 75 +0.11 +- 0.03 (seeds 99650-99657), the other
//    panel decks 0. The Play tab's "pay the cost?" question says when the cost can't be
//    paid.
// 37: bots adopt LETHAL_KW (ai::exp bit 74): the lethal predictors (lethal_through,
//    cmdr_through) count a deathtouch trampler's 1 per blocker and both hits of double
//    strike. Flat on 8 league decks (seed 99702); Thanos 75 one seat +0.018 +- 0.017 over 8
//    seeds (99730-99737); every seat T75 +0.03 (99738), JD +0.10 +- 0.08 (99739) (pilot).
// 38: 23 more abilities choose targets on announcement (CR 601.2c, 603.3d): "target
//    opponent discards / sacrifices", a drain with "you gain N life", "another" only in the
//    trigger, removal followed by surveil or a Food, taps and stuns (SlotKind::Pick), and
//    Equipment "attach it to target creature you control" (SlotKind::Attach, now Perm). League
//    identical (seed 7001); 2,277 of 10k peer games change (seed 7002); Thanos 75 hero
//    23.71 unchanged (seed 9413).
// 39: 13 more cards choose targets on announcement: "return target ... card from your
//    graveyard", Duress and Pilfer, bounce triggers, Captain America's Shield's tap,
//    "becomes prepared", and copy-of-target-creature tokens (which now respect hexproof),
//    through SlotKind::Perm and `Game::perm_target`. League results equal within 0.11
//    (seed 7001; differing logs only move a resolve line), peer within 0.27 (7002);
//    Thanos 75 hero 18.39 vs 18.37 (seed 9414).
// 40: 46 more cards choose targets on announcement (S3a batch 3): spells whose other
//    abilities choose nothing ("... Draw a card", loot, Empower, Amass), kicker / teamwork /
//    gift / flashback spells by the ability that will happen (`compile::announced_spell_as`;
//    the others of a spell whose targets are all illegal don't happen, CR 608.2b), gated
//    riders ("if it's a Zombie card, draw a card"), "another target creature you control",
//    "if it was kicked" enter triggers, untap targets, -N/-0, removal riders (Feed the
//    Swarm, Prophesied End), Tribute to Hunger, "its owner puts it on the top or bottom";
//    bounce and blink triggers in more wordings. A copy of target creature passes over a
//    hexproof best pick. League results within 0.11 (seed 7001; differing logs add
//    "targets" lines), peer within 0.26 (7002); Thanos 75 hero 18.20 vs 18.19 (9415).
// 41: 18 more cards choose targets on announcement (S3a batch 4): one card exiled from a
//    graveyard (`Game::grave_target`), a Saga chapter's discard, riders that choose
//    nothing after a bounce or a graveyard return (surveil, a counter on ~, life),
//    "you may pay {B}. If you do, target ..." triggers (mana only), counters on one or two
//    targets, "attach it ... Untap that creature", top-or-bottom tucks by "the owner of".
//    League results identical (seed 7001; 1,351 logs reorder lines), peer within 0.06
//    (7002); Thanos 75 hero 18.54 both (9416).
// 42: several targets chosen on announcement: a player and a creature (Panther Pounce;
//    "target player investigates" now gives the Clue to the targeted player), three damage
//    targets none of them twice (Drakuseth), one -X/-X pick per opponent with X read from
//    the game (Hapatra, the Desert Fang), the damaged player's permanent (Trygon
//    Predator). League results within 0.14 (seed 7001; 4,258 logs differ), peer within
//    0.25 (7002); Thanos 75 hero 19.38 vs 19.36 (9417).
//    Also in 42 (second part, PR 194), one-offs choosing on announcement: divided damage
//    with its split (Gandalf, Spark
//    Starter; Chandra, Flameshaper - CR 601.2d; an illegal target's share goes nowhere,
//    `Announced::division`), "target player draws three cards and loses 3 life" (one
//    player for both), "... Target player gains 2 life", "tap one or two target
//    creatures", a graveyard exile with "each opponent loses 2 life" (Gollum the
//    Abandoned). Trygon Predator's "that player" is the player it hit as it triggered
//    (`Pending::that_player`, CR 603.7c). Against the first part: peer games identical
//    (seed 7002), league 1 of 10k changes (7001); Thanos 75 hero 19.07 both
//    (9419).
// 43: reflexive triggers (CR 603.12): what follows "when you do" goes on the stack as a
//    trigger of its own once the part before it is done (`Pending::reflexive`,
//    `compile::reflexive_split` / `reflexive_view`) and chooses its targets then - after a
//    cost paid as it resolves (Ant-Man, Bullseye, Killmonger, Lich's Relic, Speed,
//    Spider-Man, Tether Technician) or after effects (Red Hulk, Faebloom Trick, Dáin
//    Ironfoot). Plan counters' reflexive abilities announce (Claim the Kingdom's
//    indestructible counter, Death to Our Enemies' damage divided among one or two). Also
//    River's Rebuke (its player), Old Fat Spider chapter I, Beorn's trample counter, Rite
//    of Replication kicked (five copies of one target). League 6,505 / peer 7,385 of 10k
//    games change (7001 / 7002), every deck within one SE (max 0.58); Thanos 75 hero
//    19.04 vs 19.06 (9443). Then one-offs by how often they appear in the peer field:
//    Hapatra, the Desert Frost (a tap and stun per opponent), Justice and Wiccan ("nonland,
//    nontoken permanent" now reaches noncreature permanents), Azog (amass after the
//    destroy), Extravagant Replication (another nonland permanent of ours), The Black
//    Arrow (the Dragon it announces dies), Gleaming Splendor (two players, one slot). vs PR
//    194 head: league 6,505 / peer 9,056 of 10k change, every deck within one SE (max
//    0.87); Thanos 75 hero 18.77 vs 18.86 (9444). League one-offs: World War Hulk III
//    (its creature announced), Wiccan (anyone's permanent, announced), Elrond's
//    {5}{U}{U} (read as exiling two of our permanents for good; now they come back at the
//    next end step, and "up to two" may pick fewer), and a "nonland" blink never picks a
//    basic land. vs PR 194 head: league 8,096 / peer 9,273 of 10k change; John (Elrond)
//    +1.31 league / +3.03 peer from the Elrond fix, every other deck within 1.3 SE;
//    Thanos 75 hero 18.98 vs 18.81 (9445).
// 44: the last league one-offs announce their targets: Secret Invasion (and, with nothing
//    exiled, it copies nothing, not whatever left the battlefield last), Old Fat Spider
//    Can't See Me chapter II, I Am Iron Man (anyone's artifact or creature; it needs a
//    target, so with none of ours worth it, an opponent's creature). vs SIM 43 (2c29ea7): league
//    3,306 / peer 3,831 of 10k logs change (7001 / 7002), every deck within 0.25 SE;
//    Thanos 75 hero 19.09 vs 19.07 (9447).
// 45: a spell whose effect holds no target of its own still needs a legal one to be cast
//    (CR 601.2c): I Am Iron Man, "a copy of target creature".
//    Emrakul's hand ability (its land), Powerful Broker (a permanent or a player), Face
//    Yourself (its player) and Elrond's blink (up to two permanents) announce. vs SIM 44
//    (5301bcc): league 3,590 / peer 2,590 of 10k logs change (7001 / 7002), every deck
//    within 0.15 SE; Thanos 75 hero 19.14 vs 19.14 (9449).
// 46: 40 pool one-offs announce their targets (The Theorist, Vindictive Triumph, Chaos Warp,
//    Maelstrom Pulse, Evil's Thrall, Alesha, both Teyos ...). Stingcaster Mage and Sphinx of
//    Forgotten Lore give a card flashback (they did nothing). "A copy of target creature you
//    control" needs one of ours to be cast; an announced player who gains hexproof is no
//    longer a legal target. vs SIM 45 (b8e4fa4): league 500 / peer 3,349 of 10k logs change
//    (7001 / 7002), no deck's win rate moves; Thanos 75 hero 18.87 vs 18.87 (9451).
// 47: 11 more pool cards announce their targets, some two in one slot: two graveyard cards
//    (Sanguine Indulgence, Macabre Waltz, Rewrite History), a fighter and its opponent
//    (Yoshimaru, The Super Hero Civil War III), an Equipment and its creature (Iron Hills
//    Stalwart, Swordsman), and Hall of Echoes, Absorbing Man, Klaw, Stinging Vitriol (one
//    player for its damage and its discard). "Another" in a trigger's condition or a cost no
//    longer keeps the source from being a target, nor does "another counter" (Powerful
//    Broker). vs SIM 46 (193b442): league 2 / peer 646
//    of 10k logs change (7001 / 7002), every deck within 0.1 SE; Thanos 75 hero 18.88 vs
//    18.88 (9453).
// 48: 12 more pool cards announce their targets: Garruk (who now untaps two lands, not one),
//    Paradox Shaper, Immersturm Predator, Run Away Together, Gone Fishing (Lake-town
//    Mariners), Tomik (whose flying now reaches the target), Desperate Futurescribe, Felling
//    Blow, Twisted Fates, Way of the Warlord, Harmless Offering, Settle the Wreckage. A basic
//    or legendary land is no "nonland permanent" to sacrifice (`Perm::fits_types`). vs SIM 47
//    (b9db0fe): no log of 10k league (7001) or 10k peer (7002) games changes; Thanos 75 hero
//    18.73 vs 18.73 (9455).
// 49: a spell or ability needs a legal choice for every target it has, not only the first (CR
//    601.2c): a bite needs our creature too, Run Away Together two players' creatures,
//    Harmless Offering an opponent without hexproof. The bot counts its own creature against
//    Run Away Together. Kiora, Zimone, Null Summoner, Clash of Elements and Trickster's
//    Stratagem announce (the last one's connive counter now lands). vs SIM 48 (c20db3c):
//    league 0 / peer 272 of 10k logs change (7001 / 7002), every deck within 0.1 SE; Thanos
//    75 hero 18.68 vs 18.68 (9457).
// 50: modal ("choose one") spells and abilities choose their modes, and each mode its
//    targets, as they go on the stack (CR 601.2b-c, 603.3c; `Game::announce_modes`), 48 of
//    the pool's 49 with a targeting mode (Hawkeye's arrows are paid for as they resolve); a
//    mode reads its own words only (`SimAbility::mode_views`), so a bite needs a creature of
//    ours to be chosen; a copy keeps the modes it copies (707.10). "Target creature you
//    control fights target creature ..." announces both. A target before the text's "up to"
//    is required (Trickster's Stratagem). vs SIM 49 (4bec2d5): league 8,765 / peer 9,617 of
//    10k logs change (7001 / 7002; most only add the choice or move its line), every deck
//    within 0.25 SE; Thanos 75 hero 19.03 vs 18.98 (9459).
// 51: 22 more cards choose their targets as they go on the stack (`compile::one_card_slots`):
//    Shuri, Bilbo's Burglar's Plot, The Eagles Are Coming!, Hidetsugu's Second Rite, Cruel
//    Calculations, Sting, Vow to Erebor, Flourishing Grapple, Primal Witchstalker, Grim
//    Reaper, Construct a Cosmic Cube, Doom Reigns Supreme, Inside Information, Restorative
//    Technique, Cloak and Dagger, Heroic Feast, Divine Resilience, The Super Hero Civil War,
//    Eagle's Rescue, Abyssal Harvester (which now needs a creature card put into a graveyard
//    this turn, not just any), Fiery Annihilation and Soul-Shackled Zombie. "Return target
//    ... card from your graveyard" and "destroy target token" need one to be cast or chosen
//    (Shipwreck Dowser's trigger is removed without one), and The Vision's trigger with every
//    mode used leaves the stack (CR 603.3c-d). A spell cast as a card's second face
//    (Burglar's Plot and 13 more, such as Seed Suture) announces like any other. A creature whose
//    enters modes have no target yet is worth its body (Fateshaper Aspirant). vs SIM 50
//    (c0f81b5): league 2,067 / peer 5,509 of 10k logs change (7001 / 7002), every deck
//    within 0.4 SE; Thanos 75 hero 19.16 vs 19.18 (9463).
// 52: the last cards that chose their targets late announce them: Super-Soldier Serum, Thorin
//    (Mountain-king), Taskmaster (a creature or a card in a graveyard; not one with
//    hexproof), Uldaros Theorix and Biogenic Upgrade (the split too, CR 601.2d); Bolg's
//    damage, Thorin's and Seasoned Cryomancer's taps are reflexive triggers with their own
//    targets (CR 603.12). An Adventure that doesn't resolve goes to the graveyard, not to
//    exile (CR 608.2b, 715.3d). The bot pays no
//    ward for Taskmaster's copy. vs SIM 51 (c07aa18): 0 of 10k league and 10k peer logs
//    change (7001 / 7002; no such deck plays these cards), Thanos 75 hero 18.68 vs 18.68
//    (9465); with the cards swapped into it 11.25 vs 11.43 (9475).
// 53: a triggered ability's damage is aimed at something whenever a target is legal (CR
//    603.3d): an opponent's permanent that survives it, else one of ours, or ourselves for
//    "any target" (Bolg, Thor, The Black Arrow with every opponent out of reach). vs SIM 52
//    (c0e5e39): league 4 / peer 5 of 10k logs change (7001 / 7002), no win rate moves;
//    Thanos 75 hero 18.92 vs 18.92 (9479).
// 54: a damage trigger that must have a target may take one whose ward its controller can't
//    pay (it is countered), before one of its controller's own. "3 damage to each of up to two
//    other targets" (Drakuseth) is never aimed at a player with hexproof (CR 702.11c) and may
//    hit its source. In the Play tab only: no hexproof or already chosen player is offered for
//    damage, and divided damage may mix players and permanents (Gandalf). vs SIM 53 (ee5fb00):
//    league 6 / peer 3 of 10k logs change (7001 / 7002), no win rate moves; Thanos 75 hero
//    19.18 vs 19.18 (9483).
// 55: a forced damage trigger with only warded targets takes one whose ward its controller
//    can't pay, not one it pays for. In the Play tab only: "target creature" offers every
//    legal one (either side, a ward that can't be paid), and a spell that costs less for its
//    target (Magnificent End) keeps to that target or is cast for its full cost. vs SIM 54
//    (a9bc4dd): league 1 / peer 0 of 10k logs change (7001 / 7002), no win rate moves;
//    Thanos 75 hero 18.86 vs 18.86 (9485).
// 56: a creature that can't be targeted (hexproof, shroud) earns a bot no discount on a spell
//    that costs less for its target: Luminous Rebuke was cast at nothing. "Target creature
//    gets -4/-0" (Depower, Fleeting Distraction, Burrog Befuddler) needs a legal target. vs
//    SIM 55 (4ef8e9b): league 0 / peer 95 of 10k logs change (7001 / 7002), 88 of them only
//    in the line for a Befuddler without a target; no win rate moves by more than 0.06 SE;
//    Thanos 75 hero 18.46 vs 18.46 (9487).
// 57: a bot that must weaken a creature of its own (Fleeting Distraction with no other target)
//    takes the least valuable; a modal counterspell's counter mode needs a spell on the stack
//    (Icy Reception). vs SIM 56 (730fd8c): 0 of 10k league and 10k peer logs change (7001 /
//    7002); Thanos 75 hero 19.17 vs 19.17 (9489).
// 58: a spell cast without paying as an ability resolves needs its legal targets too (CR
//    601.2c): Etali and Cosmic Cube no longer cast a counterspell at nothing. vs SIM 57
//    (e80f1f4): league 71 / peer 87 of 10k logs change (7001 / 7002), no win rate moves by
//    more than 0.17 SE; Thanos 75 hero 19.13 vs 19.12 (9492).
// 59: a bot declines a free cast whose only targets are on the wrong side (removal with only
//    its own creatures to take); Undying Malice, Multiply by Zero and Perfected Theory need a
//    creature to target. vs SIM 58 (be46d64): league 3 / peer 1 of 10k logs change (7001 /
//    7002); Thanos 75 hero 19.74 vs 19.74 (9494).
// 60: a bot no longer picks a mode whose only target is on the wrong side when another mode
//    does something; Bolt Bend needs something on the stack to redirect. vs SIM 59 (f0a2619):
//    league 1 / peer 0 of 10k logs change (7001 / 7002: HULK SMASH!); Thanos 75 hero 18.80 vs 18.80 (9496).
// 61: four cards against their text: X for Hapatra, the Desert Fang counts the cards in the
//    graveyard, not our permanents; Wood Elves finds a Forest card, not any land; Verdant
//    Kraken's Forest Tentacles are lands that tap for {G}; Origin of the Avengers II puts a
//    Hero onto the battlefield, or else draws. A land that is a creature too now counts as a
//    creature in how strong a board looks to the bots. vs SIM 60 (ce40375): league 4,850 /
//    peer 3,504 of 10k logs change (7001 / 7002); John (Verdant Kraken) as hero +0.46 and
//    +0.74 (9503-9504), reviewer +0.78 over four seeds (9499-9502); no other deck by more
//    than 1.4 SE; Thanos 75 hero 19.34 vs 19.33 (9505).
// 62: eight cards of the wider pool against their text: Treasure, Food, Clue, Map, Blood and
//    Heartwood tokens have their artifact type, so Smaug the Magnificent counts Treasures (he
//    dealt nothing); Loot, the Nexus makes mana for each different power, not its own; Quick-Draw
//    Katana's bonus applies; Kid Loki gives hexproof to what got a counter this turn; a token
//    copy of Sphinx of False Conclusions leaves no copy; The Misty Mountains Cold counts the
//    Treasure it makes; Mild-Mannered Librarian becomes a Werewolf. vs SIM 61: 0 of 10k league
//    and 10k peer logs change (7001 / 7002).
// 63: a source of several mana of one colour pays several symbols of that colour (Gilded Lotus,
//    Kwia's Lotus tokens, Doc Samson, Loot; it paid one), and New Horizons' two mana are one
//    colour; Ramos makes two of each colour, not ten of any; Baxter Building's filter pays all
//    the symbols it can, leaving the lands for its {4}. vs SIM 62 (79e5fd8): league 2,455 /
//    peer 2,379 of 10k logs change (7001 / 7002), no deck by more than 0.92 SE; Thanos 75 hero
//    19.27 vs 19.16 (9511); Andrew 5.92 vs 5.81, Spencer 2.93 vs 2.94 (9512).
// 64: Worlds Within Worlds exiles itself; a filter (Baxter Building) pays all the symbols it can
//    in the payment planner's fallback too. vs SIM 63 (3f42d77): 0 of 10k
//    league and 10k peer logs change (7001 / 7002).
// 65: Nick Fury and Loot, Exuberant Explorer put the best card they find onto the battlefield (it
//    was a random one: "the rest on the bottom in a random order" was read as the choice). In the
//    Play tab, declining a "you may" skips only that part, and a choice of keywords is asked for.
//    vs SIM 64 (7f2eb6c): league 1,201 / peer 731 of 10k logs change (7001 / 7002), no deck by
//    more than 0.50 SE; Thanos 75 hero 19.28 vs 19.25 (9517).
// 66: Speedball's controller may choose new targets for a spell that targets him (a bot sends an
//    opponent's harmful spell at the best permanent that isn't its own). No league or peer deck
//    holds him. vs SIM 65 (c62be55): 0 of 10k league and 10k peer logs change (7001 / 7002).
// 67: Bolt Bend answers only what has one target in all (bots sent away one of two), and a spell
//    aimed at a player as it resolves, not as it is cast; Plan for All Outcomes can't choose
//    itself. No league or peer deck holds them. vs SIM 66 (2923ae3): 0 of 10k league and 10k
//    peer logs change (7001 / 7002).
// 68: Bolt Bend also answers burn and other damage, harmful Aura spells, Cloak and Dagger aimed
//    at a player alone, and what shrinks a creature's base power (Multiply by Zero); a bot keeps
//    it when the damage wouldn't kill its creature, or is 1 or 2 to its face. No league or peer
//    deck holds it. vs SIM 67 (209ba30): 0 of 10k league and
//    10k peer logs change (7001 / 7002).
// 69: A bot sends burn that would kill it elsewhere with Bolt Bend, however small; the new
//    target's ward has to be paid; "target player or planeswalker" (Boros Charm, Viashino
//    Pyromancer) may hit a planeswalker. (Drafted, but in no current list: Bolt Bend by Will,
//    Boros Charm by Spencer.)
//    vs SIM 68 (e7dc276): 0 of 10k league and 10k peer logs change (7001 / 7002).
// 70: Mostly the Play tab. Garruk, Veiled Butcher's +2 may target any creature; Burglar's Plot
//    exchanges any two permanents that share a type (two opponents' too), and nothing happens
//    with two of one player's (CR 701.12b); a spell may be cast at a creature whose ward its
//    caster can't pay. Bots: Burglar's Plot respects protection; a bot's Speedball may move it
//    onto more permanents. No league or peer deck holds them.
//    vs SIM 69 (cb757a2): 0 of 10k league and 10k peer logs change (7001 / 7002).
// 71: Rules without a test until now (cr_tests.rs). A commander's Adventure may be cast from the
//    command zone, and one of a card played from exile (`exp::CMDR_ADVENTURE` for bots: Andrew's
//    Gandalf); planeswalkers start with their printed loyalty, not a guess from their cost (The
//    Theorist, Jace Beleren 3, not 4; three Ajanis); an exiled and returned creature, and a
//    token animated the turn it is made, is summoning sick (CR 302.6); what a player who leaves
//    the game put onto the battlefield from others' graveyards is exiled (CR 800.4a); a shield
//    counter heals nothing and doesn't stop state-based actions (CR 122.1c); a planeswalker that
//    is a creature is dealt damage both ways (CR 120.3c).
//    vs SIM 70 (348bf0d): 5,113 of 10k league and 3,108 of 10k peer logs change (7001 / 7002);
//    Andrew 15.33 -> 16.16 (se 0.55), no other deck moves by more than 0.6.
// 72: The eight league opponents rebuilt from cards each player can own (trade log and pack
//    openings, research/opponent_decks_2026-12-23.md); no engine change.
// 73: Darksteel Colossus and Progenitus, on their way to a graveyard, are shuffled into their
//    owner's library even if something else would exile them (Garruk, Veiled Butcher, a finality
//    counter, Rest in Peace): the affected permanent's controller, or the card's owner, chooses
//    (CR 616.1). Play tab: Biogenic Upgrade may target any creature, one whose ward can't be
//    paid too.
//    A token copy of one is shuffled away too, so it doesn't die; one that has lost its
//    abilities goes to the graveyard.
//    vs SIM 72 (07cc412): 0 of 10k league and 23 of 10k peer logs change (7001 / 7002).
// 75: Created creature tokens have the colours their text gives them, and so has Jace (CR 111.3;
//    token_color_tests.rs): Heraldic Banner, Linden, Knight of Grace, Terminal Criticism and
//    protection count them. Mischievous Mystic's text was missing "creature": its Faerie is one.
//    vs SIM 73 (b231151d): 77 of 4k league and 168 of 4k peer logs change (7001 / 7002) by
//    colours; the Mystic's text alone makes that 643 and 459. No deck moves by more than 0.3.
// 76: Cards against their official rulings (rulings_tests.rs). A spell does all it says and is put
//    into its graveyard before state-based actions and what it set off (CR 608.2m, 704.3). The X
//    chosen, and an Adventure's own cost, count in a spell's mana value (The Scarlet Witch, Thor,
//    Ovika, Loki). What an effect puts onto the battlefield at once enters at once (Genesis Wave,
//    Supper for Spiders); a returned card has its counters and types as it enters (Thunderbolts
//    Conspiracy). Robot Domination counts cards put there together once; Head of the Hunt and
//    Necrodominance exile what dies with them; Iron Man and Avengers Assemble! remember what left;
//    Ares returns the card that died; Wolverine takes damage dealt together in full; Ultron's copy
//    enters as an artifact; Chaos Warp leaves an Aura with nothing to enchant on the library; a
//    token's mana value is 0 for Lunar Insight.
//    vs SIM 75 (8b5c1a1): 2,120 of 10k league and 5,310 of 10k peer logs change (7001 / 7002); no
//    league deck moves by more than 0.4, Thanos 75 as hero 49.52 -> 49.56 (20k paired, se 0.35).
// 78: Bots cast the creatures in their hand before their other plays of the turn
//    (`exp::CREATURES_FIRST`), and a deck whose commander has a power-up no longer puts card
//    draw first. One seat: Thanos 75 +3.9 at the realistic table, the league decks +1.5 on
//    average at league tables (`exp::ADOPTED`).
//    vs the same build with both switched off: all of 10k league and 10k peer logs change
//    (7001 / 7002; the logs also show the higher values).
// 79: A creature tapped for convoke pays for one mana of its colour too, not only {1} (CR
//    702.51a: Winter, Team Player), and one that taps for mana, or such an artifact with
//    improvise, pays once, not twice. Our own creature that can't be targeted (Progenitus)
//    isn't chosen to fight, to bite, or for Equipment or counters.
//    vs SIM 73 (b231151): 0 of 10k league and 10k peer logs change (7001 / 7002).
// 80: Second batch of rulings (rulings_marvel_tests.rs) and card texts brought up to Scryfall's:
//    Vraska's Sculpture Treasures make mana (curly quotes hid it); Glóin the Mighty and
//    Glamdring, Foe-hammer added; deathtouch damage counts only the first time it is looked at
//    (CR 704.5h); Reptil's new creature types replace Human (CR 205.1a); "enters tapped unless"
//    lands don't count lands entering with them.
//    vs SIM 76: no league deck's result changes (7001, 5k games, the logs differ only by Clash of
//    Elements' words); 1,402 of 5k peer logs change (7002), no deck by more than 0.8; Thanos 75 as
//    hero 26.41 -> 26.16 (9603, 10k paired, league and peer decks, se 0.44).
// 81: Attackers tap before an attack tax is paid (CR 508.1f, 508.1i: Propaganda, Dáin), so an
//    attacking mana creature doesn't pay for it; one with vigilance that does still attacks.
//    Play tab: teamwork, convoke and improvise offered only with something to tap for them;
//    choices and attack targets name their permanents (`Ask::Pick::perms`).
//    vs SIM 80 (22553852): 133 of 10k league and 363 of 10k peer logs change (7001 / 7002); no
//    league deck moves by more than 0.11.
// 82: Bots cast one-for-one removal after the turn's other plays and aim removal at the opponent
//    likeliest to win (`exp::REMOVAL_LAST`); a counterspell answers any spell that would take
//    the last of its holder's life (`exp::COUNTER_LETHAL`). One seat, reviewer's seeds: +0.21 on
//    average over nine decks, Thanos 75 +0.6 at the realistic table, +0.2 at the stress table
//    (`exp::ADOPTED`).
//    vs the same build with both switched off: 8,949 of 9k league and peer logs change
//    (110151-110153; the logs also show the changed worths).
// 84: "That player" is the one the trigger is about at a table of three or more: Scrawling
//    Crawler, Gideon the Oathless and Mindsparker could hurt another opponent. Elrond and Gone
//    Fishing give a stolen permanent back to its owner; whoever controls a prepared creature
//    can cast its prepare spell (the Play tab crashed on a stolen one).
//    vs SIM 82 (daa7b13b): 1,328 of 10k league and 584 of 10k peer logs change (7001 / 7002),
//    mostly Andrew's Crawler: Spencer 11.86 -> 11.30 in the league, Andrew 6.91 -> 6.08
//    against peers, no other deck by more than 0.62.
// 86: A token copy enters as the card would (CR 707.5, 714.3a): with its counters and loyalty,
//    tapped, a Saga with chapter I; copies made together don't count one another (CR 614.12a),
//    nor do a kicked Rite of Replication's five double one another (Bard made 31).
//    Bots don't destroy, exile or phase out what alone keeps them from losing (Fumigate at 0
//    life or less), unless they gain enough life by it.
//    vs SIM 84 (1cd3a32b): 13 of 4k league and 121 of 4k peer logs change (7001 / 7002), 68 of
//    them only in Rite's logged worth. No league win rate moves; one peer deck by 0.15.
// 87: A small network trained on the look-ahead's choices picks every bot's play before combat
//    (`exp::LEARNED`, learned.rs, research/ai/learned-pilot.md). One seat: Thanos 75 +2.3 at the
//    realistic and +2.4 at the stress table, the league decks +1.7 on average (`exp::ADOPTED`).
//    vs the same build with it switched off: nearly every game changes.
// 88: "Target creature you own" goes by the owner (CR 108.3): Charming Prince and The Eagles Are
//    Coming! can take one of ours back from an opponent, and can't choose one we took.
//    vs SIM 87 (47c6a546): 2 of 10k league and 113 of 10k peer logs change beside the wording of
//    Prince's log line (7001 / 7002); no league win rate moves, no peer deck's by more
//    than 0.32.
// 89: Opening hands by the league's own rule (`dig`, `db::OpeningRule::League`): everyone draws
//    ten cards once, puts any number on the bottom and draws back up to seven. The bots choose
//    by what a finished hand was worth in 500,000 games. Every game changes; with
//    `Rules::opening` on London the games are SIM 88's.
// 91: The land for the turn (`exp::TAPPED_LAND_TIMING`): one that enters tapped whenever one more
//    mana gets nothing more done this turn, whatever colours the untapped ones bring; "enters
//    tapped unless" lands judged as the table stands. One seat: Thanos 75 +1.6 at the realistic
//    and +0.8 at the stress table. With the bit off the games are SIM 89's.
// 92: Two mistakes in 91's land choice (found by its review): a creature with a power-up was counted
//    alone and with it, both at once, among what more mana does; "enters tapped unless you control
//    two or more other lands" read as tapped with exactly two lands out.
// 93: A new network for the learned pilot (`data/pilot_net.bin`; the code and its inputs are
//    unchanged), taught by who won the games it was tried in, not by the win chance two rounds on
//    alone. One seat (reviewer): Thanos 75 +1.0 at the realistic and +0.9 at the stress table,
//    league decks +0.5, unseen commanders +4.1. (90 is unused.)
// 94: A small network picks the attack (`exp::ATTACK_NET`, `data/attack_net.bin`), among the bot's own
//    and others like it. One seat (reviewer): Thanos 75 +8.5 at the realistic
//    and +4.6 at the stress table, league decks +11.3, unseen commanders +4.7
//    (research/ai/learned-attacks.md). Games last longer (13 to 15 rounds): fewer creatures die in bad
//    attacks.
// 95: Head of the Hunt makes one Wolf for a death, not one for every opposing Head (CR 616.1), and none
//    for a creature that an effect exiles outright.
// 96: A new network for the attack (`data/attack_net.bin`; the code and its inputs are unchanged),
//    taught on the first one's games and on games in which everybody attacks with it
//    (research/ai/learned-attacks.md). One seat (reviewer): Thanos 75 +2.1 at the realistic and
//    +1.7 at the stress table, league decks +2.4, unseen commanders +0.8; level with the first one
//    against bots without a network.
// 97: A small network picks the blocks (`exp::BLOCK_NET`, `data/block_net.bin`), among the bot's own and
//    others like them (research/ai/learned-blocks.md). One seat (author): Thanos 75 +2.7 at the
//    realistic and +1.3 at the stress table, league decks +1.4, unseen commanders +1.0; the same
//    with every seat on it.
pub const SIM_VERSION: u32 = 97;

pub const FILE: &str = "sim_card_values.tsv";
/// Measurements shipped with the app (across the league's decks and every archetype), so the
/// builder knows card power before the user runs any playtests. The user's own
/// measurements are added on top and replace a shipped one of the same card and deck.
pub const DEFAULT_FILE: &str = "sim_card_values_default.tsv";

/// One card measured in one deck.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Measurement {
    pub card: String,
    /// Which deck it was measured in ("Thanos, the Mad Titan", "league: Bifur, Melodic Rider").
    pub deck: String,
    /// Win-rate points over a vanilla 3-drop (1.0 = one percentage point).
    pub value: f32,
    /// Its standard error, in the same points.
    pub se: f32,
    pub games: u32,
    pub sim: u32,
    pub date: String,
}

/// A card's measured power over all the decks it was measured in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Power {
    /// Confidence-weighted mean, win-rate points over a vanilla 3-drop.
    pub value: f32,
    /// Standard error of that mean.
    pub se: f32,
    /// Decks it was measured in.
    pub decks: usize,
    /// How much it varies from deck to deck (weighted standard deviation; 0 for one deck).
    pub spread: f32,
}

impl Power {
    /// Measured in three or more decks, doing about as well in each.
    pub fn consistent(&self) -> bool {
        self.decks >= 3 && self.spread <= (0.4 * self.value.abs()).max(0.8)
    }
}

#[derive(Clone, Debug, Default)]
pub struct SimValues {
    /// The user's own measurements (saved to `FILE`).
    pub rows: Vec<Measurement>,
    /// The shipped measurements (`DEFAULT_FILE`; never saved over).
    pub shipped: Vec<Measurement>,
    power: BTreeMap<String, Power>,
    /// Each card's current measurements, by deck (for `power_for`).
    by_card: BTreeMap<String, Vec<Measurement>>,
    /// Land measurements (deck label tagged `LAND_TAG`): win-rate points over a basic, a
    /// different scale from the spells', so kept apart (`land_power`).
    lands: BTreeMap<String, Vec<Measurement>>,
    /// Only current-version rows count (`set_strict`).
    strict: bool,
    /// Each deck's current spell measurements: (sum of values, count), for `level`.
    deck_level: BTreeMap<String, (f64, u32)>,
    /// Kept by `recompute` (`stale`, `stale_note`).
    stale: Option<(usize, u32)>,
    stale_note: Option<String>,
}

/// Marks a measurement's deck label as a land measured against a basic
/// (`measure_lands`), not a spell against a vanilla 3-drop.
pub const LAND_TAG: &str = " [land vs basic]";

impl SimValues {
    /// The stored measurements (none if the file is missing or unreadable). Every tool and
    /// the app load values here, so this is where a run says on stderr, once, that it rests
    /// on stale values or reads strictly (`version_note`).
    pub fn load(dir: &Path) -> SimValues {
        let mut v = SimValues {
            rows: read_rows(&dir.join(FILE)),
            shipped: read_rows(&dir.join(DEFAULT_FILE)),
            strict: std::env::var("MSH_STRICT_VALUES").is_ok_and(|v| v == "1"),
            ..Default::default()
        };
        v.recompute();
        if v.stale.is_some() || v.strict {
            static ONCE: std::sync::Once = std::sync::Once::new();
            ONCE.call_once(|| eprintln!("card values: {}", v.version_note()));
        }
        v
    }

    /// Only the user's own file (for tools that write measurements).
    pub fn load_own(dir: &Path) -> SimValues {
        let mut v = SimValues {
            rows: read_rows(&dir.join(FILE)),
            ..Default::default()
        };
        v.recompute();
        v
    }
}

fn read_rows(path: &Path) -> Vec<Measurement> {
    let text = crate::vfs::read_to_string(path).unwrap_or_default();
    text.lines()
        .filter(|l| !l.starts_with('#') && !l.starts_with("card\t") && !l.trim().is_empty())
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            if f.len() < 7 {
                return None;
            }
            Some(Measurement {
                card: f[0].to_string(),
                deck: f[1].to_string(),
                value: f[2].parse().ok()?,
                se: f[3].parse().ok()?,
                games: f[4].parse().ok()?,
                sim: f[5].parse().ok()?,
                date: f[6].to_string(),
            })
        })
        .collect()
}

impl SimValues {
    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        let mut out = String::from(
            "# Card power measured by playtests (see src/playtest/simvalues.rs): win-rate points\n\
             # over a vanilla 3-drop, one row per card and deck. Re-measure from the app.\n\
             card\tdeck\tvalue\tse\tgames\tsim\tdate\n",
        );
        for m in &self.rows {
            out += &format!(
                "{}\t{}\t{:.3}\t{:.3}\t{}\t{}\t{}\n",
                m.card, m.deck, m.value, m.se, m.games, m.sim, m.date
            );
        }
        crate::vfs::write(dir.join(FILE), out)
    }

    /// Adds measurements, replacing any earlier one of the same card in the same deck.
    pub fn add(&mut self, new: Vec<Measurement>) {
        for m in new {
            self.rows
                .retain(|r| !(r.card == m.card && r.deck == m.deck));
            self.rows.push(m);
        }
        self.recompute();
    }

    /// A card's measured power (which measurements count: `current`).
    pub fn power(&self, card: &str) -> Option<Power> {
        self.power.get(card).copied()
    }

    /// Every measured card's power, best first.
    pub fn all(&self) -> Vec<(String, Power)> {
        let mut v: Vec<(String, Power)> = self.power.iter().map(|(k, p)| (k.clone(), *p)).collect();
        v.sort_by(|a, b| b.1.value.partial_cmp(&a.1.value).unwrap());
        v
    }

    /// The decks whose measurements are in use, and how many cards each.
    pub fn decks(&self) -> BTreeMap<String, usize> {
        let mut out = BTreeMap::new();
        for m in self.current().filter(|m| !m.deck.contains(LAND_TAG)) {
            *out.entry(m.deck.clone()).or_insert(0) += 1;
        }
        out
    }

    pub fn is_empty(&self) -> bool {
        self.power.is_empty()
    }

    /// The measurements in use: the user's, and the shipped ones they don't replace.
    ///
    /// Per card (spells and lands apart), the rows of the current simulator version when
    /// the card has any. Otherwise - unless `strict` - the rows of the newest older version
    /// it has: a card measured before a rules or bot change is still far better known than
    /// an unmeasured one, and without this every `SIM_VERSION` bump switched all values off
    /// until the re-measurement shipped (the builder benchmark fell from 25% to 12%). Such
    /// cards are reported by `stale`. Rows stamped with a later version never count.
    fn current(&self) -> impl Iterator<Item = &Measurement> {
        let key = |m: &Measurement| (m.card.clone(), m.deck.contains(LAND_TAG));
        let mut newest: BTreeMap<(String, bool), u32> = BTreeMap::new();
        for m in self.rows.iter().chain(self.shipped.iter()) {
            if m.sim == SIM_VERSION || (!self.strict && m.sim < SIM_VERSION) {
                let v = newest.entry(key(m)).or_insert(m.sim);
                *v = (*v).max(m.sim);
            }
        }
        let used = move |m: &Measurement| newest.get(&key(m)) == Some(&m.sim);
        let used2 = used.clone();
        self.rows
            .iter()
            .chain(self.shipped.iter().filter(move |s| {
                !self
                    .rows
                    .iter()
                    .any(|r| r.card == s.card && r.deck == s.deck && used2(r))
            }))
            .filter(move |m| used(m))
    }

    /// Only current-version measurements count (`true`), for research that must not mix
    /// simulators; the app's default (`false`) falls back to older ones, see `current`.
    /// `load` sets it from `MSH_STRICT_VALUES=1`.
    pub fn set_strict(&mut self, strict: bool) {
        self.strict = strict;
        self.recompute();
    }

    pub fn strict(&self) -> bool {
        self.strict
    }

    /// Cards (spells and lands) whose values in use were measured on an older simulator
    /// version, and the newest such version: what the app labels as stale.
    pub fn stale(&self) -> Option<(usize, u32)> {
        self.stale
    }

    /// One line for the app and tool output when stale values are in use (kept ready by
    /// `recompute`: the app's views ask every frame).
    pub fn stale_note(&self) -> Option<&str> {
        self.stale_note.as_deref()
    }

    /// Which values a tool's results rest on, for its output: the stale note, or that only
    /// current-version values count.
    pub fn version_note(&self) -> String {
        match self.stale_note() {
            Some(note) => note.to_string(),
            None if self.strict => format!("current simulator version only (strict, {SIM_VERSION})"),
            None => format!("current simulator version ({SIM_VERSION})"),
        }
    }

    fn find_stale(&self) -> Option<(usize, u32)> {
        let mut cards: std::collections::BTreeSet<(&str, bool)> = Default::default();
        let mut newest = 0;
        for m in self.current().filter(|m| m.sim != SIM_VERSION) {
            cards.insert((&m.card, m.deck.contains(LAND_TAG)));
            newest = newest.max(m.sim);
        }
        (!cards.is_empty()).then_some((cards.len(), newest))
    }

    fn recompute(&mut self) {
        self.stale = self.find_stale();
        self.stale_note = self.stale.map(|(n, v)| {
            format!(
                "{n} card{} use stale values (measured on simulator version {v} or older; the code is at {SIM_VERSION}): re-measure to refresh them",
                if n == 1 { "" } else { "s" }
            )
        });
        let mut by: BTreeMap<String, Vec<Measurement>> = BTreeMap::new();
        let mut lands: BTreeMap<String, Vec<Measurement>> = BTreeMap::new();
        for m in self.current() {
            let map = if m.deck.contains(LAND_TAG) {
                &mut lands
            } else {
                &mut by
            };
            map.entry(m.card.clone()).or_default().push(m.clone());
        }
        self.lands = lands;
        let mut lv: BTreeMap<String, (f64, u32)> = BTreeMap::new();
        for m in by.values().flatten() {
            let e = lv.entry(m.deck.clone()).or_default();
            e.0 += m.value as f64;
            e.1 += 1;
        }
        self.deck_level = lv;
        self.power = by
            .iter()
            .map(|(card, ms)| {
                let refs: Vec<&Measurement> = ms.iter().collect();
                (card.clone(), combine(&refs))
            })
            .collect();
        self.by_card = by;
    }

    /// The zero point a deck's values sit at: the mean measured value of every spell in the
    /// decks led by `commander` (every deck with None, or when the commander has none). A
    /// campaign's baseline sets it (a vanilla 3-drop, or the average of a few typical cards),
    /// so a level a card must clear is meant above this, not above zero (12 Dec, PR 109
    /// review: the 75-card campaign's Thanos values sat 0.25 lower than the older ones).
    pub fn level(&self, commander: Option<&str>) -> f32 {
        let pick = |own: bool| {
            let (s, n) = self
                .deck_level
                .iter()
                .filter(|(d, _)| !own || commander.is_some_and(|c| d.contains(c)))
                .fold((0.0, 0), |(s, n), (_, (ds, dn))| (s + ds, n + dn));
            (n > 0).then(|| (s / n as f64) as f32)
        };
        pick(true).or_else(|| pick(false)).unwrap_or(0.0)
    }

    /// A land's measured worth over a basic (`measure_lands`) for a deck led by `commander`:
    /// that commander's measurements when there are any, else every deck's.
    pub fn land_power(&self, card: &str, commander: Option<&str>) -> Option<Power> {
        let ms = self.lands.get(card)?;
        let own: Vec<&Measurement> = ms
            .iter()
            .filter(|m| commander.is_some_and(|c| m.deck.contains(c)))
            .collect();
        let use_: Vec<&Measurement> = if own.is_empty() {
            ms.iter().collect()
        } else {
            own
        };
        Some(combine(&use_))
    }

    /// `land_power` from `commander`'s own decks only: another deck's colours say little
    /// about what a land is worth in this one.
    pub fn own_land_power(&self, card: &str, commander: Option<&str>) -> Option<Power> {
        let c = commander?;
        let own: Vec<&Measurement> =
            self.lands.get(card)?.iter().filter(|m| m.deck.contains(c)).collect();
        (!own.is_empty()).then(|| combine(&own))
    }

    /// A card's power for a deck led by `commander`: the measurements in decks with that
    /// commander lead, and the other decks' pull them only as far as the card's value
    /// really varies from deck to deck (a random-effects estimate of that variation). With
    /// no measurement for this commander, the random-effects mean over all decks, whose
    /// error includes that variation. Pooling every deck as if it measured the same thing
    /// let Tatyova's +0.4 drag Beorn's Hospitality (+1.96 and +1.55 in the Thanos lists)
    /// down and Black Widow's +2.3 lift Rage into the Valley (1 Dec).
    pub fn power_for(&self, card: &str, commander: Option<&str>) -> Option<Power> {
        self.power_for_within(card, commander, -OWN_SE_MAX)
    }

    /// `power_for` with another limit on how imprecise a commander's own measurements may be
    /// and still lead. `own_se_max` at or above zero: each own row must be within it on its
    /// own. Below zero: the limit (its absolute value) is on the commander's rows pooled, so
    /// three decks at +/-0.9 (+/-0.5 together) lead and one deck at +/-0.9 doesn't.
    pub fn power_for_within(
        &self,
        card: &str,
        commander: Option<&str>,
        own_se_max: f32,
    ) -> Option<Power> {
        let ms = self.by_card.get(card)?;
        let all: Vec<&Measurement> = ms.iter().collect();
        let (mu, se_mu, tau2) = random_effects(&all);
        // Only precise own measurements lead: the league decks' own rows (1,500 games, about
        // +/-1 each) cost 0.9 points on the benchmark when they did; the owner's lists'
        // (+/-0.4) gained (1 Dec).
        let pooled_limit = own_se_max < 0.0;
        let mut own: Vec<&Measurement> = match commander {
            Some(c) => ms
                .iter()
                .filter(|m| m.deck.contains(c) && (pooled_limit || m.se <= own_se_max))
                .collect(),
            None => Vec::new(),
        };
        if pooled_limit && !own.is_empty() && combine(&own).se > -own_se_max {
            own.clear();
        }
        let base = self.power.get(card).copied()?;
        // No measurement with this commander: the pooled value as before. (The random-effects
        // mean, whose wider error made the builder trust measurements less for every
        // commander without rows of its own, lost 2.3 points on the benchmark, 1 Dec.)
        if own.is_empty() {
            return Some(base);
        }
        let o = combine(&own);
        // The other decks as a prior centred on the mean, as wide as the true variation.
        let prior_var = tau2 + se_mu * se_mu;
        let (wo, wp) = (1.0 / o.se.max(0.05).powi(2), 1.0 / prior_var.max(1e-4));
        Some(Power {
            value: (o.value * wo + mu * wp) / (wo + wp),
            se: (1.0 / (wo + wp)).sqrt(),
            ..base
        })
    }
}

/// The largest standard error the deck's own commander's measurements, pooled, may have and
/// still lead that card's value (`SimValues::power_for`; since 6 Dec pooled, so the three
/// Thanos decks at about +/-0.9 each, +/-0.5 together, lead where one deck at +/-0.9 does
/// not). Builder benchmark on the version-14 values, four seeds: only Thanos builds change,
/// +7.6 / +3.1 / +5.2 / +0.8 and -2.7 (`research/data/builder_bench_v14/rule16384_*`).
pub const OWN_SE_MAX: f32 = 0.6;

/// Random-effects mean over decks (DerSimonian-Laird): (mean, its standard error,
/// between-deck variance tau^2).
fn random_effects(ms: &[&Measurement]) -> (f32, f32, f32) {
    let w: Vec<f32> = ms.iter().map(|m| 1.0 / m.se.max(0.05).powi(2)).collect();
    let sw: f32 = w.iter().sum();
    let mean = ms.iter().zip(&w).map(|(m, w)| m.value * w).sum::<f32>() / sw;
    let q: f32 = ms
        .iter()
        .zip(&w)
        .map(|(m, w)| w * (m.value - mean).powi(2))
        .sum();
    let k = ms.len() as f32;
    let c = sw - w.iter().map(|x| x * x).sum::<f32>() / sw;
    let tau2 = if k > 1.0 && c > 0.0 {
        ((q - (k - 1.0)) / c).max(0.0)
    } else {
        0.0
    };
    let wr: Vec<f32> = ms
        .iter()
        .map(|m| 1.0 / (m.se.max(0.05).powi(2) + tau2))
        .collect();
    let swr: f32 = wr.iter().sum();
    let mr = ms.iter().zip(&wr).map(|(m, w)| m.value * w).sum::<f32>() / swr;
    (mr, (1.0 / swr).sqrt(), tau2)
}

/// Inverse-variance mean over decks, with the between-deck spread.
fn combine(ms: &[&Measurement]) -> Power {
    let w: Vec<f32> = ms.iter().map(|m| 1.0 / m.se.max(0.05).powi(2)).collect();
    let sw: f32 = w.iter().sum();
    let mean = ms.iter().zip(&w).map(|(m, w)| m.value * w).sum::<f32>() / sw;
    let var = ms
        .iter()
        .zip(&w)
        .map(|(m, w)| w * (m.value - mean).powi(2))
        .sum::<f32>()
        / sw;
    Power {
        value: mean,
        se: (1.0 / sw).sqrt(),
        decks: ms.len(),
        spread: if ms.len() > 1 { var.sqrt() } else { 0.0 },
    }
}

/// A colourless vanilla N/N for {N} (N = 1..7): the neutral stand-in a card is measured
/// against.
pub fn vanilla(mv: u32) -> Card {
    let mv = mv.clamp(1, 7);
    Card {
        name: format!("Vanilla {}/{} for {{{}}}", mv, mv, mv),
        mana_cost: format!("{{{}}}", mv),
        cmc: mv as f32,
        type_line: "Artifact Creature — Construct".into(),
        power: Some(mv.to_string()),
        toughness: Some(mv.to_string()),
        rarity: "common".into(),
        confidence: "verified".into(),
        ..Default::default()
    }
}

/// Measures every spell of `deck` (against a vanilla stand-in of its mana value), and each
/// of `extra` (cards not in the deck, played in place of one of its 3-ish-mana spells), on
/// `games` paired games against `opponents`. `deck_name` labels the measurements.
#[allow(clippy::too_many_arguments)]
pub fn measure(
    deck_name: &str,
    deck: &Prepared,
    extra: &[&Card],
    opponents: &[Prepared],
    rules: &Rules,
    games: u32,
    seed: u64,
    done: &AtomicUsize,
    cancel: &AtomicBool,
) -> Vec<Measurement> {
    measure_opts(
        deck_name,
        deck,
        extra,
        opponents,
        rules,
        games,
        seed,
        done,
        cancel,
        &|_| true,
    )
}

/// `measure`, with only the deck's own spells that `own` accepts (by card name) measured:
/// the others are not played at all. Every variant plays each numbered game on its own, so
/// the values of the cards that are measured are exactly those `measure` gives.
#[allow(clippy::too_many_arguments)]
pub fn measure_opts(
    deck_name: &str,
    deck: &Prepared,
    extra: &[&Card],
    opponents: &[Prepared],
    rules: &Rules,
    games: u32,
    seed: u64,
    done: &AtomicUsize,
    cancel: &AtomicBool,
    own: &dyn Fn(&str) -> bool,
) -> Vec<Measurement> {
    // The deck's spells, once each (by card index), and the slot an outside card goes in.
    let mut spells: Vec<u16> = Vec::new();
    for i in 0..deck.library_len() {
        let idx = deck.library_card(i);
        let c = &deck.cards[idx as usize];
        if !c.is(T_LAND) && !spells.contains(&idx) {
            spells.push(idx);
        }
    }
    let Some(&slot) = spells
        .iter()
        .min_by_key(|&&i| (deck.cards[i as usize].mv as i32 - 3).abs())
    else {
        return Vec::new();
    };
    // Variants: 0 the deck; 1..=7 the slot as an N-mana stand-in; then each deck spell as
    // its stand-in; then each outside card in the slot.
    let mut variants: Vec<Prepared> = (1..=7u32)
        .map(|mv| deck.with_swaps(&[(slot, compile(&vanilla(mv)))]))
        .collect();
    let own_spells: Vec<u16> = spells
        .iter()
        .copied()
        .filter(|&i| own(&deck.cards[i as usize].name))
        .collect();
    for &i in &own_spells {
        let mv = deck.cards[i as usize].mv as u32;
        variants.push(deck.with_swaps(&[(i, compile(&vanilla(mv)))]));
    }
    for c in extra {
        variants.push(deck.with_swaps(&[(slot, compile(c))]));
    }
    let mut all: Vec<&Prepared> = vec![deck];
    all.extend(variants.iter());
    let o = play_all(&all, opponents, rules, games, seed, done, cancel);
    if cancel.load(std::sync::atomic::Ordering::Relaxed) {
        return Vec::new();
    }
    let van = |mv: u32| mv.clamp(1, 7) as usize;
    let date = crate::ratings::today();
    let mut out = Vec::new();
    for (k, &i) in own_spells.iter().enumerate() {
        let c = &deck.cards[i as usize];
        let mv = c.mv as u32;
        // (deck - deck with the stand-in) + (the stand-in over a vanilla 3-drop)
        let vv = o.diff(0, 8 + k);
        let shift = o.diff(van(mv), van(3));
        out.push(Measurement {
            card: c.name.clone(),
            deck: deck_name.to_string(),
            value: (vv.gain + shift.gain) * 100.0,
            se: (vv.stderr.powi(2) + shift.stderr.powi(2)).sqrt() * 100.0,
            games,
            sim: SIM_VERSION,
            date: date.clone(),
        });
    }
    for (k, c) in extra.iter().enumerate() {
        let m = o.diff(8 + own_spells.len() + k, van(3));
        out.push(Measurement {
            card: c.name.clone(),
            deck: deck_name.to_string(),
            value: m.gain * 100.0,
            se: m.stderr * 100.0,
            games,
            sim: SIM_VERSION,
            date: date.clone(),
        });
    }
    out
}

/// `measure_opts` against typical cards instead of vanilla stand-ins: `typical[m - 1]` holds
/// a few real cards of mana value m (1..=7) that the deck could play. A deck spell is valued
/// as (deck - the deck with each typical card of its cost in its place, averaged) plus (the
/// slot holding a typical card of that cost over one of 3 mana, averaged); an outside card
/// as the slot holding it over the slot holding a typical 3-drop, averaged. So values read
/// as win-rate points over an average 3-drop of the deck's colours, and the cost curve is
/// that of real cards rather than of vanilla bodies. An empty bucket falls back to the
/// vanilla stand-in of that cost; with every bucket empty this is `measure_opts`. The se is
/// that of the whole contrast over the shared games (`measure_opts` adds its two terms' as
/// if independent).
#[allow(clippy::too_many_arguments)]
pub fn measure_typical(
    deck_name: &str,
    deck: &Prepared,
    extra: &[&Card],
    opponents: &[Prepared],
    rules: &Rules,
    games: u32,
    seed: u64,
    done: &AtomicUsize,
    cancel: &AtomicBool,
    own: &dyn Fn(&str) -> bool,
    typical: &[Vec<Card>],
) -> Vec<Measurement> {
    if typical.iter().all(|b| b.is_empty()) {
        return measure_opts(
            deck_name, deck, extra, opponents, rules, games, seed, done, cancel, own,
        );
    }
    let bucket = |mv: u32| -> Vec<Card> {
        let m = mv.clamp(1, 7) as usize;
        match typical.get(m - 1) {
            Some(b) if !b.is_empty() => b.clone(),
            _ => vec![vanilla(m as u32)],
        }
    };
    let mut spells: Vec<u16> = Vec::new();
    for i in 0..deck.library_len() {
        let idx = deck.library_card(i);
        let c = &deck.cards[idx as usize];
        if !c.is(T_LAND) && !spells.contains(&idx) {
            spells.push(idx);
        }
    }
    let Some(&slot) = spells
        .iter()
        .min_by_key(|&&i| (deck.cards[i as usize].mv as i32 - 3).abs())
    else {
        return Vec::new();
    };
    let own_spells: Vec<u16> = spells
        .iter()
        .copied()
        .filter(|&i| own(&deck.cards[i as usize].name))
        .collect();
    // Index 0 is the deck; variants follow from 1.
    let mut variants: Vec<Prepared> = Vec::new();
    // The slot as each typical card of cost m: needed for m = 3 always, and for the costs
    // of the own spells measured.
    let mut costs: Vec<u32> = vec![3];
    for &i in &own_spells {
        let m = (deck.cards[i as usize].mv as u32).clamp(1, 7);
        if !costs.contains(&m) {
            costs.push(m);
        }
    }
    let mut slot_idx: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for &m in &costs {
        for b in bucket(m) {
            variants.push(deck.with_swaps(&[(slot, compile(&b))]));
            slot_idx.entry(m).or_default().push(variants.len());
        }
    }
    let mut own_idx: Vec<Vec<usize>> = Vec::new();
    for &i in &own_spells {
        let c = &deck.cards[i as usize];
        let mut ix = Vec::new();
        for b in bucket(c.mv as u32).iter().filter(|b| b.name != c.name) {
            variants.push(deck.with_swaps(&[(i, compile(b))]));
            ix.push(variants.len());
        }
        if ix.is_empty() {
            variants.push(deck.with_swaps(&[(i, compile(&vanilla(c.mv as u32)))]));
            ix.push(variants.len());
        }
        own_idx.push(ix);
    }
    let extra_start = variants.len() + 1;
    for c in extra {
        variants.push(deck.with_swaps(&[(slot, compile(c))]));
    }
    let mut all: Vec<&Prepared> = vec![deck];
    all.extend(variants.iter());
    let o = play_all(&all, opponents, rules, games, seed, done, cancel);
    if cancel.load(std::sync::atomic::Ordering::Relaxed) {
        return Vec::new();
    }
    let avg = |ix: &[usize], w: f64, terms: &mut Vec<(usize, f64)>| {
        for &d in ix {
            terms.push((d, w / ix.len() as f64));
        }
    };
    let date = crate::ratings::today();
    let mut out = Vec::new();
    let base3 = &slot_idx[&3];
    for (k, &i) in own_spells.iter().enumerate() {
        let c = &deck.cards[i as usize];
        let m = (c.mv as u32).clamp(1, 7);
        let mut terms = vec![(0usize, 1.0f64)];
        avg(&own_idx[k], -1.0, &mut terms);
        avg(&slot_idx[&m], 1.0, &mut terms);
        avg(base3, -1.0, &mut terms);
        let r = o.contrast(&terms);
        out.push(Measurement {
            card: c.name.clone(),
            deck: deck_name.to_string(),
            value: r.gain * 100.0,
            se: r.stderr * 100.0,
            games,
            sim: SIM_VERSION,
            date: date.clone(),
        });
    }
    for (k, c) in extra.iter().enumerate() {
        let mut terms = vec![(extra_start + k, 1.0f64)];
        avg(base3, -1.0, &mut terms);
        let r = o.contrast(&terms);
        out.push(Measurement {
            card: c.name.clone(),
            deck: deck_name.to_string(),
            value: r.gain * 100.0,
            se: r.stderr * 100.0,
            games,
            sim: SIM_VERSION,
            date: date.clone(),
        });
    }
    out
}

/// Measures nonbasic lands against a basic: each nonbasic land in `deck` is played against
/// the deck with its most common basic in that slot, and each of `outside` (lands not in the
/// deck) in place of one copy of that basic. The value is win-rate points over that basic
/// (not over a vanilla 3-drop: lands are only compared with lands). Empty when the deck has
/// no basic land.
#[allow(clippy::too_many_arguments)]
pub fn measure_lands(
    deck_name: &str,
    deck: &Prepared,
    outside: &[&Card],
    opponents: &[Prepared],
    rules: &Rules,
    games: u32,
    seed: u64,
    done: &AtomicUsize,
    cancel: &AtomicBool,
) -> Vec<Measurement> {
    let mut lands: Vec<u16> = Vec::new();
    for i in 0..deck.library_len() {
        let idx = deck.library_card(i);
        if deck.cards[idx as usize].is(T_LAND) && !lands.contains(&idx) {
            lands.push(idx);
        }
    }
    let is_basic = |i: u16| {
        let n = deck.cards[i as usize].name.as_str();
        matches!(
            n,
            "Plains" | "Island" | "Swamp" | "Mountain" | "Forest" | "Wastes"
        ) || n.starts_with("Snow-Covered ")
    };
    let Some(&basic) = lands
        .iter()
        .filter(|&&i| is_basic(i))
        .max_by_key(|&&i| deck.copies(i))
    else {
        return Vec::new();
    };
    let basic_card = deck.cards[basic as usize].clone();
    let inside: Vec<u16> = lands.iter().copied().filter(|&i| !is_basic(i)).collect();
    let mut variants: Vec<Prepared> = inside
        .iter()
        .map(|&i| deck.with_swaps(&[(i, basic_card.clone())]))
        .collect();
    for c in outside {
        variants.push(deck.with_swaps(&[(basic, compile(c))]));
    }
    let mut all: Vec<&Prepared> = vec![deck];
    all.extend(variants.iter());
    let o = play_all(&all, opponents, rules, games, seed, done, cancel);
    if cancel.load(std::sync::atomic::Ordering::Relaxed) {
        return Vec::new();
    }
    let date = crate::ratings::today();
    let row = |card: &str, gain: f32, se: f32| Measurement {
        card: card.to_string(),
        deck: format!("{}{}", deck_name, LAND_TAG),
        value: gain * 100.0,
        se: se * 100.0,
        games,
        sim: SIM_VERSION,
        date: date.clone(),
    };
    let mut out = Vec::new();
    for (k, &i) in inside.iter().enumerate() {
        // The deck as it is over the deck with the basic in this land's slot.
        let d = o.diff(0, 1 + k);
        out.push(row(&deck.cards[i as usize].name, d.gain, d.stderr));
    }
    for (k, c) in outside.iter().enumerate() {
        let d = o.diff(1 + inside.len() + k, 0);
        out.push(row(&c.name, d.gain, d.stderr));
    }
    out
}

/// How many deck-games `measure` plays (for progress bars).
pub fn measure_size(deck: &Prepared, extra: usize, games: u32) -> usize {
    let mut seen: Vec<u16> = Vec::new();
    for i in 0..deck.library_len() {
        let idx = deck.library_card(i);
        if !deck.cards[idx as usize].is(T_LAND) && !seen.contains(&idx) {
            seen.push(idx);
        }
    }
    (1 + 7 + seen.len() + extra) * games as usize
}

/// Measures the cards of every league opponent's deck, each against the others: a card's
/// power across a variety of decks and commanders.
pub fn measure_league(
    gauntlet: &[Prepared],
    rules: &Rules,
    games: u32,
    seed: u64,
    done: &AtomicUsize,
    cancel: &AtomicBool,
) -> Vec<Measurement> {
    let mut out = Vec::new();
    for (i, d) in gauntlet.iter().enumerate() {
        if cancel.load(std::sync::atomic::Ordering::Relaxed) {
            break;
        }
        let others: Vec<Prepared> = gauntlet
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .map(|(_, p)| p.with_swaps(&[]))
            .collect();
        let name = format!("league: {}", d.commanders_names().join(" + "));
        out.extend(measure(
            &name,
            d,
            &[],
            &others,
            rules,
            games,
            seed ^ (i as u64 * 7919),
            done,
            cancel,
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With one vanilla stand-in per cost as the "typical" cards, `measure_typical` is the
    /// vanilla measure exactly (same games, same contrasts).
    #[test]
    fn typical_baseline_of_vanillas_is_the_vanilla_measure() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data");
        let db = crate::db::CardDb::load(&dir.join("cards.json")).unwrap();
        let rules = Rules::default();
        let peers = crate::table::peer_field(&db, &rules);
        let (deck, opps) = (&peers[0], &peers[1..4]);
        let names: Vec<String> = (0..deck.library_len())
            .map(|i| &deck.cards[deck.library_card(i) as usize])
            .filter(|c| !c.is(T_LAND))
            .map(|c| c.name.clone())
            .take(3)
            .collect();
        let own = |n: &str| names.iter().any(|x| x == n);
        let extra = db.get("Pet Avengers").unwrap();
        let (done, cancel) = (AtomicUsize::new(0), AtomicBool::new(false));
        let run = |typical: &[Vec<Card>]| {
            measure_typical(
                "t",
                deck,
                &[extra],
                opps,
                &rules,
                40,
                5,
                &done,
                &cancel,
                &own,
                typical,
            )
        };
        let old = measure_opts(
            "t",
            deck,
            &[extra],
            opps,
            &rules,
            40,
            5,
            &done,
            &cancel,
            &own,
        );
        let vanillas: Vec<Vec<Card>> = (1..=7).map(|m| vec![vanilla(m)]).collect();
        let same = run(&vanillas);
        assert_eq!(old.len(), 4);
        for (a, b) in old.iter().zip(&same) {
            assert_eq!(a.card, b.card);
            assert!(
                (a.value - b.value).abs() < 1e-3,
                "{}: {} vs {}",
                a.card,
                a.value,
                b.value
            );
            // The se differs for own spells: `measure_opts` adds its two terms as if they were
            // independent, the contrast counts their shared games once.
            assert!(b.se > 0.0);
        }
        // Each measurement carries the day it was taken: a run that crosses midnight UTC
        // dates the two sides differently (CI, 18 Dec), so compare them without the date.
        let undated = |v: Vec<Measurement>| -> Vec<Measurement> {
            v.into_iter()
                .map(|m| Measurement {
                    date: String::new(),
                    ..m
                })
                .collect()
        };
        assert_eq!(undated(run(&vec![Vec::new(); 7])), undated(old));
        // Split over 3 web workers (`lab::farm`): the same measurements.
        let farmed = crate::playtest::lab::farm::simulate(3, || {
            let (done, cancel) = (AtomicUsize::new(0), AtomicBool::new(false));
            measure_typical("t", deck, &[extra], opps, &rules, 40, 5, &done, &cancel, &own, &vanillas)
        });
        assert_eq!(undated(farmed), undated(same));
    }

    fn m(card: &str, deck: &str, value: f32, se: f32) -> Measurement {
        Measurement {
            card: card.into(),
            deck: deck.into(),
            value,
            se,
            games: 1000,
            sim: SIM_VERSION,
            date: "2026-11-05".into(),
        }
    }

    #[test]
    fn power_is_the_weighted_mean_over_decks() {
        let mut v = SimValues::default();
        v.add(vec![
            m("Sol Ring", "a", 5.0, 0.5),
            m("Sol Ring", "b", 4.0, 0.5),
            m("Sol Ring", "c", 4.5, 0.5),
            m("Truck Toss", "a", -0.3, 0.3),
        ]);
        let p = v.power("Sol Ring").unwrap();
        assert!((p.value - 4.5).abs() < 1e-4);
        assert_eq!(p.decks, 3);
        assert!(p.consistent());
        assert!(p.se < 0.5, "three decks pin it down better than one");
        assert!(!v.power("Truck Toss").unwrap().consistent(), "one deck");
        // A re-measure replaces the same card in the same deck.
        v.add(vec![m("Sol Ring", "a", 6.0, 0.5)]);
        assert_eq!(v.power("Sol Ring").unwrap().decks, 3);
        // A later simulator version doesn't count.
        let mut old = m("Ramos, Dragon Engine", "a", 3.0, 0.3);
        old.sim = SIM_VERSION + 100;
        v.add(vec![old]);
        assert!(v.power("Ramos, Dragon Engine").is_none());
        assert!(v.stale().is_none());
    }

    #[test]
    fn older_values_are_a_labelled_fallback_per_card() {
        let old = |card: &str, deck: &str, value: f32, sim: u32| Measurement {
            sim,
            ..m(card, deck, value, 0.5)
        };
        let mut v = SimValues {
            shipped: vec![
                old("Sol Ring", "a", 5.0, SIM_VERSION - 2),
                old("Sol Ring", "b", 9.0, SIM_VERSION - 3),
                old("Truck Toss", "a", -1.0, SIM_VERSION - 2),
                old("Command Tower", &format!("a{LAND_TAG}"), 1.0, SIM_VERSION - 1),
            ],
            ..Default::default()
        };
        v.recompute();
        // Nothing current: each card's newest older version is used, and said to be stale.
        assert_eq!(v.power("Sol Ring").unwrap().decks, 1, "only its newest version");
        assert!((v.power("Sol Ring").unwrap().value - 5.0).abs() < 1e-4);
        assert!(v.land_power("Command Tower", None).is_some());
        assert_eq!(v.stale(), Some((3, SIM_VERSION - 1)));
        assert!(v.stale_note().unwrap().contains("stale"));
        // A current measurement of one card replaces that card's old rows, not the others'.
        v.add(vec![m("Sol Ring", "c", 3.0, 0.5)]);
        let p = v.power("Sol Ring").unwrap();
        assert!((p.value - 3.0).abs() < 1e-4 && p.decks == 1);
        assert!(v.power("Truck Toss").is_some());
        assert_eq!(v.stale().unwrap().0, 2);
        // Strict: current rows only.
        v.set_strict(true);
        assert!(v.power("Sol Ring").is_some());
        assert!(v.power("Truck Toss").is_none());
        assert!(v.land_power("Command Tower", None).is_none());
        assert!(v.stale().is_none());
    }

    #[test]
    fn values_survive_a_save_and_load() {
        let dir = std::env::temp_dir().join(format!("simvalues-{}", std::process::id()));
        crate::vfs::create_dir_all(&dir).unwrap();
        let mut v = SimValues::default();
        v.add(vec![
            m("Sol Ring", "a", 5.0, 0.5),
            m("Hero's Downfall", "b", 0.4, 0.3),
        ]);
        v.save(&dir).unwrap();
        let back = SimValues::load(&dir);
        assert_eq!(back.rows.len(), 2);
        assert_eq!(back.power("Sol Ring"), v.power("Sol Ring"));
        crate::vfs::remove_dir_all(&dir).ok();
    }
}

/// What `measure_pool` will measure: the deck, the owned spells inside the commander's colour
/// identity that aren't in it, and (with `league`) every league opponent's deck.
pub struct PoolJob {
    pub deck_name: String,
    pub deck: Prepared,
    pub extra: Vec<Card>,
    pub opponents: Vec<Prepared>,
    /// The real next-table decks (30% of each value, as the optimiser scores decks);
    /// empty when no table is set up.
    pub table: Vec<Prepared>,
    pub league: bool,
    pub games: u32,
    /// Mixed into every game seed: 0 (the default) replays the standard games, another
    /// value plays a fresh set to pool with them.
    pub seed: u64,
}

impl PoolJob {
    pub fn new(
        deck: &crate::deck::Deck,
        db: &crate::db::CardDb,
        coll: &crate::db::Collection,
        rules: &Rules,
        games: u32,
        league: bool,
    ) -> PoolJob {
        let identity = deck.identity(db);
        let mut extra: Vec<Card> = Vec::new();
        for name in coll.counts.keys() {
            let Some(c) = db.get(name) else { continue };
            if c.is_land()
                || deck.count_of(&c.name) > 0
                || deck.commander.as_deref() == Some(c.name.as_str())
                || extra.iter().any(|e| e.name == c.name)
                || identity.is_some_and(|id| !c.identity().is_subset_of(id))
            {
                continue;
            }
            extra.push(c.clone());
        }
        PoolJob {
            deck_name: deck
                .commanders()
                .iter()
                .map(|s| s.as_str())
                .collect::<Vec<_>>()
                .join(" + "),
            deck: Prepared::new(deck, db),
            extra,
            opponents: crate::table::peer_field(db, rules),
            table: rules
                .data_dir
                .as_ref()
                .map(|d| crate::table::gauntlet(&crate::table::Table::load(d), db))
                .unwrap_or_default(),
            league,
            games,
            seed: 0,
        }
    }

    /// Deck-games the whole job plays (for a progress bar).
    pub fn size(&self) -> usize {
        let mut n = measure_size(&self.deck, self.extra.len(), self.games)
            * if self.table.is_empty() { 1 } else { 2 };
        if self.league {
            let g = (self.games / 2).max(500);
            n += self
                .opponents
                .iter()
                .map(|d| measure_size(d, 0, g))
                .sum::<usize>();
        }
        n
    }

    pub fn run(&self, rules: &Rules, done: &AtomicUsize, cancel: &AtomicBool) -> Vec<Measurement> {
        let extra: Vec<&Card> = self.extra.iter().collect();
        let mut out = measure(
            &self.deck_name,
            &self.deck,
            &extra,
            &self.opponents,
            rules,
            self.games,
            0x5EED_CA2D ^ self.seed,
            done,
            cancel,
        );
        // The same referee as every deck test: the real table 30%, the peer field 70%.
        if !self.table.is_empty() && !cancel.load(std::sync::atomic::Ordering::Relaxed) {
            let t = measure(
                &self.deck_name,
                &self.deck,
                &extra,
                &self.table,
                rules,
                self.games,
                0x7AB1_E5ED ^ self.seed,
                done,
                cancel,
            );
            let w = crate::optimize::DEFAULT_TABLE_WEIGHT;
            for m in out.iter_mut() {
                if let Some(x) = t.iter().find(|x| x.card == m.card) {
                    m.value = w * x.value + (1.0 - w) * m.value;
                    m.se = ((w * x.se).powi(2) + ((1.0 - w) * m.se).powi(2)).sqrt();
                    m.games += x.games;
                }
            }
        }
        if self.league && !cancel.load(std::sync::atomic::Ordering::Relaxed) {
            let g = (self.games / 2).max(500);
            out.extend(measure_league(
                &self.opponents,
                rules,
                g,
                0x1EA6 ^ self.seed,
                done,
                cancel,
            ));
        }
        out
    }
}

#[cfg(test)]
mod shipped_tests {
    use super::*;

    fn row(card: &str, deck: &str, value: f32) -> String {
        format!(
            "{}\t{}\t{:.3}\t1.000\t1000\t{}\t2026-11-18\n",
            card, deck, value, SIM_VERSION
        )
    }

    #[test]
    fn own_measurements_replace_shipped_ones_and_only_own_are_saved() {
        let dir = std::env::temp_dir().join(format!("msh_simvalues_{}", std::process::id()));
        let _ = crate::vfs::create_dir_all(&dir);
        let head = "card\tdeck\tvalue\tse\tgames\tsim\tdate\n";
        crate::vfs::write(
            dir.join(DEFAULT_FILE),
            format!(
                "{}{}{}",
                head,
                row("Sol Ring", "A", 6.0),
                row("Opt", "A", 1.0)
            ),
        )
        .unwrap();
        crate::vfs::write(
            dir.join(FILE),
            format!("{}{}", head, row("Sol Ring", "A", 2.0)),
        )
        .unwrap();
        let v = SimValues::load(&dir);
        // The user's Sol Ring in deck A replaces the shipped one; Opt comes from the shipped file.
        assert!((v.power("Sol Ring").unwrap().value - 2.0).abs() < 1e-3);
        assert!((v.power("Opt").unwrap().value - 1.0).abs() < 1e-3);
        v.save(&dir).unwrap();
        let own = crate::vfs::read_to_string(dir.join(FILE)).unwrap();
        assert!(own.contains("Sol Ring") && !own.contains("Opt"));
        let _ = crate::vfs::remove_dir_all(&dir);
    }

    #[test]
    fn land_measurements_stay_apart_from_spell_values() {
        let m = |card: &str, deck: &str, value: f32| Measurement {
            card: card.into(),
            deck: deck.into(),
            value,
            se: 0.25,
            games: 24000,
            sim: SIM_VERSION,
            date: "2026-12-02".into(),
        };
        let mut v = SimValues::default();
        v.add(vec![
            m(
                "Command Tower",
                &format!("Thanos, the Mad Titan (S5){}", LAND_TAG),
                1.0,
            ),
            m(
                "Command Tower",
                &format!("Smaug, Wicked Worm{}", LAND_TAG),
                -1.0,
            ),
            m("Opt", "Thanos, the Mad Titan (S5)", 0.5),
        ]);
        assert!(v.power("Command Tower").is_none());
        assert!(v.decks().keys().all(|d| !d.contains(LAND_TAG)));
        let own = v
            .land_power("Command Tower", Some("Thanos, the Mad Titan"))
            .unwrap();
        assert!((own.value - 1.0).abs() < 1e-3);
        let any = v.land_power("Command Tower", Some("Nobody")).unwrap();
        assert!(any.value.abs() < 1e-3);
        assert!(v.power("Opt").is_some());
    }

    #[test]
    fn deck_aware_power_leads_with_the_commanders_own_measurements() {
        let m = |deck: &str, value: f32, se: f32| Measurement {
            card: "Beorn's Hospitality".into(),
            deck: deck.into(),
            value,
            se,
            games: 4000,
            sim: SIM_VERSION,
            date: "2026-12-01".into(),
        };
        let mut v = SimValues::default();
        v.add(vec![
            m("Tatyova, Benthic Druid (Drake)", -2.0, 0.3),
            m("league: Black Widow, Double Agent", -1.5, 0.3),
            m("Thanos, the Mad Titan (Session 5 list and pool)", 2.0, 0.3),
            m("Thanos, the Mad Titan (Session 6 list and pool)", 1.8, 0.3),
        ]);
        let pooled = v.power("Beorn's Hospitality").unwrap();
        let thanos = v
            .power_for("Beorn's Hospitality", Some("Thanos, the Mad Titan"))
            .unwrap();
        let other = v.power_for("Beorn's Hospitality", Some("Smaug")).unwrap();
        // The decks disagree a lot, so Thanos's own rows lead; a commander with no rows of
        // its own gets the pooled value.
        assert!(thanos.value > 1.5, "{:?}", thanos);
        assert!(pooled.value < 0.5, "{:?}", pooled);
        assert_eq!(other, pooled);
        // Decks that agree: the deck-aware value stays with the pooled one.
        let mut same = SimValues::default();
        same.add(vec![
            m("Tatyova, Benthic Druid (Drake)", 1.0, 0.3),
            m("Thanos, the Mad Titan (Session 5 list and pool)", 1.1, 0.3),
        ]);
        let a = same.power("Beorn's Hospitality").unwrap().value;
        let b = same
            .power_for("Beorn's Hospitality", Some("Thanos, the Mad Titan"))
            .unwrap()
            .value;
        assert!((a - b).abs() < 0.1, "{} vs {}", a, b);
    }

    #[test]
    fn a_pooled_limit_lets_several_imprecise_own_rows_lead_together() {
        let m = |deck: &str, value: f32, se: f32| Measurement {
            card: "Beorn's Hospitality".into(),
            deck: deck.into(),
            value,
            se,
            games: 2000,
            sim: SIM_VERSION,
            date: "2026-12-06".into(),
        };
        let mut v = SimValues::default();
        v.add(vec![
            m("Tatyova, Benthic Druid (league_Drake)", -2.0, 0.3),
            m("Black Widow, Double Agent (peer_Black_Widow)", -1.5, 0.3),
            m("Thanos, the Mad Titan (owner_Thanos_S5)", 2.0, 0.9),
            m("Thanos, the Mad Titan (owner_Thanos_S6)", 1.8, 0.9),
            m("Thanos, the Mad Titan (peer_Thanos)", 2.2, 0.9),
            m("Smaug, Wicked Worm (league_Will)", 3.0, 0.9),
        ]);
        let thanos = Some("Thanos, the Mad Titan");
        let smaug = Some("Smaug, Wicked Worm");
        // Per-row limit 0.6: no Thanos row is precise enough, so the pooled value.
        let pooled = v.power("Beorn's Hospitality").unwrap();
        assert_eq!(v.power_for_within("Beorn's Hospitality", thanos, 0.6).unwrap(), pooled);
        // The app's rule (pooled, since 6 Dec) lets them lead.
        assert_eq!(
            v.power_for("Beorn's Hospitality", thanos),
            v.power_for_within("Beorn's Hospitality", thanos, -0.6)
        );
        // Pooled limit 0.6: three rows at 0.9 make about 0.52 together and lead.
        let led = v.power_for_within("Beorn's Hospitality", thanos, -0.6).unwrap();
        assert!(led.value > pooled.value + 0.5, "{:?} vs {:?}", led, pooled);
        // One row at 0.9 stays out either way.
        assert_eq!(v.power_for_within("Beorn's Hospitality", smaug, -0.6).unwrap(), pooled);
    }
}
