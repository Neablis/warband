use bevy::ecs::system::RunSystemOnce;
use sim::combat::Event;
use sim::driver::Driver;
use sim::scenario::by_name;
use sim::tuning::Tuning;

use super::*;
use crate::feel::{FeelSettings, Impact, react};
use crate::feel::{Flash, Flashes};
use crate::sound::Wanted;

/// How many fighters have sprites, and how many of those there are.
fn held(world: &mut bevy::prelude::World) -> (usize, usize) {
    let mut pieces = world.query::<&Piece>();
    let owners: std::collections::HashSet<FighterId> = pieces.iter(world).map(|p| p.who).collect();
    (owners.len(), pieces.iter(world).count())
}

#[test]
fn nothing_of_the_old_fight_is_left_on_screen() -> Result<(), String> {
    let fight = |name: &str| -> Result<SimState, String> {
        let scenario = by_name(name).ok_or(format!("no {name}"))?;
        let world = World::new(&scenario, Tuning::default(), 7);
        let driver = Driver::new(&world, 7);
        Ok(SimState {
            world,
            driver,
            events: Vec::new(),
        })
    };
    let mut world = bevy::prelude::World::new();
    let mut schedule = Schedule::default();
    schedule.add_systems(spawn);
    let mut show = |world: &mut bevy::prelude::World, name: &str| {
        let sim = fight(name)?;
        let fighters = sim.world.fighters.len();
        world.insert_resource(sim);
        schedule.run(world);
        Ok::<_, String>((fighters, held(world)))
    };

    let (two, (owners, duel)) = show(&mut world, "duel")?;
    assert_eq!(owners, two);
    let (many, (owners, crowd)) = show(&mut world, "crowd-500")?;
    assert_eq!(owners, many, "the crowd was not all drawn");
    let (_, after) = show(&mut world, "duel")?;
    assert_eq!(after, (two, duel), "the crowd is still there in the duel");
    let (_, again) = show(&mut world, "crowd-500")?;
    assert_eq!(again, (many, crowd), "the crowd did not come back");
    Ok(())
}

/// Draws the fighters, and gives what is round them for a moment.
fn around(world: &mut bevy::prelude::World) -> Result<Vec<Mark>, String> {
    world.resource_mut::<Marks>().0.clear();
    world.run_system_once(fighters).map_err(|e| e.to_string())?;
    Ok(world.resource::<Marks>().0.clone())
}

fn the_mark(marks: &[Mark], wanted: impl Fn(Picture) -> bool) -> Option<Mark> {
    let is = |m: &&Mark| matches!(m.drawn, Drawn::Picture(picture) if wanted(picture));
    marks.iter().find(is).copied()
}

/// The first of the blocks at this depth: sparks and swings are at 400, and dust
/// at -440.
fn block(marks: &[Mark], z: f32) -> Option<Mark> {
    let is = |m: &&Mark| matches!(m.drawn, Drawn::Block(_)) && (m.z - z).abs() < 0.5;
    marks.iter().find(is).copied()
}
const DUST_Z: f32 = -440.0;

/// Whether a ring and a puff are on screen.
fn ring_and_puff(world: &mut bevy::prelude::World) -> Result<(bool, bool), String> {
    let marks = around(world)?;
    let shown = |picture| the_mark(&marks, |p| p == picture).is_some();
    Ok((shown(Picture::Ring), shown(Picture::Puff)))
}

fn is_burst(picture: Picture) -> bool {
    matches!(picture, Picture::Burst(_))
}

/// Where one piece of `who` was put, on the ground plane.
fn placed(world: &mut bevy::prelude::World, who: FighterId, part: Part) -> Option<Vec2> {
    let mut pieces = world.query::<(&Piece, &Transform)>();
    pieces
        .iter(world)
        .find(|(p, _)| p.who == who && p.part == part)
        .map(|(_, t)| t.translation.truncate())
}

