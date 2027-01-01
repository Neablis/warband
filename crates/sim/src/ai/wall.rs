//! A shield in a formed wall: its feet keep its place beside the others, and
//! its spear works from there. It does not step out, dodge or dash, as each
//! of those is a hole in the wall.

use super::*;

/// The chance, each time it thinks, of a poke at someone in reach: one who
/// might answer, and one who cannot.
const POKE: f32 = 0.25;
const POKE_AT_AN_OPENING: f32 = 0.7;
/// The chance of a heavy at someone crowding the wall, and how near that is.
const DRIVE_BACK: f32 = 0.35;
const CROWDING: f32 = 2.0;
/// Who counts as in front of a wall: this near, and within this arc of the
/// way it faces.
const FRONT: f32 = 4.0;
const FRONT_ARC: f32 = 110.0;
/// Metres beyond reach at which a shield goes up against someone closing.
const LUNGE: f32 = 4.0;
/// Breath kept for stopping blows.
const KEPT_FOR_THE_GUARD: f32 = 0.3;

/// What a shield in a wall does this step. `None` for one in no wall.
pub(super) fn wall_act(
    world: &World,
    own: &Fighter,
    target: &Enemy,
    purpose: Purpose,
    mind: &mut Mind,
    rethink: bool,
) -> Option<Command> {
    let place = own.wall?;
    let mv = to_place(world, own, place.slot);
    let foe = in_front(world, own, place.facing).unwrap_or(*target);
    let close = execution::danger_range(world, own, foe.troop);
    if foe.distance > close {
        mind.intent = Intent::Block;
        let mut command =
            shield_act(world, own, &foe, purpose, place.slot, None).unwrap_or_default();
        command.mv = mv;
        // Up before he is in reach, as a lunge arrives in one step.
        command.guard |= foe.distance <= close + LUNGE;
        if command.face == Vec2::ZERO {
            command.face = place.facing;
        }
        return Some(command);
    }
    let face = foe.pos - own.pos;
    let mut command = Command {
        face,
        mv,
        ..Command::default()
    };
    if matches!(own.stance, Stance::WindUp { .. }) {
        command.attack_held = mind.swing == Swing::Heavy;
        // A new guard press would call the thrust off.
        command.guard = own.guard_was_held;
        return Some(command);
    }
    mind.intent = Intent::Block;
    command.guard = true;
    let rows = &world.tuning;
    let kept = KEPT_FOR_THE_GUARD * own.stats.max_stamina;
    let (_, arc) = combat::weapon::shape(rows, own.troop, AttackKind::Quick);
    let on_line = combat::within_arc(own.pos, own.facing, foe.pos, arc);
    let free = matches!(own.stance, Stance::Ready | Stance::Guarding);
    if rethink && free && on_line {
        let open = foe.busy > 0;
        if foe.distance <= CROWDING
            && own.stamina >= rows.heavy.stamina + kept
            && mind.dice.chance(DRIVE_BACK)
        {
            mind.swing = Swing::Heavy;
        } else if foe.distance <= execution::quick_range(world, own)
            && own.stamina >= rows.quick.stamina + kept
            && mind
                .dice
                .chance(if open { POKE_AT_AN_OPENING } else { POKE })
        {
            mind.swing = Swing::Quick;
        } else {
            return Some(with_verb(world, own, &foe, purpose, command));
        }
        mind.intent = Intent::Strike;
        command.attack_pressed = true;
        command.attack_held = mind.swing == Swing::Heavy;
        command.guard = own.guard_was_held;
        return Some(command);
    }
    Some(with_verb(world, own, &foe, purpose, command))
}

/// Who a spear in a wall works on, whatever target the order names: the
/// nearest in front of the wall, and with nobody there the nearest of all.
/// Turning to one at the side would open the front to the rest.
fn in_front(world: &World, own: &Fighter, facing: Vec2) -> Option<Enemy> {
    let delay = own.stats.reaction_steps;
    let mut best: Option<(bool, f32, &Fighter)> = None;
    for (f, seen) in world.fighters.iter().zip(world.seen_all(delay)) {
        if f.side == own.side || f.routed || matches!(seen.stance, Stance::Down) {
            continue;
        }
        let distance = seen.pos.distance(own.pos);
        let aside = distance > FRONT || !combat::within_arc(own.pos, facing, seen.pos, FRONT_ARC);
        if best.is_none_or(|(was_aside, was, _)| {
            aside.cmp(&was_aside).then(distance.total_cmp(&was)).is_lt()
        }) {
            best = Some((aside, distance, f));
        }
    }
    seen_enemy(world, own, best?.2, delay)
}

/// Braces or shoves the lane open where the moment calls for it.
fn with_verb(
    world: &World,
    own: &Fighter,
    foe: &Enemy,
    purpose: Purpose,
    mut command: Command,
) -> Command {
    command.verb = execution::verb_for(
        world,
        own,
        foe.pos,
        foe.distance,
        foe.stance,
        purpose,
        false,
    );
    command
}

/// The walk to its place: at full pace from far, and easing in.
fn to_place(world: &World, own: &Fighter, slot: Vec2) -> Vec2 {
    let gap = slot - own.pos;
    let distance = gap.length();
    if distance < 0.05 {
        return Vec2::ZERO;
    }
    let mv = execution::route_toward(world, own, slot) * distance.min(1.0);
    // Dressing back in contact is a shuffle, which invites no free blow.
    if own.engaged && mv.dot(own.facing) < 0.0 {
        mv.clamp_length_max(world.tuning.engagement.opportunity_min_move)
    } else {
        mv
    }
}
