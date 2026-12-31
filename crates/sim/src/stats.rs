//! Character stats: the familiar six abilities as proxies, boxed over the
//! real derived numbers the fight runs on.
//!
//! The proxies are a reading aid and a gear hook, never a second rule set:
//! every number combat, bodies, arrows and the AI use lives in
//! [`DerivedStats`], computed once at spawn (and again if the tuning in
//! force changes) from class base, level, skills, abilities and modifiers.
//!
//! Neutrality is the contract: a fighter with its class's base abilities and
//! no modifiers derives *exactly* the numbers it fought with before this
//! module existed, so golden hashes and the win matrix do not move. Every
//! ability formula is therefore written as a delta from the class base, and
//! a delta of zero is a multiplier of one.
//!
//! What each proxy moves, per point above (or below) the class base:
//! - STR: melee health/guard damage +3%, splash share +0.02, splash radius +2%.
//! - DEX: walk and turn speed +1.5%, attack windup/recovery and draw/refire
//!   steps divided by (1 + 2% per point) and (1 + 3% per point), flat-shot
//!   spread divided by (1 + 4% per point), arrow speed +1%.
//! - CON: max health +3%, max guard +2%, max stamina +3%.
//! - INT: targeting (archer re-score) steps divided by (1 + 5% per point),
//!   multishot spread divided by (1 + 3% per point), and one extra arrow in
//!   a multishot per full +6.
//! - WIS: reaction steps and arc scatter divided by (1 + 4% per point),
//!   guard arc +1 degree, nerve +2%.
//! - CHA: nerve +3%, command radius +5% (derived and shown; no rule reads
//!   the radius yet, it is the placeholder a command system will spend).
//!
//! Gear, skills-as-items and scenario overrides speak [`StatModifier`]:
//! additive first, then multiplicative, with the *total* multiplier per
//! field clamped to 0.5..=2.0 however many items stack, and per-field caps
//! after that (counts, shares, steps). A missing idea becomes a new
//! `StatField`, never private code for one item (invariant 5).

use serde::{Deserialize, Serialize};

use crate::fighter::Fighter;
use crate::power::stat_mult;
use crate::skills::{self, Skill};
use crate::troops::{TroopKind, troop};
use crate::tuning::Tuning;

/// The six proxies. Scores run 1..=30 as written in a scenario file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Abilities {
    #[serde(rename = "str")]
    pub str_: i16,
    pub dex: i16,
    pub con: i16,
    pub int: i16,
    pub wis: i16,
    pub cha: i16,
}

/// Each class's proxy sheet. Distinct on purpose: the sheet should read as
/// the troop, and these are the neutral point every formula measures from.
pub fn class_base(kind: TroopKind) -> Abilities {
    match kind {
        TroopKind::Shield => Abilities {
            str_: 14,
            dex: 8,
            con: 16,
            int: 8,
            wis: 12,
            cha: 12,
        },
        TroopKind::Warrior => Abilities {
            str_: 14,
            dex: 12,
            con: 12,
            int: 10,
            wis: 10,
            cha: 12,
        },
        TroopKind::Archer => Abilities {
            str_: 10,
            dex: 16,
            con: 10,
            int: 12,
            wis: 14,
            cha: 8,
        },
    }
}

impl Abilities {
    /// Whether a file may hold these scores.
    pub fn validate(&self) -> Result<(), String> {
        for (name, score) in [
            ("str", self.str_),
            ("dex", self.dex),
            ("con", self.con),
            ("int", self.int),
            ("wis", self.wis),
            ("cha", self.cha),
        ] {
            if !(1..=30).contains(&score) {
                return Err(format!(
                    "abilities.{name} is {score}, but must be from 1 to 30"
                ));
            }
        }
        Ok(())
    }
}