/// The picture of one of `who`'s pieces, and whether it is on screen.
fn piece_of(
    world: &mut bevy::prelude::World,
    who: FighterId,
    part: Part,
) -> Option<(Handle<Image>, bool)> {
    let mut pieces = world.query::<(&Piece, &Sprite, &Visibility)>();
    pieces
        .iter(world)
        .find(|(p, ..)| p.who == who && p.part == part)
        .map(|(_, s, v)| (s.image.clone(), *v != Visibility::Hidden))
}

#[test]
fn a_ring_while_pinned_and_a_puff_while_resisting() -> Result<(), String> {
    let scenario = by_name("duel").ok_or("no duel")?;
    let fight = World::new(&scenario, Tuning::default(), 7);
    let driver = Driver::new(&fight, 7);
    let mut world = bevy::prelude::World::new();
    world.insert_resource(SimState {
        world: fight,
        driver,
        events: Vec::new(),
    });
    world.init_resource::<Time<Fixed>>();
    world.init_resource::<Flashes>();
    world.init_resource::<Zoom>();
    world.init_resource::<Seen>();
    world.init_resource::<Layers>();
    world.init_resource::<Fallen>();
    world.init_resource::<Marks>();
    world.init_resource::<Art>();
    world.init_resource::<Assets<Image>>();
    world.run_system_once(spawn).map_err(|e| e.to_string())?;
    let who = FighterId(1);
    assert_eq!(ring_and_puff(&mut world)?, (false, false), "marked already");
    let (standing, _) = piece_of(&mut world, who, Part::Body).ok_or("no body")?;
    let mut sim = world.resource_mut::<SimState>();
    sim.world.fighters.get_mut(1).ok_or("no enemy")?.pinned_left = 1;
    assert_eq!(ring_and_puff(&mut world)?, (true, false), "pinned");
    let (held, _) = piece_of(&mut world, who, Part::Body).ok_or("no body")?;
    assert_ne!(held, standing, "pinned, and drawn as before");
    let mut sim = world.resource_mut::<SimState>();
    sim.world.fighters.get_mut(1).ok_or("no enemy")?.pinned_left = 0;
    world.resource_mut::<Flashes>().start(Flash::Puff(who));
    assert_eq!(ring_and_puff(&mut world)?, (false, true), "resisting");
    Ok(())
}

#[test]
fn a_landed_shove_bursts_and_raises_dust_for_a_moment() -> Result<(), String> {
    let mut world = drawn()?;
    let pin = world.resource::<SimState>().world.tuning.pin_steps;
    // Burst and dust, this many steps after the shove.
    for (age, shown) in [
        (0, (true, true)),
        (BURST_STEPS, (false, true)),
        (DUST_STEPS, (false, false)),
    ] {
        let mut sim = world.resource_mut::<SimState>();
        let f = sim.world.fighters.get_mut(1).ok_or("no enemy")?;
        f.pinned_left = pin - age;
        f.knock = Vec2::new(0.15, 0.0);
        let marks = around(&mut world)?;
        let burst = the_mark(&marks, is_burst).is_some();
        let dust = block(&marks, DUST_Z).is_some();
        assert_eq!((burst, dust), shown, "{age} steps after");
    }
    // Pinned by a shove that knocks nowhere, there is no ground to raise dust from.
    let mut sim = world.resource_mut::<SimState>();
    let f = sim.world.fighters.get_mut(1).ok_or("no enemy")?;
    f.pinned_left = pin;
    f.knock = Vec2::ZERO;
    let dust = block(&around(&mut world)?, DUST_Z);
    assert!(dust.is_none(), "dust with no knock");
    Ok(())
}

