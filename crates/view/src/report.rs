//! The one line that says why you fell.

use sim::combat::Caught;
use sim::fighter::AttackKind;

/// What felled you, and what you were doing.
pub fn fall_line(kind: AttackKind, caught: Caught) -> String {
    let blow = name(kind);
    let doing = match caught {
        Caught::Open => "standing open".to_owned(),
        Caught::FromBehind => "struck from behind".to_owned(),
        Caught::WindingUp(mine) => format!("winding up {}", name(mine)),
        Caught::Swinging => "in mid-swing".to_owned(),
        Caught::Recovering => "recovering from your own swing".to_owned(),
        Caught::Staggered => "still staggered".to_owned(),
        Caught::DodgingLate => "dodging too late".to_owned(),
        Caught::GuardBroken => "with your guard broken".to_owned(),
    };
    format!("Felled by {blow}, {doing}")
}

fn name(kind: AttackKind) -> &'static str {
    match kind {
        AttackKind::Quick => "a quick",
        AttackKind::Heavy => "a heavy",
        // A shove fells no one, so no fall line reaches this.
        AttackKind::Shove => "a shove",
        AttackKind::Arrow => "an arrow",
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn fall_line_names_the_right_blows() {
        assert_eq!(
            fall_line(AttackKind::Quick, Caught::WindingUp(AttackKind::Heavy)),
            "Felled by a quick, winding up a heavy"
        );
        assert_eq!(
            fall_line(AttackKind::Heavy, Caught::Open),
            "Felled by a heavy, standing open"
        );
    }

    #[test]
    fn fall_line_covers_every_cause() {
        let kinds = [AttackKind::Quick, AttackKind::Heavy];
        let causes = [
            Caught::Open,
            Caught::FromBehind,
            Caught::WindingUp(AttackKind::Quick),
            Caught::WindingUp(AttackKind::Heavy),
            Caught::Swinging,
            Caught::Recovering,
            Caught::Staggered,
            Caught::DodgingLate,
            Caught::GuardBroken,
        ];
        let mut lines = BTreeSet::new();
        for kind in kinds {
            for caught in causes {
                let line = fall_line(kind, caught);
                assert!(!line.is_empty(), "{kind:?} {caught:?} says nothing");
                assert!(
                    lines.insert(line.clone()),
                    "{kind:?} {caught:?} repeats a line: {line}"
                );
            }
        }
    }
}
