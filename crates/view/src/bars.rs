//! Health, guard and stamina, quietly: under the person's soldier
//! only. Everyone else's bars are off by default, however hurt or
//! near; debug (O) or the all-bars toggle shows everyone's standing,
//! and the fallen show none.

use std::collections::HashMap;

use bevy::prelude::*;
use sim::attributes::straight;
use sim::combat::Event;
use sim::fighter::{Fighter, FighterId, Stance};
use sim::world::STEPS_PER_SECOND;

use crate::SimState;
use crate::draw::{Layers, Mark, Marks, Seen, Zoom, feet, snapped};
use crate::feel::{Flash, Flashes};
use crate::overlay::Overlays;

/// Whether `who`'s bars are drawn, in plain terms so the rule is
/// testable without a window: your own soldier's always, everyone
/// else's only in debug or with the all-bars toggle on.
pub(crate) fn bar_shown(possessed: bool, down: bool, overlays: Overlays) -> bool {
    !down && (possessed || overlays.debug || overlays.all_bars)
}

/// Pixels a full bar is long.
const LENGTH: f32 = 18.0;

#[derive(Clone, Copy)]
enum Bar {
    Back,
    Health,
    Guard,
    Stamina,
    /// The pale chunk a blocked blow just knocked off the stamina bar:
    /// blocking costs breath, and this is where it shows.
    BreathLost,
    Nerve,
    Quiver,
}

/// Every bar, from the back forwards.
const BARS: [Bar; 7] = [
    Bar::Back,
    Bar::Health,
    Bar::Guard,
    Bar::Stamina,
    Bar::BreathLost,
    Bar::Nerve,
    Bar::Quiver,
];

/// What a blocked blow last cost each fighter, by the fight's own
/// count of steps, for the pale chunk at the end of the stamina bar.
#[derive(Resource, Default)]
pub(crate) struct Hits {
    /// The latest step looked at.
    tick: u32,
    /// Stamina a blocked blow last cost each fighter, and when.
    breath: HashMap<FighterId, (u32, f32)>,
}

impl Hits {
    /// A count that has gone back is a new fight, with no one hit in it.
    fn look(&mut self, tick: u32) {
        if tick < self.tick {
            self.breath.clear();
        }
        self.tick = tick;
    }

    /// Breath a blocked blow cost `who` lately, if the tell is still up.
    fn breath_lost(&self, who: FighterId) -> f32 {
        let shown = u32::from(STEPS_PER_SECOND) / 2;
        self.breath
            .get(&who)
            .filter(|(hit, _)| self.tick.saturating_sub(*hit) < shown)
            .map_or(0.0, |(_, lost)| *lost)
    }
}

/// Notes what this step's blocked blows cost in breath.
pub(crate) fn mark(sim: Res<SimState>, mut hits: ResMut<Hits>) {
    let tick = sim.world.tick;
    hits.look(tick);
    for event in &sim.events {
        match *event {
            Event::Blocked {
                who, stamina_lost, ..
            } => {
                if stamina_lost > 0.0 {
                    hits.breath.insert(who, (tick, stamina_lost));
                }
            }
            Event::WindUpStarted { .. }
            | Event::Swung { .. }
            | Event::Hurt { .. }
            | Event::GuardBroke { .. }
            | Event::Fell { .. }
            | Event::Staggered { .. }
            | Event::TooTired { .. }
            | Event::Dodged { .. }
            | Event::Feinted { .. }
            | Event::Pinned { .. }
            | Event::ShoveResisted { .. }
            | Event::Shot { .. }
            | Event::Routed { .. }
            | Event::Escaped { .. }
            | Event::Rallied { .. } => {}
        }
    }
}

/// Above every body, in the order of the bodies: `depth` is the body's. One
/// fighter's bars are wholly over or under another's.
pub(crate) fn bar_z(depth: f32, back: bool) -> f32 {
    let fill = if back { 0.0 } else { 1e-4 };
    50.0 + depth + fill
}

/// Moving fast enough that neither stamina nor guard recovers (M5):
/// their bars dim, so the rule reads off the pools themselves.
fn moving_fast(f: &Fighter, tuning: &sim::tuning::Tuning) -> bool {
    f.move_speed > tuning.recovery_max_speed_share * f.stats.walk_speed
}

/// How much longer than the tuning's pool this fighter's full health and guard
/// bars stand for: what their CON multiplies them by.
fn sturdiness(f: &Fighter) -> f32 {
    straight(f.abilities.con, 0.02)
}

