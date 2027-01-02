//! The shield wall and the spear: what a locked wall stops, and the
//! matchups it must not break.

use glam::Vec2;
use sim::command::Command;
use sim::company::{SquadOrder, Verb};
use sim::driver::Driver;
use sim::fighter::{AttackKind, FighterId, Side, Stance};
use sim::scenario::{Scenario, Spawn};
use sim::scenario_file::ScenarioFile;
use sim::soldier::Identity;
use sim::troops::{Order, TroopKind};
use sim::tuning::Tuning;
use sim::world::World;

/// A rock ridge across the middle of a 40 by 24 m field, with one
/// pass through it `tiles` tiles (2 m each) wide.
fn pass(tiles: usize) -> String {
    // Odd or even as the pass is, so that the pass is in the middle.
    let (wide, high) = (20usize, 12 + tiles % 2);
    let first = (high - tiles) / 2;
    let rows: Vec<String> = (0..high)
        .map(|y| {
            let row: String = (0..wide)
                .map(|x| {
                    let ridge = (9..11).contains(&x);
                    if ridge && !(first..first + tiles).contains(&y) {
                        '^'
                    } else {
                        '.'
                    }
                })
                .collect();
            format!("\"{row}\"")
        })
        .collect();
    format!(
        "battlefield: Some((hand: Some((rows: [{}])))),",
        rows.join(", ")
    )
}

/// The shipped numbers, or for a measuring run with some changed:
/// `TUNE="orders.shield_wall_guard_share=0.4,classes.shield.quick_health=12"`.
#[expect(clippy::expect_used, reason = "a test helper")]
fn tuning() -> Tuning {
    let mut tuning = Tuning::default();
    for change in std::env::var("TUNE").iter().flat_map(|t| t.split(',')) {
        let (name, value) = change.split_once('=').expect("name=value");
        let field = Tuning::fields().iter().find(|f| f.name == name);
        (field.expect("a tuning field").set)(&mut tuning, value.parse().expect("a number"));
    }
    tuning
}

struct Setup {
    shields: usize,
    others: usize,
    other: &'static str,
    /// `Hold` or `Advance` for the shields.
    order: &'static str,
    /// Whether the shield wall is switched on as well.
    wall: bool,
    /// Width of the pass in tiles; `None` is open, flat ground.
    pass: Option<usize>,
    /// Ranks both sides stand in: few enough files to fit the pass.
    ranks: usize,
}

impl Setup {
    #[expect(clippy::expect_used, reason = "a test helper")]
    fn world(&self, seed: u64) -> World {
        let ranks = self.ranks;
        let terrain = self.pass.map(pass).unwrap_or_default();
        let text = format!(
            "(version: 1, {terrain} groups: [\
             (id: \"s\", side: Blue, count: {}, class: Shield, order: Some({}), at: (0.0, 0.0), shape: Line(ranks: {ranks}, spacing: 1.2)), \
             (id: \"o\", side: Red, count: {}, class: {}, order: Some(Advance), at: (15.0, 0.0), shape: Line(ranks: {ranks}, spacing: 1.2))])",
            self.shields, self.order, self.others, self.other
        );
        let file = ScenarioFile::from_ron(&text).expect("the scenario loads");
        let mut world = World::new(&file.expand(seed), tuning(), seed);
        if self.wall {
            let shields = world
                .squads()
                .iter()
                .find(|s| s.side == Side::Blue)
                .map(|s| s.id)
                .expect("a shield squad");
            assert!(world.issue_squad_order(shields, SquadOrder::ShieldWall(true)));
        }
        world
    }

    /// The winner of one fight; `None` after two minutes undecided.
    fn winner(&self, seed: u64) -> Option<Side> {
        let mut world = self.world(seed);
        let mut driver = Driver::new(&world, seed);
        let mut events = Vec::new();
        while !world.is_over() && world.tick < 7200 {
            events.clear();
            driver.step(&mut world, Command::default(), &mut events);
        }
        world.winner()
    }

