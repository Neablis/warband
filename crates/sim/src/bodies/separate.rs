//! Keeping bodies out of each other: overlapping fighters are pushed
//! apart, except that an anchored shield holds its ground.

use glam::Vec2;

use super::Buffers;
use crate::fighter::{Fighter, FighterId, Stance};
use crate::pathing;
use crate::terrain::Terrain;
use crate::troops::troop;
use crate::tuning::TerrainTuning;

/// Times a step that bodies are pushed apart. Once leaves a press of bodies deeply overlapped.
const PASSES: u8 = 4;

/// Pushes overlapping bodies apart.
pub(crate) fn separate(
    fighters: &mut [Fighter],
    radius: f32,
    terrain: Option<(&Terrain, &TerrainTuning)>,
    buffers: &mut Buffers,
) {
    for _ in 0..PASSES {
        push_apart(fighters, radius, terrain, buffers);
    }
    if let Some((terrain, rows)) = terrain {
        // The backstop: whatever else moved a soldier this step,
        // nobody ends it across blocking ground he did not start
        // it in. The lunge step-in is refused before it applies
        // (it moves `prev_pos` with it, so this backstop alone
        // would read him as having started in the river).
        for f in fighters {
            f.pos = pathing::refuse(terrain, rows, f.prev_pos, f.pos);
            // Bounds backstop, rout exempt: separation, lunges and
            // shoves never push a fighting soldier off the field.
            if !f.routed {
                f.pos = terrain.clamp_inside(f.pos, radius);
            }
        }
    }
}

/// Extra metres of reach a locked shield wall holds against enemies,
/// on top of the body's radius, so a dressed line leaves no gap an
/// enemy can slip through between two shields.
const WALL_EXTRA_RADIUS: f32 = 0.15;

/// A shield planted to hold ground: its guard is up, or its wall is
/// locked and it is still on its feet fighting. A broken, staggered
/// or dodging shield holds nothing, locked or not.
fn anchored(f: &Fighter) -> bool {
    troop(f.troop).guard_stops_arrows
        && (f.stance == Stance::Guarding
            || (f.shield_wall_locked
                && !matches!(
                    f.stance,
                    Stance::Staggered { .. }
                        | Stance::Dodging { .. }
                        | Stance::Broken { .. }
                        | Stance::Down
                )))
}

/// Moves everyone by the mean of what each neighbour asks, half the
/// overlap each. The sum overshoots in a crowd and never dies down.
///
/// An anchored shield is the exception, against enemies only: it is
/// not pushed at all, and the enemy takes the whole overlap, so a
/// shield line holds its ground and the archers behind it instead of
/// being walked around and through. Friends push it as usual, and
/// two anchored shields meeting still share the push, or neither
/// would ever give. A locked wall also stands wider against enemies
/// (`WALL_EXTRA_RADIUS` a shield), closing the gaps in the line.
fn push_apart(
    fighters: &mut [Fighter],
    radius: f32,
    terrain: Option<(&Terrain, &TerrainTuning)>,
    buffers: &mut Buffers,
) {
    let apart = 2.0 * radius;
    let Buffers {
        grid,
        found,
        pushes,
        ..
    } = buffers;
    grid.rebuild(fighters, apart);
    // Every push is worked out before any is made, so list order favours no one.
    pushes.clear();
    pushes.extend(fighters.iter().map(|f| {
        if f.stance == Stance::Down {
            return Vec2::ZERO;
        }
        let f_anchored = anchored(f);
        let f_wall = f_anchored && f.shield_wall_locked;
        // Wide enough to see an enemy at a locked wall's full reach,
        // whichever side of it this fighter stands.
        grid.within(f.pos, apart + 2.0 * WALL_EXTRA_RADIUS, found);
        let (sum, count) = found
            .iter()
            .copied()
            .filter_map(|(other, pos)| {
                if other == f.id {
                    return None;
                }
                // Ids are spawn order, so the slot is the fighter;
                // the search only covers a list built some other way.
                let o = fighters
                    .get(usize::try_from(other.0).unwrap_or(usize::MAX))
                    .filter(|o| o.id == other)
                    .or_else(|| fighters.iter().find(|o| o.id == other))?;
                let enemy = o.side != f.side;
                let o_anchored = anchored(o);
                let mut pair_apart = apart;
                if enemy {
                    if f_wall {
                        pair_apart += WALL_EXTRA_RADIUS;
                    }
                    if o_anchored && o.shield_wall_locked {
                        pair_apart += WALL_EXTRA_RADIUS;
                    }
                }
                let gap = f.pos - pos;
                let distance = gap.length();
                // Those only touching ask nothing, and would water down the mean.
                if distance >= pair_apart {
                    return None;
                }
                // An anchored shield gives an enemy who can be moved
                // nothing, and does not let him water down the mean
                // of the friends who may still push it.
                if enemy && f_anchored && !o_anchored {
                    return None;
                }
                let share = if enemy && o_anchored && !f_anchored {
                    1.0
                } else {
                    0.5
                };
                let away = if distance > 1e-6 {
                    gap / distance
                } else {
                    out_of_one_spot(f.id, other)
                };
                Some(away * (pair_apart - distance) * share)
            })
            .fold((Vec2::ZERO, 0.0), |(sum, count), push| {
                (sum + push, count + 1.0)
            });
        if count > 0.0 { sum / count } else { sum }
    }));
    for (f, &push) in fighters.iter_mut().zip(pushes.iter()) {
        // A crowd on a bridge shuffles along it, never off it into
        // deep water (M8 part 2).
        f.pos += match terrain {
            Some((terrain, rows)) => pathing::slide(terrain, rows, f.pos, push),
            None => push,
        };
    }
}

