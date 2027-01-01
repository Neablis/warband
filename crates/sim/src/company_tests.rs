//! M6 part 1 contract tests: the shapes later parts compile against.
//! No behavior lives here yet; these pin defaults and the one data
//! ceiling the plan names (recovery capped at +5%).

use super::*;

#[test]
fn ablations_default_to_all_on() {
    let ablations = Ablations::default();
    assert!(ablations.adoption);
    assert!(ablations.policy);
    assert!(ablations.formation);
    assert!(ablations.aura);
}

#[test]
fn aura_channels_default_to_neutral_multipliers() {
    let channels = AuraChannels::default();
    assert_eq!(channels, AuraChannels::NEUTRAL);
    assert_eq!(channels.latency.to_bits(), 1.0f32.to_bits());
    assert_eq!(channels.correction.to_bits(), 1.0f32.to_bits());
    assert_eq!(channels.discipline.to_bits(), 1.0f32.to_bits());
    assert_eq!(channels.nerve.to_bits(), 1.0f32.to_bits());
    assert_eq!(channels.recovery.to_bits(), 1.0f32.to_bits());
}

#[test]
fn recovery_is_capped_at_the_data_ceiling_when_constructed() {
    // A recipe row asking for +50% recovery gets the +5% ceiling, and
    // the other channels pass through untouched.
    let channels = AuraChannels::new(0.5, 2.0, 1.5, 1.5, 1.5);
    assert_eq!(
        channels.recovery.to_bits(),
        AuraChannels::RECOVERY_CAP.to_bits()
    );
    assert_eq!(channels.recovery.to_bits(), 1.05f32.to_bits());
    assert_eq!(channels.latency.to_bits(), 0.5f32.to_bits());
    assert_eq!(channels.correction.to_bits(), 2.0f32.to_bits());
    assert_eq!(channels.nerve.to_bits(), 1.5f32.to_bits());
}

#[test]
fn recovery_under_the_ceiling_is_left_alone() {
    let channels = AuraChannels::new(1.0, 1.0, 1.0, 1.0, 1.03);
    assert_eq!(channels.recovery.to_bits(), 1.03f32.to_bits());
}

#[test]
fn capped_reapplies_the_ceiling_after_data_is_read() {
    // Serde reads fields directly, so a row read from tuning data is
    // capped by calling `capped`, not by the constructor.
    let read = AuraChannels {
        recovery: 2.0,
        ..AuraChannels::NEUTRAL
    };
    assert_eq!(read.capped().recovery.to_bits(), 1.05f32.to_bits());
}

#[test]
fn a_new_squad_holds_rank_under_the_default_policy() {
    let anchor = Anchor {
        pos: Vec2::new(3.0, 4.0),
        facing: Vec2::new(1.0, 0.0),
        width: 6.0,
        shape: Default::default(),
    };
    let squad = Squad::new(
        SquadId(2),
        Side::Blue,
        vec![FighterId(5), FighterId(6)],
        anchor,
    );
    assert_eq!(squad.id, SquadId(2));
    assert_eq!(squad.side, Side::Blue);
    assert_eq!(squad.members, vec![FighterId(5), FighterId(6)]);
    assert_eq!(squad.anchor, anchor);
    assert_eq!(squad.order, SquadOrder::HoldRank);
    assert_eq!(squad.target_policy, TargetPolicy::Nearest);
    assert_eq!(squad.issued_tick, 0);
    assert_eq!(squad.commitment_until, 0);
}

#[test]
fn anchor_width_and_count_decide_the_depth() {
    let anchor = |width| Anchor {
        pos: Vec2::ZERO,
        facing: Vec2::X,
        width,
        shape: Default::default(),
    };
    // Narrow drag, many troops: deep ranks behind the facing.
    assert_eq!(anchor(2.4).files(12), 3);
    assert_eq!(anchor(2.4).dressed_slots(12).len(), 12);
    assert!(
        anchor(2.4)
            .dressed_slot(11, 12)
            .distance(Vec2::new(-3.6, 1.2))
            < 1e-5
    );
    // Wide drag, same troops: one shallow rank abreast.
    assert_eq!(anchor(13.2).files(12), 12);
    assert!(
        anchor(13.2)
            .dressed_slots(12)
            .iter()
            .all(|slot| slot.x == 0.0)
    );
    // Fewer troops than the width holds: spread over the full width,
    // one rank, as a short line always dressed.
    assert_eq!(anchor(4.0).files(2), 2);
    assert_eq!(anchor(4.0).dressed_slot(0, 2), Vec2::new(0.0, -2.0));
    assert_eq!(anchor(4.0).dressed_slot(1, 2), Vec2::new(0.0, 2.0));
    // Nobody, and a widthless anchor: no slots, a single file.
    assert!(anchor(4.0).dressed_slots(0).is_empty());
    assert_eq!(anchor(0.0).files(3), 1);
    assert!(
        anchor(0.0)
            .dressed_slot(2, 3)
            .distance(Vec2::new(-2.4, 0.0))
            < 1e-5
    );
}

