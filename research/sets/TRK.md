# Star Trek (TRK): what the simulator plays

Written by `examples/set_import.rs`; cards fetched 2026-12-24, set out 2026-11-13.
Off by default (`data/sets_on.txt`).

| | Cards |
|---|---|
| Read in full, each part played exactly | 233 |
| Partly played | 72 |
| Not played at all | 1 |
| Already in the league database | 0 |
| Total | 306 |

"Read in full" is the parser's own verdict. Each card still needs a test against its printed text
before it counts as exact.

Checked card by card (`TRK_verdicts.tsv`): 291 exact, each named by a test in play; 11 partial; 4 missing.

## New mechanics, most cards first

- **station** (13): Oberth-Class Starship; U.S.S. Enterprise-A, Free Spirit; U.S.S. Excelsior, Cutting Edge; Enterprise NX-01; Suurok-Class Science Vessel; U.S.S. Reliant, From Hell's Heart; D-7 Battle Cruiser; Sarcophagus, Ship of the Dead; U.S.S. Voyager, Lone Wanderer; Class-F Shuttlecraft; Deep Space 9; U.S.S. Cerritos, Following Up; U.S.S. Enterprise-D, Galaxy-Class
- **beam me up** (10): Federation Resupply; Pure Energy; There's Coffee in that Nebula; Energize; Open Communications; Pattern Buffer Preservation; Boarding Action; Transporter Malfunction; Adversary by Algorithm; Final Frontier
- **assimilate** (1): Borg Cube
- **sunburst** (1): Engineered Explosives

## New ability words, a label with no rules of its own

- federation (6): Saavik, Stoic Student; Hoshi Sato, Exolinguist; Infinite Diversity; Captain Jonathan Archer; Sarek, Federation Ambassador; Starfleet Academy

## Words no league card uses, on two cards or more

- differently (14): Excalbian Gamemaster; Cloak and Phaser; Deep Space Scan; Ensign Pavel Chekov; Seven of Nine, Unassimilated; Suus Mahna Practitioner; The Destruction of Praxis; Pah-Wraith; Astute Terraformer; Branching Timeline; Captain Pike, Fullness of Time; Species 8472; Warp Speed; The Traveler
- dilemma (9): Captain Benjamin Sisko; The Caretaker; Jett Reno, Problem Solver; Melkotian Adjudicator; Elim Garak, Simple Tailor; Gabriel Lorca, Mirror Menace; Obsidian Order Operative; Tell Me What You See; Seven of Nine
- beamed (2): Marooned; Scotty, Miracle Worker

## What stops the other cards, most cards first

