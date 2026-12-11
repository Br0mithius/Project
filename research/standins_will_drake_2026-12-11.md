# Will and Drake stand-ins rebuilt (11 Dec 2026)

Their real lists are not available. The only market on Mana Mixer (Season 2 "Trades") closed on
26 Nov, and the old stand-ins were built from their picks through round 4. Brom reported from
league session 10 (11 Dec): Will won both games, Will and Drake are the real threats (Drake held
up counterspells for Brom; both aimed their removal at him), JD is not, and Will stacking
equipment is a big problem. Brom asked us to make the assumptions ourselves, so these decks are
assumptions, not known lists.

## Assumptions

- Same commanders and colours as before: Will = Smaug, Wicked Worm (BR), Drake = Tatyova,
  Benthic Druid (UG).
- Since 26 Nov both have added cards outside the trade market (shops, skill trees, auctions).
  So each deck may use **any league card in its colours** (`build_standin --pool 400 100`,
  which takes every common, uncommon, rare and mythic), plus their known picks (`--with`).
- Will plays Voltron (archetype "Voltron"). It keeps his 12 best Equipment, including the
  indestructible Captain America's Shield and Vibranium Energy Daggers, Mjölnir, Iron Man Armor,
  Swiftfoot Boots, Basilisk Collar, Leyline Axe, Lich's Relic and My Precious, along with Whiplash
  and Ronin (his known equipment payoffs).
- Drake plays reactive Tatyova. It keeps 9 counterspells (Counterspell, Negate, An Offer You
  Can't Refuse, Voracious Greatshark, Refute, Essence Scatter, Flashfreeze, Sound the Trumpets,
  We Say Thee Nay!) and his interaction (Into the Roil, Primal Might, Reclamation Sage, Trygon
  Predator).
- JD is unchanged.

Commands (data dir = data/* + research/s5_setup/* with Brom's pool as collection.txt; seed 11):

    build_standin <dir> "Smaug, Wicked Worm" BR Voltron 11 Will.txt --pool 400 100 \
      --with "<known picks + the equipment above>" --keep-type Equipment:12 \
      --keep "Captain America's Shield;Mjölnir, Hammer of Thor;Iron Man Armor;Swiftfoot Boots;Vibranium Energy Daggers;Whiplash, Vengeful Engineer;Ronin, Shadow Stalker"
    build_standin <dir> "Tatyova, Benthic Druid" UG none 11 Drake.txt --pool 400 100 \
      --with "<known picks + counterspells>" --keep "<the counterspells and interaction above>"

## Calibration (pod_compare, 1,000 games each, SIM 20, main's card values)

Pod: Thanos Session 5 list, Will, Drake, JD.

| deck | old stand-ins | new stand-ins |
|---|---|---|
| Thanos S5 (no focus) | 67.9% | 44.5% |
| Thanos S5 (field focuses Thanos x1.5) | - | 28.9% |
| Will (no focus) | 7.5% | 26.8% |
| Drake (no focus) | 6.1% | 20.9% |
| JD (no focus) | 20.2% | 9.8% |

With the new decks Will is the strongest opponent, Drake is close behind and JD is weak, which
matches Brom's report. With the field focusing him, Thanos wins about 29% (the old real record
was 3 of 6, and he lost both session 10 games). A middle pass with the old pool size (66 rares,
14 mythics) reached Will 21% / Drake 19%, still below the real table.

The app installs the new table once (`paths::LEAGUE_DATA_VERSION` bumped; the old table is kept
as `table.before-update.json`).

Plausibility (review of PR 93): Drake has 21 rares/mythics, in line with real lists (JD 21,
Thomas 20). Will has 29 with 13 mythics, more than any known list (at most 21 / 8), because
`--pool 400 100` means owning the whole set. So **Will is an upper bound**. The doc's first build
had 7 Swamp and no Mountain under red cards; fixed to 4 Swamp and 3 Mountain (pips 23 black, 14
red), with no measurable change: 25.6% against 26.2%, paired difference -0.6 ± 0.6. The review's
pod on its own seed (4,000 games, S5 Thanos): 42.4% at focus 1.0, 31.1% at 1.25, 24.9% at 1.5.
If Will plays too strong at the table, the middle pass (default pool, about 21%) is the step down.

If Brom shares real lists or key cards, replace these decks.