    /// Fights won by the shields, won by the others, and undecided.
    #[expect(clippy::expect_used, reason = "a test helper")]
    fn fight(&self, seeds: u64) -> [u32; 3] {
        // Each fight is its own world, so the count is the same on any
        // number of threads.
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get() as u64);
        std::thread::scope(|scope| {
            let hands: Vec<_> = (0..threads)
                .map(|hand| {
                    scope.spawn(move || {
                        let mut won = [0; 3];
                        for seed in (1..=seeds).filter(|s| s % threads == hand) {
                            won[match self.winner(seed) {
                                Some(Side::Blue) => 0,
                                Some(Side::Red) => 1,
                                None => 2,
                            }] += 1;
                        }
                        won
                    })
                })
                .collect();
            hands.into_iter().fold([0; 3], |sum, hand| {
                let won = hand.join().expect("a fight panicked");
                [sum[0] + won[0], sum[1] + won[1], sum[2] + won[2]]
            })
        })
    }
}

/// Run: cargo test --profile sim-test -p sim --test shield_wall measure -- --ignored --nocapture
#[test]
#[ignore = "a measuring run, not a gate"]
fn measure_the_wall() {
    let seeds = std::env::var("SEEDS").map_or(200, |s| s.parse().expect("a number"));
    let only = std::env::var("ONLY").unwrap_or_default();
    for (count, ranks, tiles) in [(10, 2, 3), (20, 4, 3), (40, 4, 6)] {
        for (order, wall) in [
            ("Advance", false),
            ("Advance", true),
            ("Hold", false),
            ("Hold", true),
        ] {
            for other in ["Warrior", "Archer"] {
                if !other.contains(&only) {
                    continue;
                }
                for pass in [None, Some(tiles)] {
                    let won = Setup {
                        shields: count,
                        others: count,
                        other,
                        order,
                        wall,
                        pass,
                        ranks,
                    }
                    .fight(seeds);
                    println!(
                        "{count} shields ({order}, wall {wall}) v {count} {other}, {}: shields {} {other} {} undecided {}",
                        pass.map_or("open".into(), |t| format!("{} m pass", t * 2)),
                        won[0],
                        won[1],
                        won[2]
                    );
                }
            }
        }
    }
}

/// Run with `measure`: a mixed twelve against twelve shields, both advancing.
#[test]
#[ignore = "a measuring run, not a gate"]
fn measure_a_mixed_band_against_shields() {
    use sim::fight::{self, Control};
    let text = "(version: 1, groups: [\
         (id: \"bs\", side: Blue, count: 4, class: Shield, order: Some(Advance), at: (-12.5, 0.0)), \
         (id: \"bw\", side: Blue, count: 3, class: Warrior, order: Some(Advance), at: (-14.0, 0.0)), \
         (id: \"ba\", side: Blue, count: 5, class: Archer, order: Some(Advance), at: (-16.0, 0.0)), \
         (id: \"red\", side: Red, count: 12, class: Shield, order: Some(Advance), at: (12.5, 0.0), shape: Line(ranks: 2, spacing: 1.2))])";
    let file = ScenarioFile::from_ron(text).expect("the scenario loads");
    let control = Control {
        jobs: 4,
        ..Control::default()
    };
    let s = fight::run_many(&file, &tuning(), 1, 100, &control);
    println!(
        "mixed {} shields {} undecided {}",
        s.wins[0], s.wins[1], s.draws
    );
}

fn spawn(side: Side, troop: TroopKind, x: f32, y: f32) -> Spawn {
    Spawn {
        side,
        level: 1,
        ai_skill: 0.2,
        pos: Vec2::new(x, y),
        stands: false,
        troop,
        order: Some(Order::Hold),
        fire_anyway: false,
        arrows: None,
        skills: Vec::new(),
        abilities: None,
        modifiers: Vec::new(),
        identity: Identity::default(),
    }
}

