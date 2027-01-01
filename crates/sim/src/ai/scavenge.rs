//! Where an archer low on arrows walks for more, split from `archer.rs`.

use super::*;
use crate::fighter::Side;

/// What can be picked up, and how far off.
struct Source {
    distance: f32,
    at: Vec2,
    /// What a fallen quiver still holds. `None` is an arrow on the ground.
    quiver: Option<u16>,
}

/// Metres to the nearest standing enemy of `side`, `f32::MAX` with none.
pub(super) fn nearest_enemy(world: &World, side: Side, at: Vec2) -> f32 {
    world
        .fighters
        .iter()
        .filter(|f| f.side != side && !f.is_down())
        .map(|f| at.distance(f.pos))
        .fold(f32::MAX, f32::min)
}

/// The nearest arrow or fallen quiver in reach that is safe to fetch. Of any as
/// near as each other, the most arrows, and then the place, so that there is only
/// one answer.
///
/// Late in a long battle hundreds of archers ask this every step, with hundreds
/// of sources in reach. So the nearest are tried first, and only the enemies
/// who could matter are asked about.
pub(super) fn nearest_source(world: &World, own: &Fighter, purpose: Purpose) -> Option<Vec2> {
    let rows = world.tuning.archery;
    let reach = rows.scavenge_max_distance_metres;
    let safe = rows.scavenge_source_safe_enemy_metres;
    let mut sources = in_reach(world, own, reach);
    if sources.is_empty() {
        return None;
    }
    sources.sort_by(|a, b| a.distance.total_cmp(&b.distance));
    // Anyone further off than this is a safe way from every source in reach. The
    // last part is for rounding.
    let matters = reach + safe + 0.1;
    let enemies: Vec<Vec2> = world
        .fighters
        .iter()
        .filter(|f| f.side != own.side && !f.is_down())
        .map(|f| f.pos)
        .filter(|at| at.distance(own.pos) <= matters)
        .collect();
    // Empty: a source no closer to the enemy than she already stands is safe
    // enough to fetch.
    let already = (own.arrows_left == 0).then(|| nearest_enemy(world, own.side, own.pos));
    let slot = execution::dressed_slot(world, own);
    let fetchable = |source: &Source| {
        // Holding archers scavenge around their placed line, not across the
        // field from it.
        if purpose == Purpose::Hold && source.at.distance(slot) > reach {
            return false;
        }
        let nearest = enemies
            .iter()
            .map(|enemy| source.at.distance(*enemy))
            .fold(f32::MAX, f32::min);
        nearest > safe || already.is_some_and(|already| nearest >= already)
    };
    let first = sources.iter().position(fetchable)?;
    let as_near = sources
        .get(first..)?
        .iter()
        .take_while(|s| s.distance.total_cmp(&sources[first].distance).is_eq())
        .filter(|s| fetchable(s));
    as_near
        .min_by(|a, b| {
            arrows_at(b, &sources)
                .cmp(&arrows_at(a, &sources))
                .then_with(|| a.at.x.total_cmp(&b.at.x))
                .then_with(|| a.at.y.total_cmp(&b.at.y))
        })
        .map(|source| source.at)
}

/// Everything to pick up within `reach`. What she already stands on is left out:
/// the step picks that up, and it is no walk.
fn in_reach(world: &World, own: &Fighter, reach: f32) -> Vec<Source> {
    let ground = world.field_arrows.iter().map(|at| (*at, None, 0.9));
    let quivers = world
        .fighters
        .iter()
        .filter(|f| f.id != own.id && f.is_down() && f.arrows_left > 0)
        .map(|f| (f.pos, Some(f.arrows_left), 1.2));
    ground
        .chain(quivers)
        .map(|(at, quiver, underfoot)| (own.pos.distance(at), at, quiver, underfoot))
        .filter(|(distance, _, _, underfoot)| *distance <= reach && distance > underfoot)
        .map(|(distance, at, quiver, _)| Source {
            distance,
            at,
            quiver,
        })
        .collect()
}

