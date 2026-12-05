WHEEL_HAND refinement (5 Dec): should an enduring story's damage alone be reason to wheel?
Balin, Loremaster's value (measure_commander --only, 2,000 games, MSH_WHEEL_STORY = hand size
from which the damage alone suffices; 0 = always, 99 = never).
- `<deck>_<v>.tsv`: seed 4, v = 99 and 5 (v = 0 on seed 4 is stage r2 of the campaign).
- `s5_<deck>_<v>.tsv`: seed 5, v = 0 and 99.
Never (99) against always (0): Thanos S5 -1.10 vs -2.80 and -2.30 vs -3.20; S6 -1.65 vs -4.40
and -1.30 vs -2.25; Vraska -2.35 vs -3.50 and -1.25 vs -2.30. The rule now never wheels for the
damage alone (the tunable is gone).
- `WHEEL_HAND_Thomas_off_s10*.txt`: policy_ab on Thomas's deck with the final rule adopted, the
  bit turning it off: -0.32 +- 0.12 / -0.40 +- 0.13 (the rule is worth that much).
