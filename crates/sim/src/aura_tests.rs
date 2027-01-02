use glam::{Vec2, vec2};

use super::*;
use crate::company::{AuraChannels, AuraEmitter, AuraEnd, AuraSourceId, AuraSourceKind, ItemId};
use crate::fighter::{FighterId, Side};
use crate::library::{Library, SkillId};
use crate::skills::Known;
use crate::troops::TroopKind;

fn tuning() -> AuraTuning {
    AuraTuning::default()
}

fn skill(key: &str) -> SkillId {
    Library::shipped().skills.id(key).expect("a shipped skill")
}

fn resolved(id: u32, kind: AuraSourceKind, emitter: AuraEmitter, pos: Vec2) -> ResolvedAura {
    let t = tuning();
    let recipe = match kind {
        AuraSourceKind::Charisma => &t.charisma,
        AuraSourceKind::Level => &t.level,
        AuraSourceKind::Skill(_) => &t.skills[0].1,
        AuraSourceKind::Item => &t.item,
    };
    ResolvedAura {
        source: recipe.source(AuraSourceId(id), kind, emitter, 1.0),
        pos,
        side: Side::Blue,
    }
}

fn veteran(id: u32, pos: Vec2) -> ResolvedAura {
    resolved(
        id,
        AuraSourceKind::Level,
        AuraEmitter::Troop(FighterId(90 + id)),
        pos,
    )
}

fn field_at(x: f32, sources: &[ResolvedAura]) -> crate::company::AuraField {
    field_for(FighterId(1), vec2(x, 0.0), Side::Blue, sources, &tuning())
}

#[test]
fn falloff_is_full_to_eight_half_at_twelve_zero_at_sixteen() {
    assert_eq!(strength_at(0.0, 16.0, 8.0), 1.0);
    assert_eq!(strength_at(8.0, 16.0, 8.0), 1.0);
    assert_eq!(strength_at(12.0, 16.0, 8.0), 0.5);
    assert_eq!(strength_at(16.0, 16.0, 8.0), 0.0);
    assert_eq!(strength_at(20.0, 16.0, 8.0), 0.0);
    // Bad data gives no field, never NaN.
    assert_eq!(strength_at(f32::NAN, 16.0, 8.0), 0.0);
    assert_eq!(strength_at(1.0, 0.0, 8.0), 0.0);
    // The field itself follows the same curve.
    let sources = [veteran(1, Vec2::ZERO)];
    assert_eq!(field_at(8.0, &sources).channels.correction, 2.0);
    assert_eq!(field_at(12.0, &sources).channels.correction, 1.5);
    let far = field_at(16.0, &sources);
    assert_eq!(far.channels, AuraChannels::NEUTRAL);
    assert!(far.sources.is_empty());
}

#[test]
fn latency_is_seventy_two_unaided_and_twenty_four_at_full_aura() {
    let t = tuning();
    assert_eq!(t.rookie_latency_ticks, 72);
    let unaided = field_at(100.0, &[veteran(1, Vec2::ZERO)]);
    assert_eq!(latency_ticks(&unaided, &t), 72);
    let full = field_at(0.0, &[veteran(1, Vec2::ZERO)]);
    assert_eq!(latency_ticks(&full, &t), 24);
    // Half strength lands between, exactly: latency 1/(1+1) of 72.
    let half = field_at(12.0, &[veteran(1, Vec2::ZERO)]);
    assert_eq!(latency_ticks(&half, &t), 36);
    // Every channel at full strength, recovery at its +5% ceiling.
    assert_eq!(full.channels.correction, 2.0);
    assert_eq!(full.channels.discipline, 1.5);
    assert_eq!(full.channels.nerve, 1.5);
    assert_eq!(full.channels.recovery, AuraChannels::RECOVERY_CAP);
    // Channel helpers read the same field.
    assert_eq!(correction_rate(0.5, &full), 1.0);
    assert_eq!(nerve_recovery(0.27, &full), 0.27 * 1.5);
    assert_eq!(recovery_rate(1.0, &full), 1.05);
    assert!((discipline_swap_share(0.3, &full) - 0.2).abs() < 1e-6);
}

