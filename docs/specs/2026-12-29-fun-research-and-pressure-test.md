# Warband — critical police of fun

Dec 29, 2026. Research (game design literature + comparable games) plus two pressure
tests of the repo specs. Read-only; nothing run.

## The verdict in one paragraph

Warband designs the *career* beautifully and the *minute* hopefully. Fun lives in the
minute. The riskiest assumption is not politics, backstories, or godlike progression —
it's **recruit agency**: being one weak troop among many, in a battle AI mostly
resolves, can violate autonomy and competence, the two needs research (Ryan, Rigby &
Przybylski 2006) found predict enjoyment and future play. Mount & Blade's Freelancer
mods prove demand for enlisting as a nobody, but they needed rank, pay, leave/desert,
steering the AI, and optional battles to fix downtime and agency. Prototype one greybox
battle as a nobody first. If positioning, surviving, and locally tipping a flank isn't
fun, no campaign layer saves it.

## What the research says

1. **Nested loops, inside-out.** 2–5s verb+feedback → 3–10min battle (entry choice,
   escalation, clean exit, payout) → session contract/camp → campaign rank/politics.
   Meta layers amplify a core loop; they never create one. Name the MDA aesthetics
   (Fantasy + Challenge + Narrative + Fellowship), not "fun."
2. **Flow sawtooth via the rank ladder.** Each promotion must change the verb set and
   re-teach at lower difficulty. RPS classes are a pattern curriculum (Koster): without
   recombination (terrain, morale, fatigue, compositions) it's grind by hour five.
3. **Interesting-decisions audit (Meier).** Decisions should be trade-off, situational,
   informed, persistent, visible. Recruit decisions that pass: hold vs loot vs rescue
   vs flee. Soft counters + weapon swap; hard counters + locked class = unfair.
4. **Invisible sim is wasted work (Sylvester).** Politics must change which battles
   exist, what they pay, and who captains them — not hidden numbers. Failure should be
   elastic and legible: wounded/captured/demoted for the player, permadeath for
   squadmates. Determinism only helps if telegraphs and an after-action log make
   outcomes attributable.
5. **Comparables.** Bannerlord: battles carry everything; wage/late-game grind and
   autopilot AI are the complaints. Battle Brothers: anti-repetitivity, combo-breaker
   enemies, difficulty via resources not HP inflation. Kenshi: no level scaling, losing
   trains you, ~12-year solo-dev warning. RimWorld/DF: storyteller pacing beats
   uncontrolled emergence. CK3: traits+opinion+stress price roleplay. Total War:
   snowball by ~1/3 map, auto-resolve, coalitions. Wildermyth: visible transformation
   and legacy. Starsector: personal combat + command coexist because decision timescale
   grows with rank; eternal-alpha scope warning. XCOM (Solomon): permadeath + real-time
   = players blame the AI; telegraph AI intent.
6. **Snowball/death spiral:** pair positive feedback with leader taxes (wages,
   suspicion, coalitions, diminishing returns), decision-rewarding catch-up, loss
   forgiveness, a campaign ending/crisis before tedium.
7. **Progression:** fixed-strength world (difficulty as choice), weakness survivable
   and instructive, prefer new options/access over raw power. Godlike still countered
   by massed RPS and fatigue, given new problem kinds, a stage, and retirement. Slow
   is OK; invisible is not — show the ladder in session one.
8. **Attachment is cheap:** name + visual identity, shared danger, player build/gear
   choices, permanent injury/transformation, relationship facts surfaced at decision
   moments, memorial/legacy log. Wasted: long backstory prose, invisible personality
   sim, unsurfaced relationship numbers.
9. **Process:** riskiest-first greybox → vertical slice; ~5 fresh uncoached testers per
   round, watch don't coach, behavior over opinion. Bots and seeded sweeps prove
   balance/fairness, not fun. Fun gates should be behavioral: voluntary replay, can
   explain win/loss, varied builds, unprompted retelling. Dev-says-fun is necessary,
   not sufficient.

## Pressure test 1: the minute

Reconstruct a recruit battle: orders → march to contact (30–90s walking?) → hold your
spot in line → line breaks somewhere, possibly not near you → chase/rout → mop-up →
report → muster. Decision density is high in duels (proven, M1), low-to-medium in a
line, and support roles are *watching* roles: mage casts 4–8 times in a 4-minute
battle; two whiffs and your battle was "stand behind line, glow, get shot." The spec's
own words are the warning: mage "patience is the skill," cleric "timing is the skill,"
shield holds ground. Patience, timing, holding are synonyms for waiting, and waiting is
only fun when tense, readable, and short. Battle duration, time-to-contact, line-hold
time, and mop-up time are unbudgeted.