/// The real sheet: every number a fighter fights with, in one place.
/// Distances are metres, durations are steps (60 a second).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DerivedStats {
    pub max_health: f32,
    pub max_guard: f32,
    pub max_stamina: f32,
    pub walk_speed: f32,
    /// Degrees per second.
    pub turn_rate_deg: f32,
    pub guard_arc_deg: f32,
    pub quick_health_damage: f32,
    pub quick_guard_damage: f32,
    pub quick_windup: u16,
    pub quick_recovery: u16,
    pub heavy_health_damage: f32,
    pub heavy_guard_damage: f32,
    pub heavy_windup: u16,
    pub heavy_recovery: u16,
    /// Melee splash, per attack: the primary target takes full damage,
    /// further targets within the radius of the primary take this share,
    /// up to this many targets in all (the primary included).
    pub quick_splash_share: f32,
    pub quick_splash_radius: f32,
    pub quick_splash_max_targets: u16,
    pub heavy_splash_share: f32,
    pub heavy_splash_radius: f32,
    pub heavy_splash_max_targets: u16,
    /// Steps drawing a bow to full, and steps after loosing before the
    /// next draw may start (the refire).
    pub draw_steps: u16,
    pub refire_steps: u16,
    /// Steps between an archer re-scoring its target: targeting speed.
    pub targeting_steps: u16,
    /// Steps the AI's picture of the fight lags: reaction time.
    pub reaction_steps: u16,
    /// Multiplier on flat-shot aim spread and on the arcing scatter circle.
    pub flat_spread_mult: f32,
    pub arc_scatter_mult: f32,
    pub arc_sweep_steps: u16,
    pub arrow_speed: f32,
    pub arrow_range: f32,
    pub arrow_damage: f32,
    pub arrow_guard_damage: f32,
    /// Arrows loosed in one shot, fanned by this many radians between
    /// neighbours. Each arrow is paid for from the quiver.
    pub multishot_count: u16,
    pub multishot_spread: f32,
    /// The nerve a line fight starts from and recovers toward.
    pub nerve: f32,
    /// How far a commander's presence reaches. Derived and displayed;
    /// no rule spends it yet.
    pub command_radius: f32,
}

/// One derived field a modifier can move.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StatField {
    MaxHealth,
    MaxGuard,
    MaxStamina,
    WalkSpeed,
    TurnRateDeg,
    GuardArcDeg,
    QuickHealthDamage,
    QuickGuardDamage,
    QuickWindup,
    QuickRecovery,
    HeavyHealthDamage,
    HeavyGuardDamage,
    HeavyWindup,
    HeavyRecovery,
    QuickSplashShare,
    QuickSplashRadius,
    QuickSplashMaxTargets,
    HeavySplashShare,
    HeavySplashRadius,
    HeavySplashMaxTargets,
    DrawSteps,
    RefireSteps,
    TargetingSteps,
    ReactionSteps,
    FlatSpreadMult,
    ArcScatterMult,
    ArcSweepSteps,
    ArrowSpeed,
    ArrowRange,
    ArrowDamage,
    ArrowGuardDamage,
    MultishotCount,
    MultishotSpread,
    Nerve,
    CommandRadius,
}

impl StatField {
    pub const ALL: [StatField; 35] = [
        StatField::MaxHealth,
        StatField::MaxGuard,
        StatField::MaxStamina,
        StatField::WalkSpeed,
        StatField::TurnRateDeg,
        StatField::GuardArcDeg,
        StatField::QuickHealthDamage,
        StatField::QuickGuardDamage,
        StatField::QuickWindup,
        StatField::QuickRecovery,
        StatField::HeavyHealthDamage,
        StatField::HeavyGuardDamage,
        StatField::HeavyWindup,
        StatField::HeavyRecovery,
        StatField::QuickSplashShare,
        StatField::QuickSplashRadius,
        StatField::QuickSplashMaxTargets,
        StatField::HeavySplashShare,
        StatField::HeavySplashRadius,
        StatField::HeavySplashMaxTargets,
        StatField::DrawSteps,
        StatField::RefireSteps,
        StatField::TargetingSteps,
        StatField::ReactionSteps,
        StatField::FlatSpreadMult,
        StatField::ArcScatterMult,
        StatField::ArcSweepSteps,
        StatField::ArrowSpeed,
        StatField::ArrowRange,
        StatField::ArrowDamage,
        StatField::ArrowGuardDamage,
        StatField::MultishotCount,
        StatField::MultishotSpread,
        StatField::Nerve,
        StatField::CommandRadius,
    ];