fn staged(spawns: Vec<Spawn>) -> World {
    let scenario = Scenario {
        name: "test".into(),
        spawns,
        player: None,
        stalemate_draw: false,
        line_fight: false,
        objective: Default::default(),
        battlefield: None,
    };
    World::new(&scenario, Tuning::default(), 7)
}

/// Four shields across x = 0 and facing right, and one warrior out in front
/// of the gap between the middle two. They are still closing up: the gaps
/// are wide enough for a man, so bodies alone would not stop him.
fn a_wall_and_a_warrior() -> World {
    let mut spawns: Vec<Spawn> = (0..4)
        .map(|i| {
            spawn(
                Side::Blue,
                TroopKind::Shield,
                0.0,
                f32::from(i as u8) * 1.5 - 2.25,
            )
        })
        .collect();
    spawns.push(spawn(Side::Red, TroopKind::Warrior, 2.0, 0.0));
    staged(spawns)
}

const WARRIOR: usize = 4;

/// Steps with the shields standing guard and the warrior doing as `does` says.
fn with_the_warrior(world: &mut World, steps: u32, does: impl Fn(u32, &World) -> Command) {
    for step in 0..steps {
        let mut commands = vec![
            Command {
                face: Vec2::X,
                guard: true,
                ..Command::default()
            };
            WARRIOR
        ];
        commands.push(does(step, world));
        world.step(&commands, &mut Vec::new());
    }
}

fn walk(to: Vec2) -> impl Fn(u32, &World) -> Command {
    move |_, world| {
        let way = (to - world.fighters[WARRIOR].pos).clamp_length_max(1.0);
        Command {
            mv: way,
            face: way,
            ..Command::default()
        }
    }
}

#[test]
fn nobody_walks_or_dashes_through_a_wall_from_the_front() {
    for dashes in [false, true] {
        let mut world = a_wall_and_a_warrior();
        let on = walk(Vec2::new(-4.0, 0.0));
        with_the_warrior(&mut world, 240, |step, world| Command {
            verb: (dashes && step == 20).then_some(Verb::DashStrike { dir: Vec2::NEG_X }),
            ..on(step, world)
        });
        let x = world.fighters[WARRIOR].pos.x;
        assert!(
            x > 0.0,
            "dashing {dashes}: he stands at {x}, behind the wall"
        );
    }
}

#[test]
fn a_wall_can_be_walked_round() {
    let mut world = a_wall_and_a_warrior();
    with_the_warrior(&mut world, 120, walk(Vec2::new(1.0, 4.5)));
    with_the_warrior(&mut world, 240, walk(Vec2::new(-3.0, 4.5)));
    with_the_warrior(&mut world, 240, walk(Vec2::new(-1.5, 0.0)));
    let at = world.fighters[WARRIOR].pos;
    assert!(at.x < -1.2 && at.y.abs() < 0.5, "he only got to {at}");
}

#[test]
fn a_broken_guard_opens_the_wall() {
    let mut world = a_wall_and_a_warrior();
    let on = walk(Vec2::new(-4.0, 0.0));
    with_the_warrior(&mut world, 240, |step, world| on(step, world));
    for i in [1, 2] {
        world.fighters[i].stance = Stance::Broken { left: 240 };
    }
    with_the_warrior(&mut world, 200, |step, world| on(step, world));
    let x = world.fighters[WARRIOR].pos.x;
    assert!(x < -0.7, "two broken guards still hold him at {x}");
}

