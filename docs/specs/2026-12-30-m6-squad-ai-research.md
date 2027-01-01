# M6 squad AI: research, pressure test, recommendation

2026-12-30. Mitchell asked: is the squad approach savable or worth saving?
Research best practices, work backwards from the endgame, push back.

## Verdict

Savable, but only simplified past recognition of the original hierarchy.
The original design (Army > Squad > role slots, strategem assigns each
troop's behavior) failed the paper agency test because it made the squad a
behavior cage. The endgame Mitchell actually pictures is an RTS command
seat: drag formations, place them, troops run basic orders. That endgame
needs squads as **command groupings**, not behavior cages. Build that,
and the line-soldier seat falls out of one invariant:

**Intent adoption: player choices always trump AI choices, and the AI
accepts the choice as its own.** A soldier who sneaks off is a squad of
one doing as told. An archer who shoots a different target chose that
target; the squad's target policy updates around her. A captain who
changes formation changed the order; the army works with it. No layer
ever fights the player for control of a body or a group.

This is not a compromise. It is how the successful hybrids actually work.

## What the research says

### Bannerlord: three layers, orders are expectations

TaleWorlds splits combat AI into individual, formation, and tactical.
Formation AI issues commands but "only determine what is expected of each
individual agent"; individual AI interprets and carries out. Formation AI
uses "the same interface and set of commands as the player" — the AI does
not cheat, it plays the same game. Tactical AI picks a battle plan;
formations "know what is expected of them but they aren't strictly tied
to it." Order of battle lets the player lead one formation, none, or the
whole army depending on rank — stepping into command at any level is a
shipped feature, solved by assignment, not by behavior scripting.
Sources: https://store.steampowered.com/news/posts/?feed=steam_community_announcements&appids=261550&enddate=1541089796
https://www.taleworlds.com/en/Games/Bannerlord/Blog/114

Lesson: layers communicate in orders, the same orders the player gives.
No layer reaches inside another. That is intent adoption's precondition:
if AI and player speak the same order language, a player order is
indistinguishable from an AI order, so adoption is free.

### Total War: basic orders, toggles, formation as placement

Twenty years of RTS command seat: move to location with facing and width
(drag placement), fire at will on/off, skirmish mode (keep distance),
guard mode (hold formation, do not pursue), halt, withdraw, formation
shape. Troops execute these with dumb local AI. The commander's game is
placement, timing, and toggles — exactly Mitchell's endgame picture.
Guard mode is the cautionary tale: it holds the line but reduces attack
effectiveness, and guides warn not to attack with it on. A toggle that
makes troops worse at fighting is a trap; hold-rank must be a position
order, not a stat penalty.
Sources: https://r2enc.totalwar.com/en/manual/single-player/0092_enc_page_battle_play_interface/
https://wiki.totalwar.com/w/Total_War:_ATTILA_KIT_-_Battle_Script_Documentation

### Company of Heroes: squad AI serves the order, never replaces it

Relic's squads take cover, spread out, and fire-and-maneuver on their
own, explicitly so "you don't need to micromanage your troops, which
lets you focus on the bigger picture." The squad AI is local execution
quality: cover seeking near the ordered destination. It never chooses
the destination, the target priority, or the retreat. Suppression/pinning
is the failure mode: pinned squads "no longer take orders," which players
experience as the game taking their units away. Nerve must degrade
execution, never confiscate control — especially not from the player.
Sources: https://www.gamespot.com/articles/e3-06-company-of-heroes-designer-diary-1-introducing-environmental-strategy/1100-6148522/
https://www.gamespot.com/articles/e3-06-company-of-heroes-exclusive-preshow-hands-on/1100-6149084/

### Men of War: direct control proves intent adoption

Direct control of any single soldier inside an RTS, same simulation, no
mode switch in the rules. It works because the soldier was always an
individual with inventory and local AI; possession just replaces the
input source. Reviewers note the cost: micromanagement burden and AI
that is "a mix of capable and frustrating" when not possessed. Direct
control is only as fun as the default AI is competent, because the
player can only be one body.
Source: https://en.wikipedia.org/wiki/Men_of_War_(video_game)

### Hell Let Loose: hierarchy works when each level translates, not relays

Commander sets intent, squad leader translates into a squad order,
members execute and report up. The squad leader is a filter, not a
loudspeaker. Meaningful orders describe the desired result with task,
space, threat, purpose; how is the lower level's business. This is
mission command, and it is the correct semantics for Army > Squad >
Individual: each layer adds local knowledge, none micromanages below.
Sources: https://fln.gg/en/guides/hell-let-loose-commander-guide-kommunikation-fuehrung/
https://fln.gg/en/guides/hell-let-loose-squadleader-guide-kommunikation-fuehrung/

### Squad AI architecture: hierarchical, orders down, status up

Killzone 3's canonical three layers (commander, squad, individual, HTN
planners each) and SquadSmart's HTN squad planning agree: layers only
know what they need, orders flow down, completion/status flows up, no
layer reaches across. HTN gives prioritized, predictable decomposition —
important for determinism and for debugging dumb behavior. Utility AI is
better inside a layer for scoring choices (which target, which cover),
worse as the top-level structure because emergent scoring is hard to
predict and test. Influence maps and flow fields are performance tools
for routing many bodies to shared destinations; Warband's open field
does not need them yet, and building them now would be premature.
Sources: https://gdad.wiki/wiki/programming/game-ai/squad-ai-patterns
https://cdn.aaai.org/ojs/18775/18775-52-22468-1-10-20210929.pdf