- approximated: activated ability, OtherCounters (17): Oberth-Class Starship; U.S.S. Enterprise-A, Free Spirit; U.S.S. Excelsior, Cutting Edge; Enterprise NX-01; H.M.S. Bounty, Unlikely Timeship; Romulan Bird-of-Prey; Suurok-Class Science Vessel; U.S.S. Reliant, From Hell's Heart; and 9 more
- not played: keyword beam me up (10): Federation Resupply; Pure Energy; There's Coffee in that Nebula; Energize; Open Communications; Pattern Buffer Preservation; Boarding Action; Transporter Malfunction; and 2 more
- approximated: static, effect not known (8): Pet Sehlat; Starfleet Spanner Jockey; Zefram Cochrane, Warp Pioneer; Collective Drone; Ravenous Cosmozoan; Captain Kathryn Janeway; Captain Pike, Fullness of Time; The Traveler
- approximated: enters, Lock (5): Vexing Drone; Enterprise NX-01; Subcommander T'Pol; Constable Odo; Type-2 Phaser
- approximated: spell resolves, Dig (5): There's Coffee in that Nebula; Pattern Buffer Preservation; Encounter the Unknown; Reckless Impulse; First Contact
- not played: text the reader skips (5): Marooned; Scotty, Miracle Worker; Species 8472; Engineered Explosives; Starfleet Academy
- approximated: enters, Dig (3): Rutherford, Upgraded Ensign; Silicate Surveyor; Spock, Always Your Friend
- approximated: enters, FreeSpell (2): U.S.S. Voyager, Lone Wanderer; Hit It!
- approximated: event: Cast, OtherCounters (2): Anthropological Mission; Romulan Bird-of-Prey
- approximated: event: Death, OtherCounters (2): Vengeance Mission; Sarcophagus, Ship of the Dead
- approximated: event: OtherEnters, OtherCounters (2): Conquest Mission; Support Mission
- approximated: spell resolves, Lock (2): Set Phasers to . . .; Consider the Prime Directive
- approximated: activated ability, Copy (1): Gwyndala, the Progeny
- approximated: activated ability, Dig (1): Temporal Anomaly
- approximated: activated ability, Lock (1): Suus Mahna Practitioner
- approximated: activated ability, Rule "grants an ability" (1): Nog, Ambitious Cadet
- approximated: activated ability, Rule "recycles a graveyard card" (1): Cybernetic Specialist
- approximated: activated ability, Rule "sets base power/toughness" (1): Seven of Nine, Unassimilated
- approximated: deals combat damage to a player, OtherCounters (1): U.S.S. Reliant, From Hell's Heart
- approximated: dies, Dig (1): Tasha Yar, Out of Time
- approximated: enters, OtherCounters (1): U.S.S. Reliant, From Hell's Heart
- approximated: event: Landfall, OtherCounters (1): Exploratory Mission
- approximated: event: OtherEnters, Rule "grants an ability" (1): Q, Stacking the Deck
- approximated: event: OthersAttack, Dig (1): Kirk, Commanding Officer
- approximated: event: Tapped, OtherCounters (1): Beckett Mariner, Impetuous Ensign
- approximated: spell resolves, FreeSpell (1): Brazen Bluff
- approximated: static, Dig (1): Captain Pike, Fullness of Time
- approximated: static, Doubler (1): Dr. Joseph M'Benga
- approximated: static, OtherCounters (1): Lt. Cmdr. Geordi La Forge
- approximated: static, Rule "grants an ability" (1): Rok-Tahk, Budding Scientist
- not played: enters, effect not known (1): Marooned
- not played: spell resolves, effect not known (1): Live Long and Prosper

## Read in full

