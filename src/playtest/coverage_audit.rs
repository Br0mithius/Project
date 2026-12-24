//! The coverage audit of 12 Dec 2026: abilities the coverage report used to call
//! "approximated" by a blanket default for their effect category (Dig, OtherCounters,
//! Lock, Copy, FreeSpell, Doubler), statics with no parsed effect that the simulator reads
//! from the text, and "as ~ enters, choose" - each one checked against its card's text and
//! the Comprehensive Rules. An exact entry names the test that shows it
//! (`conformance_tests.rs` or an older test); an approximated one says what differs. The
//! ranked list of the gaps: `research/rules/approximated-audit-2026-12-12.md`.
//!
//! An entry applies to every ability of the named card whose text (lower case, the card's
//! name as "~") starts with `text`. `card_coverage` uses it in place of the category
//! default.

use super::coverage::Handling;

/// One audited ability.
pub struct Audited {
    pub card: &'static str,
    /// The start of the ability's text.
    pub text: &'static str,
    pub how: Handling,
    pub note: &'static str,
    /// The test that shows it ("module::function"); empty where nothing in the game state
    /// changes or the entry is approximated.
    pub test: &'static str,
}

const fn a(
    card: &'static str,
    text: &'static str,
    how: Handling,
    note: &'static str,
    test: &'static str,
) -> Audited {
    Audited {
        card,
        text,
        how,
        note,
        test,
    }
}

