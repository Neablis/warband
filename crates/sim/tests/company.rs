//! M6 part 1: the company contracts as other crates and scenario data
//! see them. Serde round-trips pin the data shapes; no rule is tested
//! here because part 1 lands no behavior.

use glam::Vec2;
use sim::company::{
    Ablations, AdoptionEvent, AdoptionKind, Anchor, AuraChannels, AuraSourceKind, CompanySnapshot,
    Squad, SquadId, SquadOrder, TargetPolicy, Verb,
};
use sim::fighter::{FighterId, Side};
use sim::library::Library;

#[test]
fn a_move_to_order_round_trips_through_serde_with_its_anchor_intact() {
    let order = SquadOrder::MoveTo(Anchor {
        pos: Vec2::new(-4.5, 12.25),
        facing: Vec2::new(0.0, -1.0),
        width: 9.5,
        shape: Default::default(),
    });
    let text = ron::to_string(&order).unwrap();
    let read: SquadOrder = ron::from_str(&text).unwrap();
    assert_eq!(read, order);
    let SquadOrder::MoveTo(anchor) = read else {
        panic!("read back {read:?}, not a move-to");
    };
    assert_eq!(anchor.pos, Vec2::new(-4.5, 12.25));
    assert_eq!(anchor.facing, Vec2::new(0.0, -1.0));
    assert_eq!(anchor.width.to_bits(), 9.5f32.to_bits());
}

#[test]
fn every_order_round_trips_through_serde() {
    let orders = [
        SquadOrder::HoldRank,
        SquadOrder::Advance,
        SquadOrder::FallBack,
        SquadOrder::Charge,
        SquadOrder::FireAtWill,
        SquadOrder::HoldFire,
        SquadOrder::ShieldWall(true),
        SquadOrder::ShieldWall(false),
    ];
    for order in orders {
        let text = ron::to_string(&order).unwrap();
        let read: SquadOrder = ron::from_str(&text).unwrap();
        assert_eq!(read, order);
    }
}

#[test]
fn target_policies_round_trip_through_serde() {
    let policies = [
        TargetPolicy::Nearest,
        TargetPolicy::Focus(FighterId(11)),
        TargetPolicy::Weakest,
        TargetPolicy::RangedFirst,
    ];
    for policy in policies {
        let text = ron::to_string(&policy).unwrap();
        let read: TargetPolicy = ron::from_str(&text).unwrap();
        assert_eq!(read, policy);
    }
    assert_eq!(TargetPolicy::default(), TargetPolicy::Nearest);
}

#[test]
fn verbs_round_trip_through_serde() {
    let verbs = [
        Verb::DashStrike {
            dir: Vec2::new(1.0, 0.5),
        },
        Verb::BracePulse,
        Verb::LaneShove {
            dir: Vec2::new(-1.0, 0.0),
        },
        Verb::PersonalShot {
            target: Some(FighterId(3)),
            arcing: true,
        },
        Verb::PersonalShot {
            target: None,
            arcing: false,
        },
    ];
    for verb in verbs {
        let text = ron::to_string(&verb).unwrap();
        let read: Verb = ron::from_str(&text).unwrap();
        assert_eq!(read, verb);
    }
}

#[test]
fn adoption_events_round_trip_through_serde() {
    let events = [
        AdoptionEvent {
            tick: 120,
            squad: SquadId(1),
            kind: AdoptionKind::OrderAdopted,
        },
        AdoptionEvent {
            tick: 121,
            squad: SquadId(1),
            kind: AdoptionKind::FactAdopted {
                who: FighterId(10),
                target: FighterId(42),
            },
        },
    ];
    for event in events {
        let text = ron::to_string(&event).unwrap();
        let read: AdoptionEvent = ron::from_str(&text).unwrap();
        assert_eq!(read, event);
    }
}

#[test]
fn aura_source_kinds_round_trip_through_serde() {
    let kinds = [
        AuraSourceKind::Charisma,
        AuraSourceKind::Level,
        AuraSourceKind::Skill(Library::shipped().skills.id("SteadyHands").unwrap()),
        AuraSourceKind::Item,
    ];
    for kind in kinds {
        let text = ron::to_string(&kind).unwrap();
        let read: AuraSourceKind = ron::from_str(&text).unwrap();
        assert_eq!(read, kind);
    }
}

#[test]
fn ablations_are_all_on_unless_data_turns_one_off() {
    assert_eq!(
        Ablations::default(),
        Ablations {
            adoption: true,
            policy: true,
            formation: true,
            aura: true,
        }
    );
    // A partial data row names only the arm it turns off.
    let read: Ablations = ron::from_str("(aura: false)").unwrap();
    assert!(!read.aura);
    assert!(read.adoption);
    assert!(read.policy);
    assert!(read.formation);
    let empty: Ablations = ron::from_str("()").unwrap();
    assert_eq!(empty, Ablations::default());
}

#[test]
fn aura_channels_round_trip_through_serde() {
    let channels = AuraChannels::new(0.34, 2.0, 1.25, 1.5, 1.05);
    let text = ron::to_string(&channels).unwrap();
    let read: AuraChannels = ron::from_str(&text).unwrap();
    assert_eq!(read, channels);
}

#[test]
fn a_squad_and_an_empty_snapshot_are_plain_data() {
    let squad = Squad::new(
        SquadId(0),
        Side::Red,
        vec![FighterId(1)],
        Anchor {
            pos: Vec2::ZERO,
            facing: Vec2::new(-1.0, 0.0),
            width: 2.0,
            shape: Default::default(),
        },
    );
    assert_eq!(squad.order, SquadOrder::HoldRank);
    // The snapshot of an empty world: nothing in any list.
    let snapshot = CompanySnapshot::empty();
    assert!(snapshot.is_empty());
}