/// Those behind hold the target back, so it travels less than the whole knock.
#[test]
fn the_burst_and_dust_start_where_the_shove_landed() -> Result<(), String> {
    let scenario = by_name("duel").ok_or("no duel")?;
    let fight = World::new(&scenario, Tuning::default(), 7);
    let driver = Driver::new(&fight, 7);
    let (pin, radius) = (fight.tuning.pin_steps, fight.tuning.body_radius);
    let mut world = bevy::prelude::World::new();
    world.insert_resource(SimState {
        world: fight,
        driver,
        events: Vec::new(),
    });
    world.init_resource::<Time<Fixed>>();
    world.init_resource::<Flashes>();
    world.init_resource::<FeelSettings>();
    world.init_resource::<Impact>();
    world.init_resource::<Shake>();
    world.init_resource::<Pan>();
    world.init_resource::<Wanted>();
    world.init_resource::<Zoom>();
    world.init_resource::<Seen>();
    world.init_resource::<Layers>();
    world.init_resource::<Fallen>();
    world.init_resource::<Marks>();
    world.init_resource::<Art>();
    world.init_resource::<Assets<Image>>();
    world.run_system_once(spawn).map_err(|e| e.to_string())?;
    let (who, by) = (FighterId(1), FighterId(0));
    let mut sim = world.resource_mut::<SimState>();
    sim.events = vec![Event::Pinned { who, by }];
    let hit = sim.world.fighters.get(1).ok_or("no enemy")?.pos;
    world.run_system_once(react).map_err(|e| e.to_string())?;
    let mut frames = Vec::new();
    // It has been driven half a metre of the knock's metre and a half.
    for age in [5, BURST_STEPS - 1] {
        let mut sim = world.resource_mut::<SimState>();
        let f = sim.world.fighters.get_mut(1).ok_or("no enemy")?;
        f.pos = hit + Vec2::new(0.5, 0.0);
        f.prev_pos = f.pos;
        f.pinned_left = pin - age;
        f.knock = Vec2::new(0.15, 0.0);
        let marks = around(&mut world)?;
        let burst = the_mark(&marks, is_burst).ok_or("no burst")?;
        let behind = to_pixels(hit - Vec2::new(radius, 0.0));
        let expected = snapped(behind + Vec2::new(0.0, AIM_HEIGHT), Zoom::default());
        assert_eq!(burst.at, expected, "{age} steps after");
        let clod = block(&marks, DUST_Z).ok_or("no dust")?.at;
        let (from, to) = (
            to_pixels(hit).x,
            to_pixels(hit).x + to_pixels(Vec2::X).x * 0.5,
        );
        assert!(
            (from..to).contains(&clod.x),
            "{clod} not from {from} to {to}"
        );
        frames.push(burst.drawn);
    }
    assert!(frames.first() != frames.last(), "the burst never spreads");
    Ok(())
}

/// Whatever is written counts as changed, and Bevy then does it all again.
#[test]
fn a_still_picture_is_not_written_again() -> Result<(), String> {
    type Rewritten = (
        With<Piece>,
        Or<(Changed<Sprite>, Changed<Transform>, Changed<Visibility>)>,
    );
    let mut world = drawn()?;
    let run = |world: &mut bevy::prelude::World| -> Result<usize, String> {
        world.clear_trackers();
        world.run_system_once(fighters).map_err(|e| e.to_string())?;
        let mut rewritten = world.query_filtered::<Entity, Rewritten>();
        Ok(rewritten.iter(world).count())
    };
    assert!(run(&mut world)? > 0, "nothing was drawn");
    assert_eq!(run(&mut world)?, 0, "pieces written again as they were");
    let mut sim = world.resource_mut::<SimState>();
    let f = sim.world.fighters.get_mut(1).ok_or("no enemy")?;
    f.pos += Vec2::X;
    f.prev_pos = f.pos;
    assert!(run(&mut world)? > 0, "one who moved was not drawn again");
    Ok(())
}

#[test]
fn a_shove_cuts_no_air() -> Result<(), String> {
    let scenario = by_name("duel").ok_or("no duel")?;
    let fight = World::new(&scenario, Tuning::default(), 7);
    let driver = Driver::new(&fight, 7);
    let mut world = bevy::prelude::World::new();
    world.insert_resource(SimState {
        world: fight,
        driver,
        events: Vec::new(),
    });
    world.init_resource::<Time<Fixed>>();
    world.init_resource::<Flashes>();
    world.init_resource::<Zoom>();
    world.init_resource::<Seen>();
    world.init_resource::<Layers>();
    world.init_resource::<Fallen>();
    world.init_resource::<Marks>();
    world.init_resource::<Art>();
    world.init_resource::<Assets<Image>>();
    world.run_system_once(spawn).map_err(|e| e.to_string())?;
    for (kind, cuts) in [(AttackKind::Quick, true), (AttackKind::Shove, false)] {
        let mut sim = world.resource_mut::<SimState>();
        sim.world.fighters.get_mut(1).ok_or("no enemy")?.stance = Stance::Active { kind, left: 1 };
        let shown = block(&around(&mut world)?, 400.0).is_some();
        assert_eq!(shown, cuts, "{kind:?}");
    }
    Ok(())
}

