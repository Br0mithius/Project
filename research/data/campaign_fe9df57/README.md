# campaign_fe9df57: planeswalker re-measure on SIM 30 (13 Dec 2026)

Why: SIM 30 (PR 148) has every bot keep its non-token planeswalkers alive (PW_KEEP). Drift
check (seed 30101, `/mnt/project-files/sim30_drift_check/`): The Theorist, Jace Beleren
+2.99 -> +5.75 in Drake's deck and +2.12 -> +4.14 in JD's; Will's four planeswalkers
+0.38 mean; non-planeswalkers flat. So only planeswalkers are re-measured.

- Code: main fe9df57 (SIM 30). Inputs: copied unchanged from campaign_ec72db5 (same frozen
  data, decks and pool), so rows line up with the pooled 75-card values.
- Stage 2 only: picks2/<deck>.txt = every planeswalker in campaign_ec72db5's picks3 for that
  deck (legal in its colours) plus any in the deck: 139 measurements over 21 decks.
- measure_commander --typical 5 (as DECKS.txt), 2,000 games per card, seed 91.
- Export: pooled with the earlier campaigns; the pooling rule drops an older row that
  differs from this campaign's by more than 3 se.