    fn get(self, d: &DerivedStats) -> f32 {
        match self {
            StatField::MaxHealth => d.max_health,
            StatField::MaxGuard => d.max_guard,
            StatField::MaxStamina => d.max_stamina,
            StatField::WalkSpeed => d.walk_speed,
            StatField::TurnRateDeg => d.turn_rate_deg,
            StatField::GuardArcDeg => d.guard_arc_deg,
            StatField::QuickHealthDamage => d.quick_health_damage,
            StatField::QuickGuardDamage => d.quick_guard_damage,
            StatField::QuickWindup => f32::from(d.quick_windup),
            StatField::QuickRecovery => f32::from(d.quick_recovery),
            StatField::HeavyHealthDamage => d.heavy_health_damage,
            StatField::HeavyGuardDamage => d.heavy_guard_damage,
            StatField::HeavyWindup => f32::from(d.heavy_windup),
            StatField::HeavyRecovery => f32::from(d.heavy_recovery),
            StatField::QuickSplashShare => d.quick_splash_share,
            StatField::QuickSplashRadius => d.quick_splash_radius,
            StatField::QuickSplashMaxTargets => f32::from(d.quick_splash_max_targets),
            StatField::HeavySplashShare => d.heavy_splash_share,
            StatField::HeavySplashRadius => d.heavy_splash_radius,
            StatField::HeavySplashMaxTargets => f32::from(d.heavy_splash_max_targets),
            StatField::DrawSteps => f32::from(d.draw_steps),
            StatField::RefireSteps => f32::from(d.refire_steps),
            StatField::TargetingSteps => f32::from(d.targeting_steps),
            StatField::ReactionSteps => f32::from(d.reaction_steps),
            StatField::FlatSpreadMult => d.flat_spread_mult,
            StatField::ArcScatterMult => d.arc_scatter_mult,
            StatField::ArcSweepSteps => f32::from(d.arc_sweep_steps),
            StatField::ArrowSpeed => d.arrow_speed,
            StatField::ArrowRange => d.arrow_range,
            StatField::ArrowDamage => d.arrow_damage,
            StatField::ArrowGuardDamage => d.arrow_guard_damage,
            StatField::MultishotCount => f32::from(d.multishot_count),
            StatField::MultishotSpread => d.multishot_spread,
            StatField::Nerve => d.nerve,
            StatField::CommandRadius => d.command_radius,
        }
    }

    fn set(self, d: &mut DerivedStats, value: f32) {
        // Counts round; the caps in `finalize` keep every value sane.
        let count = |v: f32| v.round().clamp(0.0, 600.0) as u16;
        match self {
            StatField::MaxHealth => d.max_health = value,
            StatField::MaxGuard => d.max_guard = value,
            StatField::MaxStamina => d.max_stamina = value,
            StatField::WalkSpeed => d.walk_speed = value,
            StatField::TurnRateDeg => d.turn_rate_deg = value,
            StatField::GuardArcDeg => d.guard_arc_deg = value,
            StatField::QuickHealthDamage => d.quick_health_damage = value,
            StatField::QuickGuardDamage => d.quick_guard_damage = value,
            StatField::QuickWindup => d.quick_windup = count(value),
            StatField::QuickRecovery => d.quick_recovery = count(value),
            StatField::HeavyHealthDamage => d.heavy_health_damage = value,
            StatField::HeavyGuardDamage => d.heavy_guard_damage = value,
            StatField::HeavyWindup => d.heavy_windup = count(value),
            StatField::HeavyRecovery => d.heavy_recovery = count(value),
            StatField::QuickSplashShare => d.quick_splash_share = value,
            StatField::QuickSplashRadius => d.quick_splash_radius = value,
            StatField::QuickSplashMaxTargets => d.quick_splash_max_targets = count(value),
            StatField::HeavySplashShare => d.heavy_splash_share = value,
            StatField::HeavySplashRadius => d.heavy_splash_radius = value,
            StatField::HeavySplashMaxTargets => d.heavy_splash_max_targets = count(value),
            StatField::DrawSteps => d.draw_steps = count(value),
            StatField::RefireSteps => d.refire_steps = count(value),
            StatField::TargetingSteps => d.targeting_steps = count(value),
            StatField::ReactionSteps => d.reaction_steps = count(value),
            StatField::FlatSpreadMult => d.flat_spread_mult = value,
            StatField::ArcScatterMult => d.arc_scatter_mult = value,
            StatField::ArcSweepSteps => d.arc_sweep_steps = count(value),
            StatField::ArrowSpeed => d.arrow_speed = value,
            StatField::ArrowRange => d.arrow_range = value,
            StatField::ArrowDamage => d.arrow_damage = value,
            StatField::ArrowGuardDamage => d.arrow_guard_damage = value,
            StatField::MultishotCount => d.multishot_count = count(value),
            StatField::MultishotSpread => d.multishot_spread = value,
            StatField::Nerve => d.nerve = value,
            StatField::CommandRadius => d.command_radius = value,
        }
    }
}

/// One piece of gear, one skill-as-item, one scenario override: what it adds
/// to a derived field, and what it multiplies it by. `add: 0, mult: 1` is
/// the neutral modifier a file may leave out.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatModifier {
    pub field: StatField,
    #[serde(default)]
    pub add: f32,
    #[serde(default = "one")]
    pub mult: f32,
}