### Formation movement: offsets plus steering, snap on stop

Standard practice: formation assigns target offsets from a group anchor;
steering (separation/cohesion/alignment) handles transit; snap to
offsets when stopped or in combat. Rigid slot-chasing during movement
produces the conga line and the grinder march from the paper test.
Formation is a placement the commander drags (anchor, facing, width),
not a cage each troop is bolted into.
Source: https://www.slashskill.com/how-to-build-a-combat-system-for-your-rts-game-complete-guide/

## Where Mitchell is right

- Endgame is RTS command seat with drag placement and basic troop
  orders. Total War and Bannerlord both prove this carries a game.
- Player choices trump and AI adopts them. This is the invariant that
  makes every seat work with one system.
- Strip the macro individual AI. M4 cleverness was scaffolding; local
  execution quality (CoH cover-seeking equivalent: spacing, facing,
  verb timing) is what individuals should keep.
- Simple rules composing, squad-level checks amortized for performance.
  Inherited target is fine as a default policy, fatal as a cage.

## Where to push back

1. **"Squad of one doing as told" needs a return rhythm, not just
   permission.** If breaking formation is free and always right, squads
   are fiction. If it is punished, archer #10 is a turret. The price
   should be positional and legible: you lose the shield line's cover,
   the volley's timing, the rally point's nerve — real costs the player
   can weigh, never a stat penalty or a leash. Bannerlord solves this
   with physics: leaving the shield wall means arrows hit you.
2. **Intent adoption must not make AI incoherent.** If the player archer
   picks a new target, the squad adopting it wholesale could waste 19
   bows on one man. Adoption means: her choice stands, the squad's
   policy accounts for it (target claimed, arrows in flight counted),
   others keep their orders. Adopt the fact, not necessarily the order.
   Captain changing formation is different: that is an order, adopted
   wholesale, because captains command.
3. **Basic orders are not basic to execute well.** "Shoot when in range,
   hold rank, chase, shield wall" each hide the dumb-squad failure
   modes: target selection, friendly fire lanes, pursuit into a trap,
   wall facing. CoH spent its budget exactly here. Budget M6 for
   execution quality, not order count. Five orders executed competently
   beat fifteen executed stupidly.
4. **The veteran layer should be cut from M6.** Army > Squad >
   Individual is enough to prove the seat-switching game. Veterans
   calling tactics is M7 flavor once command works; adding a fourth
   decision layer now multiplies the dumb-behavior surface before the
   prototype verdict.
5. **Drag placement is a UI milestone, not a footnote.** RTS command
   feel lives in selection, drag width/facing, order feedback, and
   reading the field. If M6 builds squad logic without the command UI,
   the command seat cannot be playtested and the milestone proves
   nothing about the endgame. Prototype UI is in scope.

## Revised M6 shape

1. **Orders as the only language.** Move-to (anchor, facing, width),
   hold rank, advance, fall back, charge/chase, fire at will / hold
   fire, shield wall. Same orders for player, squad AI, army AI.
2. **Squad = command grouping.** Membership, anchor, current order,
   target policy. No role slots, no strategem behavior script.
   Composition effects emerge: shields in front because the commander
   placed them there and shield-wall order faces threat; archers behind
   because placed behind and skirmish keeps distance.
3. **Individual execution quality.** Spacing, facing, lane discipline,
   verb timing, local target choice within policy. Skill/level raises
   execution quality of the same primitives.
4. **Intent adoption invariant**, tested: possess any troop, do the
   wrong thing, AI accounts and continues; possess captain, change
   order, squad follows, army plan updates.
5. **Player verbs** (warrior dash-strike, shield brace/shove) so the
   soldier seat has decisions the orders cannot make for him.
6. **Command UI prototype**: select squad, drag placement, order
   toggles, visualizer overlay (anchor, order, target policy).
7. **Agency retest** against the paper-test bars, possess-each-seat.

Cut from original M6: role slots, strategem-as-behavior, veteran command layer and callers (aura kept, see re-pressure-test amendment),
army counter-picking AI (scripted enemy orders suffice),
influence maps/flow fields until terrain exists.

## Prototype, cheapest first

One squad vs one squad, both under orders, player can possess any body
or command either squad. Three compositions as data. Ablations: intent
adoption on/off, target policy inherited/local, formation snap/steer.
Falsification bars from the pressure test stand: two agency misses and
the seat-switching claim is false, redesign the soldier seat before
building army layer.
