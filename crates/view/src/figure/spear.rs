//! A shield troop's spear: its picture, and where each stance holds it. It
//! is thrust and not swung, so that it never reads as a warrior's blade.

use sim::combat::weapon;
use sim::fighter::{AttackKind, Side, Stance};
use sim::troops::TroopKind;
use sim::tuning::Tuning;

use super::{
    BLINK, Canvas, DARK, GOLD, HEAVY_PULL, Hold, Look, STEEL, WEAPON_SIZE, WEAPON_TIP, WHITE, WOOD,
    between, fraction, stroke, team_colour,
};

/// Pixels from the middle of the image back to the butt of the shaft.
const BUTT: f32 = -22.0;
/// Where the point rests, in radians from the facing and metres out.
const REST_ANGLE: f32 = 1.1;
const REST_REACH: f32 = 1.5;
/// Level over the shield's rim, and how far the point then stands out.
const GUARD_ANGLE: f32 = 0.12;
const GUARD_REACH: f32 = 1.7;
/// How far back the point is drawn before a quick thrust, and a heavy.
const QUICK_BACK: f32 = 1.0;
const HEAVY_BACK: f32 = 0.5;

pub(super) fn picture(look: Look, angle: f32, tip_flash: bool) -> Vec<u8> {
    let mut canvas = Canvas::new(WEAPON_SIZE, WEAPON_SIZE);
    let tip = WEAPON_TIP - 0.25;
    let metal = if tip_flash { WHITE } else { STEEL };
    let shaft = match look.side {
        Side::Blue => WOOD,
        Side::Red => DARK,
    };
    let mut part = |from: f32, to: f32, half: f32, colour| {
        stroke(&mut canvas, angle, (from, to), (-half, half), colour);
    };
    part(BUTT, tip - 6.0, 0.0, shaft);
    // The side's colour tied on below the head.
    let band = if look.champion {
        GOLD
    } else {
        team_colour(look.side)
    };
    part(tip - 8.0, tip - 6.0, 1.0, band);
    // A leaf of a blade: widest near its socket.
    part(tip - 5.0, tip - 2.5, 1.25, metal);
    part(tip - 2.5, tip, 0.0, metal);
    if tip_flash {
        part(tip - 6.0, tip - 1.0, 2.0, WHITE);
        part(tip - 3.5, tip - 2.5, 4.0, WHITE);
    }
    canvas.outlined()
}

/// Where a stance puts the spear. `None` where it is carried as any weapon is.
pub(super) fn hold(stance: &Stance, tuning: &Tuning, rest: Hold) -> Option<Hold> {
    let level = |reach: f32| Hold {
        weapon_angle: 0.0,
        weapon_reach: reach,
        shield_out: 0.5,
        ..rest
    };
    Some(match *stance {
        Stance::Ready | Stance::Dodging { .. } | Stance::Down => Hold {
            weapon_angle: REST_ANGLE,
            weapon_reach: REST_REACH,
            ..rest
        },
        Stance::Guarding => Hold {
            weapon_angle: GUARD_ANGLE,
            shield_out: 0.6,
            ..level(GUARD_REACH)
        },
        Stance::WindUp {
            kind: AttackKind::Quick,
            elapsed,
        } => {
            let part = fraction(elapsed, tuning.quick.windup);
            level(between(GUARD_REACH, QUICK_BACK, part))
        }
        Stance::WindUp {
            kind: AttackKind::Heavy,
            elapsed,
        } => {
            // The tell begins where a quick would have been thrust.
            let told = elapsed.saturating_sub(tuning.quick.windup);
            let part = (f32::from(told) / HEAVY_PULL).min(1.0);
            Hold {
                tip_flash: (told / BLINK).is_multiple_of(2),
                ..level(between(QUICK_BACK, HEAVY_BACK, part))
            }
        }
        Stance::Active {
            kind: kind @ (AttackKind::Quick | AttackKind::Heavy),
            ..
        } => level(weapon::reach(tuning, TroopKind::Shield, kind)),
        Stance::Recovery { left } => {
            let part = fraction(left, tuning.quick.recovery);
            level(between(GUARD_REACH, 2.0, part))
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::super::{hold, weapon as paint};
    use super::*;

    const KINDS: [AttackKind; 2] = [AttackKind::Quick, AttackKind::Heavy];

    #[test]
    fn a_thrust_goes_straight_out_as_far_as_it_hits() {
        let tuning = Tuning::default();
        for kind in KINDS {
            let out = hold(
                &Stance::Active { kind, left: 1 },
                TroopKind::Shield,
                &tuning,
            );
            let back = hold(
                &Stance::WindUp { kind, elapsed: 30 },
                TroopKind::Shield,
                &tuning,
            );
            assert_eq!(
                out.weapon_reach,
                weapon::reach(&tuning, TroopKind::Shield, kind),
                "{kind:?} is not drawn where it hits"
            );
            assert!(out.weapon_reach > back.weapon_reach + 1.0, "{kind:?}");
            assert_eq!(
                (out.weapon_angle, back.weapon_angle),
                (0.0, 0.0),
                "{kind:?}"
            );
        }
    }

    #[test]
    fn a_spear_is_twice_the_length_of_a_sword() {
        for side in [Side::Blue, Side::Red] {
            let length = |troop| {
                let painted = paint(Look::new(side, false, troop), 0, false);
                let width = WEAPON_SIZE as usize;
                let columns = painted
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| p.ends_with(&[255]))
                    .map(|(i, _)| i % width);
                columns.clone().max().unwrap_or(0) - columns.min().unwrap_or(0)
            };
            let (spear, sword) = (length(TroopKind::Shield), length(TroopKind::Warrior));
            assert!(spear >= sword * 2, "{side:?}: {spear} px beside {sword} px");
        }
    }
}
