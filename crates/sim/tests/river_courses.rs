//! River courses: a river need not run north to south. It can run
//! east to west, enter at the top and bend out the right side, run
//! from the top into a forest, or end in a lake — and the seed
//! picks among them when the spec does not pin one. Measured from
//! outside the generator: where the deep water touches the edges,
//! where the armies stand, and what the objective stands on.

use std::collections::VecDeque;

use sim::battlefield::{
    BattlefieldSpec, GeneratedBattlefield, HandMap, RiverCourse, RiverSpec, generate,
};
use sim::terrain::TerrainKind;
use sim::tuning::TerrainTuning;

const COURSES: [RiverCourse; 5] = [
    RiverCourse::NorthSouth,
    RiverCourse::EastWest,
    RiverCourse::Bend,
    RiverCourse::ToForest,
    RiverCourse::ToLake,
];

#[expect(clippy::expect_used, reason = "a test helper")]
fn field(seed: u64, river: RiverSpec, road: bool) -> GeneratedBattlefield {
    let spec = BattlefieldSpec {
        seed,
        river: Some(river),
        road,
        ..BattlefieldSpec::default()
    };
    generate(&spec, &TerrainTuning::default()).expect("river field generates")
}

fn pinned(course: RiverCourse) -> RiverSpec {
    RiverSpec {
        course,
        ..RiverSpec::default()
    }
}

/// Which field edges hold deep water: north, east, south, west.
fn deep_edges(field: &GeneratedBattlefield) -> [bool; 4] {
    let (width, height) = field.terrain.dims();
    let deep = |x: usize, y: usize| field.terrain.at_tile(x, y) == Some(TerrainKind::Deep);
    [
        (0..width).any(|x| deep(x, height - 1)),
        (0..height).any(|y| deep(width - 1, y)),
        (0..width).any(|x| deep(x, 0)),
        (0..height).any(|y| deep(0, y)),
    ]
}

/// Connected components of one kind, as tile lists.
fn components(field: &GeneratedBattlefield, kind: TerrainKind) -> Vec<Vec<(usize, usize)>> {
    let (width, height) = field.terrain.dims();
    let mut seen = vec![false; width * height];
    let mut out = Vec::new();
    for y in 0..height {
        for x in 0..width {
            if seen[y * width + x] || field.terrain.at_tile(x, y) != Some(kind) {
                continue;
            }
            let mut component = Vec::new();
            let mut queue = VecDeque::from([(x, y)]);
            seen[y * width + x] = true;
            while let Some((cx, cy)) = queue.pop_front() {
                component.push((cx, cy));
                for (nx, ny) in [
                    (cx.wrapping_sub(1), cy),
                    (cx + 1, cy),
                    (cx, cy.wrapping_sub(1)),
                    (cx, cy + 1),
                ] {
                    if nx < width
                        && ny < height
                        && !seen[ny * width + nx]
                        && field.terrain.at_tile(nx, ny) == Some(kind)
                    {
                        seen[ny * width + nx] = true;
                        queue.push_back((nx, ny));
                    }
                }
            }
            out.push(component);
        }
    }
    out
}

fn objective_kind(field: &GeneratedBattlefield) -> Option<TerrainKind> {
    let (x, y) = field.terrain.tile_at(field.objective)?;
    field.terrain.at_tile(x, y)
}