- 70,000 Light-Years from Home
- Andromedan Automatons
- Antagonist Incorporator
- Assembly Specialist
- Brad Boimler, Eager Ensign
- Captain Benjamin Sisko
- Captain Jean-Luc Picard
- Command Decision
- Command Subadjunct
- Deanna Troi, Psychic Counsel
- DOT-7 Repair Squad
- Dr. Beverly Crusher
- Dr. McCoy, Surly Surgeon
- Emergency Medical Hologram
- Excalbian Gamemaster
- Federation Field Medic
- Free Borg Revolutionaries
- Ghost of Illyria
- Hologram Janeway
- Malfunctioning Holodeck
- The Measure of a Man
- Miles O'Brien, Transporter Ops
- The Needs of the Many
- Peace in Our Time
- Picard, Leading by Example
- Primary Unimatrix Adjunct
- Saavik, Stoic Student
- Shields Up!
- Shuttle Ace
- Sulu, Space Swashbuckler
- Tactical Officer
- Test of Conviction
- Troubling Tribbles
- Una Chin-Riley, Number One
- The Caretaker
- Cetacean Ops
- Cloak and Phaser
- Cloistered Telepath
- Data, New Life
- Deep Space Scan
- Dominion Saboteur
- Emergency Holographic Crew
- Ensign Pavel Chekov
- Federation Probe
- Guidance Failure
- Highly Illogical
- Hoshi Sato, Exolinguist
- Humpback Whales
- Interstellar Effigy
- Jett Reno, Problem Solver
- Kobayashi Maru Scenario
- Lieutenant Commander Data
- Make It So
- Melkotian Adjudicator
- Mr. Spock, Science Officer
- Nyota Uhura, Communications
- Rules of Acquisition
- Test of Priorities
- Those Old Scientists
- V'Ger, the Intruder
- Vulcan Mind-Meld
- Wesley Crusher, Starfleet Cadet
- Armus, Skin of Evil
- Assault Drone
- Automated Warfare System
- Bat'leth
- Battle-Scarred Survivalist
- Blastoneuron
- Cha'DIch Investigator
- Collation Trimatrix
- Commander Raffi Musiker
- D'Ghor Bloodletter
- Death Is Irrelevant
- The Destruction of Praxis
- De-evolve
- Eject the Warp Core
- Elim Garak, Simple Tailor
- Fugitive Listener
- Gabriel Lorca, Mirror Menace
- General Chang, Cold Warrior
- Georgiou, Terran Emperor
- A Good Day to Die
- Grand Nagus Zek
- Gul Dukat, Colonial Prefect
- He's Dead, Jim
- Hive Mind Coprocessor
- Impossible Choice
- In the Pale Moonlight
- Kai Winn, Faithless Leader
- Khan, Vengeful Heart
- Obsidian Order Operative
- Organic Avulsion Unit
- Overflow Submatrix
- Relentless Drednok
- Resistance Is Futile
- Rogue Artificial Intelligence
- Salt Vampire
- Sela, Tal Shiar Paradox
- Storied Veteran
- Stray from History
- Tal Shiar Operative
- Tell Me What You See
- Tenacious Drone
- Test of Loyalty
- Academy Instructor
- Cantankerous Captain
- Captain James T. Kirk
- Captain Michael Burnham
- Captain's Tutelage
- Dahar Master
- Dominion Infiltration
- Erica Ortegas, Plucky Pilot
- Genesis Effect
- Horta
- Infinite Diversity
- Khaaaaaaaaaaaannn!
- Khan, Despot by Design
- La'An Noonien-Singh, Security
- Lwaxana Troi, Charming Guest
- Munitions Enthusiast
- The Naked Time
- Pah-Wraith
- Perils of the Past
- Planetary Bombardment
- Planetary Patrol
- Plasma Cascade
- Quark, Humble Proprietor
- Red Alert!
- Savvy Profiteer
- Starfleet Security
- Tal Shiar Analyst
- Targ Wrangler
- Test of Identity
- Will Riker, First in the Field
- Worf, Intelligence Contractor
- The Wrath of Khan
- Amok Time
- Astute Terraformer
- Branching Timeline
- Captain Jonathan Archer
- Cold-Blooded Crew
- Common Goal
- Culber and Stamets, Star-Crossed
- Dathon and Picard at El-Adrel
- David and Carol Marcus, Creators
- Dominion Assault Force
- Dominion Supervisor
- Dr. Leonard "Bones" McCoy
- Genesis Device
- Holo-Engineer
- Hologram Stalker
- I'm a Doctor, Not a . . .
- Jadzia Dax, Living Legacy
- Jake Sisko, War Correspondent
- MACO Strike Team
- Moopsy
- Mugato
- Neelix, Moral Support
- Photosynthetic Physician
- Saru, Unthreatened
- Saurian Explorer
- Stable Wormhole
- Sylvia Tilly, Joy of Discovery
- Syndicate Liquidators
- Temporal Conqueror
- Test of Courage
- Warp Speed
- Xenobotanist
- Xindi Surveyors
- All Good Things...
- The City on the Edge of Forever
- Cleveland Booker, Empath
- Dal R'El, Augment Orphan
- Daniels, Temporal Agent
- Dathon, His Heart Open
- The Doctor, EMH
- The Duras Sisters
- D'Vana Tendi, Optimistic Ensign
- Gowron, Eager for Battle
- Gray and Adira, Forever Joined
- Hemmer, Fixing What Is Broken
- The Inner Light
- Kira Nerys, Firebrand
- Locutus, the One Who Speaks
- Lore, Positronic Provocateur
- L'Rell, Fierce Visionary
- Mirror Universe Intrusion
- Phlox, Unorthodox Doctor
- Sarek, Federation Ambassador
- Seven of Nine
- Vash, Freelance Archaeologist
- Worf, Honor-Bound Warrior
- Year of Hell
- Zero, Incorporeal Sensate
- Combadge
- Crystalline Entity
- The Holodeck
- Isolinear Processor
- Replicator
- Sickbay
- Tea, Earl Grey, Hot
- Tricorder
- Warp Core
- Andoria
- Artificial Anomaly
- Bajor
- Blood Crypt
- Breeding Pool
- Cardassia Prime
- Earth, Sector 001
- Federation Outpost
- Ferenginar
- Gaseous Anomaly
- Godless Shrine
- Hallowed Fountain
- Ni'Var Science Academy
- Orion
- Overgrown Tomb
- Q Continuum
- Qo'noS
- Quark's Bar
- Risa
- Romulus
- Sacred Foundry
- Spatial Anomaly
- Steam Vents
- Stomping Ground
- Subspace Anomaly
- Temple Garden
- Unexplored Territory
- The Unicomplex
- Vulcan
- Watery Grave