/// How many arrows going there gives: the quiver's, or those lying close together.
fn arrows_at(source: &Source, sources: &[Source]) -> usize {
    source.quiver.map_or_else(
        || {
            sources
                .iter()
                .filter(|s| s.quiver.is_none() && s.at.distance(source.at) <= 0.9)
                .count()
        },
        usize::from,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenario::by_name;
    use crate::tuning::Tuning;

    /// The rule read plainly: weigh every source against every enemy, then sort.
    fn plainly(world: &World, own: &Fighter, purpose: Purpose) -> Option<Vec2> {
        let rows = world.tuning.archery;
        let reach = rows.scavenge_max_distance_metres;
        let slot = execution::dressed_slot(world, own);
        let sources = in_reach(world, own, reach);
        let mut fetchable: Vec<&Source> = sources
            .iter()
            .filter(|s| {
                let nearest = nearest_enemy(world, own.side, s.at);
                (nearest > rows.scavenge_source_safe_enemy_metres
                    || (own.arrows_left == 0 && nearest >= nearest_enemy(world, own.side, own.pos)))
                    && (purpose != Purpose::Hold || s.at.distance(slot) <= reach)
            })
            .collect();
        fetchable.sort_by(|a, b| {
            a.distance
                .total_cmp(&b.distance)
                .then_with(|| arrows_at(b, &sources).cmp(&arrows_at(a, &sources)))
                .then_with(|| a.at.x.total_cmp(&b.at.x))
                .then_with(|| a.at.y.total_cmp(&b.at.y))
        });
        fetchable.first().map(|s| s.at)
    }

    /// On whole metres, so that many are exactly as near as each other.
    fn somewhere(dice: &mut Dice, far: f32) -> Vec2 {
        let mut whole = || dice.range(-far, far).round();
        Vec2::new(whole(), whole())
    }

    #[test]
    fn the_source_found_quickly_is_the_one_the_plain_rule_picks() -> Result<(), &'static str> {
        let mut scenario = by_name("duel").ok_or("no duel")?;
        let (blue, red) = (scenario.spawns[0].clone(), scenario.spawns[1].clone());
        scenario.spawns = (0..30)
            .map(|i| {
                if i % 2 == 0 {
                    blue.clone()
                } else {
                    red.clone()
                }
            })
            .collect();
        scenario.spawns[0].troop = TroopKind::Archer;
        let mut dice = Dice::new(5);
        let (mut none, mut ties, mut unsafe_first) = (0, 0, 0);
        for round in 0..600_usize {
            let mut world = World::new(&scenario, Tuning::default(), 1);
            for f in world.fighters.iter_mut().skip(1) {
                f.pos = somewhere(&mut dice, 24.0);
                f.arrows_left = if dice.chance(0.5) { 3 } else { 0 };
                if dice.chance(0.6) {
                    f.stance = Stance::Down;
                }
            }
            world.fighters[0].pos = somewhere(&mut dice, 6.0);
            world.fighters[0].arrows_left = u16::from(round % 2 == 1);
            world.field_arrows = (0..[3, 60][round / 2 % 2])
                .map(|_| somewhere(&mut dice, 18.0))
                .collect();
            let own = &world.fighters[0];
            for purpose in [Purpose::Hold, Purpose::Advance] {
                let quick = nearest_source(&world, own, purpose);
                assert_eq!(quick, plainly(&world, own, purpose), "round {round}");
                let Some(at) = quick else {
                    none += 1;
                    continue;
                };
                let sources = in_reach(&world, own, 16.0);
                let distance = own.pos.distance(at);
                let as_near = |s: &&Source| s.distance.total_cmp(&distance).is_eq() && s.at != at;
                ties += usize::from(sources.iter().filter(as_near).count() > 0);
                unsafe_first += usize::from(sources.iter().any(|s| s.distance < distance));
            }
        }
        // The hard cases have to come up for this to say anything.
        assert!(
            none > 40 && ties > 50 && unsafe_first > 100,
            "{none} with none, {ties} ties, {unsafe_first} past a nearer one"
        );
        Ok(())
    }
}
