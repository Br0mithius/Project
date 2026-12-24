# Mystery Booster Commander Edition (MBC): what the simulator plays

Written by `examples/set_import.rs`; cards fetched 2026-12-24, set out 2026-10-19.
Off by default (`data/sets_on.txt`).

| | Cards |
|---|---|
| Read in full, each part played exactly | 15 |
| Partly played | 53 |
| Not played at all | 4 |
| Already in the league database | 8 |
| Total | 80 |

"Read in full" is the parser's own verdict. Each card still needs a test against its printed text
before it counts as exact.

## New mechanics, most cards first

- **conjure** (10): Ruby Collector; Case of the Lost Witness; Emerald Collector; Oracle of the Alpha; Pearl Collector; Perforator Crocodile; Overcooked; Sapphire Collector; Jet Collector; Euru, Acorn Scrounger
- **shadow** (3): Boss Uramon, Shadow's Reach; Lyna, Veil of Vengeance; The Weaver King
- **goad** (2): Balefang the Unslayable; Sifa Grent
- **discover** (1): Ashaya's Enduring Bond
- **forage** (1): Euru, Acorn Scrounger
- **manifest** (1): Sash and Waistcoat, Unmen
- **start your engines!** (1): Tsagan, Raider Warlord

## New ability words, a label with no rules of its own

- rulebreaker (8): Seluma, Light of Aysen; Tolabow, Loch Rascal; The Unluckiest Planeswalker; Maular, the Next Evolution; Grizzlegom, Hurloon Hero; Whtz, the Bibliophile; The Everforger; Valko Indorian

## Words no league card uses, on two cards or more

- activation (2): Glava, Five-Advents Mage; Jeweled Amulet

## What stops the other cards, most cards first

- not played: text the reader skips (34): Ekthi, Contaminator Priest; Seluma, Light of Aysen; Worzel, the Protector; Dyfed, the Guiding Hand; Sash and Waistcoat, Unmen; Boss Uramon, Shadow's Reach; Istvan, Butcher of Eln; Thomil, the Destroyer; and 26 more
- approximated: static, effect not known (6): Grakk the Pacifist; Tolabow, Loch Rascal; Istvan, Butcher of Eln; Dragon's Smile; Jabs, Mistress of Mockery; Case of the Lost Witness
- not played: event: Other, trigger not known (3): Nivea, Beloved Battlemage; Sahir, Visitor in Darkness; Matoc, Lavamancer
- approximated: activated ability, OtherCounters (2): Lyna, Veil of Vengeance; Jet Collector
- approximated: loyalty ability, Dig (2): Worzel, the Protector; Greensleeves
- not played: beginning of Main, effect not known (2): Pearl Collector; Jet Collector
- not played: enters, effect not known (2): Oracle of the Alpha; Perforator Crocodile
- approximated: activated ability, Rule "sets base power/toughness" (1): Emerald Collector
- approximated: activated ability, condition decided by chance (1): Jeweled Amulet
- approximated: attacks, OtherCounters (1): Olinda the Oblivious
- approximated: beginning of End, FreeSpell (1): Kuroki, Thief of Talents
- approximated: beginning of End, Rule "grants an ability" (1): Zagorka, Mother of Sanctum
- approximated: beginning of Upkeep, FreeSpell (1): Itazura, Lingering Wick
- approximated: beginning of Upkeep, OtherCounters (1): Rikala, Homarid King
- approximated: beginning of Upkeep, condition decided by chance (1): Chief Magistrate of Mercadia
- approximated: deals combat damage to a player, Dig (1): Dragon's Smile
- approximated: dies, Rule "grants an ability" (1): Selenia, the Cursed Heart
- approximated: enters, OtherCounters (1): Olinda the Oblivious
- approximated: enters, Rule "grants an ability" (1): Massimo, the Magician
- approximated: event: Cast, Copy (1): The Everforger
- approximated: event: Cast, Dig (1): The Madcap Jester
- approximated: event: CombatDamageAny, OtherCounters (1): Euru, Acorn Scrounger
- approximated: event: OtherEnters, Rule "grants an ability" (1): Massimo, the Magician
- approximated: loyalty ability, FreeSpell (1): Sifa Grent
- approximated: loyalty ability, Rule "sets base power/toughness" (1): Greensleeves
- approximated: static, condition decided by chance (1): The Muckslinger Gang
- not played: activated ability, effect not known (1): Nivea, Beloved Battlemage
- not played: event: Cast, effect not known (1): Sapphire Collector
- not played: event: Draw, effect not known (1): Emerald Collector
- not played: event: OthersAttack, effect not known (1): Ruby Collector

