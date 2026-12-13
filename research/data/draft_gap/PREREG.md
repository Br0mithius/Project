# Thanos draft gap: slot decomposition (pre-registered 13 Dec ~10:45 UTC, SIM 30)

Question (coordinator, 10:29 UTC): the auto-build draft trails the Dec 17 hand list by about -0.47
(gate seeds 1013-1015, SIM 30). Which slots does the draft get wrong, and is the cause the card
values, the curve/role quotas or land cap, or synergy the values cannot see?

Prior evidence (SIM 28, /mnt/project-files/thanos_gap/, 42-swap matrix on the hand list): an
additive per-card model fits it to residual sd 0.19 (about the noise), so no pair synergy is
visible. Field worths relative to the hand cards' mean: Ninja +0.86, Quinjet +0.91, Kree +0.43,
Pet +0.46, Blades -0.44, Coursework -0.58, Triumph -0.63, HULK SMASH! -0.61, Saheeli -0.76.

Diagnostic (decks in decks/, built by mk.py from the hand list):
D0 = draft (hand list - Acumen, Dedicated Commons, HULK SMASH!, Island, Ninja, Pounce, Saheeli, Swamp
+ Ghalta the Unstoppable, Coursework, Kree, Pet, Triumph, Blades, 2 Plains; 32 lands), H = hand list,
and single or grouped reversions s1-s9 from D0 (see file names).
Games: 12,000 each, paired library slots, deck_compare peer field seed 30201 and pod_compare
Will/Drake/JD focus 1.3 seed 30203. Reported as paired difference vs D0 ± se.

Reading rule (decided before running): a slot "counts" if its reversion is >= +2 se in field AND
not worse than -1 se in pod (the ship rule's field+pod reading). The cause of each slot that counts
is read from explain_build (score, power, jobs, filler flag, quota, land cap). This step is
diagnostic only: no fix is chosen on these seeds. Any fix gets its own pre-registration and fresh
bench seeds (>= 725) across all commanders plus Thanos gates from 1025.