## Partly played

- Conquest Mission: "whenever a nontoken artifact you control enters, put a quest counter on ~.": OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals
- Federation Resupply: new mechanic: beam me up; "beam me up {3}{w}": keyword beam me up {3}{w} isn't played
- Oberth-Class Starship: new mechanic: station; "tap another untapped creature you control: put charge counters equal to its power on ~. activate only as a sorcery.": OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals
- Pet Sehlat: "~ can't attack alone.": no parsed effect; simulator reads the text ("can't attack")
- Pure Energy: new mechanic: beam me up; "beam me up {2}{w}": keyword beam me up {2}{w} isn't played
- Rutherford, Upgraded Ensign: "when ~ enters, look at the top six cards of your library. you may reveal an artifact card from among them and put it into your hand. put the rest on the bottom of your library in a random order.": Dig: look at the top N (3 if unnamed), take the best
- Set Phasers to . . .: "choose one —": Lock: can't attack or block (abilities kept); short locks tap and stun | OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals
- There's Coffee in that Nebula: new mechanic: beam me up; "look at the top five cards of your library. you may reveal a plains card or nonland permanent card with mana value 3 or less from among them and put it into your hand. put the rest on the bottom in a random order.": Dig: look at the top N (3 if unnamed), take the best; "beam me up {2}{w}": keyword beam me up {2}{w} isn't played
- U.S.S. Enterprise-A, Free Spirit: new mechanic: station; "tap another untapped creature you control: put charge counters equal to its power on ~. activate only as a sorcery.": OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals
- U.S.S. Excelsior, Cutting Edge: new mechanic: station; "tap another untapped creature you control: put charge counters equal to its power on ~. activate only as a sorcery.": OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals
- Vexing Drone: "when ~ enters, tap target creature an opponent controls.": Lock: can't attack or block (abilities kept); short locks tap and stun
- Anthropological Mission: "whenever you cast a noncreature spell, put a quest counter on ~. draw a card.": OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals
- Consider the Prime Directive: "choose one —": Lock: can't attack or block (abilities kept); short locks tap and stun | OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals
- Energize: new mechanic: beam me up; "beam me up {3}{u}": keyword beam me up {3}{u} isn't played
- Enterprise NX-01: new mechanic: station; "when ~ enters, tap target creature an opponent controls and put a stun counter on it.": Lock: can't attack or block (abilities kept); short locks tap and stun | OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals; "tap another untapped creature you control: put charge counters equal to its power on ~. activate only as a sorcery.": OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals
- Gwyndala, the Progeny: "{2}: each equipment token you control becomes a copy of target equipment you control until end of turn.": Copy: token copy of a creature; spell copies repeat your last instant/sorcery; "becomes a copy" takes size and keywords
- H.M.S. Bounty, Unlikely Timeship: "tap another untapped creature you control: put charge counters equal to its power on ~. activate only as a sorcery.": OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals
- Lt. Cmdr. Geordi La Forge: "if you would put one or more charge counters on an artifact you control, put twice that many charge counters on that artifact instead.": OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals | Doubler: doubles tokens, counters or damage (no stacking order)
- Marooned: "when ~ enters, you may pay {3}. if you do, tap enchanted permanent.": no parsed effect; "enchanted permanent doesn't untap during its controller's untap step and can't be beamed up.": the parser skips "enchanted permanent doesn't untap during its controller's untap step and can't be beamed up."
- Open Communications: new mechanic: beam me up; "beam me up {2}{u}": keyword beam me up {2}{u} isn't played
- Romulan Bird-of-Prey: "whenever you cast a noncreature spell, if ~ isn't a creature, put two charge counters on it.": OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals; "tap another untapped creature you control: put charge counters equal to its power on ~. activate only as a sorcery.": OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals
- Seven of Nine, Unassimilated: "{6}{u}: ~'s base power and toughness become 7/9. activate only if you control seven or more differently named lands.": Rule "sets base power/toughness": special rule acted on in a simplified way
- Starfleet Spanner Jockey: "as long as you've cast a noncreature spell this turn, ~ can attack as though it didn't have defender.": no parsed effect; simulator reads the text ("cast a noncreature spell this turn")
- Subcommander T'Pol: "when ~ enters, choose one —": Lock: can't attack or block (abilities kept); short locks tap and stun | OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals
- Suurok-Class Science Vessel: new mechanic: station; "tap another untapped creature you control: put charge counters equal to its power on ~. activate only as a sorcery.": OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals
- Suus Mahna Practitioner: "{4}{u}, {t}: tap target creature. this ability costs {x} less to activate, where x is the number of differently named lands you control.": Lock: can't attack or block (abilities kept); short locks tap and stun
- Zefram Cochrane, Warp Pioneer: "you may look at the top card of your library any time.": no parsed effect; simulator reads the text ("look at the top ")
- Collective Drone: "~'s power is equal to the number of artifact creatures you control.": no parsed effect; simulator reads the text (" you control")
- Pattern Buffer Preservation: new mechanic: beam me up; "look at the top two cards of your library. put one of them into your hand and the other into your graveyard.": Dig: look at the top N (3 if unnamed), take the best; "beam me up {1}{b}": keyword beam me up {1}{b} isn't played
- U.S.S. Reliant, From Hell's Heart: new mechanic: station; "whenever ~ enters or deals combat damage to a player, return target creature card with mana value 4 or less from your graveyard to the battlefield with a finality counter on it.": OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals; "whenever ~ enters or deals combat damage to a player, return target creature card with mana value 4 or less from your graveyard to the battlefield with a finality counter on it.": OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals; "tap another untapped creature you control: put charge counters equal to its power on ~. activate only as a sorcery.": OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals
- Vengeance Mission: "whenever a creature dies, put a quest counter on ~.": OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals
- Beckett Mariner, Impetuous Ensign: "whenever ~ becomes tapped, put a promotion counter on ~.": OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals
- Boarding Action: new mechanic: beam me up; "beam me up {2}{r}": keyword beam me up {2}{r} isn't played
- Brazen Bluff: "choose target noncreature spell an opponent controls. that player may exile it. if they don't, you may cast a noncreature spell from your hand without paying its mana cost.": FreeSpell: casts the best affordable card from hand, or the top card, for free
- D-7 Battle Cruiser: new mechanic: station; "tap another untapped creature you control: put charge counters equal to its power on ~. activate only as a sorcery.": OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals
- Encounter the Unknown: "choose one —": Dig: look at the top N (3 if unnamed), take the best
- Exploratory Mission: "whenever a land you control enters, put a quest counter on ~.": OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals
- Q, Stacking the Deck: "when q enters, shuffle your library, then exile cards from the top of your library until you exile a nonland card. that nonland card gains "exile a card from your hand: create a copy of ~. you may cast the copy. activate only during your turn and only if ~ is exiled."": Rule "grants an ability": a quoted trigger a permanent gains becomes its own; "base power equal to" grants are played; loyalty abilities given to planeswalkers are activated from the granting permanent; New Horizons' land mana is played; other quoted activated abilities given to other permanents are not
- Ravenous Cosmozoan: "~ costs {1} less to cast for each noncreature, nonland card in your graveyard.": no parsed effect; simulator reads the text (" in your graveyard")
- Reckless Impulse: "exile the top two cards of your library. until the end of your next turn, you may play those cards.": Dig: look at the top N (3 if unnamed), take the best
- Sarcophagus, Ship of the Dead: new mechanic: station; "whenever a creature dies, if ~ isn't a creature, put a charge counter on it.": OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals; "tap another untapped creature you control: put charge counters equal to its power on ~. activate only as a sorcery.": OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals
- Silicate Surveyor: "when ~ enters, exile the top card of your library. until the end of your next turn, you may play that card.": Dig: look at the top N (3 if unnamed), take the best
- Tasha Yar, Out of Time: "when ~ dies, exile the top card of your library. until the end of your next turn, you may play that card.": Dig: look at the top N (3 if unnamed), take the best
- Transporter Malfunction: new mechanic: beam me up; "beam me up {3}{r}{r}{r}": keyword beam me up {3}{r}{r}{r} isn't played
- Adversary by Algorithm: new mechanic: beam me up; "beam me up {3}{g}": keyword beam me up {3}{g} isn't played
- Captain Kathryn Janeway: "you may play an additional land on each of your turns.": no parsed effect; simulator reads the text ("play an additional land on each of your turns")
- Captain Pike, Fullness of Time: "~'s power and toughness are each equal to the number of differently named lands you control.": no parsed effect; simulator reads the text (" you control"); "you may look at the top card of your library any time.": no parsed effect; simulator reads the text ("look at the top "); "you may play lands from the top of your library.": Dig: look at the top N (3 if unnamed), take the best
- Dr. Joseph M'Benga: "if you would put one or more counters on a creature you control, put twice that many of each of those kinds of counters on that creature instead.": Doubler: doubles tokens, counters or damage (no stacking order)
- Final Frontier: new mechanic: beam me up; "beam me up {1}{g}": keyword beam me up {1}{g} isn't played
- First Contact: "mill four cards. you may put a permanent card from among them into your hand.": Dig: look at the top N (3 if unnamed), take the best
- Rok-Tahk, Budding Scientist: "creatures you control have "{t}: add {g}{g}."": Rule "grants an ability": a quoted trigger a permanent gains becomes its own; "base power equal to" grants are played; loyalty abilities given to planeswalkers are activated from the granting permanent; New Horizons' land mana is played; other quoted activated abilities given to other permanents are not
- Species 8472: "~ can't be the target of abilities from artifact sources your opponents control.": the parser skips "~ can't be the target of abilities from artifact sources your opponents control."
- Support Mission: "whenever a creature you control enters, put a quest counter on ~.": OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals
- U.S.S. Discovery, at Black Alert: "tap another untapped creature you control: put charge counters equal to its power on ~. activate only as a sorcery.": OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals
- U.S.S. Voyager, Lone Wanderer: new mechanic: station; "when ~ enters, reveal cards from the top of your library until you reveal two land cards. put those land cards onto the battlefield tapped and the rest on the bottom of your library in a random order.": FreeSpell: casts the best affordable card from hand, or the top card, for free; "tap another untapped creature you control: put charge counters equal to its power on ~. activate only as a sorcery.": OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals
- Borg Cube: new mechanic: assimilate; "tap another untapped creature you control: put charge counters equal to its power on ~. activate only as a sorcery.": OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals
- Constable Odo: "when ~ enters, choose one —": Lock: can't attack or block (abilities kept); short locks tap and stun | OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals
- Hit It!: "when ~ enters, reveal the top five cards of your library. put a land card from among them onto the battlefield tapped and the rest into your graveyard.": FreeSpell: casts the best affordable card from hand, or the top card, for free
- Kirk, Commanding Officer: "whenever you attack while creatures you control have total power 8 or greater, exile the top card of your library. you may play that card this turn.": Dig: look at the top N (3 if unnamed), take the best
- Live Long and Prosper: "~ can't be countered.": no parsed effect
- Nog, Ambitious Cadet: "{1}: if ~ is a rogue, it becomes a ferengi scout 3/4 and gains "whenever ~ becomes tapped, surveil 2."": Rule "grants an ability": a quoted trigger a permanent gains becomes its own; "base power equal to" grants are played; loyalty abilities given to planeswalkers are activated from the granting permanent; New Horizons' land mana is played; other quoted activated abilities given to other permanents are not; "{3}: if ~ is a scout, it becomes a ferengi officer and gains "you may play lands from your graveyard" and "you may play an additional land on each of your turns."": Rule "grants an ability": a quoted trigger a permanent gains becomes its own; "base power equal to" grants are played; loyalty abilities given to planeswalkers are activated from the granting permanent; New Horizons' land mana is played; other quoted activated abilities given to other permanents are not
- Spock, Always Your Friend: "when ~ enters, look at the top four cards of your library. you may reveal a noncreature, nonland card from among them and put it into your hand. put the rest on the bottom of your library in any order.": Dig: look at the top N (3 if unnamed), take the best
- The Traveler: "~'s power is equal to the number of differently named lands you control.": no parsed effect; simulator reads the text (" you control")
- Class-F Shuttlecraft: new mechanic: station; "tap another untapped creature you control: put charge counters equal to its power on ~. activate only as a sorcery.": OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals
- Cybernetic Specialist: "{1}, {t}: put target card from your graveyard on the bottom of your library.": Rule "recycles a graveyard card": special rule acted on in a simplified way
- Deep Space 9: new mechanic: station; "tap another untapped creature you control: put charge counters equal to its power on ~. activate only as a sorcery.": OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals
- Engineered Explosives: new mechanic: sunburst; "sunburst": the parser skips "sunburst"
- Type-2 Phaser: "when ~ enters, tap target creature an opponent controls and put a stun counter on it.": Lock: can't attack or block (abilities kept); short locks tap and stun | OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals
- U.S.S. Cerritos, Following Up: new mechanic: station; "tap another untapped creature you control: put charge counters equal to its power on ~. activate only as a sorcery.": OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals
- U.S.S. Enterprise-D, Galaxy-Class: new mechanic: station; "tap another untapped creature you control: put charge counters equal to its power on ~. activate only as a sorcery.": OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals
- Starfleet Academy: "federation — {5}, {t}: choose a color. add an amount of mana of that color equal to the number of creature types among non-borg creatures you control.": the parser skips "federation — {5}, {t}: choose a color. add an amount of mana of that color equal to the number of creature types among non-borg creatures you control."
- Temporal Anomaly: "{3}{g}, {t}, sacrifice ~: mill four cards. you may put a permanent card from among them into your hand. create a tapped planet land token named new planet with "{t}: add one mana of any color."": Dig: look at the top N (3 if unnamed), take the best

## Not played at all

- Scotty, Miracle Worker: "during your main phase, each card in your graveyard has beam me up. the beam me up cost is equal to that spell's mana cost. ~ can't be beamed up to cast a spell this way.": the parser skips "during your main phase, each card in your graveyard has beam me up. the beam me up cost is equal to that spell's mana cost. ~ can't be beamed up to cast a spell this way."

## Already in the league database