/// The audited abilities, cards in the Thanos list, the league decks and the peer field
/// first.
pub const AUDITED: &[Audited] = &[
    a("Avengers Tower", "{4}, {t}: look at the top three cards of", Handling::Exact, "the top three; only a Hero card may be taken; the rest go to the bottom", "conformance_tests::avengers_tower_takes_only_a_hero_from_the_top_three"),
    a("Dáin, Lord of the Iron Hills", "as long as you have an enduring story, c", Handling::Exact, "attack tax {1} per creature while you have an enduring story (CR 508.1h)", "conformance_tests::dain_taxes_attacks_only_with_an_enduring_story"),
    a("Political Triumph", "whenever a creature you control enters, ", Handling::Exact, "scry 1 and a plan counter; the fourth fires its sacrifice ability", "conformance_tests::political_triumph_goes_off_on_its_fourth_plan_counter"),
    a("Thor, God of Thunder", "when ~ enters, exile target equipment, i", Handling::Exact, "exiles the targeted graveyard card; playable until the end of your next turn", "conformance_tests::thor_card_is_playable_until_the_end_of_the_next_turn"),
    a("Thought Vessel", "you have no maximum hand size.", Handling::Exact, "no discard to hand size at cleanup", "tests::thought_vessel_means_no_maximum_hand_size"),
    a("Captain Marvel, Earth's Protector", "{5}{w}{w}: put a +1/+1 counter and an in", Handling::Exact, "a +1/+1 counter and an indestructible counter (a keyword counter, CR 122.1b)", "conformance_tests::captain_marvel_power_up_adds_an_indestructible_counter"),
    a("Ghalta the Immovable", "~ costs {x} less to cast, where x is the", Handling::Exact, "costs {X} less: the greatest toughness among your creatures", "conformance_tests::ghaltas_and_the_lord_of_the_eagles_cost_x_less"),
    a("Ghalta the Immovable", "creatures you control can attack as thou", Handling::Exact, "rule bit: your defenders can attack", "tests::rule_changing_statics"),
    a("Ghalta the Immovable", "each creature you control with toughness", Handling::Exact, "rule bit: toughness assigns the combat damage when greater", "tests::rule_changing_statics"),
    a("Rapid Rescue", "mill two cards. you may put a permanent ", Handling::Exact, "mills two; a permanent card from those two to hand; gain 2", "tests::milled_and_returned_cards_are_the_kind_named"),
    a("Secluded Courtyard", "as ~ enters, choose a creature type.", Handling::Exact, "the type is fixed when the game starts (the deck's most common creature type, a legal choice; players are not asked); its coloured mana pays only for that type", "conformance_tests::secluded_courtyard_mana_pays_only_for_the_chosen_type"),
    a("Propaganda", "creatures can't attack you unless their ", Handling::Exact, "attack tax {2} per attacking creature (CR 508.1h)", "tests::cost_taxes_and_reductions"),
    a("Captain America's Shield", "whenever equipped creature attacks, tap ", Handling::Exact, "taps a creature of the defending player; only a tap", "conformance_tests::captain_americas_shield_only_taps"),
    a("Super-Adaptoid", "~'s power is equal to the number of lege", Handling::Exact, "characteristic-defining power: legendary creatures you control (CR 604.3)", "conformance_tests::power_set_by_counting"),
    a("Super-Adaptoid", "whenever ~ enters or attacks, choose ano", Handling::Exact, "targets another creature; a keyword counter for each listed keyword it lacks", "audit_triggers_tests::super_adaptoid_targets_the_creature_whose_keywords_it_copies"),
    a("Boughside Wanderers", "when ~ enters, look at the top four card", Handling::Exact, "only a permanent card of the top four may be taken (SIM 23)", "tests::boughside_wanderers_takes_only_a_permanent_card"),
    a("Captain Mar-Vell, Space-Born", "as long as an opponent has cast a spell ", Handling::Exact, "your spells have flash while an opponent has cast a spell this turn", "conformance_tests::captain_mar_vell_gives_flash_after_an_opponents_spell"),
    a("Garruk, Veiled Butcher", "if a creature an opponent controls would", Handling::Exact, "an opponent's creature that would die is exiled instead (CR 614.6)", "conformance_tests::garruk_exiles_opponents_dying_creatures"),
    a("Koma, World-Eater", "~ can't be countered.", Handling::Exact, "compiled: the spell can't be countered", "conformance_tests::koma_and_ruric_thar_cant_be_countered"),
    a("Etali, Primal Storm", "whenever ~ attacks, exile the top card o", Handling::Exact, "top card of each library; any number cast free, under your control", "tests::free_spells_from_the_top_of_libraries"),
    a("Ghalta, Primal Hunger", "~ costs {x} less to cast, where x is the", Handling::Exact, "costs {X} less: the total power of your creatures", "conformance_tests::ghaltas_and_the_lord_of_the_eagles_cost_x_less"),
    a("Mjölnir, Hammer of Thor", "double all damage equipped creature woul", Handling::Exact, "doubles damage the equipped creature deals, only that creature", "conformance_tests::mjolnir_doubles_only_the_equipped_creatures_damage"),
    a("Secret Invasion", "when ~ enters, exile up to one target cr", Handling::Exact, "exiles its target; \"becomes a copy\" takes every copiable value until the Aura leaves (CR 707.2; SIM 23)", "tests::secret_invasion_copies_the_whole_creature_until_the_aura_leaves"),
    a("Chandra, Torch of Defiance", "[+1]: exile the top card of your library", Handling::Exact, "the top card is cast if castable, otherwise 2 damage to each opponent", "conformance_tests::chandra_torch_casts_the_top_card_or_deals_two"),
    a("Daredevil, Man Without Fear", "you may look at the top card of your lib", Handling::Exact, "information only: no effect on the game state", ""),
    a("Daredevil, Man Without Fear", "whenever you attack, you may exile the t", Handling::Exact, "top card exiled, playable this turn; +2/+1 if it is a Hero card", "conformance_tests::daredevil_exiles_the_top_card_and_grows_for_a_hero"),
    a("Draconic Visitor", "if one or more artifact tokens would be ", Handling::Exact, "artifact tokens become that many 5/5 flying Dragons (CR 614.1a)", "tests::draconic_visitor_turns_artifact_tokens_into_dragons"),
    a("Heraldic Banner", "as ~ enters, choose a color.", Handling::Exact, "the colour is chosen as it enters and kept for its mana and its +1/+0", "tests::heraldic_banner_keeps_the_colour_chosen_as_it_enters"),
    a("Hulk, Gamma Goliath", "power-up abilities of other creatures yo", Handling::Exact, "other creatures' power-up costs {3} less (generic only)", "conformance_tests::hulk_reduces_other_creatures_power_up"),
    a("Uncharted Haven", "as ~ enters, choose a color.", Handling::Exact, "the colour is chosen as it enters; one colour of mana", "tests::heraldic_banner_keeps_the_colour_chosen_as_it_enters"),
    a("Herald of Eternal Dawn", "you can't lose the game and your opponen", Handling::Exact, "you can't lose and opponents can't win (CR 104.3)", "tests::hands_life_and_the_game"),
    a("Death to Our Enemies", "whenever you cast a noncreature spell, c", Handling::Exact, "a tapped Treasure and a plan counter; the fourth deals 7 divided", "conformance_tests::death_to_our_enemies_makes_treasure_and_deals_seven_on_the_fourth"),
    a("Blasphemous Edict", "you may pay {b} rather than pay ~'s mana cost if t", Handling::Exact, "the alternative cost {B} with thirteen or more creatures on the battlefield (CR 118.9), read by Game::cast_cost", "rule_label_tests::blasphemous_edict_costs_b_with_thirteen_creatures"),
    a("Beorn's Hospitality", "{5}{g}{g}: ~ becomes a bear creature in", Handling::Exact, "becomes a Bear creature in addition to its other types, power and toughness equal to the lands its controller has (CR 613.4a)", "rule_label_tests::beorns_hospitality_becomes_a_bear_that_grows_with_lands"),
    a("Beorn the Fierce", "at the beginning of combat on your turn, put a tra", Handling::Exact, "a trample counter on a creature of yours, which becomes a Bear", "conformance_tests::beorn_gives_a_trample_counter_and_makes_a_bear"),
    a("Bifur, Melodic Rider", "as long as you have an enduring story, i", Handling::Exact, "a Dwarf's triggered ability triggers twice with an enduring story", "tests::bifur_doubles_dwarf_triggers_with_an_enduring_story"),
    a("Chandra, Flameshaper", "[+2]: add {r}{r}{r}. exile the top three", Handling::Exact, "{R}{R}{R}; three cards exiled, one of them playable this turn", "conformance_tests::chandra_flameshaper_plus_two_makes_one_of_three_playable"),
    a("Cosmic Cube", "whenever you attack, look at the top six", Handling::Exact, "a spell from the top six with mana value up to the attackers' greatest power, cast free; rest to the bottom", "conformance_tests::cosmic_cube_casts_a_spell_no_bigger_than_the_attackers_power"),
    a("Gandalf, Goblins' Bane", "look at the top two cards of your librar", Handling::Exact, "exiled face down, playable while you control a Wizard", "tests::flameshape_cards_need_a_wizard"),
    a("Ghalta the Unstoppable", "~ costs {x} less to cast, where x is the", Handling::Exact, "costs {X} less: the greatest power among your creatures", "tests::self_reductions_equip_flashback_and_modes"),
    a("Captain America, Super-Soldier", "~ enters with a shield counter on him.", Handling::Exact, "enters with a shield counter", "conformance_tests::captain_america_enters_with_a_shield_counter"),
    a("Captain America, Super-Soldier", "as long as ~ has a shield counter on him", Handling::Exact, "you and other Heroes have hexproof while he has a shield counter", "tests::captain_america_super_soldier_gives_his_player_hexproof"),
    a("Drake Hatcher", "whenever ~ deals combat damage to a play", Handling::Exact, "incubation counters equal to the damage dealt", "tests::drake_hatcher_gets_a_counter_for_each_damage"),
    a("Enigma Drake", "~'s power is equal to the number of inst", Handling::Exact, "characteristic-defining power: instants and sorceries in your graveyard", "conformance_tests::power_set_by_counting"),
    a("Fin Fang Foom", "whenever you cast an instant or sorcery ", Handling::Exact, "the trigger and counters are exact; the copy is a spell on the stack that keeps X, kicker and overload and can be countered (CR 707.10; SIM 25, the shared copy path tested with Thousand-Year Storm)", "audit_zones_tests::a_spell_copy_is_a_spell_a_counterspell_can_counter"),
    a("Gratuitous Violence", "if a creature you control would deal dam", Handling::Exact, "doubles damage from creatures you control, not spells", "tests::gratuitous_violence_doubles_only_creatures_damage"),
    a("Leyline Axe", "if ~ is in your opening hand, you may be", Handling::Exact, "starts the game on the battlefield from the opening hand (CR 103.6)", "conformance_tests::leyline_axe_begins_the_game_on_the_battlefield"),
    a("Mirkwood Pathmaker", "~'s power and toughness are each equal t", Handling::Exact, "characteristic-defining power and toughness: lands you control", "conformance_tests::power_set_by_counting"),
    a("Nick Fury, Agent of S.H.I.E.L.D.", "{w}{u}{b}{r}{g}: put two +1/+1 counters ", Handling::Exact, "a Hero, Equipment or Vehicle card goes onto the battlefield; a double-faced Hero may be transformed (SIM 23)", "tests::nick_fury_transforms_the_double_faced_hero_he_finds"),
    a("Ruric Thar, Magecrusher", "~ can't be countered.", Handling::Exact, "compiled: the spell can't be countered", "conformance_tests::koma_and_ruric_thar_cant_be_countered"),
    a("Spinner of Souls", "whenever another nontoken creature you c", Handling::Exact, "reveals until a creature card: to hand, the rest to the bottom", "conformance_tests::spinner_of_souls_finds_the_next_creature_card"),
    a("Thranduil's Company", "as long as you control another elf, you ", Handling::Exact, "an extra land drop while you control another Elf", "conformance_tests::extra_land_drops_with_and_without_a_condition"),
    a("Twinflame Tyrant", "if a source you control would deal damag", Handling::Exact, "doubles damage to opponents and their permanents only", "tests::twinflame_tyrant_doubles_damage_to_opponents_only"),
    a("Hapatra, the Desert Frost", "when ~ enters, for each opponent, tap up", Handling::Exact, "one target per opponent, tapped with a stun counter", "conformance_tests::hapatra_taps_and_stuns_one_creature_per_opponent"),
    a("The Lord of the Eagles", "~ costs {x} less to cast, where x is the", Handling::Exact, "costs {X} less: the total power of your fliers", "conformance_tests::ghaltas_and_the_lord_of_the_eagles_cost_x_less"),
    a("Doc Samson, Super Psychiatrist", "if you would put one or more counters on", Handling::Exact, "one more of each kind of counter you put on your permanents (CR 616.1 order)", "tests::doc_samson_adds_one_counter_of_each_kind"),
    a("Traxos, Academy Guardian", "~ costs {2} less to cast if you've cast ", Handling::Exact, "costs {2} less after a noncreature spell this turn", "conformance_tests::traxos_costs_two_less_after_a_noncreature_spell"),
    a("Bard, King of Dale", "if one or more tokens would be created u", Handling::Exact, "tokens created under your control are doubled (CR 614.1a)", "conformance_tests::bard_doubles_our_tokens_only"),
    a("Bilbo, Thief in the Night", "spells you cast from anywhere other than", Handling::Exact, "spells cast from outside the hand cost {1} less", "tests::bilbo_only_reduces_spells_cast_from_outside_the_hand"),
    a("Chandra, Chill of Compliance", "[-x]: tap target artifact or creature. p", Handling::Exact, "taps the target and puts X stun counters on it", "conformance_tests::chandra_chill_minus_x_taps_and_stuns_x"),
    a("Doom Reigns Supreme", "whenever a villain you control enters, e", Handling::Exact, "each opponent loses 1, you gain 1, a plan counter", "conformance_tests::doom_reigns_supreme_casts_two_of_the_opponents_top_five"),
    a("Doom Reigns Supreme", "when the fifth plan counter is put on ~,", Handling::Exact, "on the fifth: target opponent exiles five; up to two cast free", "conformance_tests::doom_reigns_supreme_casts_two_of_the_opponents_top_five"),
    a("Jessica Jones, Private Eye", "{t}, put a stun counter on ~: exile the ", Handling::Exact, "the top X (her power) exiled, playable this turn", "tests::free_casts_and_casting_from_other_zones"),
    a("Kíli the Resourceful", "as long as you have an enduring story, y", Handling::Exact, "the first equip each turn costs {0} with an enduring story", "conformance_tests::kili_makes_the_first_equip_each_turn_free_with_an_enduring_story"),
    a("Loot, Exuberant Explorer", "you may play an additional land on each ", Handling::Exact, "an extra land drop each turn", "conformance_tests::extra_land_drops_with_and_without_a_condition"),
    a("Loot, Exuberant Explorer", "{4}{g}{g}, {t}: look at the top six card", Handling::Exact, "a creature card with mana value up to your lands onto the battlefield; rest to the bottom", "conformance_tests::loot_puts_a_creature_no_bigger_than_your_lands_onto_the_battlefield"),
    a("Loot, the Anomaly", "if ~'s power is negative, he assigns com", Handling::Exact, "rule bit: negative power assigns damage as positive", "tests::rule_changing_statics"),
    a("Part in Friendship", "whenever a nontoken creature you control", Handling::Exact, "reveals until a creature card: onto the battlefield if small enough, else to hand", "conformance_tests::part_in_friendship_puts_the_creature_into_play_or_hand"),
    a("Sting, Bilbo's Sword", "when ~ enters, put a hone counter on ~ f", Handling::Exact, "a hone counter per opposing creature; attaches to your creature", "conformance_tests::sting_hones_for_each_opposing_creature_and_attaches"),
    a("Surveillance Phantasm", "as long as you've scried or surveilled t", Handling::Exact, "can attack despite defender after a scry or surveil this turn", "conformance_tests::surveillance_phantasm_attacks_after_a_scry"),
    a("Thalia, the Survivor", "noncreature spells your opponents cast c", Handling::Exact, "opponents' noncreature spells cost {1} more", "tests::cost_taxes_and_reductions"),
    a("The Wondrous Wasp", "when ~ enters, tap up to one target crea", Handling::Exact, "taps once; no abilities while the Wasp remains", "tests::wondrous_wasp_taps_once_and_blanks_while_it_remains"),
    a("Vivien Reid", "[+1]: look at the top four cards of your", Handling::Exact, "a creature or land card from the top four; rest to the bottom", "conformance_tests::vivien_reid_takes_a_creature_or_land_card"),
    a("Absorbing Man", "at the beginning of your first main phas", Handling::Exact, "becomes a copy with every copiable value (CR 707.2; SIM 23)", "tests::pool_review_readings"),
    a("Adaptive Automaton", "as ~ enters, choose a creature type.", Handling::Exact, "the type is chosen as it enters (most common among your creatures) and kept", "tests::adaptive_automaton_is_the_chosen_type"),
    a("Ajani Resolute", "whenever you gain life, put a loyalty co", Handling::Exact, "a loyalty counter on itself when you gain life", "conformance_tests::loyalty_counters_from_triggers"),
    a("Alien Invasion", "at the beginning of combat on your turn,", Handling::Exact, "a hasty Alien with a +1/+1 counter per invasion counter, then an invasion counter", "conformance_tests::alien_invasion_tokens_grow_with_its_invasion_counters"),
    a("An Unexpected Party", "as ~ enters, choose a creature type.", Handling::Exact, "the type is chosen as it enters and kept; with no creature out, its deck's most common type (SIM 23)", "audit_zones_tests::an_unexpected_party_keeps_the_type_chosen_as_it_enters"),
    a("Archmage of Runes", "instant and sorcery spells you cast cost", Handling::Exact, "instants and sorceries cost {1} less", "conformance_tests::spells_of_a_kind_cost_one_less"),
    a("Ares, God of War", "~ attacks each combat if able.", Handling::Exact, "must attack each combat if able", "conformance_tests::creatures_that_attack_each_combat_must_attack"),
    a("Authority of the Consuls", "creatures your opponents control enter t", Handling::Exact, "opponents' creatures enter tapped", "tests::more_rule_statics_and_turn_cost_changes"),
    a("Ballyrush Banneret", "kithkin spells and soldier spells you ca", Handling::Exact, "Kithkin and Soldier spells cost {1} less", "conformance_tests::spells_of_a_kind_cost_one_less"),
    a("Banner of Kinship", "as ~ enters, choose a creature type. ~ e", Handling::Exact, "the type is chosen as it enters; a fellowship counter per creature of that type", "tests::kellan_soulstone_sanctuary_and_banner_of_kinship"),
    a("Bard's Company", "you may cast ~ as though it had flash if", Handling::Exact, "flash while you control a Human", "tests::bards_company_has_flash_with_a_human"),
    a("Baron Helmut Zemo", "exile any number of black cards from you", Handling::Exact, "only if Zemo himself attacked, once each turn; fifteen black pips exiled; up to three copies cast as spells on the stack, permanent copies resolve into tokens (CR 707.12)", "rule_label_tests::baron_zemo_casts_the_copies_as_spells"),
    a("Baron Strucker, HYDRA Overlord", "villain spells you cast cost {1} less to", Handling::Exact, "Villain spells cost {1} less", "conformance_tests::spells_of_a_kind_cost_one_less"),
    a("Blazing Crescendo", "exile the top card of your library. unti", Handling::Exact, "the top card is always exiled; playable until the end of your next turn", "tests::blazing_crescendo_always_exiles_the_top_card"),
    a("Bombur, Gentle Dreamer", "~ doesn't untap during your untap step u", Handling::Exact, "doesn't untap unless you have an enduring story", "conformance_tests::creatures_that_dont_untap"),
    a("Cantankerous Keepers", "when ~ enters, mill four cards, then put", Handling::Exact, "mills four; every Elf card among them to hand", "conformance_tests::more_mills_take_the_kind_named"),
    a("Chief Warg's Company", "~ can't attack unless you control two or", Handling::Exact, "can't attack without two other Wolves", "tests::attack_restrictions_and_granted_ward"),
    a("Claim the Kingdom", "whenever a land you control enters, put ", Handling::Exact, "a +1/+1 counter and a plan counter; the fourth fires", "tests::sagas_plans_and_jace"),
    a("Claim the Kingdom", "when the fourth plan counter is put on ~", Handling::Exact, "on the fourth plan counter: sacrificed, an indestructible counter on your creature", "tests::sagas_plans_and_jace"),
    a("Codie, Ravenous Codex", "whenever you cast a prepared spell, copy", Handling::Exact, "the copy is a spell on the stack that keeps X, kicker and overload and can be countered (CR 707.10; SIM 25, the shared copy path tested with Thousand-Year Storm)", "audit_zones_tests::a_spell_copy_is_a_spell_a_counterspell_can_counter"),
    a("Construct a Cosmic Cube", "whenever you draw your second card each ", Handling::Exact, "exact: the second card drawn each turn (only that one) makes a 2/1 menace Villain and adds a plan counter", "conformance_tests::construct_a_cosmic_cube_triggers_on_the_second_draw"),
    a("Consuming Aberration", "~'s power and toughness are each equal t", Handling::Exact, "characteristic-defining P/T: cards in opponents' graveyards", "conformance_tests::more_power_set_by_counting"),
    a("Crimson Operative", "when ~ enters, exile the top card of you", Handling::Exact, "the top card exiled, playable until the end of your next turn", "conformance_tests::impulse_draws_play_for_the_time_named"),
    a("Crusader of Odric", "~'s power and toughness are each equal t", Handling::Exact, "characteristic-defining P/T: creatures you control", "tests::counters_on_entering_and_counted_power"),
    a("Cryotheory Adept", "{3}{u}, exile ~ from your graveyard: tap", Handling::Exact, "from the graveyard it taps and stuns, only as a sorcery: its controller's main phase with an empty stack (CR 307.5; SIM 24)", "audit_zones_tests::sorcery_speed_activations_wait_for_a_main_phase"),
    a("Crystal Barricade", "prevent all noncombat damage that would ", Handling::Exact, "exact: noncombat damage to its controller's other creatures is prevented; not to itself or to the opponents' creatures", "conformance_tests::crystal_barricade_prevents_noncombat_damage_to_our_other_creatures"),
    a("Curator of Destinies", "~ can't be countered.", Handling::Exact, "compiled: the spell can't be countered", "conformance_tests::more_spells_that_cant_be_countered"),
    a("Curator of Destinies", "when ~ enters, look at the top five card", Handling::Exact, "two piles of the top five; the opponent hands over the lesser pile, the other goes to the graveyard (same code as Riddles in the Dark)", "tests::two_piles_give_the_lesser_half_of_the_cards_looked_at"),
    a("Diamond Mare", "as ~ enters, choose a color.", Handling::Exact, "exact: the colour is chosen as it enters (its deck's main colour) and kept; a spell of that colour gains 1 life, another colour nothing", "conformance_tests::diamond_mare_gains_life_for_the_chosen_colour"),
    a("Divining Duelist", "when ~ enters, choose one —", Handling::Exact, "exact: the tap mode taps an opponent's creature", "conformance_tests::modal_tappers_tap_an_opponents_creature"),
    a("Doubling Season", "if an effect would create one or more to", Handling::Exact, "tokens created under your control are doubled", "conformance_tests::doubling_season_doubles_tokens"),
    a("Doubling Season", "if an effect would put one or more count", Handling::Exact, "counters put on your permanents are doubled, in the controller's order (CR 616.1)", "tests::doubling_season_doubles_every_kind_of_counter"),
    a("Dragonlord's Servant", "dragon spells you cast cost {1} less to ", Handling::Exact, "Dragon spells cost {1} less", "conformance_tests::spells_of_a_kind_cost_one_less"),
    a("Dreaded Bat-Cloud", "~ costs {3} less to cast if a creature d", Handling::Exact, "costs {3} less if a creature died this turn", "conformance_tests::spells_of_a_kind_cost_one_less"),
    a("Dwalin, Weaponmaster", "whenever ~ enters or attacks, put a hone", Handling::Exact, "a hone counter on each Equipment you control (+1/+0 each)", "tests::dwalins_hone_counters_grant_power"),
    a("Dwarven Mauler", "equip abilities you activate that target", Handling::Exact, "exact: an equip that targets it costs {2} less; other targets pay full", "conformance_tests::equip_discounts_by_target"),
    a("Dáin's Company", "when ~ enters, look at the top four card", Handling::Exact, "a Dwarf or Equipment card from the top four; rest to the bottom", "conformance_tests::more_looks_at_the_top_four_take_the_kind_named"),
    a("Earth's Mightiest Heroes", "reveal the top eight cards of your libra", Handling::Exact, "exact: of the top eight, one creature card onto the battlefield (any number with teamwork), the rest into the graveyard", "conformance_tests::earths_mightiest_heroes_puts_one_creature_down"),
    a("Eaten by Piranhas", "enchanted creature loses all abilities a", Handling::Exact, "loses all abilities; a black 1/1 Skeleton (layers 4-7b)", "tests::characteristic_changes_and_odd_effects"),
    a("Echo, Perceptive Prodigy", "{1}, {t}: copy target activated or trigg", Handling::Approx, "copies target ability of ours on the stack (CR 707.10; SIM 27, rule_label_tests::echo_copies_the_ability_on_the_stack), but the bots activate it only after their ability has resolved, so in bot games it copies the last one that resolved this turn", ""),
    a("Elven Raft-Steerer", "whenever a land you control enters, choo", Handling::Exact, "exact: landfall; the tap mode taps an opponent's creature", "conformance_tests::modal_tappers_tap_an_opponents_creature"),
    a("Enchanted River's Grasp", "when ~ enters, tap enchanted creature an", Handling::Exact, "taps the creature and removes every counter, keyword and finality counters included (SIM 24)", "audit_zones_tests::remove_all_counters_takes_keyword_and_finality_counters"),
    a("Enchanted River's Grasp", "enchanted creature loses all abilities a", Handling::Exact, "loses all abilities and doesn't untap", "tests::enters_tapped_doesnt_untap_and_vehicles"),
    a("Esgaroth Garrison", "~'s power is equal to the number of crea", Handling::Exact, "characteristic-defining power: creatures you control", "conformance_tests::more_power_set_by_counting"),
    a("Faebloom Trick", "create two 1/1 blue faerie creature toke", Handling::Exact, "exact: two 1/1 flying Faeries, then the reflexive trigger taps an opponent's creature", "conformance_tests::faebloom_trick_makes_faeries_then_taps"),
    a("Fblthp, Knows the Way", "~'s power is equal to the number of basi", Handling::Exact, "characteristic-defining power: basic land types among your lands", "conformance_tests::more_power_set_by_counting"),
    a("Flamewake Phoenix", "~ attacks each combat if able.", Handling::Exact, "must attack each combat if able", "conformance_tests::creatures_that_attack_each_combat_must_attack"),
    a("Flourishing Grapple", "target creature or planeswalker an oppon", Handling::Exact, "the target loses all abilities until end of turn, then is dealt the damage", "tests::flourishing_grapple_blanks_and_gaze_in_wonder_taps_two"),
    a("Frozen in Ice", "when ~ enters, tap enchanted creature.", Handling::Exact, "taps the enchanted creature", "tests::frozen_in_ice_stops_untap_effects"),
    a("Frozen in Ice", "enchanted creature loses all abilities a", Handling::Exact, "loses all abilities and can't become untapped", "tests::frozen_in_ice_stops_untap_effects"),
    a("Gardenize", "whenever a creature you control dies, pu", Handling::Exact, "charge counters, counted by its mana ability", "tests::gardenize_koth_angelic_destiny_and_dryad_militant"),
    a("Geist of Saint Thalia", "noncreature spells you cast cost {1} les", Handling::Exact, "noncreature spells cost {1} less", "conformance_tests::spells_of_a_kind_cost_one_less"),
    a("Genesis Wave", "reveal the top x cards of your library. ", Handling::Exact, "exact: of the top X, permanent cards with mana value X or less onto the battlefield, every other revealed card into the graveyard", "conformance_tests::genesis_wave_puts_small_permanents_down_and_bins_the_rest"),
    a("Getaway Barrel", "when ~ is put into a graveyard from the ", Handling::Exact, "exact: when it goes to the graveyard, a creature card of the top thirteen onto the battlefield, the rest to the bottom", "conformance_tests::getaway_barrel_finds_a_creature_when_it_dies"),
    a("Giada, Font of Hope", "each other angel you control enters with", Handling::Exact, "exact: each other Angel of ours enters with one extra +1/+1 counter for each Angel already here; not the opponents'", "conformance_tests::giada_counts_the_angels_already_here"),
    a("Giant-Sized Flying Ant", "when ~ enters, choose one —", Handling::Exact, "exact: the tap mode taps an opponent's nonland permanent", "conformance_tests::modal_tappers_tap_an_opponents_creature"),
    a("Gigantic Big Bear", "~ can't be countered.", Handling::Exact, "compiled: the spell can't be countered", "conformance_tests::more_spells_that_cant_be_countered"),
    a("Gollum, Riddle Master", "as ~ enters, choose odd or even.", Handling::Exact, "odd or even is chosen as it enters", "tests::gollum_riddle_master_triggers_on_the_chosen_parity"),
    a("Grappling Kraken", "whenever a land you control enters, tap ", Handling::Exact, "taps the target and puts a stun counter on it", "conformance_tests::tap_and_stun_effects"),
    a("Grim Reaper, Lethal Legionnaire", "whenever ~ attacks, you may pay {3}{b}. ", Handling::Exact, "paid, the creature card returns tapped and attacking the player Grim Reaper attacks, can be blocked, deals combat damage, and is exiled instead of dying (finality counter; CR 506.3a, 508.4)", "rule_label_tests::a_creature_returned_attacking_deals_combat_damage"),
    a("Grim Repriser", "{b}{r}: return ~ from your graveyard to ", Handling::Exact, "exact: returns from the graveyard with a finality counter, only once an opponent was dealt noncombat damage this turn", "conformance_tests::finality_returns_need_their_condition"),
    a("Gundabad Opportunist", "when ~ enters, exile the top card of you", Handling::Exact, "the top card exiled, playable until the end of your next turn", "conformance_tests::impulse_draws_play_for_the_time_named"),
    a("Hall of Echoes", "{5}: ~ becomes a copy of target creature", Handling::Exact, "the copy part: a spell on the stack that keeps X, kicker and overload and can be countered (CR 707.10; SIM 25, the shared copy path tested with Thousand-Year Storm)", "audit_zones_tests::a_spell_copy_is_a_spell_a_counterspell_can_counter"),
    a("Harbinger of the Tides", "you may cast ~ as though it had flash if", Handling::Exact, "castable at instant speed for {2} more", "tests::harbinger_of_the_tides_has_flash_for_two_more"),
    a("Hare Apparent", "a deck can have any number of cards name", Handling::Exact, "a deck-building rule: no effect on the game state (the deck checker still applies singleton to it)", ""),
    a("High Fae Trickster", "you may cast spells as though they had f", Handling::Exact, "all your spells have flash", "conformance_tests::flash_from_statics"),
    a("Identity Echo", "{3}{r}: exile target creature or planesw", Handling::Exact, "reveal until a creature or planeswalker card, onto the battlefield; rest to the bottom", "tests::identity_echo_exiles_the_least_valuable_creature"),
    a("Imprisoned in the Moon", "enchanted permanent is a colorless land ", Handling::Exact, "the enchanted permanent is a colourless land with only {T}: Add {C}", "tests::imprisoned_in_the_moon_goes_on_an_opponents_creature"),
    a("Infinite Coursework", "when ~ enters, tap enchanted creature. i", Handling::Exact, "taps the enchanted creature; it becomes unprepared", "tests::codie_and_hexhaven_prepare_creatures_with_prepare_spells"),
    a("Infinite Coursework", "enchanted creature loses all abilities a", Handling::Exact, "loses all abilities and doesn't untap", "tests::a_creature_held_down_by_infinite_coursework_is_worth_little"),
    a("Inside Information", "exile the top x cards of target opponent", Handling::Exact, "the opponent's top X are exiled and playable this turn; a spell cast this way costs life equal to its mana value, no mana (CR 118.9)", "rule_label_tests::inside_information_pays_life_instead_of_mana"),
    a("Iron Lad, Diverging Destiny", "you may look at the top card of your lib", Handling::Exact, "information only: no effect on the game state", ""),
    a("Ironheart, Clever Champion", "noncreature spells you cast have improvi", Handling::Exact, "noncreature spells have improvise, which taps any untapped artifact, artifact creatures included (CR 702.126a; SIM 24)", "audit_zones_tests::improvise_taps_artifact_creatures_too"),
    a("Jennifer Walters", "your opponents can't cast spells during ", Handling::Exact, "opponents can't cast spells during your turn", "tests::transforming_cards_turn_into_their_back_face"),
    a("Juggernaut", "~ attacks each combat if able.", Handling::Exact, "must attack each combat if able", "conformance_tests::creatures_that_attack_each_combat_must_attack"),
    a("Ka-Zar of the Savage Land", "you may look at the top card of your lib", Handling::Exact, "information only: no effect on the game state", ""),
    a("Ka-Zar of the Savage Land", "you may play lands from the top of your ", Handling::Exact, "lands may be played from the top of the library", "conformance_tests::playing_from_the_top_of_the_library"),
    a("Kaito, Cunning Infiltrator", "whenever a creature you control deals co", Handling::Exact, "a loyalty counter on itself on combat damage", "conformance_tests::loyalty_counters_from_triggers"),
    a("Karn, Argent Defender", "artifacts and creatures entering the bat", Handling::Exact, "artifacts and creatures entering trigger nothing", "tests::rule_changing_statics"),
    a("Kellan, Planar Trailblazer", "whenever ~ deals combat damage to a play", Handling::Exact, "granted as a Detective; the top card exiled, playable this turn", "tests::kellan_soulstone_sanctuary_and_banner_of_kinship"),
    a("Last Light of Durin's Day", "whenever a mountain you control enters, ", Handling::Exact, "quest counters; at six, sacrificed and a Dragon from hand or library", "tests::last_light_of_durins_day_finds_a_dragon_in_hand_or_library"),
    a("Loki Laufeyson", "{1}, {t}: when you next cast an instant ", Handling::Exact, "the copy is a spell on the stack that keeps X, kicker and overload and can be countered (CR 707.10; SIM 25, the shared copy path tested with Thousand-Year Storm)", "audit_zones_tests::a_spell_copy_is_a_spell_a_counterspell_can_counter"),
    a("Mocking Sprite", "instant and sorcery spells you cast cost", Handling::Exact, "instants and sorceries cost {1} less", "conformance_tests::spells_of_a_kind_cost_one_less"),
    a("Mole Man, Moloid Master", "you may play lands from your graveyard.", Handling::Exact, "lands may be played from the graveyard", "tests::free_casts_and_casting_from_other_zones"),
    a("Moonstone, Harsh Mistress", "whenever you discard a card, you may exi", Handling::Exact, "exact: a discarded card is exiled and playable until the end of its controller's next turn", "conformance_tests::moonstone_replays_a_discarded_card"),
    a("Most Decrepit Old Bird", "mill four cards, then put an instant or ", Handling::Exact, "mills four; an instant or sorcery card among them to hand", "conformance_tests::more_mills_take_the_kind_named"),
    a("Ms. Marvel, Kamala Khan", "you have no maximum hand size.", Handling::Exact, "no discard to hand size", "conformance_tests::maximum_hand_size_statics"),
    a("Muldrotha, the Gravetide", "during each of your turns, you may play ", Handling::Exact, "a land and a permanent spell of each type from the graveyard each turn", "tests::free_casts_and_casting_from_other_zones"),
    a("Myojin of Night's Reach", "~ enters with a divinity counter on it i", Handling::Exact, "a divinity counter only if cast from hand; indestructible while it has one", "tests::myojin_needs_the_hand_and_discards_card_by_card"),
    a("Myojin of Night's Reach", "~ has indestructible as long as it has a", Handling::Exact, "indestructible while it has a divinity counter", "tests::myojin_needs_the_hand_and_discards_card_by_card"),
    a("Namor the Sub-Mariner", "~'s power is equal to the number of merf", Handling::Exact, "characteristic-defining power: Merfolk you control", "conformance_tests::more_power_set_by_counting"),
    a("Necrodominance", "skip your draw step.", Handling::Exact, "skips the draw step", "tests::necrodominance"),
    a("Necrodominance", "your maximum hand size is five.", Handling::Exact, "hand size effects apply in timestamp order (CR 402.2, 613.7; SIM 27)", "rule_label_tests::hand_size_effects_apply_in_timestamp_order"),
    a("Nine-Lives Familiar", "~ enters with eight revival counters on ", Handling::Exact, "revival counters; returns at the next end step with one fewer", "tests::resolution_counts_and_delayed_triggers"),
    a("Nine-Lives Familiar", "when ~ dies, if it had a revival counter", Handling::Exact, "returns at the next end step with one fewer revival counter", "tests::resolution_counts_and_delayed_triggers"),
    a("Niv-Mizzet, Visionary", "you have no maximum hand size.", Handling::Exact, "no discard to hand size", "conformance_tests::maximum_hand_size_statics"),
    a("Null Summoner", "as long as there are seven or more cards", Handling::Exact, "the exiled card castable with threshold, any mana", "tests::null_summoner_vindictive_triumph_and_mabel"),
    a("Omnipresence", "you may cast spells with mana value less", Handling::Exact, "spells from hand free up to your creature count", "tests::free_casts_and_casting_from_other_zones"),
    a("Omniscience", "you may cast spells from your hand witho", Handling::Exact, "spells from hand free", "tests::free_casts_and_casting_from_other_zones"),
    a("Pacifism", "enchanted creature can't attack or block", Handling::Exact, "the enchanted creature can't attack or block", "conformance_tests::tap_and_stun_effects"),
    a("Proctor of Potential", "{w}{u}: return ~ from your graveyard to ", Handling::Exact, "exact: returns from the graveyard with a finality counter, only once its controller scried or surveilled this turn", "conformance_tests::finality_returns_need_their_condition"),
    a("Pyromancer's Goggles", "{t}: add {r}. when that mana is spent to", Handling::Exact, "the copy is a spell on the stack that keeps X, kicker and overload and can be countered (CR 707.10; SIM 25, the shared copy path tested with Thousand-Year Storm)", "audit_zones_tests::a_spell_copy_is_a_spell_a_counterspell_can_counter"),
    a("Quake, Agent of S.H.I.E.L.D.", "whenever you cast a noncreature spell, t", Handling::Exact, "taps the target creature or land", "conformance_tests::tap_and_stun_effects"),
    a("Quicksilver, Brash Blur", "if ~ is in your opening hand, you may be", Handling::Exact, "starts the game on the battlefield from the opening hand (same code as Leyline Axe)", "conformance_tests::leyline_axe_begins_the_game_on_the_battlefield"),
    a("Quicksilver, Brash Blur", "{4}{r}: put a +1/+1 counter and a double", Handling::Exact, "a +1/+1 counter and a double strike counter", "conformance_tests::quicksilver_power_up_adds_a_double_strike_counter"),
    a("Radagast of Rhosgobel", "the first creature spell you cast each t", Handling::Exact, "the first creature spell each turn costs {2} less and has flash", "tests::cost_taxes_and_reductions"),
    a("Raft Security Officer", "{2}, {t}: tap target creature. this abil", Handling::Exact, "taps the target; {1} less against power 3 or less", "tests::raft_security_officer_is_cheaper_against_small_creatures"),
    a("Ravenous Amulet", "{1}, {t}, sacrifice a creature: draw a c", Handling::Exact, "exact: sacrifice a creature to draw and add a soul counter; sacrificed, each opponent loses a life for each soul counter", "conformance_tests::ravenous_amulet_counts_souls"),
    a("Redcap Gutter-Dweller", "at the beginning of your upkeep, you may", Handling::Exact, "exact: at upkeep the bot sacrifices a Rat for a +1/+1 counter and the top card, playable this turn only", "conformance_tests::redcap_gutter_dweller_eats_a_rat_at_upkeep"),
    a("Rewrite History", "whenever one or more creatures you contr", Handling::Exact, "loots and adds a plan counter once per batch of taps", "tests::rewrite_history_sees_creatures_becoming_tapped"),
    a("Rick Jones, Destined Sidekick", "{3}, {t}: mill four cards. you may put a", Handling::Exact, "mills four; a Hero or enchantment card among them to hand", "tests::rick_jones_takes_a_hero_and_angel_of_vitality_adds_one"),
    a("Riddles in the Dark", "look at the top four cards of your libra", Handling::Exact, "two piles of the top four; the opponent hands over the lesser pile", "tests::two_piles_give_the_lesser_half_of_the_cards_looked_at"),
    a("Robot Domination", "whenever one or more creature cards are ", Handling::Exact, "exact: creature cards put into the graveyard, once for those put there together, draw a card, cost 1 life and add a plan counter; at the third, sacrificed for three 2/2 Robots", "conformance_tests::robot_domination_plans_on_creature_cards_in_the_graveyard"),
    a("Samut, Tyrant of Naktamun", "instant and sorcery spells you control h", Handling::Exact, "your instants and sorceries have split second", "tests::samut_yuriko_carnelian_orb_thorin_and_winter_soldier"),
    a("Sanctum Lurker", "planeswalkers you control aren't put int", Handling::Exact, "exact: its controller's planeswalkers at 0 loyalty stay; the opponents' don't", "conformance_tests::sanctum_lurker_keeps_our_planeswalkers_at_zero"),
    a("Scientist Supreme of A.I.M.", "pay 2 life: copy target activated or tri", Handling::Approx, "copies target ability of ours on the stack (CR 707.10; SIM 27, rule_label_tests::echo_copies_the_ability_on_the_stack), but the bots activate it only after their ability has resolved, so in bot games it copies the last one that resolved this turn", ""),
    a("Seasoned Cryomancer", "when ~ enters, draw two cards, then disc", Handling::Exact, "taps up to as many targets as nonland cards discarded, with stun counters", "tests::seasoned_cryomancer_taps_as_many_as_nonland_cards_discarded"),
    a("Shang-Chi, Master of Kung Fu", "you may activate abilities of creatures ", Handling::Exact, "exact: a summoning-sick creature of ours activates its {T} ability", "conformance_tests::shang_chi_lets_new_creatures_tap"),
    a("Shuri, Wakandan Inventor", "artifact spells you cast cost {1} less t", Handling::Exact, "artifact spells cost {1} less", "conformance_tests::spells_of_a_kind_cost_one_less"),
    a("Shuri, Wakandan Inventor", "{1}, {t}: target artifact you control be", Handling::Exact, "a nonlegendary copy with every copiable value for the turn (CR 707.2, 707.9b; SIM 23)", "tests::shuri_makes_a_nonlegendary_copy_for_the_turn"),
    a("Slumbering Cerberus", "~ doesn't untap during your untap step.", Handling::Exact, "doesn't untap during your untap step", "conformance_tests::creatures_that_dont_untap"),
    a("Snowslope Hunter", "sacrifice another creature or artifact: ", Handling::Exact, "the sacrifice, the impulse, once each turn and only during your turn (SIM 24)", "audit_zones_tests::turn_limited_activations_wait_for_their_controllers_turn"),
    a("Something Worth Saving", "mill four cards. you may put a permanent", Handling::Exact, "mills four; a permanent card among them to hand; gain 1", "conformance_tests::more_mills_take_the_kind_named"),
    a("Sphinx of the Final Word", "~ can't be countered.", Handling::Exact, "compiled: the spell can't be countered", "conformance_tests::more_spells_that_cant_be_countered"),
    a("Sphinx of the Final Word", "instant and sorcery spells you control c", Handling::Exact, "your instants and sorceries can't be countered", "conformance_tests::more_spells_that_cant_be_countered"),
    a("Spider-Woman, Secret Agent", "when ~ enters, tap target creature an op", Handling::Exact, "taps it; it can't untap while you control her", "tests::spider_woman_keeps_the_creature_tapped_while_she_is_controlled"),
    a("Squad Rallier", "{2}{w}: look at the top four cards of yo", Handling::Exact, "a creature card with power 2 or less from the top four", "conformance_tests::more_looks_at_the_top_four_take_the_kind_named"),
    a("Starlight Snare", "when ~ enters, tap enchanted creature.", Handling::Exact, "exact: taps the enchanted creature as it enters, and it doesn't untap in its controller's untap step", "conformance_tests::starlight_snare_taps_and_holds_down"),
    a("Starlight Snare", "enchanted creature doesn't untap during ", Handling::Exact, "exact: taps the enchanted creature as it enters, and it doesn't untap in its controller's untap step", "conformance_tests::starlight_snare_taps_and_holds_down"),
    a("Strongbox Raider", "when ~ enters, if you attacked this turn", Handling::Exact, "two exiled if you attacked, one playable until the end of your next turn", "conformance_tests::impulse_draws_play_for_the_time_named"),
    a("Tam, the Possibility", "planeswalker spells you cast cost {1} le", Handling::Exact, "planeswalker spells cost {1} less", "conformance_tests::spells_of_a_kind_cost_one_less"),
    a("Tarmogoyf", "~'s power is equal to the number of card", Handling::Exact, "characteristic-defining P/T: card types in all graveyards", "conformance_tests::more_power_set_by_counting"),
    a("Taskmaster, Mercenary Mimic", "at the beginning of your first main phas", Handling::Exact, "copies anew each turn: every copiable value but his name (CR 707.9b; SIM 23)", "tests::taskmaster_has_the_copied_abilities_but_keeps_his_name"),
    a("Teach by Example", "when you cast your next instant or sorce", Handling::Exact, "the copy is a spell on the stack that keeps X, kicker and overload and can be countered (CR 707.10; SIM 25, the shared copy path tested with Thousand-Year Storm)", "audit_zones_tests::a_spell_copy_is_a_spell_a_counterspell_can_counter"),
    a("Teyo, Diamondblade Mage", "when ~ enters, target permanent you cont", Handling::Exact, "a +1/+1 counter if a creature, a loyalty counter if a planeswalker", "tests::teyo_gives_each_kind_of_permanent_its_own_counter"),
    a("Teyo, Lightshield Expert", "when ~ enters, target permanent you cont", Handling::Exact, "a +1/+1 counter if a creature, a loyalty counter if a planeswalker", "tests::teyo_gives_each_kind_of_permanent_its_own_counter"),
    a("The Great Goblin", "whenever another goblin, orc, or army yo", Handling::Exact, "exact: another Goblin of ours dying exiles the top card, playable until the end of our next turn; not for other creatures", "conformance_tests::the_great_goblin_impulses_on_a_goblins_death"),
    a("The Scarlet Witch", "instant and sorcery spells you cast with", Handling::Exact, "instants and sorceries of mana value 4+ cost {X} less (her power)", "tests::cost_taxes_and_reductions"),
    a("The Ten Rings", "your maximum hand size is ten.", Handling::Exact, "maximum hand size ten", "conformance_tests::maximum_hand_size_statics"),
    a("Thousand-Year Storm", "whenever you cast an instant or sorcery ", Handling::Exact, "the copy is a spell on the stack that keeps X, kicker and overload and can be countered (CR 707.10; SIM 25, the shared copy path tested with Thousand-Year Storm)", "audit_zones_tests::a_spell_copy_is_a_spell_a_counterspell_can_counter"),
    a("Thranduil, Sindarin Liege", "mill four cards, then put up to two land", Handling::Exact, "mills four; up to two land cards among them to hand", "tests::silvan_rally_takes_up_to_two_lands"),
    a("Through the Forest Gate", "look at the top twenty cards of your lib", Handling::Exact, "exact: every land card of the top twenty onto the battlefield tapped, then shuffle, and 8 life", "conformance_tests::through_the_forest_gate_puts_down_every_land_tapped"),
    a("Thunderbolts Conspiracy", "whenever a villain you control dies, ret", Handling::Exact, "the Villain returns with a finality counter, a Hero too", "tests::thunderbolts_conspiracy_returns_the_villain_that_died"),
    a("Tinybones, Bauble Burglar", "during your turn, you may play cards you", Handling::Exact, "stashed cards playable during your turn with any mana", "tests::free_casts_and_casting_from_other_zones"),
    a("Tolarian Terror", "~ costs {1} less to cast for each instan", Handling::Exact, "{1} less per instant and sorcery card in your graveyard", "tests::cost_taxes_and_reductions"),
    a("Tony Stark", "{1}, {t}: look at the top four cards of ", Handling::Exact, "an artifact card from the top four; rest to the bottom", "conformance_tests::more_looks_at_the_top_four_take_the_kind_named"),
    a("Traxos, Scourge Eternal", "~ doesn't untap during your untap step.", Handling::Exact, "doesn't untap during your untap step", "conformance_tests::creatures_that_dont_untap"),
    a("Uldaros Theorix", "when ~ enters, if you cast him, exile up", Handling::Exact, "one card per card type (an artifact creature fills one slot), total mana value 6 or less; each copy is cast as a spell on the stack (cast triggers, can be countered) and a permanent copy resolves into a token (CR 707.12, 111.1)", "rule_label_tests::uldaros_casts_the_copies_as_spells"),
    a("Velvetwing Butterflies", "tap one or two target creatures.", Handling::Exact, "taps one or two target creatures", "conformance_tests::tap_and_stun_effects"),
    a("Vizier of the Menagerie", "you may look at the top card of your lib", Handling::Exact, "information only: no effect on the game state", ""),
    a("Vizier of the Menagerie", "you may cast creature spells from the to", Handling::Exact, "creature spells may be cast from the top of the library", "conformance_tests::playing_from_the_top_of_the_library"),
    a("Warrior's Blades", "equip {3}. this ability costs {1} less t", Handling::Exact, "exact: equip {3}, {1} less for each +1/+1 counter on the creature it targets", "conformance_tests::equip_discounts_by_target"),
    a("Way of the Cryomancer", "[-3]: when you next cast an instant or s", Handling::Exact, "the copy is a spell on the stack that keeps X, kicker and overload and can be countered (CR 707.10; SIM 25, the shared copy path tested with Thousand-Year Storm)", "audit_zones_tests::a_spell_copy_is_a_spell_a_counterspell_can_counter"),
    a("Old Fat Spider Can't See Me", "ii — prevent all damage that would be dealt by up", Handling::Exact, "the target deals no damage for as long as the Saga stays (CR 615.1, 611.2b)", "rule_label_tests::old_fat_spider_stops_a_creatures_damage_while_it_stays"),
    a("The Prismatic Piper", "if ~ is your commander, choose a color before the", Handling::Exact, "as a commander it is the colour its deck chose, in its colours and the commanders' identity (CR 903.3d)", "rule_label_tests::the_prismatic_piper_is_its_chosen_colour"),
    a("Sphinx's Approach", "a deck can have any number of cards named ~.", Handling::Exact, "a deck rule: the builder's singleton and copy limits exempt it (CR 903.5b, 100.2a); no effect on the game state", "rule_label_tests::any_number_cards_are_exempt_from_singleton"),
    a("Theorist's Proxy", "{u}, sacrifice ~: the next spell you cast this tu", Handling::Exact, "the next spell its controller casts this turn can't be countered, the one after it can (SIM 27)", "rule_label_tests::theorists_proxy_protects_the_next_spell"),
    a("Yuriko, Blade of the Mighty", "during combat, players can't cast spells or activ", Handling::Exact, "no spells and no non-mana abilities during combat, for every player (Game::combat_lock)", "rule_label_tests::yuriko_stops_spells_during_combat"),
    a("Way of the Deathbringer", "planeswalkers you control have \"[-2]: y", Handling::Exact, "a planeswalker of ours activates it, paying its own loyalty, once each turn (CR 606.3, 613.1f)", "rule_label_tests::granted_loyalty_abilities_are_paid_by_a_planeswalker"),
    a("Way of the Wildspeaker", "planeswalkers you control have \"[-4]: c", Handling::Exact, "a planeswalker of ours activates it, paying its own loyalty, once each turn (CR 606.3, 613.1f)", "rule_label_tests::granted_loyalty_abilities_are_paid_by_a_planeswalker"),
    a("Way of the Healer", "planeswalkers you control have \"[-2]: c", Handling::Exact, "a planeswalker of ours activates it, paying or gaining its own loyalty, once each turn (CR 606.3, 613.1f)", "rule_label_tests::every_granted_loyalty_ability_is_activated_by_a_planeswalker"),
    a("Way of the Pyromancer", "planeswalkers you control have \"[+1]: a", Handling::Exact, "a planeswalker of ours activates it, paying or gaining its own loyalty, once each turn (CR 606.3, 613.1f)", "rule_label_tests::every_granted_loyalty_ability_is_activated_by_a_planeswalker"),
    a("Way of the Warlord", "planeswalkers you control have \"[-4]: ~", Handling::Exact, "a planeswalker of ours activates it, paying or gaining its own loyalty, once each turn (CR 606.3, 613.1f)", "rule_label_tests::every_granted_loyalty_ability_is_activated_by_a_planeswalker"),
    a("Way of the Cryomancer", "planeswalkers you control have \"[-3]: w", Handling::Exact, "a planeswalker of ours activates it, paying or gaining its own loyalty, once each turn (CR 606.3, 613.1f)", "rule_label_tests::every_granted_loyalty_ability_is_activated_by_a_planeswalker"),
    a("Sanctum Lurker", "planeswalkers you control have \"[+2]: ~", Handling::Exact, "a planeswalker of ours activates it, paying or gaining its own loyalty, once each turn (CR 606.3, 613.1f)", "rule_label_tests::every_granted_loyalty_ability_is_activated_by_a_planeswalker"),
    a("Kiora of Salt and Sand", "planeswalkers you control have \"[-8]: c", Handling::Exact, "a planeswalker of ours activates it, paying or gaining its own loyalty, once each turn (CR 606.3, 613.1f)", "rule_label_tests::every_granted_loyalty_ability_is_activated_by_a_planeswalker"),
    a("Avatar of Burgeoning Echoes", "planeswalkers you control have \"[-10]: ", Handling::Exact, "a planeswalker of ours activates it, paying or gaining its own loyalty, once each turn (CR 606.3, 613.1f)", "rule_label_tests::every_granted_loyalty_ability_is_activated_by_a_planeswalker"),
    a("Tomik, Orzhov Lawmage", "planeswalkers you control have \"no more ", Handling::Exact, "a second creature can't attack one of his controller's planeswalkers in the same combat", "tests::tomik_lets_only_one_creature_attack_a_planeswalker"),
    a("Thranduil, the Elvenking", "~ has all activated abilities of all elf", Handling::Exact, "the activated abilities of Elf cards in its controller's graveyard, listed after its own and resolved with Thranduil as the source; their mana abilities make it a mana source (CR 113.6, 113.7a)", "rule_label_tests::thranduil_borrows_elf_abilities_from_the_graveyard"),
    a("Bolt Bend", "change the target of target spell or abi", Handling::Exact, "a harmful spell or ability with a single target is sent elsewhere: a permanent target at one of the caster's permanents (tests::bolt_bend_sends_removal_back_at_the_caster), a player target at its caster or, for target opponent, another opponent (CR 115.7)", "rule_label_tests::bolt_bend_redirects_a_spell_aimed_at_a_player"),
    a("Fishing Pole", "equipped creature has \"{1}, {t}, tap ~: ", Handling::Exact, "the creature's {T} (not while summoning sick) and the Pole's tap pay for a bait counter on the Pole", "rule_label_tests::fishing_pole_baits_with_the_equipped_creatures_tap"),
    a("Fishing Pole", "{1}, {t}: put a bait counter on ~.", Handling::Exact, "the granted ability compiled onto the Pole: a bait counter, removed by its untap trigger for a Fish", "rule_label_tests::fishing_pole_baits_with_the_equipped_creatures_tap"),
    a("Supper for Spiders", "put onto the battlefield under your contr", Handling::Exact, "the opponents' creature cards that died this turn enter ours as noncreature Food artifacts (never as creatures) with the Food ability, and go to their owners' graveyards when eaten (CR 614.12)", "rule_label_tests::supper_for_spiders_brings_back_food"),
    a("Down in the Valley", "ii — ~ gains \"landfall — whenever a la", Handling::Exact, "the landfall trigger works from chapter II on, not before", "rule_label_tests::gained_triggers_start_when_they_are_gained"),
    a("Kellan, Planar Trailblazer", "{1}{r}: if ~ is a scout, it becomes a hu", Handling::Exact, "only a Scout becomes a Human Faerie Detective and gains the combat-damage trigger from then on", "rule_label_tests::gained_triggers_start_when_they_are_gained"),
    a("Paradox Shaper", "{2}: put target card from your graveyard", Handling::Exact, "a card from our own graveyard goes to the bottom of our library", "rule_label_tests::paradox_shaper_puts_a_graveyard_card_on_the_bottom"),
    a("Bilbo, Luckwearer", "exchange control of two target nonland p", Handling::Exact, "Burglar's Plot: two nonland permanents sharing a card type change controllers at once, for good (CR 701.12a)", "rule_label_tests::burglars_plot_exchanges_two_permanents_of_a_shared_type"),
    a("Perfected Theory", "choose one —", Handling::Exact, "either mode sets the base in layer 7b until the cleanup; counters still apply (which mode is the bot's choice)", "rule_label_tests::perfected_theory_sets_either_base"),
    a("Undying Malice", "until end of turn, target creature gains", Handling::Exact, "the creature that dies this turn returns tapped with a +1/+1 counter (CR 603.6c leaves-the-battlefield trigger)", "tests::characteristic_changes_and_odd_effects"),
    a("Tinybones, Bauble Burglar", "whenever an opponent discards a card, ex", Handling::Exact, "the discarded card is exiled with a stash counter, playable by us on our turn with any mana, and goes to its owner's graveyard", "tests::free_casts_and_casting_from_other_zones"),
    a("Wolverine, Fierce Fighter", "if damage would be dealt to ~, instead t", Handling::Exact, "each time he is dealt damage, the damage already marked is removed (CR 614.1a replacement)", "tests::wolverine_heals_earlier_damage_when_dealt_damage"),
    a("Adaptive Automaton", "~ is the chosen type in addition to its", Handling::Exact, "it has the chosen type in addition to its others; lords of that type pump the others, not itself", "tests::adaptive_automaton_is_the_chosen_type"),
    a("Sorcerous Spyglass", "as ~ enters, look at an opponent's hand,", Handling::Exact, "names a card from an opponent's hand as it enters (looking changes nothing in the game state)", "tests::rule_changing_statics"),
    a("Sorcerous Spyglass", "activated abilities of sources with the", Handling::Exact, "the named card's activated abilities stop in every zone: battlefield, graveyard, hand and cycling (CR 113.6, 602.5)", "rule_label_tests::sorcerous_spyglass_stops_the_named_cards_abilities_in_every_zone"),
    a("Ms. Marvel, Kamala Khan", "whenever you cast a spell that targets a", Handling::Exact, "draws a card and her base power is the hand size until the cleanup (layer 7a characteristic-defining, CR 613.4a)", "tests::embiggen_fist_sets_base_power_to_the_hand_size"),
    a("Construct a Cosmic Cube", "when the seventh plan counter is put on", Handling::Exact, "sacrificed at the seventh plan counter; its controller controls the opponent's next turn (CR 724)", "rule_label_tests::construct_a_cosmic_cube_takes_the_next_turn_at_seven_plans"),
    a("Multiply by Zero", "target creature has base power and tough", Handling::Exact, "0/0 base in layer 7b; +1/+1 counters still apply; ends at the cleanup (CR 613.4b)", "rule_label_tests::base_power_and_toughness_setters_are_layer_7b"),
    a("Mirkwood Meditator", "whenever a land you control enters, you", Handling::Exact, "4/2 base in layer 7b until the cleanup, counters on top (CR 613.4b)", "rule_label_tests::base_power_and_toughness_setters_are_layer_7b"),
    a("Moon Girl and Devil Dinosaur", "whenever you draw your second card each", Handling::Exact, "6/6 base and trample on the second card drawn in a turn, not the first (CR 613.4b)", "rule_label_tests::base_power_and_toughness_setters_are_layer_7b"),
    a("Reptil, Dinomorpher", "{3}: until end of turn, ~ becomes a din", Handling::Exact, "Dinosaur Hero 3/5 with vigilance and reach; types end at the cleanup (CR 205.1b, 613.4b)", "rule_label_tests::base_power_and_toughness_setters_are_layer_7b"),
    a("Reptil, Dinomorpher", "{6}: until end of turn, ~ becomes a din", Handling::Exact, "6/6 trample; the later base-setting effect wins by timestamp (CR 613.7)", "rule_label_tests::base_power_and_toughness_setters_are_layer_7b"),
    a("I Am Iron Man", "until end of turn, target artifact or c", Handling::Exact, "a noncreature artifact can be the target and becomes a 4/4 flying artifact creature until the cleanup (CR 613.1d, 613.4b)", "rule_label_tests::base_power_and_toughness_setters_are_layer_7b"),
    a("Puppet Crafting", "enchanted permanent is a construct creat", Handling::Exact, "a 5/5 Construct creature in addition to its other types while the Aura stays (CR 205.1b, 613.4b)", "rule_label_tests::base_power_and_toughness_setters_are_layer_7b"),
    a("Galion, Elvenking's Butler", "whenever ~ attacks, choose up to one oth", Handling::Exact, "the base becomes Galion's power and toughness as the trigger resolves, locked in until the cleanup (CR 608.2h)", "rule_label_tests::base_power_and_toughness_setters_are_layer_7b"),
    a("Way of the Mentor", "whenever you gain life, put a loyalty co", Handling::Exact, "a loyalty counter on each planeswalker you control when you gain life", "conformance_tests::loyalty_counters_from_triggers"),
    a("Way of the Necromancer", "whenever a creature you control dies, pu", Handling::Exact, "a loyalty counter on each planeswalker you control when a creature of yours dies", "conformance_tests::loyalty_counters_from_triggers"),
    a("Winter Soldier, Icy Assassin", "{3}{w}{b}: return ~ from your graveyard ", Handling::Exact, "returns with a finality counter; an Equipment may be attached to him", "tests::samut_yuriko_carnelian_orb_thorin_and_winter_soldier"),
    a("Wishclaw Talisman", "~ enters with three wish counters on it.", Handling::Exact, "enters with three wish counters", "tests::characteristic_changes_and_odd_effects"),
    a("Witness Protection", "enchanted creature loses all abilities a", Handling::Exact, "loses all abilities; a green and white 1/1 Citizen named Legitimate Businessperson", "tests::witness_protection_changes_colours_and_types"),
    a("Wizard's Staff", "if an ability of equipped creature trigg", Handling::Exact, "the equipped creature's triggered abilities trigger twice", "tests::fblthp_elven_passage_command_beacon_and_more"),
    a("Wonder Man, Hollywood Hero", "each power-up ability of permanents you ", Handling::Exact, "each power-up may be activated a second time", "tests::wonder_man_allows_a_second_power_up"),
    a("Yoshimaru, Beloved Companion", "if one or more +1/+1 counters would be p", Handling::Exact, "one more +1/+1 counter on your creatures", "tests::more_rule_statics_and_turn_cost_changes"),
];