/// Which way `me` leaves a spot shared exactly with `other`. `other` goes the opposite way.
fn out_of_one_spot(me: FighterId, other: FighterId) -> Vec2 {
    let (low, high) = (me.min(other), me.max(other));
    let degrees = low.0.wrapping_mul(137).wrapping_add(high.0) % 360;
    let angle = u16::try_from(degrees).map_or(0.0, f32::from).to_radians();
    let toward_high = Vec2::from_angle(angle);
    if me == high {
        toward_high
    } else {
        -toward_high
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fighter::Side;
    use crate::scenario::{Objective, Scenario, Spawn};
    use crate::troops::TroopKind;
    use crate::tuning::Tuning;
    use crate::world::World;

    /// A blue shield at the origin and one other fighter `gap` metres
    /// east of it, after separation. `set` puts the shield in the
    /// state under test.
    fn separated(
        set: impl Fn(&mut Fighter),
        other_side: Side,
        other_troop: TroopKind,
        gap: f32,
    ) -> (Vec2, Vec2) {
        let spawn = |side, troop, pos| Spawn {
            side,
            level: 1,
            ai_skill: 0.2,
            pos,
            stands: false,
            troop,
            order: None,
            fire_anyway: false,
            arrows: None,
            skills: Vec::new(),
            abilities: None,
            modifiers: Vec::new(),
        };
        let scenario = Scenario {
            name: "bodies".into(),
            spawns: vec![
                spawn(Side::Blue, TroopKind::Shield, Vec2::ZERO),
                spawn(other_side, other_troop, Vec2::new(gap, 0.0)),
            ],
            player: None,
            stalemate_draw: true,
            line_fight: false,
            objective: Objective::None,
            battlefield: None,
        };
        let tuning = Tuning::default();
        let mut fighters = World::new(&scenario, tuning.clone(), 1).fighters;
        // Spawning may dress the shield in a locked wall; the state
        // under test is the one `set` names, and no other.
        fighters[0].shield_wall_locked = false;
        set(&mut fighters[0]);
        separate(
            &mut fighters,
            tuning.body_radius,
            None,
            &mut Buffers::default(),
        );
        (fighters[0].pos, fighters[1].pos)
    }

    #[test]
    fn a_guarding_shield_holds_its_ground_and_the_enemy_takes_the_whole_push() {
        let apart = 2.0 * Tuning::default().body_radius;
        let (shield, enemy) = separated(
            |f| f.stance = Stance::Guarding,
            Side::Red,
            TroopKind::Warrior,
            apart - 0.3,
        );
        assert_eq!(shield, Vec2::ZERO, "the anchored shield is not pushed");
        assert!(
            enemy.x >= apart - 1e-4,
            "the enemy is pushed the whole overlap out, to {}",
            enemy.x
        );
    }

    #[test]
    fn a_shield_with_its_guard_down_is_pushed_as_usual() {
        let apart = 2.0 * Tuning::default().body_radius;
        let (shield, enemy) = separated(
            |f| f.stance = Stance::Ready,
            Side::Red,
            TroopKind::Warrior,
            apart - 0.3,
        );
        assert!(shield.x < -0.1, "the shield gives ground: {}", shield.x);
        assert!(
            (enemy.x - shield.x - apart).abs() < 1e-3,
            "and the pair still ends a body's width apart"
        );
    }

    #[test]
    fn a_locked_wall_is_wider_than_a_body_and_holds_even_between_guards() {
        let apart = 2.0 * Tuning::default().body_radius;
        // Inside the wall's wider reach, outside a body's: without the
        // wall the enemy would already be slipping past.
        let (shield, enemy) = separated(
            |f| {
                f.stance = Stance::Ready;
                f.shield_wall_locked = true;
            },
            Side::Red,
            TroopKind::Warrior,
            apart + 0.1,
        );
        assert_eq!(shield, Vec2::ZERO, "the locked shield is not pushed");
        assert!(
            enemy.x >= apart + 0.15 - 1e-4,
            "the enemy is kept at the wall's reach, at {}",
            enemy.x
        );
    }

    #[test]
    fn a_friend_still_pushes_a_guarding_shield_as_usual() {
        let apart = 2.0 * Tuning::default().body_radius;
        let (shield, friend) = separated(
            |f| f.stance = Stance::Guarding,
            Side::Blue,
            TroopKind::Archer,
            apart - 0.3,
        );
        assert!(shield.x < -0.1, "friends share the push: {}", shield.x);
        assert!(friend.x > apart - 0.3, "and the friend gives ground too");
    }
}
