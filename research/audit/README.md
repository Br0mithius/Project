# Audits

Status (3 Dec 2026): both card rounds and both bot audits are fixed. What is left needs a
new subsystem and is listed in ROADMAP.md (phase 2) and FINDINGS.md.

## Card audits, rules text against the simulator (28-29 Nov)

- findings_0..5.md: first round (424 in-play cards), fixed on 2026-11-28 (67 of 76).
- findings_6..17.md: second round, all 842 cards reviewed, 169 findings; about 146 fixed
  (29 Nov), the rest listed in research/FINDINGS.md as needing a subsystem.
  Batch 6 first: cards played by the field decks or with distorted values (Valkyrie's Call,
  Bilbo Thief in the Night, Loki God of Mischief, The Wondrous Wasp, Evil's Thrall; bot
  misplays on Imprisoned in the Moon, Identity Echo, M.O.D.O.K., Solitary Cell).
- fixer_partial_UNTESTED.patch: obsolete (an interrupted fixer's work on findings_6; those
  findings were fixed from scratch on 29 Nov). Kept for the record only.
- BRIEF.md / FIXER.md: the briefs given to reviewers and fixers. Reviewer inputs are made
  with `examples/probe_cards` and data/scryfall_rulings.json.

## Bot audits, 1 Dec 2026

- bot_valuation_scan.txt: every card's bot rating at several X, on boards differing in what
  it counts, with and without kicker (re-run: `cargo test --release --lib valuation_scan --
  --ignored --nocapture`); bot_valuation_scan_before.txt is the same scan before the fixes.
- bot_play_audit.md: card-by-card audit of 40 logged games per Thanos list, the trade
  targets and the table's decks (rule errors and misplays found and fixed).

## Self-review of the bots' decisions, 3 Dec 2026

- `examples/bot_regret` replays each decision of 590 games (both Thanos lists, all seats)
  with every alternative and compares win rates. Counted once per decision, no card shows a
  bot mistake beyond noise; the three rules it suggested were dropped on paired games.
  Tables: research/data/self_review_2026-12-03.txt; summary tool research/tools/regret_by_card.py.