fn one() -> f32 {
    1.0
}

impl StatModifier {
    pub fn validate(&self) -> Result<(), String> {
        if !self.add.is_finite() || self.add.abs() > 1000.0 {
            return Err(format!(
                "modifier add {} must be within -1000 to 1000",
                self.add
            ));
        }
        if !self.mult.is_finite() || !(0.0..=4.0).contains(&self.mult) {
            return Err(format!("modifier mult {} must be from 0 to 4", self.mult));
        }
        Ok(())
    }
}

/// The total multiplier gear may give one field, however much stacks.
pub const MULT_CAP: (f32, f32) = (0.5, 2.0);

/// Steps scaled by a speed factor: faster divides. Neutral at factor 1.
fn faster(steps: u16, factor: f32) -> u16 {
    // A recovery of no steps stays no steps; everything else keeps a floor.
    if steps == 0 {
        return 0;
    }
    (f32::from(steps) / factor.max(0.1))
        .round()
        .clamp(1.0, 600.0) as u16
}

/// Reaction steps at an AI skill: 24 at none down to 15 at full, as the AI
/// has always had it. The derived sheet owns the number now.
fn reaction_at_skill(skill: f32) -> u16 {
    let wanted = 24.0 - 9.0 * skill.clamp(0.0, 1.0);
    (15..24)
        .find(|&steps| f32::from(steps) + 0.5 > wanted)
        .unwrap_or(24)
}

/// The whole derivation: class row and tuning as the base, level scaling as
/// it always was, skills through the archer profile, abilities as deltas
/// from the class base, then modifiers, then caps.
pub fn derive(
    kind: TroopKind,
    level: u8,
    ai_skill: f32,
    skills: &[Skill],
    abilities: Abilities,
    modifiers: &[StatModifier],
    tuning: &Tuning,
) -> DerivedStats {
    let row = troop(kind);
    let base = class_base(kind);
    let d = |score: i16, neutral: i16| f32::from(score - neutral);
    let (ds, dd, dc, di, dw, dh) = (
        d(abilities.str_, base.str_),
        d(abilities.dex, base.dex),
        d(abilities.con, base.con),
        d(abilities.int, base.int),
        d(abilities.wis, base.wis),
        d(abilities.cha, base.cha),
    );
    let level_mult = stat_mult(level);
    let profile = skills::profile(skills, level);
    let bow = row.bow;
    // A type's damage is its design row scaled by how far the tuning in
    // force sits from the warrior's design row, as combat always scaled it.
    let melee = 1.0 + 0.03 * ds;
    let (heavy_health, heavy_guard) = row.heavy.unwrap_or((row.quick_health, row.quick_guard));
    let mut stats = DerivedStats {
        max_health: row.health * (tuning.max_health / 100.0) * level_mult * (1.0 + 0.03 * dc),
        max_guard: row.guard * (tuning.max_guard / 100.0) * level_mult * (1.0 + 0.02 * dc),
        max_stamina: tuning.max_stamina * (1.0 + 0.03 * dc),
        walk_speed: row.walk_speed * tuning.walk_speed / 3.0 * (1.0 + 0.015 * dd),
        turn_rate_deg: tuning.turn_rate * (1.0 + 0.015 * dd),
        guard_arc_deg: row.guard_arc_deg * tuning.guard_arc_deg / 120.0 + dw,
        quick_health_damage: row.quick_health * tuning.quick.health_damage / 25.0
            * level_mult
            * melee,
        quick_guard_damage: row.quick_guard * tuning.quick.guard_damage / 25.0 * level_mult * melee,
        quick_windup: faster(tuning.quick.windup, 1.0 + 0.02 * dd),
        quick_recovery: faster(tuning.quick.recovery, 1.0 + 0.02 * dd),
        heavy_health_damage: heavy_health * tuning.heavy.health_damage / 50.0 * level_mult * melee,
        heavy_guard_damage: heavy_guard * tuning.heavy.guard_damage / 60.0 * level_mult * melee,
        heavy_windup: faster(tuning.heavy.windup, 1.0 + 0.02 * dd),
        heavy_recovery: faster(tuning.heavy.recovery, 1.0 + 0.02 * dd),
        quick_splash_share: tuning.quick.splash_share + 0.02 * ds,
        quick_splash_radius: tuning.quick.splash_radius * (1.0 + 0.02 * ds),
        quick_splash_max_targets: tuning.quick.max_targets,
        heavy_splash_share: tuning.heavy.splash_share + 0.02 * ds,
        heavy_splash_radius: tuning.heavy.splash_radius * (1.0 + 0.02 * ds),
        heavy_splash_max_targets: tuning.heavy.max_targets,
        draw_steps: faster(profile.draw_steps, 1.0 + 0.03 * dd),
        refire_steps: faster(profile.recover_steps, 1.0 + 0.03 * dd),
        targeting_steps: faster(6, 1.0 + 0.05 * di),
        reaction_steps: faster(reaction_at_skill(ai_skill), 1.0 + 0.04 * dw),
        flat_spread_mult: profile.spread_mult / (1.0 + 0.04 * dd).max(0.1),
        arc_scatter_mult: profile.arc_scatter_mult / (1.0 + 0.04 * dw).max(0.1),
        arc_sweep_steps: profile.arc_sweep_steps,
        arrow_speed: bow.map_or(30.0, |b| b.flat_speed) * (1.0 + 0.01 * dd),
        arrow_range: bow.map_or(20.0, |b| b.flat_range),
        // Bow damage is the design's 25, scaled with the tuning as melee is.
        arrow_damage: tuning.quick.health_damage * level_mult,
        arrow_guard_damage: bow.map_or(5.0, |b| b.guard_damage) * level_mult,
        multishot_count: (i32::from(tuning.multishot_count)
            + i32::from(abilities.int - base.int).div_euclid(6))
        .clamp(1, 5) as u16,
        multishot_spread: tuning.multishot_spread / (1.0 + 0.03 * di).max(0.1),
        nerve: 100.0 * (1.0 + 0.02 * dw) * (1.0 + 0.03 * dh),
        command_radius: 10.0 * (1.0 + 0.05 * dh),
    };
    apply_modifiers(&mut stats, modifiers);
    finalize(&mut stats);
    stats
}