#[test]
fn shoving_and_being_pinned_are_posed() {
    let shoving = [
        Stance::WindUp {
            kind: AttackKind::Shove,
            elapsed: 3,
        },
        Stance::Active {
            kind: AttackKind::Shove,
            left: 1,
        },
    ];
    for stance in shoving {
        assert_eq!(pose(stance, false, true, 0, 14), Pose::Shove, "{stance:?}");
    }
    for stance in [Stance::Ready, Stance::Recovery { left: 3 }] {
        assert_eq!(pose(stance, true, false, 0, 14), Pose::Pinned, "{stance:?}");
    }
    // Pinned, a fighter can still guard and strike, and is drawn doing so.
    assert_eq!(pose(Stance::Guarding, true, false, 0, 14), Pose::Guard);
}

/// The duel drawn: #0 the person's, #1 six metres off.
fn drawn() -> Result<bevy::prelude::World, String> {
    let scenario = by_name("duel").ok_or("no duel")?;
    let fight = World::new(&scenario, Tuning::default(), 7);
    let mut driver = Driver::new(&fight, 7);
    driver.possessed = Some(FighterId(0));
    let mut world = bevy::prelude::World::new();
    world.insert_resource(SimState {
        world: fight,
        driver,
        events: Vec::new(),
    });
    world.init_resource::<Time<Fixed>>();
    world.init_resource::<Time<Real>>();
    world.init_resource::<Flashes>();
    world.init_resource::<Zoom>();
    world.init_resource::<Seen>();
    world.init_resource::<Layers>();
    world.init_resource::<Fallen>();
    world.init_resource::<Marks>();
    world.init_resource::<Shake>();
    world.init_resource::<Pan>();
    world.init_resource::<Art>();
    world.init_resource::<Assets<Image>>();
    world.run_system_once(spawn).map_err(|e| e.to_string())?;
    Ok(world)
}

/// Who has an arrow over them.
fn arrows(world: &mut bevy::prelude::World) -> Result<Vec<u32>, String> {
    let marks = around(world)?;
    let sim = world.resource::<SimState>();
    let over = |f: &&Fighter| {
        let arrow = the_mark(&marks, |p| p == Picture::Arrow);
        arrow.is_some_and(|m| {
            let above = m.at - feet(f, 0.0);
            above.x.abs() < 0.5 && above.y > 18.0 && above.y < 30.0
        })
    };
    Ok(sim
        .world
        .fighters
        .iter()
        .filter(over)
        .map(|f| f.id.0)
        .collect())
}

#[test]
fn arrow_is_over_the_controlled_soldier_only() -> Result<(), String> {
    let mut world = drawn()?;
    assert_eq!(arrows(&mut world)?, [0]);
    world.resource_mut::<SimState>().driver.possessed = Some(FighterId(1));
    assert_eq!(arrows(&mut world)?, [1]);
    world.resource_mut::<SimState>().driver.possessed = None;
    assert_eq!(arrows(&mut world)?, [0_u32; 0], "an arrow while watching");
    Ok(())
}

#[test]
fn the_body_higher_up_is_drawn_behind() -> Result<(), String> {
    let mut world = drawn()?;
    // The later id, which would be drawn over if level, higher and to the left.
    let mut sim = world.resource_mut::<SimState>();
    for (index, at) in [(0, Vec2::new(1.0, 0.0)), (1, Vec2::new(-1.0, 1.0))] {
        let f = sim.world.fighters.get_mut(index).ok_or("no one")?;
        (f.pos, f.prev_pos) = (at, at);
    }
    world.run_system_once(fighters).map_err(|e| e.to_string())?;
    let mut pieces = world.query::<(&Piece, &Transform)>();
    let mut body = |who| {
        pieces
            .iter(&world)
            .find(|(p, _)| p.who == FighterId(who) && p.part == Part::Body)
            .map(|(_, t)| t.translation.z)
            .ok_or("no body")
    };
    let (lower, higher) = (body(0)?, body(1)?);
    assert!(
        higher < lower,
        "higher up at {higher}, lower down at {lower}"
    );
    Ok(())
}