#[test]
fn stacking_is_strongest_plus_a_quarter_of_the_rest_capped_at_one_and_a_half() {
    let t = tuning();
    // In the field: two veterans give 1.25x the excess, three the cap.
    let two = [veteran(1, Vec2::ZERO), veteran(2, Vec2::ZERO)];
    let f2 = field_at(0.0, &two);
    assert_eq!(f2.channels.correction, 2.25);
    assert_eq!(latency_ticks(&f2, &t), 21);
    // Recovery never stacks past +5%, however many sources stand there.
    assert_eq!(f2.channels.recovery, AuraChannels::RECOVERY_CAP);
    let three = [
        veteran(1, Vec2::ZERO),
        veteran(2, Vec2::ZERO),
        veteran(3, Vec2::ZERO),
    ];
    let f3 = field_at(0.0, &three);
    assert_eq!(f3.channels.correction, 2.5);
    assert_eq!(f3.channels.nerve, 1.75);
    assert_eq!(latency_ticks(&f3, &t), 18);
    assert_eq!(f3.sources.len(), 3);
    // A different stacking group adds instead of sharing the cap.
    let mut other = veteran(4, Vec2::ZERO);
    other.source.stacking_group = 1;
    let f = field_at(0.0, &[veteran(1, Vec2::ZERO), other]);
    assert_eq!(f.channels.correction, 3.0);
    // The other side's aura never reaches this fighter.
    let mut enemy = veteran(5, Vec2::ZERO);
    enemy.side = Side::Red;
    assert_eq!(field_at(0.0, &[enemy]).channels, AuraChannels::NEUTRAL);
}

#[test]
fn source_swap_identical_rows_give_identical_fields_tick_for_tick() {
    // Veteran recipe, banner item, high-CHA rookie and skill bearer, all
    // with identical schema values at full potency: the field cannot tell
    // them apart. Source ids differ, so compare channels tick for tick
    // while the rookie walks through the field.
    let arms: [Vec<ResolvedAura>; 4] = [
        vec![veteran(1, Vec2::ZERO)],
        vec![resolved(
            2,
            AuraSourceKind::Item,
            AuraEmitter::Item(ItemId(7)),
            Vec2::ZERO,
        )],
        vec![resolved(
            3,
            AuraSourceKind::Charisma,
            AuraEmitter::Troop(FighterId(3)),
            Vec2::ZERO,
        )],
        vec![resolved(
            4,
            AuraSourceKind::Skill(skill("SteadyHands")),
            AuraEmitter::Troop(FighterId(4)),
            Vec2::ZERO,
        )],
    ];
    for step in 0..=32 {
        let x = step as f32 * 0.5;
        let first = field_at(x, &arms[0]).channels;
        for arm in &arms[1..] {
            assert_eq!(field_at(x, arm).channels, first, "x={x}");
        }
    }
}