## Read in full

- Yume, Chronicler of Valor
- Flitwing, Lyev Detective
- Grandmother Goby
- Gustha Ebbasdotter
- Miss Highwater
- Chira, All In
- Blor the Impervious
- Meatsqueak, Hoard Lord
- Davvol, Evincar of Rath
- Homer, the Hermit
- Nephilim Epochal
- Olag and Miau, New Friends
- Tresserhorn's Lord, Returned
- Uugguu, the Omniplasm
- Dust to Dust

## Partly played

- Ekthi, Contaminator Priest: "each equipment you control has living weapon.": the parser skips "each equipment you control has living weapon."
- Grakk the Pacifist: "~ can't attack or block.": no parsed effect; simulator reads the text ("can't attack")
- Seluma, Light of Aysen: "rulebreaker — a deck with this commander can have angel cards of any color identity and any basic land cards.": the parser skips "rulebreaker — a deck with this commander can have angel cards of any color identity and any basic land cards."
- Worzel, the Protector: "[-1]: look at the top six cards of your library. you may reveal a planeswalker or basic plains card from among them and put it into your hand. put the rest on the bottom of your library in a random order.": Dig: look at the top N (3 if unnamed), take the best; "[-8]: create ten scryb sprites tokens.": the parser skips "[-8]: create ten scryb sprites tokens."; "~ can be your commander.": the parser skips "~ can be your commander."
- Dyfed, the Guiding Hand: "[-x]: untap x target artifacts.": the parser skips "[-x]: untap x target artifacts."; "~ can be your commander.": the parser skips "~ can be your commander."
- Sash and Waistcoat, Unmen: new mechanic: manifest; "{3}: manifest the top card of your library. any player may activate this ability but only as a sorcery.": the parser skips "{3}: manifest the top card of your library. any player may activate this ability but only as a sorcery."
- Tolabow, Loch Rascal: "if ~ is your commander, the color identity of instant and sorcery cards in your deck can include one color of your choice not in your commander's color identity, and your deck can have any basic land cards.": condition decided by chance | no parsed effect; simulator reads the text ("commander's color identity")
- Boss Uramon, Shadow's Reach: new mechanic: shadow; "shadow": the parser skips "shadow"
- Istvan, Butcher of Eln: "~ attacks each combat if able.": no parsed effect; simulator reads the text ("attacks each combat if able"); "prevent all damage that would be dealt to ~ by creatures.": the parser skips "prevent all damage that would be dealt to ~ by creatures."
- Kuroki, Thief of Talents: "at the beginning of your end step, target opponent may draw four cards. if they do, look at that player's hand and you may cast a spell from their hand without paying its mana cost. if they don't, put two +1/+1 counters on ~.": FreeSpell: casts the best affordable card from hand, or the top card, for free
- Olinda the Oblivious: "whenever ~ enters or attacks, for each opponent, put an odor counter on up to one target creature that player controls without an odor counter on it. each of those creatures has "at the beginning of your upkeep, you lose 2 life" for as long as it has an odor counter on it.": OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals | OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals | OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals; "whenever ~ enters or attacks, for each opponent, put an odor counter on up to one target creature that player controls without an odor counter on it. each of those creatures has "at the beginning of your upkeep, you lose 2 life" for as long as it has an odor counter on it.": OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals | OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals | OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals
- Sahir, Visitor in Darkness: "whenever a source you control deals exactly 1 damage to you and whenever a spell or ability you control causes you to lose exactly 1 life, put a +1/+1 counter on ~.": trigger event never fires; "whenever a source you control deals exactly 1 damage to you and whenever a spell or ability you control causes you to lose exactly 1 life, if this is the second time this ability has resolved this turn, draw a card": trigger event never fires
- Thomil, the Destroyer: "[-5]: create a lord of the pit token.": the parser skips "[-5]: create a lord of the pit token."; "~ can be your commander.": the parser skips "~ can be your commander."
- Balefang the Unslayable: new mechanic: goad
- Dragon's Smile: "once during each of your turns, you may pay {0} rather than pay the mana cost for a spell you cast from exile.": no parsed effect; simulator reads the text ("you may pay "); "whenever ~ deals combat damage to a player, that player exiles that many cards from the top of their library. you may play those cards this turn.": Dig: look at the top N (3 if unnamed), take the best
- Jabs, Mistress of Mockery: "if a triggered ability of a permanent you control but don't own triggers, that ability triggers an additional time.": no parsed effect; simulator reads the text (" you control")
- Joven and Chandler: "whenever an artifact is put into a graveyard from the battlefield, put a number of +1/+1 counters equal to that artifact's mana value on ~.": the parser skips "whenever an artifact is put into a graveyard from the battlefield, put a number of +1/+1 counters equal to that artifact's mana value on ~."
- Matoc, Lavamancer: "whenever a source you control deals damage, if at least one permanent or player was dealt exactly 2 of that damage, exile the top card of your library. you may play it until the end of your next turn.": trigger event never fires | condition decided by chance | Dig: look at the top N (3 if unnamed), take the best
- The Unluckiest Planeswalker: "rulebreaker — a deck with this commander can have aura cards of any color identity and any basic land cards.": the parser skips "rulebreaker — a deck with this commander can have aura cards of any color identity and any basic land cards."; "~ can be your commander.": the parser skips "~ can be your commander."
- Autumn Willow, Harmony: "whenever you tap a land creature for mana, add an additional {g}.": the parser skips "whenever you tap a land creature for mana, add an additional {g}."
- Greensleeves: "[-3]: mill three cards. put all permanent cards from among them into your hand.": Dig: look at the top N (3 if unnamed), take the best; "[-8]: until end of turn, creatures you control have base power and toughness 8/8 and gain trample.": Rule "sets base power/toughness": special rule acted on in a simplified way; "[+2]: create a giant badger token.": the parser skips "[+2]: create a giant badger token."; "~ can be your commander.": the parser skips "~ can be your commander."
- Maular, the Next Evolution: "rulebreaker — a deck with this commander can have creature cards with mana value 7 or greater of any color identity and any basic land cards.": the parser skips "rulebreaker — a deck with this commander can have creature cards with mana value 7 or greater of any color identity and any basic land cards."
- Arzakon: "[-3]: create a black lotus token.": the parser skips "[-3]: create a black lotus token."; "~ can be your commander.": the parser skips "~ can be your commander."
- Chief Magistrate of Mercadia: "at the beginning of your upkeep, if you're the monarch, for each creature token you control, create a token that's a copy of it": condition decided by chance; "when ~ enters, you become the monarch.": the parser skips "when ~ enters, you become the monarch."
- Feroz, Ulgrotha's Warden: "[-7]: create a ~'s ban token.": the parser skips "[-7]: create a ~'s ban token."; "~ can be your commander.": the parser skips "~ can be your commander."
- Grizzlegom, Hurloon Hero: "rulebreaker — a deck with this commander can have any land cards.": the parser skips "rulebreaker — a deck with this commander can have any land cards."
- Itazura, Lingering Wick: "at the beginning of your upkeep, exile the top three cards of your library. each opponent secretly chooses a number 0 or greater. then those numbers are revealed. choose an opponent with the highest number. ~ deals that much damage to them, then they may cast a spell from among those cards without paying its mana cost. you put a card from among them that wasn't cast this way into your hand.": FreeSpell: casts the best affordable card from hand, or the top card, for free | Dig: look at the top N (3 if unnamed), take the best
- Jandor, Fortuned Traveler: "each beast, camel, horse, elephant, and wolf creature you control is a mount in addition to its other types and has saddle 2.": the parser skips "each beast, camel, horse, elephant, and wolf creature you control is a mount in addition to its other types and has saddle 2."
- Lyna, Veil of Vengeance: new mechanic: shadow; "{3}: put a shadow counter on another target creature. activate only as a sorcery.": OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals; "shadow": the parser skips "shadow"
- The Madcap Jester: "whenever a spell or ability you control causes one or more cards to be exiled from an opponent's library, you may play those cards until the end of your next turn. mana of any type can be spent to cast spells this way.": Dig: look at the top N (3 if unnamed), take the best; "whenever ~ attacks, each opponent exiles the top card of their library.": the parser skips "whenever ~ attacks, each opponent exiles the top card of their library."
- Massimo, the Magician: "whenever ~ or another creature you control enters, exile up to one target instant or sorcery card with mana value 1 from your graveyard. if a card is exiled this way, that creature gains "whenever ~ deals combat damage to a player, copy the exiled card. you may cast the copy without paying its mana cost."": Rule "grants an ability": a quoted trigger a permanent gains becomes its own; "base power equal to" grants are played; loyalty abilities given to planeswalkers are activated from the granting permanent; New Horizons' land mana is played; other quoted activated abilities given to other permanents are not; "whenever ~ or another creature you control enters, exile up to one target instant or sorcery card with mana value 1 from your graveyard. if a card is exiled this way, that creature gains "whenever ~ deals combat damage to a player, copy the exiled card. you may cast the copy without paying its mana cost."": Rule "grants an ability": a quoted trigger a permanent gains becomes its own; "base power equal to" grants are played; loyalty abilities given to planeswalkers are activated from the granting permanent; New Horizons' land mana is played; other quoted activated abilities given to other permanents are not
- The Muckslinger Gang: "each other creature you control gets +3/+3 as long as it's not attacking or blocking.": condition decided by chance
- Rikala, Homarid King: "at the beginning of your upkeep, put a tide counter on ~. then if there are four or more tide counters on ~, remove them.": OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals; "whenever you tap an island for mana, if there are three or more tide counters on ~, add an additional {u}.": the parser skips "whenever you tap an island for mana, if there are three or more tide counters on ~, add an additional {u}."
- Selenia, the Cursed Heart: "when ~ dies, create a legendary black aura curse enchantment token named ~'s curse attached to target opponent. the token has enchant player and "if enchanted player would lose life, they lose twice that much life instead."": Rule "grants an ability": a quoted trigger a permanent gains becomes its own; "base power equal to" grants are played; loyalty abilities given to planeswalkers are activated from the granting permanent; New Horizons' land mana is played; other quoted activated abilities given to other permanents are not; "if you would gain life, you gain twice that much life instead.": the parser skips "if you would gain life, you gain twice that much life instead."
- Sifa Grent: new mechanic: goad; "[-6]: each opponent exiles the top two cards of their library. until end of turn, you may play those cards without paying their mana costs.": FreeSpell: casts the best affordable card from hand, or the top card, for free | Dig: look at the top N (3 if unnamed), take the best; "~ can be your commander.": the parser skips "~ can be your commander."
- Tsagan, Raider Warlord: new mechanic: start your engines!; "start your engines!": the parser skips "start your engines!"
- Venser, Visionary Traveler: "each nontoken creature you control that wasn't cast from your hand enters with two additional +1/+1 counters on it.": the parser skips "each nontoken creature you control that wasn't cast from your hand enters with two additional +1/+1 counters on it."; "~ can be your commander.": the parser skips "~ can be your commander."
- The Weaver King: new mechanic: shadow; "shadow": the parser skips "shadow"
- Whtz, the Bibliophile: "rulebreaker — a deck with this commander has no maximum deck size.": the parser skips "rulebreaker — a deck with this commander has no maximum deck size."
- Zagorka, Mother of Sanctum: "at the beginning of your end step, each player may create a tapped land token named sanctum with "{t}: add one mana of any color." each opponent who does can't attack you during their next turn.": Rule "grants an ability": a quoted trigger a permanent gains becomes its own; "base power equal to" grants are played; loyalty abilities given to planeswalkers are activated from the granting permanent; New Horizons' land mana is played; other quoted activated abilities given to other permanents are not
- The Everforger: "whenever you cast an artifact creature or equipment spell, you may copy that spell. do this only once each turn.": Copy: token copy of a creature; spell copies repeat your last instant/sorcery; "becomes a copy" takes size and keywords; "rulebreaker — a deck with this commander can have artifact creature and equipment cards of any color identity and any basic land cards.": the parser skips "rulebreaker — a deck with this commander can have artifact creature and equipment cards of any color identity and any basic land cards."
- Valko Indorian: "rulebreaker — a deck with this commander can have phyrexian cards of any color identity and any basic land cards.": the parser skips "rulebreaker — a deck with this commander can have phyrexian cards of any color identity and any basic land cards."
- Ruby Collector: new mechanic: conjure; "when you attack with three or more creatures, conjure a card named mox ruby into your hand. this ability triggers only once.": no parsed effect
- Case of the Lost Witness: new mechanic: conjure; "you may look at the top card of your library any time and you may play lands and cast spells from the top of your library.": no parsed effect; simulator reads the text ("from the top"); "to solve — you control a legendary homunculus.": the parser skips "to solve — you control a legendary homunculus."
- Emerald Collector: new mechanic: conjure; "when you draw your third card in a turn, conjure a card named mox emerald into your hand. this ability triggers only once.": no parsed effect; "{2}{g}: ~ has base power and toughness 4/4 until end of turn.": Rule "sets base power/toughness": special rule acted on in a simplified way
- Oracle of the Alpha: new mechanic: conjure; "when ~ enters, conjure the power nine into your library, then shuffle.": no parsed effect
- Pearl Collector: new mechanic: conjure; "at the beginning of your second main phase, if you gained 4 or more life this turn, conjure a card named mox pearl into your hand. this ability triggers only once.": no parsed effect
- Perforator Crocodile: new mechanic: conjure; "when ~ enters, for each creature your opponents control, conjure a card named stab wound onto the battlefield attached to that creature.": no parsed effect
- Overcooked: new mechanic: conjure
- Sapphire Collector: new mechanic: conjure; "when you cast your second noncreature spell in a turn, conjure a card named mox sapphire into your hand. this ability triggers only once.": no parsed effect
- Jet Collector: new mechanic: conjure; "at the beginning of your second main phase, if four or more cards are in your graveyard, conjure a card named mox jet into your hand. this ability triggers only once.": no parsed effect; "{x}{b}: put target creature card with mana value x from your graveyard onto the battlefield with a finality counter on it. activate only as a sorcery.": OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals
- Euru, Acorn Scrounger: new mechanic: conjure; new mechanic: forage; "whenever one or more squirrels you control deal combat damage to a player, you may sacrifice a token. if you do, put an acorn counter on each permanent you control named chitterspitter.": OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals; "when ~ enters, you may forage. when you do, conjure a card named chitterspitter onto the battlefield.": the parser skips "when ~ enters, you may forage. when you do, conjure a card named chitterspitter onto the battlefield."
- Jeweled Amulet: "{1}, {t}: put a charge counter on ~. note the type of mana spent to pay this activation cost. activate only if there are no charge counters on ~.": condition decided by chance | OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals

## Not played at all

- Nivea, Beloved Battlemage: "whenever a creature you control becomes blocked, you may untap it and remove it from combat.": trigger event never fires | Rule "untaps your creatures": special rule acted on in a simplified way; "{5}{w}{w}{w}, sacrifice ~: create an akroma, angel of wrath token.": no parsed effect
- Glava, Five-Advents Mage: "whenever you cast a permanent spell with {x} in its mana cost or activate an ability with {x} in its activation cost that isn't a mana ability, you may have the value of x become 5. do this only once each turn.": the parser skips "whenever you cast a permanent spell with {x} in its mana cost or activate an ability with {x} in its activation cost that isn't a mana ability, you may have the value of x become 5. do this only once each turn."
- Ashaya's Enduring Bond: new mechanic: discover; "discover x, where x is the amount of mana spent to cast ~.": the parser skips "discover x, where x is the amount of mana spent to cast ~."; "~ can be your commander.": the parser skips "~ can be your commander."
- Elda, Conjurer of Spectacle: "the first nonlegendary creature spell you cast each turn has demonstrate.": the parser skips "the first nonlegendary creature spell you cast each turn has demonstrate."

## Already in the league database

- Chaos Warp
- Chromatic Lantern
- Fellwar Stone
- Mind Stone
- Swiftfoot Boots
- Thought Vessel
- Exotic Orchard
- Path of Ancestry