#[test]
fn each_pinned_course_runs_where_it_says() {
    // North, east, south, west edges holding deep water.
    let want: [(RiverCourse, [bool; 4]); 5] = [
        (RiverCourse::NorthSouth, [true, false, true, false]),
        (RiverCourse::EastWest, [false, true, false, true]),
        // In at the top, bend, out the right side.
        (RiverCourse::Bend, [true, true, false, false]),
        // In at the top, ends in the forest: no other edge.
        (RiverCourse::ToForest, [true, false, false, false]),
        // In from the west, ends in the lake: no other edge.
        (RiverCourse::ToLake, [false, false, false, true]),
    ];
    for (course, edges) in want {
        for seed in [1u64, 7, 42, 1234] {
            let field = field(
                seed,
                RiverSpec {
                    bridges: 1,
                    ..pinned(course)
                },
                false,
            );
            assert_eq!(field.river_course, Some(course), "{course:?} seed {seed}");
            assert_eq!(
                deep_edges(&field),
                edges,
                "{course:?} seed {seed} deep-water edges"
            );
            assert_eq!(
                objective_kind(&field),
                Some(TerrainKind::Bridge),
                "{course:?} seed {seed} objective stands on the bridge"
            );
            assert_eq!(
                components(&field, TerrainKind::Bridge).len(),
                1,
                "{course:?} seed {seed} one pinned bridge"
            );
        }
    }
}

#[test]
fn deployments_stand_on_opposite_sides_of_the_course() {
    for seed in [3u64, 19, 88] {
        let ns = field(seed, pinned(RiverCourse::NorthSouth), false);
        assert!(
            ns.deploy_a.center.x < 0.0 && ns.deploy_b.center.x > 0.0,
            "NS west/east"
        );

        let ew = field(seed, pinned(RiverCourse::EastWest), false);
        assert!(
            ew.deploy_a.center.y < 0.0 && ew.deploy_b.center.y > 0.0,
            "EW south/north"
        );

        // The bend divides the north-east corner from the rest.
        let bend = field(seed, pinned(RiverCourse::Bend), false);
        assert!(
            bend.deploy_a.center.x < 0.0 && bend.deploy_a.center.y < 0.0,
            "bend A south-west: {:?}",
            bend.deploy_a.center
        );
        assert!(
            bend.deploy_b.center.x > 0.0 && bend.deploy_b.center.y > 0.0,
            "bend B north-east: {:?}",
            bend.deploy_b.center
        );

        let forest = field(seed, pinned(RiverCourse::ToForest), false);
        assert!(
            forest.deploy_a.center.x < 0.0 && forest.deploy_b.center.x > 0.0,
            "to-forest west/east"
        );

        let lake = field(seed, pinned(RiverCourse::ToLake), false);
        assert!(
            lake.deploy_a.center.y < 0.0 && lake.deploy_b.center.y > 0.0,
            "to-lake south/north"
        );
    }
}

#[test]
fn terminal_courses_paint_their_grove_and_lake() {
    for seed in [5u64, 23] {
        let forest = field(seed, pinned(RiverCourse::ToForest), false);
        let (width, height) = forest.terrain.dims();
        let grove = (0..height / 2)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .filter(|&(x, y)| forest.terrain.at_tile(x, y) == Some(TerrainKind::Forest))
            .count();
        assert!(
            grove > 20,
            "seed {seed}: terminal grove holds {grove} forest tiles"
        );

        let lake = field(seed, pinned(RiverCourse::ToLake), false);
        let (width, height) = lake.terrain.dims();
        let water = (0..height)
            .flat_map(|y| (width * 2 / 3..width).map(move |x| (x, y)))
            .filter(|&(x, y)| lake.terrain.at_tile(x, y) == Some(TerrainKind::Deep))
            .count();
        assert!(
            water > 12,
            "seed {seed}: terminal lake holds {water} deep tiles east"
        );
    }
}

#[test]
fn bridge_counts_pin_and_the_ford_stands_clear_on_every_course() {
    for course in COURSES {
        for bridges in [2u8, 3] {
            let field = field(
                11,
                RiverSpec {
                    bridges,
                    ..pinned(course)
                },
                false,
            );
            assert_eq!(
                components(&field, TerrainKind::Bridge).len(),
                bridges as usize,
                "{course:?} {bridges} pinned bridges"
            );
        }
        // Bridge and ford together: separate crossings, not one wide one.
        let both = field(
            17,
            RiverSpec {
                bridge: true,
                ford: true,
                bridges: 1,
                ..pinned(course)
            },
            false,
        );
        let centroid = |tiles: &[(usize, usize)]| {
            let n = tiles.len() as f32;
            (
                tiles.iter().map(|t| t.0 as f32).sum::<f32>() / n,
                tiles.iter().map(|t| t.1 as f32).sum::<f32>() / n,
            )
        };
        let bridge = centroid(&components(&both, TerrainKind::Bridge)[0]);
        let fords = components(&both, TerrainKind::Shallow);
        assert!(!fords.is_empty(), "{course:?} ford painted");
        let ford = centroid(fords.iter().max_by_key(|c| c.len()).expect("ford"));
        let (dx, dy) = (bridge.0 - ford.0, bridge.1 - ford.1);
        let apart = (dx * dx + dy * dy).sqrt();
        assert!(
            apart > 4.0,
            "{course:?} ford {apart:.1} tiles from the bridge"
        );
    }
}

