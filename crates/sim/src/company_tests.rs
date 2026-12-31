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
