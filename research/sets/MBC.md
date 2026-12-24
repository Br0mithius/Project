# Mystery Booster Commander Edition (MBC): what the simulator plays

Written by `examples/set_import.rs`; cards fetched 2026-12-24, set out 2026-10-19.
Off by default (`data/sets_on.txt`).

| | Cards |
|---|---|
| Read in full, each part played exactly | 54 |
| Partly played | 16 |
| Not played at all | 2 |
| Already in the league database | 8 |
| Total | 80 |

"Read in full" is the parser's own verdict. Each card still needs a test against its printed text
before it counts as exact.

Checked card by card (`MBC_verdicts.tsv`): 60 exact, each named by a test in play; 12 partial; 0 missing.

## New mechanics, most cards first

- **shadow** (3): Boss Uramon, Shadow's Reach; Lyna, Veil of Vengeance; The Weaver King
- **forage** (1): Euru, Acorn Scrounger
- **manifest** (1): Sash and Waistcoat, Unmen

## New ability words, a label with no rules of its own

- rulebreaker (8): Seluma, Light of Aysen; Tolabow, Loch Rascal; The Unluckiest Planeswalker; Maular, the Next Evolution; Grizzlegom, Hurloon Hero; Whtz, the Bibliophile; The Everforger; Valko Indorian

## Words no league card uses, on two cards or more

- conjure (10): Ruby Collector; Case of the Lost Witness; Emerald Collector; Oracle of the Alpha; Pearl Collector; Perforator Crocodile; Overcooked; Sapphire Collector; Jet Collector; Euru, Acorn Scrounger
- activation (2): Glava, Five-Advents Mage; Jeweled Amulet

## What stops the other cards, most cards first

- not played: event: Other, trigger not known (7): Nivea, Beloved Battlemage; Sahir, Visitor in Darkness; Chira, All In; Joven and Chandler; Matoc, Lavamancer; Glava, Five-Advents Mage; The Madcap Jester
- approximated: static, effect not known (2): Istvan, Butcher of Eln; Case of the Lost Witness
- approximated: activated ability, Rule "sets base power/toughness" (1): Emerald Collector
- approximated: loyalty ability, Dig (1): Worzel, the Protector
- approximated: loyalty ability, Rule "sets base power/toughness" (1): Greensleeves
- approximated: static, condition decided by chance (1): The Muckslinger Gang

## Read in full

- Ekthi, Contaminator Priest
- Grakk the Pacifist
- Seluma, Light of Aysen
- Yume, Chronicler of Valor
- Dyfed, the Guiding Hand
- Flitwing, Lyev Detective
- Grandmother Goby
- Gustha Ebbasdotter
- Tolabow, Loch Rascal
- Kuroki, Thief of Talents
- Miss Highwater
- Olinda the Oblivious
- Thomil, the Destroyer
- Balefang the Unslayable
- Dragon's Smile
- Jabs, Mistress of Mockery
- The Unluckiest Planeswalker
- Autumn Willow, Harmony
- Blor the Impervious
- Maular, the Next Evolution
- Meatsqueak, Hoard Lord
- Arzakon
- Ashaya's Enduring Bond
- Chief Magistrate of Mercadia
- Davvol, Evincar of Rath
- Elda, Conjurer of Spectacle
- Feroz, Ulgrotha's Warden
- Grizzlegom, Hurloon Hero
- Homer, the Hermit
- Itazura, Lingering Wick
- Jandor, Fortuned Traveler
- Massimo, the Magician
- Nephilim Epochal
- Olag and Miau, New Friends
- Rikala, Homarid King
- Selenia, the Cursed Heart
- Sifa Grent
- Tresserhorn's Lord, Returned
- Tsagan, Raider Warlord
- Uugguu, the Omniplasm
- Venser, Visionary Traveler
- Whtz, the Bibliophile
- Zagorka, Mother of Sanctum
- The Everforger
- Valko Indorian
- Ruby Collector
- Oracle of the Alpha
- Pearl Collector
- Perforator Crocodile
- Overcooked
- Sapphire Collector
- Jet Collector
- Dust to Dust
- Jeweled Amulet

## Partly played

- Nivea, Beloved Battlemage: "whenever a creature you control becomes blocked, you may untap it and remove it from combat.": trigger event never fires
- Worzel, the Protector: "[-1]: look at the top six cards of your library. you may reveal a planeswalker or basic plains card from among them and put it into your hand. put the rest on the bottom of your library in a random order.": Dig: look at the top N (3 if unnamed), take the best
- Sash and Waistcoat, Unmen: new mechanic: manifest
- Boss Uramon, Shadow's Reach: new mechanic: shadow
- Istvan, Butcher of Eln: "~ attacks each combat if able.": no parsed effect; simulator reads the text ("attacks each combat if able")
- Sahir, Visitor in Darkness: "whenever a source you control deals exactly 1 damage to you and whenever a spell or ability you control causes you to lose exactly 1 life, put a +1/+1 counter on ~.": trigger event never fires; "whenever a source you control deals exactly 1 damage to you and whenever a spell or ability you control causes you to lose exactly 1 life, if this is the second time this ability has resolved this turn, draw a card": trigger event never fires
- Joven and Chandler: "whenever an artifact is put into a graveyard from the battlefield, put a number of +1/+1 counters equal to that artifact's mana value on ~.": trigger event never fires
- Matoc, Lavamancer: "whenever a source you control deals exactly 2 damage, exile the top card of your library. you may play it until the end of your next turn.": trigger event never fires | Dig: look at the top N (3 if unnamed), take the best
- Greensleeves: "[-8]: until end of turn, creatures you control have base power and toughness 8/8 and gain trample.": Rule "sets base power/toughness": special rule acted on in a simplified way
- Lyna, Veil of Vengeance: new mechanic: shadow
- The Madcap Jester: "whenever a spell or ability you control causes one or more cards to be exiled from an opponent's library, you may play those cards until the end of your next turn. mana of any type can be spent to cast spells this way.": trigger event never fires
- The Muckslinger Gang: "each other creature you control gets +3/+3 as long as it's not attacking or blocking.": condition decided by chance
- The Weaver King: new mechanic: shadow
- Case of the Lost Witness: "as long as ~ is solved, you may look at the top card of your library any time and you may play lands and cast spells from the top of your library.": no parsed effect; simulator reads the text ("from the top")
- Emerald Collector: "{2}{g}: ~ has base power and toughness 4/4 until end of turn.": Rule "sets base power/toughness": special rule acted on in a simplified way
- Euru, Acorn Scrounger: new mechanic: forage

## Not played at all

- Chira, All In: "whenever you discard one or more cards at random, select one or more targets at random, choose one or more modes at random, flip one or more coins, or roll one or more dice, put a +1/+1 counter on ~ and create a tapped treasure token.": trigger event never fires
- Glava, Five-Advents Mage: "whenever you cast a permanent spell with {x} in its mana cost or activate an ability with {x} in its activation cost that isn't a mana ability, you may have the value of x become 5. do this only once each turn.": trigger event never fires

## Already in the league database

- Chaos Warp
- Chromatic Lantern
- Fellwar Stone
- Mind Stone
- Swiftfoot Boots
- Thought Vessel
- Exotic Orchard
- Path of Ancestry