/// Whole pixels of a bar to fill. Anything left at all shows one.
fn filled(value: f32, max: f32) -> f32 {
    if value <= 0.0 || max <= 0.0 {
        return 0.0;
    }
    (value / max * LENGTH).round().clamp(1.0, LENGTH)
}

/// The colour of one of a fighter's bars, its width and height, and how far under
/// the feet it is.
fn bar_of(
    bar: Bar,
    f: &Fighter,
    sim: &SimState,
    flashes: &Flashes,
    hits: &Hits,
) -> (Color, f32, f32, f32) {
    let tuning = &sim.world.tuning;
    let mult = sturdiness(f);
    match bar {
        Bar::Back => (Color::srgb_u8(24, 16, 28), LENGTH + 2.0, 9.0, 6.0),
        Bar::Health => (
            Color::srgb_u8(216, 72, 64),
            filled(f.health, tuning.max_health * mult),
            1.0,
            3.0,
        ),
        Bar::Guard => (
            if moving_fast(f, tuning) {
                Color::srgb_u8(150, 120, 58)
            } else {
                Color::srgb_u8(232, 192, 80)
            },
            filled(f.guard, tuning.max_guard * mult),
            1.0,
            5.0,
        ),
        Bar::Nerve => (
            if f.routed {
                Color::srgb_u8(255, 64, 64)
            } else if f.nerve < 40.0 {
                Color::srgb_u8(240, 160, 64)
            } else {
                Color::srgb_u8(150, 110, 220)
            },
            if sim.world.line_fight {
                filled(f.nerve, 100.0)
            } else {
                0.0
            },
            1.0,
            9.0,
        ),
        Bar::Quiver => (
            if f.arrows_left == 0 && sim::troops::troop(f.troop).has_bow {
                Color::srgb_u8(255, 64, 64)
            } else {
                Color::srgb_u8(210, 170, 110)
            },
            if sim::troops::troop(f.troop).has_bow {
                filled(f32::from(f.arrows_left), 20.0).max(1.0)
            } else {
                0.0
            },
            1.0,
            11.0,
        ),
        Bar::Stamina => {
            let tired = flashes.shows(Flash::Stamina(f.id));
            let (colour, width) = if tired {
                // Lit end to end, so that it shows even with nothing left.
                (Color::WHITE, LENGTH)
            } else if moving_fast(f, tuning) {
                // Dim while moving fast: no breath is coming back.
                (
                    Color::srgb_u8(58, 108, 54),
                    filled(f.stamina, tuning.max_stamina),
                )
            } else {
                (
                    Color::srgb_u8(96, 184, 80),
                    filled(f.stamina, tuning.max_stamina),
                )
            };
            (colour, width, 1.0, 7.0)
        }
        Bar::BreathLost => (
            Color::srgb_u8(226, 240, 214),
            filled(hits.breath_lost(f.id), tuning.max_stamina),
            1.0,
            7.0,
        ),
    }
}