Top fun risks, ranked, each with a cheap falsification test and a kill criterion
decided *before* playing:

1. **Line battle is mostly waiting.** Play 40v40 as plain warrior, tally decision vs
   dead time. Kill: >40% dead time.
2. **Recruit is a caddy, not a protagonist.** Shove sets up AI finishers. Kill: fewer
   than ~3 self-caused moments per battle, or credit invisible.
3. **AI decides; you're decoration.** Same seed: play normally / stand at back / play
   recklessly. If outcomes barely differ, recruit agency is fictional.
4. **Support roles are watching roles.** Kill: <6 meaningful decisions/min sustained.
5. **You can't read the crowd.** Pause 500-soldier battle at random: who's winning on
   my left, who's my threat, where's the opening? >2s or wrong = readability fails.
   M2 measures frame rate and fun verdict, not comprehension. It should.
6. **Death feels random, wake feels cheap.** Die 5 times as recruit; majority
   unseen/unavoidable = fail.
7. **Player skill vs character power exchange rate.** Skilled L1 vs veteran AI; sloppy
   L9 vs recruits. The spec wants both to matter; decide the rate explicitly — that
   decision *is* the recruit experience.
8. **Commander hands overloaded.** WASD + mouse facing + attacks + guard + dodge +
   shove + orders + map. M&B orders are coarse and issued in lulls. If orders only
   happen in lulls, design for lulls.
9. **Loop around battles is homework.** Paper-test report+muster now, before the
   triangle: three fake results, real choices, tight money.
10. **Designer-bias fun gate.** One outside player, no explanation, watch silently.
    Kill: they need the design explained to find the fun.

Protect: openings as visible states, stamina brake, stop rules, sandbox-first,
same-commands. Cut/defer first if the minute wobbles: reputation audiences (three
judges is two too many), trust granularity, multiclassing, gear formula, politics/LOD.

## Pressure test 2: loops and complexity budget

The spec describes roughly three games: (1) real-time crowd fighter, (2) career/
management with two full careers, (3) living-world simulation. A solo dev ships one
well, two if the second is thin. The roadmap's stop rules know this; the danger is
enthusiasm-scope (12 classes, politics, godlike endgame) being treated as committed.

Ranked: two careers cannibalizing each other (every system doubles in design/test
surface; commander fun spends troops, soldier fun spends them badly) — career-table
bots checking richer/safer/faster are the highest-value tool, build before "One war."
Snowball/death spiral in the career loop (lose veteran core in battle 6, battles 7–10
are dead-but-playing). Politics: highest cost, lowest perceptibility — fake it with
hand-authored briefings first; if decisions don't change, it's writing, not systems.
12 classes + multiclass is scope creep beyond the spec's five + specialists. Nerve is
keystone but invisible-math risk: glance test from a still or it doesn't ship. Session
length unmeasured: target battle 3–6 min, report <30s, muster <2 min with ≤3 real
decisions. Balance tooling can become the game; cap it at the next milestone's gate.

**Minimum fun game:** duel+crowd, triangle, shove, nerve-lite, 3 tactics with visible
callers; 6–10 linked battles, one region, doubtful orders, report, tight muster,
permadeath, Legacy; levels 1–9, gear 3 tiers, no ultimates/multiclass synergy/pacts;
scripted 2-faction war as composition/objective tables. That tests every claim. If fun,
deferred systems have a proven loop to plug into. If not, months lost, not years.

**Complexity budget rule:** per milestone, one new player verb, one new visible state,
one new muster decision. Every system answers in one sentence: what decision does this
change, and how does the player see it?

## Standing orders for the fun police

- No new design doc approved while a stop rule is unmet; ideas wait in candidates.
- Every mechanic ships with its falsification test and kill criterion written first.
- Fun gates behavioral, not just Mitchell-says-fun: voluntary replay, explains
  win/loss, unprompted retelling, outside player finds it unaided.
- Waiting is a budget: battle length, time-to-contact, decisions/minute per role.
- Invisible systems are cut candidates by default, however elegant.
