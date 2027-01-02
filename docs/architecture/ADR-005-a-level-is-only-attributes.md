# ADR-005: A level is only attributes, and a class is only gear

Status: accepted by Mitchell, 2027-01-01. Revised on his word, 2027-01-02: smaller growth, and scores that
do not depend on the weapon. Built in M9.

**Decision.** A soldier is attributes, skills and what they hold. Each level adds attributes: some set
by race, some placed. No fight rule reads the level, except how much others make of a soldier's reputation
(nerve). What a soldier is worth, as a price, as experience and as a threat, is a fixed sum of their
attributes and gear. The level only sets what the next level costs.

- Everyone starts at 10 in every attribute, whatever they hold. 10 changes nothing. Each point above or
  below moves what it controls by the same small step, up to 99.
- An attribute changes what a soldier does with a weapon, or how they hold and obey. It never changes how
  often the game thinks for them, or how they move.

- There is no class on a soldier. Shield, warrior and archer are weapon kits.
- A skill may name the gear it needs. Without that gear it does nothing.
- An archetype is never selected. Auto leveling works out which build a soldier is closest to. A
  title is worked out the same way, when it is shown, and is never stored.
- A squad is a name and its members. It has no type.

**Why.** Mitchell wants to hand a swordsman a bow and start making an archer. A class that carried
hidden strength, or a level that multiplied damage by itself, would make that swap either free or
impossible. With attributes alone it costs exactly what was not trained.

**What it costs.** Growth is small, so training alone no longer makes one soldier worth many: a level 9 is
worth less than two recruits. Skills, gear and later magic have to carry the
rest, and old scenarios built on a few high levels need measuring. INT and WIS do nothing until magic. In
code `TroopKind` keeps its name and now means the weapon kit.
