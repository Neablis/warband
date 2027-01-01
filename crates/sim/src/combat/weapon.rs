//! What a class's weapon makes of the shared attack rows: how far it
//! reaches, how wide it sweeps and how hard it drives back. Combat and the
//! AI ask here, so a spear is numbers in the class row and not a rule.

use super::attack;
use crate::fighter::{AttackKind, Fighter};
use crate::troops::TroopKind;
use crate::tuning::Tuning;

/// Metres of reach, to the edge of the target's body, and degrees of arc.
pub fn shape(tuning: &Tuning, troop: TroopKind, kind: AttackKind) -> (f32, f32) {
    let row = attack(tuning, kind);
    match kind {
        AttackKind::Quick | AttackKind::Heavy => {
            let weapon = tuning.class(troop).weapon;
            (row.reach * weapon.reach_mult, row.arc_deg * weapon.arc_mult)
        }
        // The body does the shoving, whatever is in the hand.
        AttackKind::Shove | AttackKind::Arrow => (row.reach, row.arc_deg),
    }
}

/// Metres of reach alone.
pub fn reach(tuning: &Tuning, troop: TroopKind, kind: AttackKind) -> f32 {
    shape(tuning, troop, kind).0
}

/// The furthest any class reaches with anything.
pub(super) fn longest(tuning: &Tuning) -> f32 {
    TroopKind::ALL
        .into_iter()
        .flat_map(|troop| [AttackKind::Quick, AttackKind::Heavy].map(|kind| (troop, kind)))
        .map(|(troop, kind)| reach(tuning, troop, kind))
        .fold(tuning.shove.reach, f32::max)
}

/// How much harder a quick thrust lands for where its owner stands: a
/// spear is braced in a planted wall.
pub(super) fn braced(attacker: &Fighter, tuning: &Tuning) -> f32 {
    if attacker.in_planted_wall() {
        tuning.orders.shield_wall_thrust_mult
    } else {
        1.0
    }
}