/// The audit's verdict for ability `text` of card `card`, if it was audited.
pub fn audited(card: &str, text: &str) -> Option<&'static Audited> {
    AUDITED
        .iter()
        .find(|e| e.card == card && text.starts_with(e.text))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::CardDb;
    use crate::playtest::compile;

    /// Every entry still names a real ability, and every exact entry's test exists (or says
    /// the ability changes nothing in the game state).
    #[test]
    fn audit_entries_name_real_abilities_and_tests() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data");
        let db = CardDb::load(&dir.join("cards.json")).unwrap();
        let sources: &[(&str, &str)] = &[
            ("conformance_tests", include_str!("conformance_tests.rs")),
            ("tests", include_str!("tests.rs")),
            (
                "audit_triggers_tests",
                include_str!("audit_triggers_tests.rs"),
            ),
            ("audit_zones_tests", include_str!("audit_zones_tests.rs")),
            ("rule_label_tests", include_str!("rule_label_tests.rs")),
        ];
        for e in AUDITED {
            let card = db
                .get(e.card)
                .unwrap_or_else(|| panic!("{} not in the card data", e.card));
            let sim = compile::compile(card);
            let back = sim.back.iter().flat_map(|b| b.abilities.iter());
            let n = sim
                .abilities
                .iter()
                .chain(back)
                .filter(|a| a.text.starts_with(e.text))
                .count();
            assert!(n > 0, "{}: no ability starts with {:?}", e.card, e.text);
            assert!(!e.note.is_empty(), "{}: a note", e.card);
            if e.how == Handling::Exact {
                if e.test.is_empty() {
                    assert!(
                        e.note.contains("no effect on the game state"),
                        "{}: an exact entry names its test",
                        e.card
                    );
                    continue;
                }
                let (module, func) = e.test.split_once("::").expect("module::function");
                let src = sources
                    .iter()
                    .find(|s| s.0 == module)
                    .unwrap_or_else(|| panic!("{}: unknown module {}", e.card, module))
                    .1;
                assert!(
                    src.contains(&format!("fn {}()", func)),
                    "{}: no test {}",
                    e.card,
                    e.test
                );
            } else {
                assert!(e.test.is_empty() || e.how == Handling::Approx);
            }
        }
    }
}