#[test]
fn recipes_derive_from_cha_level_and_skill_as_data() {
    let t = tuning();
    let book = &Library::shipped().skills;
    let (hands, rhythm) = ([skill("SteadyHands")], [skill("Rhythm")]);
    let known = |ids, gear| Known { book, ids, gear };
    let none = known(&[], TroopKind::Warrior);
    // A rookie of ordinary CHA and level emits nothing.
    assert!(troop_source(AuraSourceId(1), FighterId(1), 12, 1, none, &t).is_none());
    // Level past the threshold is the veteran recipe, full at level_full.
    assert_eq!(level_potency(4, &t), 0.0);
    assert!(level_potency(5, &t) > 0.0);
    assert_eq!(level_potency(9, &t), 1.0);
    let vet = troop_source(AuraSourceId(1), FighterId(1), 12, 9, none, &t).expect("veteran");
    assert_eq!(vet.kind, AuraSourceKind::Level);
    assert_eq!(vet.channels.correction, 2.0);
    assert!(vet.end.contains(&AuraEnd::BearerDown));
    // High CHA scaled by level: a charismatic rookie already emits, and
    // the same CHA at higher level emits more.
    assert_eq!(charisma_potency(12, 9, &t), 0.0);
    let rookie = charisma_potency(20, 1, &t);
    assert!(rookie > 0.0 && rookie < 1.0);
    assert_eq!(charisma_potency(20, 5, &t), 1.0);
    let cha = troop_source(AuraSourceId(2), FighterId(2), 20, 1, none, &t).expect("charisma");
    assert_eq!(cha.kind, AuraSourceKind::Charisma);
    // A named skill is a recipe row; an unlisted skill is not.
    let skilled = troop_source(
        AuraSourceId(3),
        FighterId(3),
        8,
        3,
        known(&hands, TroopKind::Archer),
        &t,
    )
    .expect("skill");
    assert_eq!(skilled.kind, AuraSourceKind::Skill(hands[0]));
    let unlisted = known(&rhythm, TroopKind::Archer);
    assert!(troop_source(AuraSourceId(4), FighterId(4), 8, 3, unlisted, &t).is_none());
    // A skill for other gear is asleep.
    let asleep = known(&hands, TroopKind::Warrior);
    assert!(troop_source(AuraSourceId(4), FighterId(4), 8, 3, asleep, &t).is_none());
    // One troop, one source: a veteran with high CHA does not stack with
    // themselves; the strongest recipe wins.
    let both = troop_source(AuraSourceId(5), FighterId(5), 20, 9, none, &t).expect("one");
    assert_eq!(both.channels.correction, 2.0);
    // Every number is a tuning row: retuning the recipe retunes the field.
    let mut retuned = t.clone();
    retuned.level.radius = 10.0;
    retuned.level.falloff = 5.0;
    retuned.level.channels.correction = 3.0;
    let source = troop_source(AuraSourceId(6), FighterId(6), 12, 9, none, &retuned).expect("row");
    assert_eq!((source.radius, source.falloff), (10.0, 5.0));
    assert_eq!(source.channels.correction, 3.0);
    assert!(retuned.validate().is_ok());
    retuned.second_share = 2.0;
    assert!(retuned.validate().is_err());
}

#[test]
fn banner_carried_dropped_planted_destroyed_captured() {
    let t = tuning();
    let mut banner = Banner::carried(ItemId(1), AuraSourceId(1), Side::Blue, FighterId(10));
    // Carried: the field stands where the bearer stands.
    let live = banner.resolved(Some(vec2(3.0, 0.0)), &t).expect("carried");
    assert_eq!(live.pos, vec2(3.0, 0.0));
    assert_eq!(live.source.kind, AuraSourceKind::Item);
    // Bearer down: it drops where they fell and still stands there.
    banner.bearer_down(vec2(4.0, 0.0));
    assert_eq!(
        banner.state,
        BannerState::Dropped {
            pos: vec2(4.0, 0.0)
        }
    );
    assert_eq!(
        banner.resolved(None, &t).expect("dropped").pos,
        vec2(4.0, 0.0)
    );
    // Picking it up makes the picker the source, player or AI alike.
    banner.pickup(FighterId(11), Side::Blue);
    assert_eq!(banner.state, BannerState::Carried { by: FighterId(11) });
    assert_eq!(
        banner.resolved(Some(vec2(5.0, 0.0)), &t).expect("held").pos,
        vec2(5.0, 0.0)
    );
    // Planted: holds position with no bearer.
    banner.plant(vec2(6.0, 0.0));
    assert_eq!(
        banner.resolved(None, &t).expect("planted").pos,
        vec2(6.0, 0.0)
    );
    // Captured by the other side ends it; destroyed ends it.
    banner.capture(Side::Red);
    assert!(banner.resolved(None, &t).is_none());
    assert!(banner.is_ended());
    let mut second = Banner::carried(ItemId(2), AuraSourceId(2), Side::Blue, FighterId(10));
    second.destroy();
    assert!(second.resolved(Some(Vec2::ZERO), &t).is_none());
    // An enemy picking it up is a capture, not a new bearer.
    let mut third = Banner::carried(ItemId(3), AuraSourceId(3), Side::Blue, FighterId(10));
    third.drop_at(vec2(1.0, 0.0));
    third.pickup(FighterId(20), Side::Red);
    assert!(third.is_ended());
    // Data can say a dropped banner emits nothing until raised again.
    let mut strict = t.clone();
    strict.banner_emits_when_dropped = false;
    let mut fourth = Banner::carried(ItemId(4), AuraSourceId(4), Side::Blue, FighterId(10));
    fourth.drop_at(Vec2::ZERO);
    assert!(fourth.resolved(None, &strict).is_none());
}