pub(crate) fn draw(
    (sim, time): (Res<SimState>, Res<Time<Fixed>>),
    (flashes, zoom, seen): (Res<Flashes>, Res<Zoom>, Res<Seen>),
    (overlays, layers): (Res<Overlays>, Res<Layers>),
    mut hits: ResMut<Hits>,
    mut marks: ResMut<Marks>,
) {
    // A fight started again waits for a press before it has a step to mark.
    hits.look(sim.world.tick);
    let zoom = *zoom;
    for f in &sim.world.fighters {
        let yours = sim.driver.possessed == Some(f.id);
        if !bar_shown(yours, f.stance == Stance::Down, *overlays) {
            continue;
        }
        let at = snapped(feet(f, time.overstep_fraction()), zoom);
        if !seen.near(at, LENGTH) {
            continue;
        }
        for bar in BARS {
            let (colour, width, height, below) = bar_of(bar, f, &sim, &flashes, &hits);
            if width <= 0.0 {
                continue;
            }
            let left = match bar {
                Bar::Back => -(LENGTH + 2.0) / 2.0,
                // The breath chunk sits where the stamina was, at the end
                // of what is left.
                Bar::BreathLost => -LENGTH / 2.0 + filled(f.stamina, sim.world.tuning.max_stamina),
                Bar::Health | Bar::Guard | Bar::Stamina | Bar::Nerve | Bar::Quiver => -LENGTH / 2.0,
            };
            // The left end is what stays put as a bar empties.
            let middle = snapped(at + Vec2::new(left, -below), zoom) + Vec2::new(width / 2.0, 0.0);
            let z = bar_z(layers.of(f.id), matches!(bar, Bar::Back));
            marks
                .0
                .push(Mark::block(colour, Vec2::new(width, height), middle, z));
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::ecs::system::RunSystemOnce;
    use sim::combat::{Caught, Event};
    use sim::driver::Driver;
    use sim::fighter::AttackKind;
    use sim::scenario::by_name;
    use sim::tuning::Tuning;
    use sim::world::World as Fight;

    use super::*;
    use crate::draw::{Drawn, fighter, layers};

    const YOU: FighterId = FighterId(0);
    const THEM: FighterId = FighterId(1);

    /// A duel on screen, with the person in the first body.
    fn duel() -> Result<World, String> {
        let scenario = by_name("duel").ok_or("no duel")?;
        let fight = Fight::new(&scenario, Tuning::default(), 7);
        let mut driver = Driver::new(&fight, 7);
        driver.possessed = Some(YOU);
        let mut world = World::new();
        world.insert_resource(SimState {
            world: fight,
            driver,
            events: Vec::new(),
        });
        world.insert_resource(Time::<Fixed>::from_hz(60.0));
        world.init_resource::<Flashes>();
        world.init_resource::<Zoom>();
        world.init_resource::<Hits>();
        world.init_resource::<Overlays>();
        world.init_resource::<Seen>();
        world.init_resource::<Layers>();
        world.init_resource::<Marks>();
        Ok(world)
    }

    /// Whether `who`'s bars are on screen once step `tick` has had `events`.
    fn shown(
        world: &mut World,
        who: FighterId,
        tick: u32,
        events: &[Event],
    ) -> Result<bool, String> {
        let mut sim = world.resource_mut::<SimState>();
        sim.world.tick = tick;
        sim.events = events.to_vec();
        world.run_system_once(mark).map_err(|e| e.to_string())?;
        world.resource_mut::<Marks>().0.clear();
        world.run_system_once(draw).map_err(|e| e.to_string())?;
        Ok(!under(world, who)?.is_empty())
    }

    /// The bars drawn under `who` right now.
    fn under(world: &World, who: FighterId) -> Result<Vec<Mark>, String> {
        let sim = world.resource::<SimState>();
        let f = fighter(&sim.world, who).ok_or("no one")?;
        let marks = world.resource::<Marks>().0.iter().copied();
        Ok(marks
            .filter(|m| m.at.distance(feet(f, 0.0)) < LENGTH)
            .collect())
    }

    /// Pixels of breath-lost tell drawn under `who` right now.
    fn breath_width(world: &World, who: FighterId) -> Result<f32, String> {
        let lost = Color::srgb_u8(226, 240, 214);
        let bars = under(world, who)?.into_iter();
        Ok(bars
            .filter(|m| m.colour == lost)
            .map(|m| match m.drawn {
                Drawn::Block(size) => size.x,
                Drawn::Picture(_) => 0.0,
            })
            .sum())
    }

    fn blows() -> [Event; 4] {
        let (who, by, kind) = (THEM, YOU, AttackKind::Quick);
        let caught = Caught::Open;
        [
            Event::Hurt {
                who,
                by,
                kind,
                amount: 1.0,
                caught,
            },
            Event::Blocked {
                who,
                by,
                kind,
                guard_lost: 1.0,
                stamina_lost: 0.0,
            },
            Event::GuardBroke { who, by },
            Event::Fell {
                who,
                by,
                kind,
                caught,
            },
        ]
    }

    #[test]
    fn only_you_have_bars_until_debug() -> Result<(), String> {
        for blow in blows() {
            let mut world = duel()?;
            assert!(shown(&mut world, YOU, 1, &[])?, "you have no bar");
            assert!(!shown(&mut world, THEM, 1, &[])?, "unhurt, with a bar");
            // A blow, and hurt standing right by you, still show
            // nothing: everyone else's bars are off by default.
            assert!(!shown(&mut world, THEM, 10, &[blow])?, "{blow:?} shows");
            world.resource_mut::<SimState>().world.fighters[1].health -= 1.0;
            assert!(!shown(&mut world, THEM, 11, &[])?, "hurt near you, shown");
            assert!(shown(&mut world, YOU, 11, &[])?, "yours went");
            // Debug (O) and the all-bars toggle each restore everyone's.
            world.resource_mut::<Overlays>().debug = true;
            assert!(shown(&mut world, THEM, 12, &[])?, "debug shows none");
            {
                let mut overlays = world.resource_mut::<Overlays>();
                overlays.debug = false;
                overlays.all_bars = true;
            }
            assert!(shown(&mut world, THEM, 13, &[])?, "all-bars shows none");
        }
        Ok(())
    }

    #[test]
    fn a_sturdy_fighters_full_bars_are_full_and_half_is_half() -> Result<(), String> {
        let red = Color::srgb_u8(216, 72, 64);
        let mut world = duel()?;
        let health = |world: &mut World, share: f32| -> Result<f32, String> {
            {
                let mut sim = world.resource_mut::<SimState>();
                let you = &mut sim.world.fighters[0];
                // CON 60 is twice the health and guard of 10.
                you.abilities.con = 60;
                you.health = 200.0 * share;
            }
            shown(world, YOU, 1, &[])?;
            Ok(under(world, YOU)?
                .into_iter()
                .filter(|m| m.colour == red)
                .map(|m| match m.drawn {
                    Drawn::Block(size) => size.x,
                    Drawn::Picture(_) => 0.0,
                })
                .sum())
        };
        assert_eq!(health(&mut world, 1.0)?, LENGTH);
        assert_eq!(health(&mut world, 0.5)?, LENGTH / 2.0);
        Ok(())
    }

    #[test]
    fn a_new_fight_forgets_who_was_hit() -> Result<(), String> {
        let mut world = duel()?;
        // Debug, so their bars (and the breath tell on them) draw.
        world.resource_mut::<Overlays>().debug = true;
        let blocked = Event::Blocked {
            who: THEM,
            by: YOU,
            kind: AttackKind::Quick,
            guard_lost: 1.0,
            stamina_lost: 12.0,
        };
        assert!(shown(&mut world, THEM, 10, &[blocked])?);
        assert!(breath_width(&world, THEM)? > 0.0, "no breath tell");
        // Started again, and waiting for a press; then its first step.
        assert!(shown(&mut world, THEM, 0, &[])?);
        assert_eq!(breath_width(&world, THEM)?, 0.0, "tell before any blow");
        assert!(shown(&mut world, THEM, 1, &[])?);
        assert_eq!(breath_width(&world, THEM)?, 0.0, "tell from the old fight");
        Ok(())
    }

    #[test]
    fn breath_tells_read_off_the_bars() {
        let tuning = Tuning {
            recovery_max_speed_share: 0.7,
            ..Tuning::default()
        };
        let scenario = by_name("duel").expect("duel");
        let fight = Fight::new(&scenario, tuning.clone(), 7);
        let mut f = fight.fighters[0].clone();
        f.move_speed = f.stats.walk_speed;
        assert!(moving_fast(&f, &tuning), "ordinary walking is fast");
        f.move_speed = f.stats.walk_speed * 0.5;
        assert!(!moving_fast(&f, &tuning), "guarding pace breathes");
        // A blocked heavy costs 12 of 100 stamina: two pixels of tell.
        let mut hits = Hits::default();
        hits.look(10);
        hits.breath.insert(YOU, (10, 12.0));
        assert_eq!(filled(hits.breath_lost(YOU), 100.0), 2.0);
        hits.look(10 + u32::from(STEPS_PER_SECOND));
        assert_eq!(hits.breath_lost(YOU), 0.0, "the tell fades");
    }

    #[test]
    fn the_quiet_bar_rule_in_plain_terms() {
        let quiet = Overlays::default();
        assert!(bar_shown(true, false, quiet), "you");
        assert!(!bar_shown(false, false, quiet), "anyone else");
        assert!(!bar_shown(true, true, quiet), "you, down");
        let debug = Overlays {
            debug: true,
            ..quiet
        };
        assert!(bar_shown(false, false, debug), "debug");
        assert!(!bar_shown(false, true, debug), "down in debug");
        let all = Overlays {
            all_bars: true,
            ..quiet
        };
        assert!(bar_shown(false, false, all), "all bars");
    }

    #[test]
    fn overlapping_bars_do_not_interleave() {
        // Level with each other, at the back of five hundred and at the front.
        let depths = layers(std::iter::repeat_n(0.0, 500));
        for pair in depths.windows(2) {
            let &[a, b] = pair else { continue };
            assert!(
                bar_z(a, false) < bar_z(b, true),
                "one fighter's fill shows through the other's bar at {a}"
            );
            assert!(bar_z(a, true) < bar_z(a, false));
        }
    }
}