#[test]
fn an_empty_snapshot_is_empty() {
    let snapshot = CompanySnapshot::empty();
    assert!(snapshot.is_empty());
    assert!(snapshot.squads.is_empty());
    assert!(snapshot.adoptions.is_empty());
    assert!(snapshot.auras.is_empty());
    assert!(snapshot.affected.is_empty());
    assert_eq!(CompanySnapshot::default(), snapshot);
}

#[test]
fn an_unaided_field_is_neutral_with_no_sources() {
    let field = AuraField::unaided(FighterId(7));
    assert_eq!(field.fighter, FighterId(7));
    assert_eq!(field.channels, AuraChannels::NEUTRAL);
    assert!(field.sources.is_empty());
}

#[test]
fn a_drawn_line_turns_to_face_threat_but_hold_rank_anchors() {
    use crate::driver::Driver;
    use crate::scenario_file::ScenarioFile;
    use crate::tuning::Tuning;
    use crate::world::World;
    let scenario = ScenarioFile::from_ron(include_str!(
        "../../../content/scenarios/company-shield-archer.ron"
    ))
    .expect("scenario")
    .expand(7);
    let mut world = World::new(&scenario, Tuning::default(), 7);
    let mut driver = Driver::new(&world, 7);
    let shields = world.squads()[0].id;
    // Draw the line facing east; the flank comes from the north-east,
    // so autonomy should rotate the anchor north of east, in place.
    assert!(world.issue_squad_order(
        shields,
        SquadOrder::MoveTo(Anchor {
            pos: Vec2::new(-3.8, 0.0),
            facing: Vec2::X,
            width: 8.4,
            shape: Default::default(),
        })
    ));
    let mut events = Vec::new();
    for _ in 0..240 {
        driver.step(&mut world, crate::command::Command::default(), &mut events);
    }
    let anchor = world.squad(shields).expect("squad").anchor;
    assert!(
        anchor.facing.y > 0.2,
        "line did not turn to flank: {:?}",
        anchor.facing
    );
    assert!(
        anchor.pos.distance(Vec2::new(-3.8, 0.0)) < 0.01,
        "place moved"
    );
    // Hold rank anchors facing exactly (the ford).
    assert!(world.issue_squad_order(shields, SquadOrder::HoldRank));
    for _ in 0..120 {
        driver.step(&mut world, crate::command::Command::default(), &mut events);
    }
    let held = world.squad(shields).expect("squad").anchor.facing;
    for _ in 0..120 {
        driver.step(&mut world, crate::command::Command::default(), &mut events);
    }
    assert_eq!(world.squad(shields).expect("squad").anchor.facing, held);
}

#[test]
fn wedge_and_column_dress_differently_from_line() {
    let anchor = |shape| Anchor {
        pos: Vec2::ZERO,
        facing: Vec2::X,
        width: 6.0,
        shape,
    };
    let wedge = anchor(Formation::Wedge).dressed_slots(6);
    assert_eq!(wedge[0], Vec2::ZERO);
    assert!(wedge[1].x < 0.0 && wedge[2].x < 0.0);
    assert!(wedge[3].x < wedge[1].x);
    assert!(wedge[3].y < wedge[4].y && wedge[4].y < wedge[5].y);
    let column = anchor(Formation::Column).dressed_slots(6);
    assert!(column.iter().all(|slot| slot.y.abs() <= 3.0));
    assert!(column[5].x < column[1].x);
    assert_eq!(Formation::Line.next(), Formation::Wedge);
    assert_eq!(Formation::Column.next(), Formation::Line);
}

#[test]
fn dragging_wide_spreads_every_formation_to_fill_the_width() {
    // A wide drag is a spacing order, not just a line order: the
    // outermost troops land on the drag's ends whatever the shape,
    // so two columns fill the space between start and end point.
    for shape in [Formation::Line, Formation::Wedge, Formation::Column] {
        let wide = Anchor {
            pos: Vec2::ZERO,
            facing: Vec2::X,
            width: 12.0,
            shape,
        }
        .dressed_slots(6);
        let span = wide.iter().map(|slot| slot.y).fold(f32::MIN, f32::max)
            - wide.iter().map(|slot| slot.y).fold(f32::MAX, f32::min);
        assert!(
            (span - 12.0).abs() < 0.001,
            "{shape:?} span {span} does not fill the 12m drag"
        );
        // A narrow drag never squeezes troops closer than slot spacing.
        let narrow = Anchor {
            width: 0.5,
            ..wide_anchor(shape)
        }
        .dressed_slots(6);
        let span = narrow.iter().map(|slot| slot.y).fold(f32::MIN, f32::max)
            - narrow.iter().map(|slot| slot.y).fold(f32::MAX, f32::min);
        // Line dresses deep instead, one file wide; wedge and column
        // keep at least slot spacing between their files.
        if shape != Formation::Line {
            assert!(span >= Anchor::SLOT_SPACING, "{shape:?} squeezed to {span}");
        }
    }
}

fn wide_anchor(shape: Formation) -> Anchor {
    Anchor {
        pos: Vec2::ZERO,
        facing: Vec2::X,
        width: 12.0,
        shape,
    }
}