#[test]
fn a_ford_only_river_puts_the_objective_on_the_ford() {
    for course in COURSES {
        let field = field(
            29,
            RiverSpec {
                bridge: false,
                ford: true,
                ..pinned(course)
            },
            false,
        );
        assert_eq!(
            objective_kind(&field),
            Some(TerrainKind::Shallow),
            "{course:?}"
        );
        assert!(
            components(&field, TerrainKind::Bridge).is_empty(),
            "{course:?}"
        );
    }
}

#[test]
fn the_seed_picks_every_course_with_north_south_common() {
    let mut counts = [0usize; 5];
    for i in 0..200u64 {
        let field = field(i * 7919 + 1, RiverSpec::default(), false);
        let course = field.river_course.expect("a river resolves its course");
        assert_ne!(course, RiverCourse::Seed, "resolved course is concrete");
        counts[COURSES.iter().position(|c| *c == course).expect("known")] += 1;
    }
    assert!(counts[0] >= 50, "north-south common: {counts:?}");
    assert!(
        counts.iter().all(|count| *count >= 12),
        "every course in the sample: {counts:?}"
    );
    assert!(
        counts[0] > counts[1..].iter().max().copied().unwrap_or(0),
        "north-south the most common: {counts:?}"
    );
}

#[test]
fn no_river_and_hand_maps_resolve_no_course() {
    let rows = TerrainTuning::default();
    let plain = generate(&BattlefieldSpec::default(), &rows).expect("plain field");
    assert_eq!(plain.river_course, None);

    let hand = BattlefieldSpec {
        hand: Some(HandMap {
            rows: vec!["............".to_owned(); 12],
        }),
        ..BattlefieldSpec::default()
    };
    let field = generate(&hand, &rows).expect("hand field");
    assert_eq!(field.river_course, None);
}

#[test]
fn seed_course_is_the_default_and_stays_out_of_the_file() {
    assert_eq!(RiverSpec::default().course, RiverCourse::Seed);
    let text = ron::to_string(&RiverSpec::default()).expect("serializes");
    assert!(!text.contains("course"), "seed course not written: {text}");
    let back: RiverSpec = ron::from_str("(bridge: true)").expect("old file parses");
    assert_eq!(back.course, RiverCourse::Seed);
    let pinned_text = ron::to_string(&pinned(RiverCourse::Bend)).expect("serializes");
    assert!(
        pinned_text.contains("Bend"),
        "pinned course written: {pinned_text}"
    );
    let back: RiverSpec = ron::from_str(&pinned_text).expect("parses");
    assert_eq!(back.course, RiverCourse::Bend);
}

