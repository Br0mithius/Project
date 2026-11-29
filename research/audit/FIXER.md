# Card audit: fixer brief

Project: /home/user/Project, a Rust crate with a Magic: The Gathering game simulator
(src/playtest/: compile.rs turns card text into compiled abilities, resolve.rs resolves
effects, state.rs triggers/filters/rules, combat.rs, ai.rs bot choices; src/abilities.rs is
the text parser shared with the deck builder). Card data: data/cards.json. Official text and
rulings: data/scryfall_rulings.json.

Reviewers compared what the simulator does with each card's literal text and official
rulings. Their findings are in the files you are given (same folder as this brief). Your job
is to fix them in the engine, one finding at a time, most severe first.

For each finding:
1. Verify it by reading the code (reviewers can be wrong; if a finding is wrong, skip it and
   say why in your report).
2. Add a unit test in src/playtest/tests.rs that fails before your fix and passes after. Use
   the existing helpers there (`game`, `put`, `lands`, `db()`, ...; read a few neighbouring
   tests first and copy their style). Tests on the test board start at 30 life.
3. Fix the engine so the card does what its text and rulings say. Prefer a general fix for the
   wording (other cards with the same phrase should benefit) over a card-name special case.
   Principle: a qualifier the engine cannot read must never make an ability fire more often
   or do more than printed - when in doubt the ability should do less, not more.
4. Do not change bot heuristics, card values, or anything in the deck builder's scoring.
   If a fix needs a human-play prompt, keep the bot's choice as the default suggestion.
5. If a finding needs a large new subsystem (for example copying a spell on the stack),
   do not half-implement it: skip it and list it under "not fixed" with the reason.

Build and test:
- `cargo test --release --lib 2>&1 | grep -E "test result|FAILED|panicked"` runs the suite
  (about 275 tests; a build takes a few minutes because another job shares the CPU - be
  patient, never run two cargo commands at once, and do not use `cargo build --examples`).
- The test `probe_snapshot` compares every card's behaviour with data/probe_snapshot.txt.
  When your fix changes a card it fails and prints the changed cards. Check that each
  changed card is one you meant to change and that the new behaviour is right, then accept
  with `UPDATE_PROBE_SNAPSHOT=1 cargo test --release --lib probe_snapshot`.
- Run `cargo fmt` before each commit. All tests must pass before each commit.

Commits: commit after each fix or small group of related fixes (git add -A; git commit).
Message: a one-line summary naming the card(s), a short body, and these two trailer lines
exactly:
Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_014kcXgc9gtnVn89fcWenfSK
Do NOT push, do not create branches, do not touch files outside /home/user/Project except
your scratch notes. Do not run long simulations.

Work for as long as it takes to get through the list. Final report (as text, not a file):
for each finding one line - FIXED (commit hash) / WRONG FINDING (why) / NOT FIXED (why) -
then the final test result line.