/// Adds first, then the capped total multiplier, field by field.
fn apply_modifiers(stats: &mut DerivedStats, modifiers: &[StatModifier]) {
    for field in StatField::ALL {
        let mut add = 0.0;
        let mut mult = 1.0;
        let mut touched = false;
        for m in modifiers.iter().filter(|m| m.field == field) {
            touched = true;
            if m.add.is_finite() {
                add += m.add;
            }
            if m.mult.is_finite() {
                mult *= m.mult;
            }
        }
        if touched {
            let value = (field.get(stats) + add) * mult.clamp(MULT_CAP.0, MULT_CAP.1);
            field.set(stats, value);
        }
    }
}

/// Per-field caps, whatever abilities and gear asked for. A quick stays
/// quicker than a heavy, so holding one can still become the other.
fn finalize(d: &mut DerivedStats) {
    let sane = |v: f32, lo: f32, hi: f32| if v.is_finite() { v.clamp(lo, hi) } else { lo };
    d.max_health = sane(d.max_health, 1.0, 100_000.0);
    d.max_guard = sane(d.max_guard, 0.0, 100_000.0);
    d.max_stamina = sane(d.max_stamina, 1.0, 100_000.0);
    d.walk_speed = sane(d.walk_speed, 0.1, 20.0);
    d.turn_rate_deg = sane(d.turn_rate_deg, 10.0, 7200.0);
    d.guard_arc_deg = sane(d.guard_arc_deg, 0.0, 360.0);
    for damage in [
        &mut d.quick_health_damage,
        &mut d.quick_guard_damage,
        &mut d.heavy_health_damage,
        &mut d.heavy_guard_damage,
        &mut d.arrow_damage,
        &mut d.arrow_guard_damage,
    ] {
        *damage = sane(*damage, 0.0, 100_000.0);
    }
    d.quick_splash_share = sane(d.quick_splash_share, 0.0, 1.0);
    d.heavy_splash_share = sane(d.heavy_splash_share, 0.0, 1.0);
    d.quick_splash_radius = sane(d.quick_splash_radius, 0.0, 100.0);
    d.heavy_splash_radius = sane(d.heavy_splash_radius, 0.0, 100.0);
    d.quick_splash_max_targets = d.quick_splash_max_targets.clamp(1, 20);
    d.heavy_splash_max_targets = d.heavy_splash_max_targets.clamp(1, 20);
    d.multishot_count = d.multishot_count.clamp(1, 5);
    d.multishot_spread = sane(d.multishot_spread, 0.0, 1.0);
    d.flat_spread_mult = sane(d.flat_spread_mult, 0.01, 10.0);
    d.arc_scatter_mult = sane(d.arc_scatter_mult, 0.01, 10.0);
    d.arrow_speed = sane(d.arrow_speed, 1.0, 200.0);
    d.arrow_range = sane(d.arrow_range, 1.0, 200.0);
    d.nerve = sane(d.nerve, 1.0, 1000.0);
    d.command_radius = sane(d.command_radius, 0.0, 200.0);
    for steps in [
        &mut d.quick_windup,
        &mut d.heavy_windup,
        &mut d.draw_steps,
        &mut d.targeting_steps,
        &mut d.reaction_steps,
        &mut d.arc_sweep_steps,
    ] {
        *steps = (*steps).clamp(1, 600);
    }
    d.quick_recovery = d.quick_recovery.min(600);
    d.heavy_recovery = d.heavy_recovery.min(600);
    d.refire_steps = d.refire_steps.min(600);
    if d.quick_windup >= d.heavy_windup {
        d.quick_windup = d.heavy_windup.saturating_sub(1).max(1);
    }
}

