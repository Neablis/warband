# KI-20270101-a: a soldier killed while giving ground falls without an event

- **Severity:** minor. The fight is right, the telling of it is not.
- **Where:** `crates/sim/src/bodies.rs`, the opportunity hit in `advance_verbs`.
- **What happens:** backing away in contact costs health, and that hit can kill. The soldier goes
  down, but no `Hurt` or `Fell` is sent: the log has no line for the death, nobody is credited with
  the kill, and friends nearby take no shock from it. Expected: the same events as any other death.
- **Since the soldier records:** the death is still counted as a kill, with nobody named for it
  (`Fate::Killed { by: None }`), because the ledger also looks at who is down.
- **Why not fixed here:** sending the event gives nearby soldiers a nerve shock they do not get
  today, which changes how fights go and would move the golden hashes.
- **First seen:** 2027-01-01, reading the code while building rout and escape. Not seen in a fight.