#[test]
fn the_camera_is_brought_to_the_zoom() -> Result<(), String> {
    let mut world = bevy::prelude::World::new();
    world.init_resource::<Zoom>();
    world.init_resource::<Seen>();
    world.init_resource::<Layers>();
    world.init_resource::<Fallen>();
    world.init_resource::<Marks>();
    let view = world
        .spawn((
            Camera2d,
            Projection::Orthographic(OrthographicProjection::default_2d()),
        ))
        .id();
    *world.resource_mut::<Zoom>() = Zoom::default().stepped(-1);
    world.run_system_once(lens).map_err(|e| e.to_string())?;
    match world.get::<Projection>(view) {
        Some(Projection::Orthographic(seen)) => {
            assert!(
                (seen.scale - 1.0 / 3.0).abs() < 1e-6,
                "scale {}",
                seen.scale
            );
            Ok(())
        }
        _ => Err("no camera".to_string()),
    }
}

#[test]
fn zoom_steps_one_further_out_and_arrows_pan() {
    // One more zoom-out level than before: art pixel to screen pixel.
    assert_eq!(Zoom::default().stepped(-3), Zoom(1));
    assert_eq!(Zoom(1).stepped(-1), Zoom(1));
    // Up pans up, at most of a window a second, and no further
    // than the cap however long the key is held.
    let window = Vec2::new(1600.0, 900.0);
    let up = Pan::default().moved(Vec2::Y, 0.5, window, Zoom(2));
    assert!(up.0.x == 0.0 && up.0.y > 0.0, "panned {up:?}");
    let far = Pan::default().moved(Vec2::X, 60.0, window, Zoom(1));
    assert!(far.0.length() <= PAN_MOST + 0.01, "panned {far:?}");
}

#[test]
fn the_grass_covers_a_big_window_zoomed_out() -> Result<(), String> {
    let mut world = bevy::prelude::World::new();
    world.init_resource::<Art>();
    world.init_resource::<Assets<Image>>();
    world.run_system_once(setup).map_err(|e| e.to_string())?;
    let mut ground = world.query::<&Ground>();
    let furthest = ground.iter(&world).map(|g| g.0.x).fold(0.0, f32::max);
    // The camera can be half a square from the middle one, and a square
    // reaches half a square past its middle.
    let covered = furthest * 2.0 * Zoom(ZOOM_LEAST).scale();
    assert!(
        covered >= 3008.0,
        "grass across only {covered} of the window"
    );
    Ok(())
}

#[test]
fn view_slides_to_a_new_body() -> Result<(), String> {
    let mut world = drawn()?;
    world.spawn((Window::default(), PrimaryWindow));
    let view = world.spawn((Camera2d, Transform::default())).id();
    // A schedule keeps the camera's memory between runs, as the program does.
    let mut frames = Schedule::default();
    frames.add_systems(camera);
    let step = Duration::from_nanos(1_000_000_000 / 60);
    let across = |world: &mut bevy::prelude::World, frames: &mut Schedule, steps: u32| {
        for _ in 0..steps {
            world.resource_mut::<Time<Real>>().advance_by(step);
            frames.run(world);
        }
        world.get::<Transform>(view).map(|t| t.translation.x)
    };
    let old = across(&mut world, &mut frames, 1).ok_or("no camera")?;
    world.resource_mut::<SimState>().driver.possessed = Some(FighterId(1));
    let began = across(&mut world, &mut frames, 1).ok_or("no camera")?;
    assert!((began - old).abs() < 1.0, "it jumped from {old} to {began}");
    let new = old + 6.0 * figure::PIXELS_PER_METRE;
    let half = across(&mut world, &mut frames, 10).ok_or("no camera")?;
    assert!(
        (half - (old + new) / 2.0).abs() < 2.0,
        "{half} after 10 steps, from {old} to {new}"
    );
    let there = across(&mut world, &mut frames, 10).ok_or("no camera")?;
    assert!(
        (there - new).abs() < 1.0,
        "{there} after 20 steps, not {new}"
    );
    // A fight started over is cut to.
    world.resource_mut::<SimState>().world.tick = 50;
    across(&mut world, &mut frames, 1);
    let mut sim = world.resource_mut::<SimState>();
    sim.world.tick = 0;
    sim.driver.possessed = Some(FighterId(0));
    let cut = across(&mut world, &mut frames, 1).ok_or("no camera")?;
    assert!((cut - old).abs() < 1.0, "slid into a new fight: {cut}");
    Ok(())
}