/// Ordered to advance with the wall up, shields spawned wide apart close to
/// arm's length and keep it on the move; without it they do not.
#[test]
fn a_wall_on_the_move_stands_side_by_side() {
    let widest = |wall: bool| {
        let mut spawns: Vec<Spawn> = (0..6)
            .map(|i| Spawn {
                order: Some(Order::Advance),
                ..spawn(
                    Side::Blue,
                    TroopKind::Shield,
                    0.0,
                    f32::from(i as u8) * 2.0 - 5.0,
                )
            })
            .collect();
        spawns.push(spawn(Side::Red, TroopKind::Warrior, 40.0, 0.0));
        let mut world = staged(spawns);
        if wall {
            let squad = world.squads()[0].id;
            assert!(world.issue_squad_order(squad, SquadOrder::ShieldWall(true)));
        }
        let mut driver = Driver::new(&world, 1);
        for _ in 0..480 {
            driver.step(&mut world, Command::default(), &mut Vec::new());
        }
        let mut shields: Vec<Vec2> = world.fighters[..6].iter().map(|f| f.pos).collect();
        assert!(
            shields.iter().all(|at| at.x > 3.0),
            "they did not advance: {shields:?}"
        );
        shields.sort_by(|a, b| a.y.total_cmp(&b.y));
        shields
            .windows(2)
            .map(|pair| pair[0].distance(pair[1]))
            .fold(0.0, f32::max)
    };
    let (locked, loose) = (widest(true), widest(false));
    assert!(locked < 1.1, "a gap of {locked} m in the wall");
    assert!(loose > 1.5, "a loose line stands as close, at {loose} m");
}

/// One blow at a standing warrior, `at` metres off and aimed along x:
/// the health it took, and how far he was driven.
fn struck(by: TroopKind, kind: AttackKind, at: Vec2) -> (f32, f32) {
    let mut world = staged(vec![
        spawn(Side::Blue, by, 0.0, 0.0),
        spawn(Side::Red, TroopKind::Warrior, at.x, at.y),
    ]);
    for step in 0..90 {
        let blow = Command {
            face: Vec2::X,
            attack_pressed: step == 0,
            attack_held: kind == AttackKind::Heavy,
            ..Command::default()
        };
        let still = Command::default();
        world.step(&[blow, still], &mut Vec::new());
    }
    let hit = &world.fighters[1];
    (hit.stats.max_health - hit.health, hit.pos.distance(at))
}

#[test]
fn a_spear_reaches_past_a_sword_but_only_straight_ahead() {
    let quick = AttackKind::Quick;
    let far = Vec2::new(2.5, 0.0);
    let aside = Vec2::from_angle(30f32.to_radians()) * 1.5;
    assert!(
        struck(TroopKind::Shield, quick, far).0 > 0.0,
        "the spear falls short"
    );
    assert_eq!(
        struck(TroopKind::Warrior, quick, far).0,
        0.0,
        "the sword reaches as far"
    );
    assert_eq!(
        struck(TroopKind::Shield, quick, aside).0,
        0.0,
        "the spear sweeps"
    );
    assert!(
        struck(TroopKind::Warrior, quick, aside).0 > 0.0,
        "the sword does not sweep"
    );
}

#[test]
fn a_heavy_thrust_drives_him_back_and_a_heavy_swing_does_not() {
    let near = Vec2::new(1.5, 0.0);
    let (_, thrust) = struck(TroopKind::Shield, AttackKind::Heavy, near);
    let (_, swing) = struck(TroopKind::Warrior, AttackKind::Heavy, near);
    let (_, poke) = struck(TroopKind::Shield, AttackKind::Quick, near);
    let tuning = Tuning::default();
    let push = tuning.classes.shield.weapon.heavy_push;
    assert!(
        (thrust - push).abs() < 0.1,
        "driven {thrust} m, and not {push}"
    );
    assert!(swing < 0.1 && poke < 0.1, "swing {swing} m, poke {poke} m");
    let gap = near.x + thrust - tuning.body_radius;
    assert!(gap > tuning.quick.reach, "a sword still reaches him");
}

#[test]
fn a_poke_does_not_knock_an_equal_out_of_step_and_a_sword_does() {
    let rocked = |by| {
        let mut world = staged(vec![
            spawn(Side::Blue, by, 0.0, 0.0),
            spawn(Side::Red, TroopKind::Warrior, 1.5, 0.0),
        ]);
        (0..60).any(|step| {
            let blow = Command {
                face: Vec2::X,
                attack_pressed: step == 0,
                ..Command::default()
            };
            world.step(&[blow, Command::default()], &mut Vec::new());
            matches!(world.fighters[1].stance, Stance::Staggered { .. })
        })
    };
    assert!(rocked(TroopKind::Warrior), "the sword did not rock him");
    assert!(!rocked(TroopKind::Shield), "the poke rocked him");
}