/// The character sheet as text: proxies first, then the numbers under them.
/// The sandbox shows these lines for the possessed fighter; the formatting
/// lives here so it is tested without a window.
pub fn sheet_lines(f: &Fighter) -> Vec<String> {
    let a = f.abilities;
    let d = f.stats;
    vec![
        format!(
            "{} level {}  STR {} DEX {} CON {} INT {} WIS {} CHA {}",
            f.troop.name(),
            f.level,
            a.str_,
            a.dex,
            a.con,
            a.int,
            a.wis,
            a.cha
        ),
        format!(
            "health {:.0}/{:.0}  guard {:.0}/{:.0}  stamina {:.0}/{:.0}  nerve {:.0}",
            f.health, d.max_health, f.guard, d.max_guard, f.stamina, d.max_stamina, d.nerve
        ),
        format!(
            "walk {:.1} m/s  turn {:.0}/s  guard arc {:.0}  command {:.0} m",
            d.walk_speed, d.turn_rate_deg, d.guard_arc_deg, d.command_radius
        ),
        format!(
            "quick {:.0} dmg {}+{} steps  heavy {:.0} dmg {}+{} steps",
            d.quick_health_damage,
            d.quick_windup,
            d.quick_recovery,
            d.heavy_health_damage,
            d.heavy_windup,
            d.heavy_recovery
        ),
        format!(
            "splash heavy {:.0}% within {:.1} m, {} targets; quick {} target",
            d.heavy_splash_share * 100.0,
            d.heavy_splash_radius,
            d.heavy_splash_max_targets,
            d.quick_splash_max_targets
        ),
        format!(
            "draw {}  refire {}  targeting {}  reaction {}  spread x{:.2}  arc x{:.2}",
            d.draw_steps,
            d.refire_steps,
            d.targeting_steps,
            d.reaction_steps,
            d.flat_spread_mult,
            d.arc_scatter_mult
        ),
        format!(
            "arrow {:.0} dmg at {:.0} m/s to {:.0} m  multishot {} x {:.2} rad",
            d.arrow_damage, d.arrow_speed, d.arrow_range, d.multishot_count, d.multishot_spread
        ),
    ]
}

/// One proxy as the examine panel shows it: score, bar fill, what it moves.
#[derive(Clone, Debug, PartialEq)]
pub struct ProxyLine {
    pub name: &'static str,
    pub score: i16,
    /// 0..1 of the 1..30 scale, for a bar.
    pub fill: f32,
    pub moves: &'static str,
}

/// One derived number with its translation into play.
#[derive(Clone, Debug, PartialEq)]
pub struct ExamineLine {
    pub label: &'static str,
    pub value: String,
    pub plain: String,
}

