# Optimiser from Brom's Dec 17 Thanos list (13 Dec 2026, SIM 29)

Start: `decks/Thanos - 75-card singleton for Dec 17 (Kree Sentinel for Saheeli).txt` (project files;
copy in `dec17_start.txt`). Brom's pool (data/collection.txt), never-use list empty (PR 146 fix).
Binary: PR 114 branch merged with main 7812e6f (SIM 29). Run: `IX_DECK=<start> IX_HOLDOUT=1
IX_SEED=902001 IX_GATE_SEED=10902 interaction_lab /tmp/d <start> 2` (480 variants x 300 games, kappa 2).

- Search: no swap set has a positive lower bound, so nothing was proposed (round 1, 17 min).
  Model (cards only; pairs add nothing, held-out 2.46 vs 2.38): best bench cards Arcane Amphisbaena +0.17,
  Island +0.15, Ravening Warg +0.07; weakest deck cards Stasis Snare -0.48, Extended Absence -0.46,
  Stony-Voiced Goblins -0.45, Beorn's Hospitality -0.36, Panther Pounce -0.34, Artifist Acumen -0.28.
- Fresh check of the model's best single swap, Stasis Snare -> Arcane Amphisbaena, 20,000 games per set,
  seed 10903: pod (Will/Drake/JD table) **+0.93 ± 0.19**, field (peer league) **-0.28 ± 0.17**, combined +0.09 ± 0.13.
  It clears z >= 3 in the pod but not in the field (it is worse there), so it fails the "pod and field" rule.

Verdict: keep the Dec 17 list unchanged. If Brom wants a pod-only tweak for Will/Drake/JD,
Amphisbaena for Stasis Snare is +0.9 there, at a small cost against the wider field.
