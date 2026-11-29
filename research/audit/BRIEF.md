# Card audit brief (reviewer)

Goal: find every card whose behaviour in our Magic: The Gathering game simulator differs from
what the card literally says under the official rules. The project owner found that Storm,
Windrider ("whenever you cast a spell that targets one or more creatures") triggered on every
noncreature spell because the engine dropped a qualifier it did not recognise. We want every
other mistake of that kind, and any other departure from the literal text or official rulings.

You are a reviewer only. Do NOT edit any file in /home/user/Project, do NOT run cargo or any
build or simulation (the machine is busy and a build would collide with other work). Reading
source is allowed and encouraged to confirm a suspicion:
/home/user/Project/src/playtest/compile.rs (text -> compiled abilities),
resolve.rs (effects), state.rs (triggers and filters), combat.rs, ai.rs (bot choices).

Inputs for your batch N (in the audit folder next to this file):
- probe_N.txt: for each card, "TEXT" (our database's rules text) and what the SIMULATOR
  actually does: static facts ("SIM:"), what happens on entering, and each ability fired on a
  standard board ("BOARD:" line describes it) with the resulting changes. Triggers fire as
  if their event happened; an ability with a condition is also forced to show its effect.
  "(no effects read)" or "(nothing changes)" on an ability whose text clearly does something
  is a finding unless the "SIM:" line or another line shows the engine handles it elsewhere
  (many static rules are implemented outside the ability list, e.g. enters tapped, mana
  abilities, cost reductions, attack restrictions - check the SIM line and, if unsure, grep
  the source for a phrase from the text).
- scryfall_N.txt: for the same cards, the OFFICIAL TEXT from Scryfall and every official
  RULING. Compare our TEXT with the official text too: a card whose text in our database is
  wrong or outdated in a way that changes how it plays is a finding. (Pure wording updates
  such as "of their choice", reminder text, or naming the card versus "this creature" are
  not findings.)

For every card in the batch check, clause by clause:
1. Triggers: does it fire exactly when the text says - right event, right player ("you" vs
   "a player" vs "an opponent"), right object, every qualifier kept ("another", "nontoken",
   "that targets ...", "for the first time each turn", "if ...", "with power N or greater",
   "during your turn", zones)? A filter printed with empty/zero fields where the text has a
   qualifier is suspicious.
2. Effects: right amount, right targets (yours/theirs/any, "up to", "each"), right duration,
   "may", costs ("unless you pay"), and nothing extra.
3. Static abilities, keywords, costs, alternative costs, restrictions ("activate only as a
   sorcery", "only during your turn", "once each turn").
4. The official rulings: does the simulator's behaviour contradict any ruling?

Write your findings to findings_N.md in the same folder (create the file; that folder is a
scratch folder, writing there is fine). Format, one block per finding:

## <Card name>
- severity: HIGH (card does clearly more or less than printed; changes who wins) | MEDIUM |
  LOW (rare corner case)
- confidence: CONFIRMED (you read the engine code and saw it) | LIKELY | UNSURE
- clause: "<the exact text clause>"
- simulator: what it does instead (quote the probe line)
- should: what the literal text / ruling requires
- where: file and function or line in the source if you found it

Only real departures: no style notes, no "could not verify" entries without a concrete
suspected difference. At the end of the file add a line "REVIEWED: <number of cards>" and a
short list "CLEAN:" is not needed. Your final message back should be a five-line summary:
how many cards reviewed, how many findings by severity, and the three most serious.