/// The paused character examine panel, as data: the sandbox draws it, the
/// words and sums live here where they are tested without a window.
#[derive(Clone, Debug, PartialEq)]
pub struct Examine {
    /// Name, class and level: "warrior #3, level 1".
    pub title: String,
    pub skills: String,
    /// Current health, guard, stamina, arrows and nerve, one line.
    pub current: String,
    pub proxies: Vec<ProxyLine>,
    /// Body, Melee, Bow, Guard, Nerve & command.
    pub groups: Vec<(&'static str, Vec<ExamineLine>)>,
    /// Gear modifiers as deltas; empty means none.
    pub modifiers: Vec<String>,
}

fn line(label: &'static str, value: String, plain: String) -> ExamineLine {
    ExamineLine {
        label,
        value,
        plain,
    }
}

/// How many hits of `each` a pool of `pool` holds, at least one.
fn hits(pool: f32, each: f32) -> u32 {
    if each <= 0.0 {
        return 0;
    }
    (pool / each).ceil().max(1.0) as u32
}

fn seconds(steps: u16) -> String {
    format!("{:.2}s", f32::from(steps) / 60.0)
}

/// A modifier as a delta a player can read: "+20 max health, x3.00".
fn modifier_line(m: &StatModifier) -> String {
    let field = match m.field {
        StatField::MaxHealth => "max health",
        StatField::MaxGuard => "max guard",
        StatField::MaxStamina => "max stamina",
        StatField::WalkSpeed => "walk speed",
        StatField::TurnRateDeg => "turn rate",
        StatField::GuardArcDeg => "guard arc",
        StatField::QuickHealthDamage => "quick damage",
        StatField::QuickGuardDamage => "quick guard damage",
        StatField::QuickWindup => "quick windup",
        StatField::QuickRecovery => "quick recovery",
        StatField::HeavyHealthDamage => "heavy damage",
        StatField::HeavyGuardDamage => "heavy guard damage",
        StatField::HeavyWindup => "heavy windup",
        StatField::HeavyRecovery => "heavy recovery",
        StatField::QuickSplashShare => "quick splash share",
        StatField::QuickSplashRadius => "quick splash radius",
        StatField::QuickSplashMaxTargets => "quick splash targets",
        StatField::HeavySplashShare => "heavy splash share",
        StatField::HeavySplashRadius => "heavy splash radius",
        StatField::HeavySplashMaxTargets => "heavy splash targets",
        StatField::DrawSteps => "draw steps",
        StatField::RefireSteps => "refire steps",
        StatField::TargetingSteps => "targeting steps",
        StatField::ReactionSteps => "reaction steps",
        StatField::FlatSpreadMult => "flat spread",
        StatField::ArcScatterMult => "arc scatter",
        StatField::ArcSweepSteps => "arc sweep steps",
        StatField::ArrowSpeed => "arrow speed",
        StatField::ArrowRange => "arrow range",
        StatField::ArrowDamage => "arrow damage",
        StatField::ArrowGuardDamage => "arrow guard damage",
        StatField::MultishotCount => "multishot arrows",
        StatField::MultishotSpread => "multishot spread",
        StatField::Nerve => "nerve",
        StatField::CommandRadius => "command radius",
    };
    let mut parts = Vec::new();
    if m.add != 0.0 {
        parts.push(format!("{:+.1} {field}", m.add));
    }
    if (m.mult - 1.0).abs() > f32::EPSILON {
        parts.push(format!("{field} x{:.2}", m.mult));
    }
    if parts.is_empty() {
        format!("{field} unchanged")
    } else {
        parts.join(", ")
    }
}

/// The examine panel for one fighter under the tuning in force.
pub fn examine(f: &Fighter, tuning: &Tuning) -> Examine {
    let a = f.abilities;
    let d = f.stats;
    let proxy = |name, score, moves| ProxyLine {
        name,
        score,
        fill: f32::from(score) / 30.0,
        moves,
    };
    let skills = if f.skills.is_empty() {
        "no skills".to_owned()
    } else {
        f.skills
            .iter()
            .map(|s| s.data().name)
            .collect::<Vec<_>>()
            .join(", ")
    };
    // Reference opponents at level 1 under this tuning, for translations.
    let shield_guard = troop(TroopKind::Shield).guard * tuning.max_guard / 100.0;
    let warrior_quick = troop(TroopKind::Warrior).quick_health * tuning.quick.health_damage / 25.0;
    let warrior_heavy_guard =
        troop(TroopKind::Warrior).heavy.map_or(60.0, |(_, g)| g) * tuning.heavy.guard_damage / 60.0;
    let bow = troop(f.troop).bow;
    let scatter_25 = bow.map_or(0.0, |b| {
        crate::arrows::arc_scatter(&b, 25.0, d.arc_scatter_mult, 0.012)
    });
    Examine {
        title: format!("{} #{}, level {}", f.troop.name(), f.id.0, f.level),
        skills,
        current: format!(
            "health {:.0}/{:.0} · guard {:.0}/{:.0} · stamina {:.0}/{:.0} · arrows {} · nerve {:.0}/{:.0}",
            f.health,
            d.max_health,
            f.guard,
            d.max_guard,
            f.stamina,
            d.max_stamina,
            f.arrows_left,
            f.nerve,
            d.nerve
        ),
        proxies: vec![
            proxy("STR", a.str_, "melee damage, splash"),
            proxy("DEX", a.dex, "speed, draw, refire, spread"),
            proxy("CON", a.con, "health, guard, stamina"),
            proxy("INT", a.int, "targeting, multishot"),
            proxy("WIS", a.wis, "reaction, arc accuracy, nerve"),
            proxy("CHA", a.cha, "nerve, command radius"),
        ],
        groups: vec![
            (
                "Body",
                vec![
                    line(
                        "health",
                        format!("{:.0}", d.max_health),
                        format!("takes {} warrior quicks", hits(d.max_health, warrior_quick)),
                    ),
                    line(
                        "stamina",
                        format!("{:.0}", d.max_stamina),
                        format!(
                            "{} heavies in a row",
                            hits(d.max_stamina, tuning.heavy.stamina)
                        ),
                    ),
                    line(
                        "walk / turn",
                        format!("{:.1} m/s, {:.0}°/s", d.walk_speed, d.turn_rate_deg),
                        "how fast ground and facing change".to_owned(),
                    ),
                ],
            ),
            (
                "Melee",
                vec![
                    line(
                        "quick",
                        format!(
                            "{:.0} dmg, {} windup, {} recovery",
                            d.quick_health_damage,
                            seconds(d.quick_windup),
                            seconds(d.quick_recovery)
                        ),
                        format!(
                            "{} quicks to fell a warrior",
                            hits(100.0 * tuning.max_health / 100.0, d.quick_health_damage)
                        ),
                    ),
                    line(
                        "heavy",
                        format!(
                            "{:.0} dmg, {} windup, {} recovery",
                            d.heavy_health_damage,
                            seconds(d.heavy_windup),
                            seconds(d.heavy_recovery)
                        ),
                        format!(
                            "breaks a shield's guard in {}",
                            hits(shield_guard, d.heavy_guard_damage)
                        ),
                    ),
                    line(
                        "splash",
                        format!(
                            "heavy {:.0}% within {:.1} m, {} targets",
                            d.heavy_splash_share * 100.0,
                            d.heavy_splash_radius.min(99.0),
                            d.heavy_splash_max_targets
                        ),
                        "the first target takes it whole, neighbours the share".to_owned(),
                    ),
                ],
            ),
            (
                "Bow",
                if bow.is_some() {
                    vec![
                        line(
                            "draw / refire",
                            format!("{} / {}", seconds(d.draw_steps), seconds(d.refire_steps)),
                            format!(
                                "a shot every {} at full draw",
                                seconds(d.draw_steps.saturating_add(d.refire_steps))
                            ),
                        ),
                        line(
                            "arrow",
                            format!(
                                "{:.0} dmg at {:.0} m/s to {:.0} m",
                                d.arrow_damage, d.arrow_speed, d.arrow_range
                            ),
                            format!(
                                "{} arrows to fell a warrior",
                                hits(100.0 * tuning.max_health / 100.0, d.arrow_damage)
                            ),
                        ),
                        line(
                            "accuracy",
                            format!(
                                "flat spread x{:.2}, arc scatter x{:.2}",
                                d.flat_spread_mult, d.arc_scatter_mult
                            ),
                            format!("arcing shots land in a {scatter_25:.1} m circle at 25 m"),
                        ),
                        line(
                            "multishot",
                            format!(
                                "{} arrows, {:.2} rad apart",
                                d.multishot_count, d.multishot_spread
                            ),
                            "each arrow is paid from the quiver".to_owned(),
                        ),
                    ]
                } else {
                    vec![line(
                        "bow",
                        "none".to_owned(),
                        "this class fights hand to hand".to_owned(),
                    )]
                },
            ),
            (
                "Guard",
                vec![line(
                    "guard",
                    format!("{:.0} over {:.0}°", d.max_guard, d.guard_arc_deg),
                    format!(
                        "holds {} warrior heavies before it breaks",
                        hits(d.max_guard, warrior_heavy_guard)
                    ),
                )],
            ),
            (
                "Nerve & command",
                vec![
                    line(
                        "nerve",
                        format!("{:.0}", d.nerve),
                        "how much shock a line fight can take before routing".to_owned(),
                    ),
                    line(
                        "command radius",
                        format!("{:.0} m", d.command_radius),
                        "presence reach; no rule spends it yet".to_owned(),
                    ),
                    line(
                        "reaction / targeting",
                        format!(
                            "{} / {}",
                            seconds(d.reaction_steps),
                            seconds(d.targeting_steps)
                        ),
                        "how stale the AI's picture is, and how often an archer re-aims".to_owned(),
                    ),
                ],
            ),
        ],
        modifiers: f.modifiers.iter().map(modifier_line).collect(),
    }
}
