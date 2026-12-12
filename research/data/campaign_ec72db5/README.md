# Card values on the 75-card singleton format, typical-card baseline (SIM_VERSION 22, 11 Dec 2026)

Code: main 2d9adfa (PR 97 75-card singleton, PR 98 Reality Fracture cards, PR 99 opponents from
Brom-sized pools, PR 100 RF bot fixes) plus `measure_commander --typical K` (a4d496f), merged as ec72db5.

Baseline: each card against the average of 5 typical real cards of its cost from the deck's
colours (`--typical 5`, seed 1), not a vanilla N/N. Chosen because on SIM 21 the typical-card
campaign beat the vanilla one by +2.23 ± 0.18 builder-bench points over 8 seeds, ahead on all 8
(campaign_07f4923 vs campaign_a61a571, seeds 463-509).

- `inputs/`: built from the repo at ec72db5 by the campaign script: `data/` = data/cards.json,
  data/peer_field.txt and research/s6_setup/{rules,table,avoid,unavailable}; `decks/` = the 8
  league decks (league_data/decks, 75 cards), the owner's 75-card Thanos list (owner_Thanos_75)
  and the 12 peer-field decks (75 cards); `collection.txt` = Brom's pool with the 41 RF cards.
  The Session 5 / Session 6 60-card lists are gone (the league is 75-card singleton now).
- Stages: s1 every legal card 500 games seed 81; s2 picks 1,500 seed 82; s3 every card again
  1,500 seed 83 (side branch -s3); lands of the Thanos 75 list 12,000 per opponent set seed 84
  (side branch -lands).

Note (12 Dec review): this campaign and campaign_07f4923 both used `--typical-seed 1`, so most decks
share their low-cost baseline cards; the export counts them as one baseline group (`--center`). Use a
new `--typical-seed` for the next campaign.