#[test]
fn the_view_holds_when_the_cursor_leaves() {
    let window = Vec2::new(1280.0, 720.0);
    let leaning = lean(
        Some(Vec2::new(1280.0, 360.0)),
        window,
        Vec2::ZERO,
        Zoom::default(),
    );
    assert!(leaning.x > 0.0, "no lean towards the cursor");
    let held = lean(None, window, leaning, Zoom::default());
    assert_eq!(held, leaning, "the view jumped");
}

#[test]
fn lower_is_in_front_for_any_ids() {
    // Five hundred, all level but the first, who is lowest, and the last, highest.
    let mut feet = vec![0.5; 500];
    if let [first, .., last] = &mut feet[..] {
        (*first, *last) = (0.0, 1.0);
    }
    let depths = layers(feet.into_iter());
    assert!(
        depths[0] > depths[499],
        "one higher up is drawn over one lower down"
    );
    assert!(depths[0] > depths[1], "nor over one a little higher");
}

#[test]
fn level_fighters_have_their_own_depth() {
    let depths = layers([12.25, 12.25].into_iter());
    assert!(depths[0] < depths[1], "two bodies share a depth");
}

/// One who got away alive is not a body: they are seen to run on, fading, and
/// then nothing of them is left. One who was killed still lies there.
#[test]
fn one_who_gets_away_runs_out_of_sight_and_leaves_no_body() -> Result<(), String> {
    let scenario = by_name("duel").ok_or("no duel")?;
    let mut fight = World::new(&scenario, Tuning::default(), 7);
    let (away, dead) = (fight.fighters[0].id, fight.fighters[1].id);
    for f in &mut fight.fighters {
        f.stance = Stance::Down;
    }
    fight.fighters[0].escaped = true;
    let driver = Driver::new(&fight, 7);
    let mut world = bevy::prelude::World::new();
    world.insert_resource(SimState {
        world: fight,
        driver,
        events: vec![Event::Escaped { who: away }],
    });
    world.init_resource::<FeelSettings>();
    world.init_resource::<Flashes>();
    world.init_resource::<Impact>();
    world.init_resource::<crate::feel::Shake>();
    world.init_resource::<Wanted>();
    world.init_resource::<Zoom>();
    world.init_resource::<Seen>();
    world.init_resource::<Layers>();
    world.init_resource::<Fallen>();
    world.init_resource::<Marks>();
    world.init_resource::<Art>();
    world.init_resource::<Assets<Image>>();
    world.init_resource::<Time<Fixed>>();
    world.run_system_once(spawn).map_err(|e| e.to_string())?;
    let look = |world: &mut bevy::prelude::World| -> Result<_, String> {
        world.run_system_once(react).map_err(|e| e.to_string())?;
        world.resource_mut::<SimState>().events.clear();
        world.run_system_once(fighters).map_err(|e| e.to_string())?;
        let (_, seen) = piece_of(world, away, Part::Body).ok_or("no body")?;
        let (_, lies) = piece_of(world, dead, Part::Body).ok_or("no body")?;
        let at = placed(world, away, Part::Body).ok_or("nowhere")?;
        Ok((seen, lies, at))
    };
    let (seen, _, start) = look(&mut world)?;
    assert!(seen, "gone at once");
    let mut later = start;
    for _ in 0..30 {
        let (seen, _, at) = look(&mut world)?;
        assert!(seen, "gone too soon");
        later = at;
    }
    assert!(later.distance(start) > 16.0, "stood still: {start} {later}");
    for _ in 0..40 {
        look(&mut world)?;
    }
    let (seen, lies, _) = look(&mut world)?;
    assert!(!seen, "left a body behind");
    assert!(lies, "the killed one is gone too");
    Ok(())
}