#[test]
fn source_loss_shocks_once_and_never_chains() {
    let t = tuning();
    let mut engine = AuraEngine::new(t.clone());
    let troops = [(FighterId(1), vec2(2.0, 0.0), Side::Blue)];
    let both = [veteran(1, Vec2::ZERO), veteran(2, Vec2::ZERO)];
    let update = engine.update(0, &both, &troops);
    assert_eq!(latency_ticks(&update.fields[0], &t), 21);
    assert!(update.shocks_started.is_empty());
    // Killing one bearer ends that field the same tick: one capped dip,
    // and a latency spike lasting the tuning row (120 ticks).
    let update = engine.update(10, &[veteran(2, Vec2::ZERO)], &troops);
    assert_eq!(update.ended, vec![AuraSourceId(1)]);
    assert_eq!(update.shocks_started.len(), 1);
    assert_eq!(update.shocks_started[0].0, FighterId(1));
    assert_eq!(
        update.shocks_started[0].1,
        t.shock_nerve_dip.min(t.shock_dip_cap)
    );
    let field = &update.fields[0];
    assert_eq!(engine.latency_ticks_for(FighterId(1), field, 10), 24 + 48);
    assert_eq!(engine.latency_ticks_for(FighterId(1), field, 129), 24 + 48);
    assert_eq!(engine.latency_ticks_for(FighterId(1), field, 130), 24);
    // The second source ending inside the spike does not chain: no new
    // dip, no extended spike, even though the field is now gone.
    let update = engine.update(60, &[], &troops);
    assert_eq!(update.ended, vec![AuraSourceId(2)]);
    assert!(update.shocks_started.is_empty());
    assert_eq!(update.fields[0].channels, AuraChannels::NEUTRAL);
    assert_eq!(
        engine.latency_ticks_for(FighterId(1), &update.fields[0], 60),
        72 + 48
    );
    assert_eq!(
        engine.latency_ticks_for(FighterId(1), &update.fields[0], 130),
        72
    );
    // A troop the source never reached is not shocked by its loss.
    let mut engine = AuraEngine::new(t);
    let far = [(FighterId(9), vec2(100.0, 0.0), Side::Blue)];
    engine.update(0, &[veteran(1, Vec2::ZERO)], &far);
    let update = engine.update(10, &[], &far);
    assert!(update.shocks_started.is_empty());
}

#[test]
fn examine_and_overlay_say_why_a_rookie_is_competent() {
    let t = tuning();
    let sources = [veteran(1, Vec2::ZERO)];
    let troops = [
        (FighterId(1), vec2(2.0, 0.0), Side::Blue),
        (FighterId(2), vec2(100.0, 0.0), Side::Blue),
    ];
    let (auras, affected) = overlay(&sources, &troops, &t);
    assert_eq!(auras.len(), 1);
    assert_eq!(auras[0].radius, 16.0);
    assert_eq!(auras[0].kind, AuraSourceKind::Level);
    // Only reached troops are listed as affected.
    assert_eq!(affected.len(), 1);
    assert_eq!(affected[0].fighter, FighterId(1));
    let examine = examine(&affected[0], &sources, vec2(2.0, 0.0), &t);
    assert_eq!(examine.latency_ticks, 24);
    assert_eq!(examine.sources.len(), 1);
    assert_eq!(examine.sources[0].strength, 1.0);
    assert_eq!(examine.rookie_latency_ticks, 72);
    assert_eq!(examine.sources[0].kind, AuraSourceKind::Level);
    assert_eq!(examine.channels.correction, 2.0);
}

#[test]
fn rookie_only_troops_still_get_their_order_late_not_never() {
    // No source at all: latency is the rookie row, finite, and the
    // correction/discipline/nerve helpers stay at their unaided rates.
    let t = tuning();
    let field = field_at(0.0, &[]);
    assert_eq!(latency_ticks(&field, &t), 72);
    assert_eq!(correction_rate(0.5, &field), 0.5);
    assert_eq!(discipline_swap_share(0.3, &field), 0.3);
    assert_eq!(nerve_recovery(0.27, &field), 0.27);
}

#[test]
fn a_recipe_for_a_skill_the_book_lacks_is_refused() {
    let mut t = tuning();
    assert!(t.validate().is_ok());
    t.skills[0].0 = "SteadyHand".to_owned();
    assert!(t.validate().is_err());
}
