//! A shield carrying out its order out of hand-to-hand reach, split from
//! `ai.rs` for the code-size cap. Same ownership.

use super::*;

/// A shield executing its order outside hand-to-hand range: dress at
/// its slot or advance with the line, face the threat, spend the
/// guard only when it stops something, brace or lane-shove on time.
/// It does not leave the line to protect anyone: where the shield
/// stands is the commander's placement, and composition emerges from
/// that or not at all. `None` hand to hand, where the duel brain and
/// its shove take over.
pub(super) fn shield_act(
    world: &World,
    own: &Fighter,
    enemy: &Enemy,
    purpose: Purpose,
    slot: Vec2,
    grid: Option<&Grid>,
) -> Option<Command> {
    if own.troop != TroopKind::Shield || feared(own, enemy.level) {
        return None;
    }
    if enemy.distance <= execution::danger_range(world, own, enemy.troop) + 0.3 {
        return None;
    }
    // Threat facing: enemy archers drawing and melee closing, weighted
    // by nearness; arrows already flying pull the face to their source.
    let mut threat = Vec2::ZERO;
    let mut enemy_centroid = Vec2::ZERO;
    let mut enemies = 0u32;
    for f in world
        .fighters
        .iter()
        .filter(|f| f.side != own.side && !f.is_down())
    {
        enemies += 1;
        enemy_centroid += f.pos;
        let d = own.pos.distance(f.pos).max(1.0);
        let weight = match (f.troop, f.stance) {
            (TroopKind::Archer, Stance::Drawing { .. }) => 30.0 / d,
            (TroopKind::Archer, _) if d <= 25.0 => 10.0 / d,
            (_, Stance::WindUp { .. }) if d <= 6.0 => 20.0 / d,
            _ if d <= 8.0 => 8.0 / d,
            _ => 0.0,
        };
        threat += (f.pos - own.pos).normalize_or_zero() * weight;
    }
    if enemies == 0 {
        return None;
    }
    enemy_centroid /= enemies as f32;
    let mut arrows_near = false;
    let mut arrow_imminent = false;
    for a in world.projectiles.iter().filter(|a| a.side != own.side) {
        threat += (a.start - own.pos).normalize_or_zero() * 2.0;
        if a.arcing {
            if a.left <= 24 && a.landing.distance(own.pos) <= 4.0 {
                arrows_near = true;
            }
            if a.left <= 14 && a.landing.distance(own.pos) <= 3.0 {
                arrow_imminent = true;
            }
        } else {
            let speed = a.vel.length().max(1.0);
            let eta = (own.pos - a.pos).dot(a.vel.normalize_or_zero()) / speed;
            let miss = (own.pos - a.pos).perp_dot(a.vel.normalize_or_zero()).abs();
            if eta > 0.0 && eta <= 0.45 && miss <= 2.5 {
                arrows_near = true;
            }
            if eta > 0.0 && eta <= 0.25 && miss <= 1.5 {
                arrow_imminent = true;
            }
        }
    }
    let face = if threat == Vec2::ZERO {
        enemy_centroid - own.pos
    } else {
        threat
    };
    let front = (enemy_centroid - own.pos).normalize_or_zero();
    // Guard discipline: up against arrows in flight or a drawing bow;
    // down between volleys. A worn guard rests unless an arrow lands.
    let guard_frac = own.guard / own.stats.max_guard.max(1.0);
    let bows_drawing = world.fighters.iter().any(|f| {
        f.side != own.side
            && matches!(f.stance, Stance::Drawing { left, .. } if left <= 12)
            && own.pos.distance(f.pos) <= 25.0
    });
    let guard = if guard_frac < 0.3 {
        arrow_imminent
    } else {
        arrows_near || bows_drawing
    };
    let mv = execution::shield_mv(
        world,
        own,
        purpose,
        slot,
        (enemy.pos, enemy_centroid, front),
        grid,
    );
    let mut command = Command {
        face,
        mv,
        guard,
        ..Command::default()
    };
    command.verb = execution::verb_for(
        world,
        own,
        enemy.pos,
        enemy.distance,
        enemy.stance,
        purpose,
        matches!(purpose, Purpose::Advance | Purpose::Charge),
    );
    Some(command)
}