#[test]
fn the_road_joins_deployments_objective_and_edges_on_every_course() {
    for course in COURSES {
        for seed in [2u64, 31, 97] {
            let field = field(seed, pinned(course), true);
            let (width, height) = field.terrain.dims();
            let on_road = |x: usize, y: usize| {
                matches!(
                    field.terrain.at_tile(x, y),
                    Some(TerrainKind::Road | TerrainKind::Bridge)
                )
            };
            let start = field
                .terrain
                .tile_at(field.objective)
                .expect("objective tile");
            let mut seen = vec![false; width * height];
            let mut queue = VecDeque::from([start]);
            seen[start.1 * width + start.0] = true;
            while let Some((x, y)) = queue.pop_front() {
                for (nx, ny) in [
                    (x.wrapping_sub(1), y),
                    (x + 1, y),
                    (x, y.wrapping_sub(1)),
                    (x, y + 1),
                ] {
                    if nx < width && ny < height && !seen[ny * width + nx] && on_road(nx, ny) {
                        seen[ny * width + nx] = true;
                        queue.push_back((nx, ny));
                    }
                }
            }
            let edges = [
                (0..width).any(|x| seen[(height - 1) * width + x]),
                (0..height).any(|y| seen[y * width + width - 1]),
                (0..width).any(|x| seen[x]),
                (0..height).any(|y| seen[y * width]),
            ];
            assert!(
                edges.iter().filter(|edge| **edge).count() >= 2,
                "{course:?} seed {seed}: road reaches edges {edges:?}"
            );
            for zone in [field.deploy_a, field.deploy_b] {
                let (x, y) = field.terrain.tile_at(zone.center).expect("deploy tile");
                assert!(
                    seen[y * width + x],
                    "{course:?} seed {seed}: deployment on the road network"
                );
            }
        }
    }
}

/// Reachable, unsealed, legal ground — judged from outside, over
/// combinations with the features that used to seal fields.
#[test]
fn every_course_stays_valid_beside_mountain_town_and_walls() {
    let rows = TerrainTuning::default();
    for course in COURSES {
        for seed in 0..40u64 {
            let spec = BattlefieldSpec {
                seed: seed * 104729 + 3,
                river: Some(RiverSpec {
                    bridge: true,
                    ford: true,
                    ..pinned(course)
                }),
                mountain: if seed % 2 == 0 { 0.8 } else { 0.0 },
                town: if seed % 3 == 0 { 0.6 } else { 0.0 },
                walls: seed % 4 == 0,
                forest_density: 0.2,
                road: true,
                ..BattlefieldSpec::default()
            };
            let field = generate(&spec, &rows)
                .unwrap_or_else(|why| panic!("{course:?} seed {seed}: {why}"));
            assert_eq!(field.river_course, Some(course));
            let (width, height) = field.terrain.dims();
            let passable = |x: usize, y: usize| field.terrain.passable_tile(x, y, &rows);
            let start = field
                .terrain
                .tile_at(field.deploy_a.center)
                .expect("deploy a");
            let mut seen = vec![false; width * height];
            let mut queue = VecDeque::from([start]);
            seen[start.1 * width + start.0] = true;
            while let Some((x, y)) = queue.pop_front() {
                for (nx, ny) in [
                    (x.wrapping_sub(1), y),
                    (x + 1, y),
                    (x, y.wrapping_sub(1)),
                    (x, y + 1),
                ] {
                    if nx < width && ny < height && !seen[ny * width + nx] && passable(nx, ny) {
                        seen[ny * width + nx] = true;
                        queue.push_back((nx, ny));
                    }
                }
            }
            let covers = |pos: glam::Vec2| {
                field
                    .terrain
                    .tile_at(pos)
                    .is_some_and(|(x, y)| seen[y * width + x])
            };
            assert!(
                covers(field.deploy_b.center),
                "{course:?} seed {seed}: B reachable"
            );
            assert!(
                covers(field.objective),
                "{course:?} seed {seed}: objective reachable"
            );
            let sealed =
                (0..height).any(|y| (0..width).any(|x| passable(x, y) && !seen[y * width + x]));
            assert!(!sealed, "{course:?} seed {seed}: no sealed pocket");
        }
    }
}

#[test]
fn the_same_seed_and_course_give_the_same_field() {
    for course in COURSES {
        let a = field(123, pinned(course), true);
        let b = field(123, pinned(course), true);
        assert_eq!(a.terrain.tiles(), b.terrain.tiles(), "{course:?}");
        assert_eq!(a.river_course, b.river_course);
        assert_eq!(a.deploy_a, b.deploy_a);
        assert_eq!(a.objective, b.objective);
    }
}
