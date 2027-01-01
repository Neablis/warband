# Scenario win-rate audit (2026-12-31)

AI-vs-AI starting orders, seed 1. Fights: 200 small, 60-100 medium,
20 large, 5 crowd-500; mixed-500 skipped (too slow to audit).
Blue win % shown; draws noted. A scenario need not be 50/50, but
0/100 and 100/0 teach nothing and usually mean the decision the
scenario exists to test has vanished.

| Scenario | Blue % | Note |
|---|---:|---|
| archer-mirror | 1 (98% draws) | stalemate, see below |
| archer-v-warrior | 67 | counter in band |
| archers-v-charge | 45 | fine |
| chain-1-hold-the-ring | 60 | fine |
| chain-2-guard-the-archers | 85 | hard for red, playable |
| chain-3-the-army | 0 -> 50 | tweaked 90->81 red |
| champion-v-twenty | 0 -> 15 | tweaked 20->10 recruits |
| champions | 49 | fine |
| company-archers-hold | 25 | hold loses, command decides: intended |
| company-commander-synergy | 78 | ordered vs unordered: intended |
| company-guards-archers | 100 -> 33 | tweaked 24->31 warriors |
| company-mixed | 100 -> 50 | tweaked 19->26 warriors |
| company-naive-baseline | 99 -> mirrors mixed | tweaked with mixed |
| company-practice | 100 | dummies by design |
| company-shield-archer | 100 -> 41 | tweaked 12->17 warriors |
| crowd-500 | 100 (5 fights) | symmetric; small sample, watch |
| deadeye-v-skirmisher | 100 -> 37 | tweaked 5v5 -> 2v5 |
| duel | 78 | skill gap by design |
| duel-master | 19 | hard by design |
| duel-veteran | 49 | fine |
| mixed-100 | 50 | fine |
| mixed-40 / hold-ground | 50 / 52 | fine |
| mixed-army | 30 (25% draws) | drawish |
| mixed-fire-anyway | 41 (24% draws) | drawish |
| one-v-three | 0 -> 44 | blue now level 5 |
| recruit-in-forty | 95 | recruit side favoured, watch |
| shield-v-archer | 100 | counter saturated, see below |
| shields-flank-split | 79 | fine |
| shields-guard-archer | 91 | easy, watch |
| shields-hold-ground | 79 | fine |
| still-v-three | 0 | measurement arm by design |
| warrior-v-shield | 100 | counter saturated, see below |

## Common causes

1. **Armor + shield-holding flipped the company scenarios.**
   They were composed when holding lost (31/9/33% blue); after
   one-shot arrows vs light armor and anchored shield lines,
   holding won 100% and the command decision disappeared.
   Fixed by raising red counts until holding is a real risk
   again (mixed 50, shield-archer 41, guards 33% blue).
2. **Cliff thresholds.** A few bodies flip 100% to near 0%
   (mixed 22->94%, 26->50%, 28->6%; chain-3 red warriors
   14/group ->5% blue, 13/group ->50%). Numbers overwhelm
   through nerve and engagement places, not gradual exchange.
   Foundational: soften nerve cascade / local superiority so
   win rate slopes instead of cliffs. Not fixed here.
3. **Counters saturated.** Warrior>shield and shield>archer
   are 100% at 10v10 (band 55-80); handicapping counts shows
   the same cliff (shield v 18 archers 62%, v 19 archers 0%).
   Foundational tuning, not scenario tweaks: counters should
   be graded. Left as the clearest next tuning target.
4. **Archer mirror stalemate.** 98% draws at any starting
   distance: both dodge/guard forever, arrows never resolve.
   Foundational: stamina/nerve pressure or closing behaviour
   for ranged duels. Not fixed here.
5. **Path imbalance.** Deadeye beats Skirmisher 5v5 at 100%;
   2v5 is 37%. Either Deadeye skills are underpriced or
   Skirmisher movement does not actually avoid arrows.
6. **Solo vs numbers impossible.** Champion v 20 and 1v3 were
   0%; level/numbers tweaks make them hard-but-possible.
   Same cliff as (2) at small scale.

## Tweaks applied

Counts/levels only, comments updated, filenames stable:
company-mixed + naive baseline 19->26, company-shield-archer
12->17, company-guards-archers 24->31, chain-3 red warrior
groups 16->13 (90->81 red), champion-v-twenty 20->10,
one-v-three blue level 5, deadeye-v-skirmisher 2v5.
Each verified at the counts above before applying.
