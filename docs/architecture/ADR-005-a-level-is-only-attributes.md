# ADR-005: A level is only attributes, and a class is only gear

Status: direction set by Mitchell, 2027-01-01. Built in M9, once that build is approved.

**Decision.** A soldier is attributes, skills and what they hold. Each level adds attributes: some set
by race, some placed. No fight rule reads the level. Level remains a price, a measure of what an
enemy is worth, and how others judge a threat.

- There is no class on a soldier. Shield, warrior and archer are weapon kits.
- A skill may name the gear it needs. Without that gear it does nothing.
- An archetype is never selected. Auto leveling works out which build a soldier is closest to. A
  title is worked out the same way, when it is shown, and is never stored.
- A squad is a name and its members. It has no type.

**Why.** Mitchell wants to hand a swordsman a bow and start making an archer. A class that carried
hidden strength, or a level that multiplied damage by itself, would make that swap either free or
impossible. With attributes alone it costs exactly what was not trained.

**What it costs.** Attributes now carry the whole power curve, so 8 points double what they control.
DEX also speeds up the bow, so trained archers get stronger than before and old scenarios need
measuring. In code `TroopKind` keeps its name and now means the weapon kit.