/// The middle one of `shields` pokes a warrior who stands still: what it
/// took from him, and whether it knocked him out of step.
fn poked_by(shields: u8) -> (f32, bool) {
    let mut spawns: Vec<Spawn> = (0..shields)
        .map(|i| {
            let y = (f32::from(i) - f32::from(shields / 2)) * 0.9;
            spawn(Side::Blue, TroopKind::Shield, 0.0, y)
        })
        .collect();
    spawns.push(spawn(Side::Red, TroopKind::Warrior, 1.5, 0.0));
    let (poker, warrior) = (usize::from(shields / 2), usize::from(shields));
    let mut world = staged(spawns);
    let mut rocked = false;
    for step in 0..60 {
        let mut commands = vec![Command::default(); warrior + 1];
        commands[poker].face = Vec2::X;
        commands[poker].attack_pressed = step == 0;
        world.step(&commands, &mut Vec::new());
        rocked |= matches!(world.fighters[warrior].stance, Stance::Staggered { .. });
    }
    let hit = &world.fighters[warrior];
    (hit.stats.max_health - hit.health, rocked)
}

#[test]
fn a_planted_wall_thrusts_harder_but_never_knocks_an_equal_out_of_step() {
    let ((alone, _), (braced, rocked)) = (poked_by(1), poked_by(3));
    let mult = Tuning::default().orders.shield_wall_thrust_mult;
    assert!(alone > 0.0, "the poke missed");
    assert!(
        (braced - alone * mult).abs() < 0.1,
        "{braced} from a wall and {alone} alone"
    );
    assert!(!rocked, "a poke from the wall rocked him");
}

/// A shield in a wall thrusts over his shield and is still behind it: the
/// same blow into the same thrust hurts one who stands alone.
#[test]
fn a_thrust_from_the_wall_does_not_lower_the_shield() {
    let hurt = |shields: u8| {
        let mut spawns: Vec<Spawn> = (0..shields)
            .map(|i| spawn(Side::Blue, TroopKind::Shield, 0.0, f32::from(i) * 0.9))
            .collect();
        spawns.push(spawn(Side::Red, TroopKind::Warrior, 1.4, 0.0));
        let last = spawns.len() - 1;
        let mut world = staged(spawns);
        for step in 0..30 {
            let commands: Vec<Command> = (0..=last)
                .map(|i| Command {
                    face: if i == last { Vec2::NEG_X } else { Vec2::X },
                    // The warrior first, so that his blow meets the thrust.
                    attack_pressed: (i == last && step == 0) || (i == 0 && step == 6),
                    ..Command::default()
                })
                .collect();
            world.step(&commands, &mut Vec::new());
        }
        let first = &world.fighters[0];
        assert_eq!(first.id, FighterId(0));
        first.stats.max_health - first.health
    };
    assert!(hurt(1) > 0.0, "one alone is covered as he thrusts");
    assert_eq!(hurt(3), 0.0, "one in the wall is not covered as he thrusts");
}

/// The rule the whole feature answers to: ground decides it. The bounds are
/// far from the measured shares (see `measure_the_wall`), for these seeds.
#[test]
fn warriors_beat_a_wall_in_the_open_and_lose_to_it_in_a_pass() {
    for (count, ranks) in [(10, 2), (20, 4)] {
        let fight = |pass| {
            Setup {
                shields: count,
                others: count,
                other: "Warrior",
                order: "Hold",
                wall: true,
                pass,
                ranks,
            }
            .fight(40)
        };
        let (open, narrow) = (fight(None), fight(Some(3)));
        assert!(open[1] >= 28, "{count} a side in the open: {open:?}");
        assert!(narrow[0] >= 24, "{count} a side in the pass: {narrow:?}");
    }
}