#[test]
fn a_body_fades_once_there_are_too_many_and_then_is_gone() -> Result<(), String> {
    let mut world = drawn()?;
    let mut fight = crate::draw::crowd(1)?;
    for f in &mut fight.fighters {
        f.stance = Stance::Down;
    }
    world.resource_mut::<SimState>().world = fight;
    world.run_system_once(spawn).map_err(|e| e.to_string())?;
    let mut alphas = |steps: u32| -> Result<Vec<Option<f32>>, String> {
        world.resource_mut::<SimState>().world.tick = steps;
        let run = world.run_system_once(note_fallen);
        run.and_then(|()| world.run_system_once(fighters))
            .map_err(|e| e.to_string())?;
        let mut pieces = world.query::<(&Piece, &Sprite, &Visibility)>();
        let of = |who: u32| {
            let body = pieces
                .iter(&world)
                .find(|(p, ..)| p.who == FighterId(who) && p.part == Part::Body);
            body.filter(|(.., v)| **v != Visibility::Hidden)
                .map(|(_, sprite, _)| sprite.color.alpha())
        };
        Ok([0, 1].map(of).to_vec())
    };
    assert_eq!(alphas(0)?, [Some(1.0), Some(1.0)]);
    assert_eq!(alphas(60)?, [Some(0.5), Some(1.0)], "half way");
    assert_eq!(alphas(120)?, [None, Some(1.0)], "the oldest still shows");
    Ok(())
}

/// Which of the two in the duel have a body on screen.
fn bodies(world: &mut bevy::prelude::World) -> Vec<bool> {
    [0, 1]
        .map(|who| piece_of(world, FighterId(who), Part::Body).is_some_and(|(_, seen)| seen))
        .to_vec()
}

#[test]
fn one_out_of_view_is_not_drawn_until_they_come_back() -> Result<(), String> {
    let mut world = drawn()?;
    let sim = world.resource_mut::<SimState>().into_inner();
    sim.world.fighters.get_mut(1).ok_or("no enemy")?.pinned_left = 1;
    let feet_of = |f: &Fighter| to_pixels(f.pos);
    let (you, them) = (
        feet_of(&sim.world.fighters[0]),
        feet_of(&sim.world.fighters[1]),
    );
    let view = |at: Vec2| Seen(Rect::from_center_half_size(at, Vec2::splat(8.0)));
    world.insert_resource(view(you));
    let (ring, _) = ring_and_puff(&mut world)?;
    assert_eq!(bodies(&mut world), [true, false], "looking at you");
    assert!(!ring, "the ring of one out of view");
    // Their feet are off the edge, and the tip of a heavy blow is not.
    let reach = world.resource::<SimState>().world.tuning.heavy.reach;
    let away = (them - you).normalize() * (8.0 + to_pixels(Vec2::X).x * reach);
    world.insert_resource(view(them + away));
    let (ring, _) = ring_and_puff(&mut world)?;
    assert!(bodies(&mut world)[1], "gone with a weapon still in view");
    assert!(ring, "no ring on one in view");
    Ok(())
}

#[test]
fn the_camera_says_what_is_in_view() -> Result<(), String> {
    let mut world = drawn()?;
    world.spawn((Window::default(), PrimaryWindow));
    let at = world.spawn((Camera2d, Transform::default())).id();
    world.run_system_once(camera).map_err(|e| e.to_string())?;
    let middle = world.get::<Transform>(at).ok_or("no camera")?.translation;
    let Seen(view) = *world.resource::<Seen>();
    assert_eq!(view.center(), middle.truncate());
    // A window of 1280 by 720, at four screen pixels to one of art.
    assert_eq!(view.size(), Vec2::new(320.0, 180.0));
    Ok(())
}
