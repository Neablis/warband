//! Every combat number, as data. `content/tuning.ron` holds the shipped values.
//!
//! Distances are metres, durations are steps (60 a second), rates are per second.

use ron::ser::PrettyConfig;
use serde::{Deserialize, Serialize};

mod classes;
mod fields;
mod orders;
mod terrain;

pub use orders::{ArcheryTuning, OrdersTuning};
use terrain::default_terrain;
pub use terrain::{TerrainKindRow, TerrainTuning};

pub use classes::{BowTuning, ClassTuning, ClassesTuning, EngagementTuning, NerveTuning};
use classes::{default_classes, default_engagement, default_nerve};
pub use fields::Field;
use fields::{FIELDS, to_count};

/// One kind of attack.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AttackTuning {
    pub windup: u16,
    pub active: u16,
    pub recovery: u16,
    /// Metres, measured to the edge of the target's body.
    pub reach: f32,
    /// The whole arc in degrees, centred on the facing.
    pub arc_deg: f32,
    pub guard_damage: f32,
    pub health_damage: f32,
    pub stamina: f32,
    pub max_targets: u16,
    /// Share of the blow further targets take: the primary takes it whole.
    /// 1 is the old behaviour, every target in the arc at full damage.
    #[serde(default = "full_share")]
    pub splash_share: f32,
    /// Metres from the primary target inside which further targets splash.
    /// The shipped value is effectively "anywhere in the arc", as before.
    #[serde(default = "anywhere")]
    pub splash_radius: f32,
    /// Steps added to the attacker's recovery when the blow is blocked.
    pub block_recoil: u16,
    /// Steps the blocker is staggered.
    pub block_stagger: u16,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tuning {
    pub max_health: f32,
    pub max_guard: f32,
    pub max_stamina: f32,
    pub walk_speed: f32,
    pub guard_speed: f32,
    pub body_radius: f32,
    pub dodge_speed: f32,
    pub dodge_steps: u16,
    pub dodge_safe_steps: u16,
    pub dodge_stamina: f32,
    pub stagger_steps: u16,
    /// Degrees per second.
    pub turn_rate: f32,
    /// Metres another enemy must be nearer than the one an AI fighter has before it
    /// changes. 0 has it take the nearest every step.
    pub target_stickiness: f32,
    pub guard_arc_deg: f32,
    pub guard_regen: f32,
    pub guard_regen_delay: u16,
    pub stamina_regen: f32,
    pub stamina_regen_delay: u16,
    pub broken_steps: u16,
    pub broken_damage_mult: f32,
    /// A fraction of maximum guard.
    pub guard_after_break: f32,
    /// A fraction of the target's maximum health or guard.
    pub stagger_threshold: f32,
    pub press_memory_steps: u16,
    /// Steps a shove pins for. 0 switches the shove off, the knock too.
    pub pin_steps: u16,
    /// Metres a shove that pins knocks its target back, straight from the shover.
    pub knockback_distance: f32,
    /// Steps the knock takes to cover that distance, or more where the knock is so short
    /// that a step would be longer than a body's radius.
    pub knockback_steps: u16,
    /// Steps after a pin ends before another can take.
    pub pin_immune_steps: u16,
    pub quick: AttackTuning,
    pub heavy: AttackTuning,
    /// Only its timing, reach, arc, stamina and targets count: a shove is not a blow.
    pub shove: AttackTuning,
    /// The share of damage a projectile does to a friend. Melee never hurts friends.
    pub friendly_damage: f32,
    /// Metres an arrow that lands in health knocks its target back, away from
    /// the shooter. A guard that stops arrows takes none of it. 0 is off.
    /// Mitchell-proposed experiment, 2026-12-30; shipped value set by measure.
    pub arrow_knockback: f32,
    /// Share of walk speed kept while slowed by an arrow hit. 1 is no slow.
    pub arrow_slow_speed: f32,
    /// Steps an arrow hit slows for. Refreshes, never stacks. 0 is off.
    pub arrow_slow_steps: u16,
    /// Multiplier on arrow health damage against a guard raised in the arc
    /// that does not stop arrows: guarding against a blade leaves a warrior
    /// exposed to arrows, where a shield's guard stops them outright.
    /// 1 is no difference. Mitchell-proposed experiment, 2026-12-30.
    pub arrow_vs_guard_mult: f32,
    /// Stamina to raise the guard. Re-raising inside the recovery window
    /// costs double, so raise/lower spam is not free. 0 is off.
    pub guard_raise_stamina: f32,
    /// Stamina a second while the guard is held. Holding through a volley
    /// is a commitment; a timed intercept is cheaper. 0 is off.
    pub guard_hold_drain: f32,
    /// Stamina a blocked arrow costs the blocker. A timed intercept
    /// (raised within `guard_perfect_steps`) costs none of it.
    pub guard_block_stamina: f32,
    /// Steps after raising in which a block is a timed intercept: half
    /// guard damage, no block stamina.
    pub guard_perfect_steps: u16,
    /// Steps after lowering before a re-raise is full price again.
    pub guard_recovery_steps: u16,
    /// Steps staggered when stamina runs out under a held guard.
    pub guard_exhausted_steps: u16,
    /// Share of the guard arc that actually intercepts arrows: facing the
    /// shot matters more than the wide melee arc suggests. 1 is the arc.
    pub guard_arrow_arc_share: f32,
    /// Arrows an out-of-combat archer slowly replenishes up to. Conserving
    /// arrows is anti-fun (Mitchell, 2026-12-30): the floor keeps shooting
    /// possible, scavenging field arrows refills fast.
    pub arrow_replenish_floor: u16,
    /// Steps per replenished arrow while out of combat. 0 is off.
    pub arrow_replenish_steps: u16,
    /// Total quiet-replenished arrows per fighter per fight.
    pub arrow_replenish_total: u16,
    /// Arrows loosed in one shot. 1 is the single arrow there has always
    /// been; more fan out by `multishot_spread` and each costs an arrow.
    #[serde(default = "one_arrow")]
    pub multishot_count: u16,
    /// Radians between neighbouring arrows of a multishot.
    #[serde(default = "default_multishot_spread")]
    pub multishot_spread: f32,
    /// The three classes' numbers (M5 part 1). Defaults are the rows
    /// `troops.rs` carried, so moving them changed no fight.
    #[serde(default = "default_classes")]
    pub classes: ClassesTuning,
    /// Nerve and engagement numbers for line fights (M5 part 1).
    #[serde(default = "default_nerve")]
    pub nerve: NerveTuning,
    #[serde(default = "default_engagement")]
    pub engagement: EngagementTuning,
    /// Stamina stopping a blow costs the blocker, by the kind of blow
    /// (M5 ground rules). 0 is off. With too little left, the guard
    /// breaks. Stamina does not grow with level, so a champion feels a
    /// recruit's blows here and nowhere else.
    #[serde(default)]
    pub blocked_quick_stamina: f32,
    #[serde(default)]
    pub blocked_heavy_stamina: f32,
    /// Share of speed kept walking backwards: the backward component of
    /// a walk is scaled by this, sideways is untouched, so between
    /// sideways and backwards the speed changes smoothly. 1 is off.
    #[serde(default = "full_share")]
    pub backward_speed_share: f32,
    /// Above this share of a fighter's own walk speed, neither stamina
    /// nor guard recovers: ordinary walking counts as moving fast.
    /// Guarding and stepping straight backwards are slow enough.
    /// A share no walk reaches is off.
    #[serde(default = "recovery_off")]
    pub recovery_max_speed_share: f32,
    /// Player-verb rows (M6 part 3), sequenced into the file by part 5.
    #[serde(default)]
    pub verbs: crate::combat::VerbTuning,
    /// Aura recipe rows (M6 part 4): sources are data, never private code.
    #[serde(default)]
    pub aura: crate::stats::aura::AuraTuning,
    /// Individual-execution rows (M6 part 5): how a soldier carries out
    /// an order, never what purpose they choose.
    #[serde(default)]
    pub execution: ExecutionTuning,
    /// Orders-reward rows (M6 playtest fixes): compliance, the
    /// basic-action buff, commander synergy and the role unlocks.
    #[serde(default)]
    pub orders: OrdersTuning,
    /// Archer shot-selection rows: direct versus arc, and the arc's
    /// stamina, cooldown and multishot price.
    #[serde(default)]
    pub archery: ArcheryTuning,
    /// Agency-gate measurement rows (M6 part 7): bars and scripted-arm
    /// cadences. Measurement data, never a rule: changing a bar changes
    /// no fight, only what the gate table calls passing.
    #[serde(default)]
    pub gate: GateTuning,
    /// Terrain kind rows (M8 part 1): what each kind of ground does,
    /// as data. Flat scenarios never read them.
    #[serde(default)]
    pub terrain: TerrainTuning,
}

/// The M6 gate's bars and scripted arms, as tweakable data.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GateTuning {
    /// Meaningful decisions a minute asked of the contact minute.
    pub agency_bar_per_minute: f32,
    /// Useful command actions a minute the command seat may spend.
    pub command_cap_per_minute: f32,
    /// Preset placement may trail hand placement by this win-rate share.
    pub preset_win_tolerance: f32,
    /// Ticks in the contact minute the agency proxy is read over.
    pub contact_minute_ticks: u32,
    /// Order-spam arm: re-issue cadence in ticks.
    pub spam_cadence_ticks: u32,
    /// Committed-orders arm: re-issue cadence in ticks.
    pub committed_cadence_ticks: u32,
    /// Scripted commander / adoption-report cadence in ticks.
    pub script_cadence_ticks: u32,
    /// Hand-placement arm: shields this many metres further forward.
    pub hand_shield_forward_metres: f32,
    /// Hand-placement arm: archers this many metres further back.
    pub hand_archer_back_metres: f32,
    /// Hand-placement arm: warriors this many metres further out.
    pub hand_warrior_out_metres: f32,
    /// A verb-class switch counts as a decision only if the last
    /// counted switch was at least this many ticks ago: sustained
    /// intent, not per-tick command jitter.
    pub decision_debounce_ticks: u32,
}

impl Default for GateTuning {
    fn default() -> Self {
        Self {
            agency_bar_per_minute: 6.0,
            command_cap_per_minute: 8.0,
            preset_win_tolerance: 0.10,
            contact_minute_ticks: 3600,
            spam_cadence_ticks: 10,
            committed_cadence_ticks: 600,
            script_cadence_ticks: 600,
            hand_shield_forward_metres: 1.0,
            hand_archer_back_metres: 1.0,
            hand_warrior_out_metres: 1.0,
            decision_debounce_ticks: 300,
        }
    }
}

impl GateTuning {
    fn validate(&self) -> Result<(), String> {
        for (name, value, min, max) in [
            (
                "gate.agency_bar_per_minute",
                self.agency_bar_per_minute,
                0.0,
                600.0,
            ),
            (
                "gate.command_cap_per_minute",
                self.command_cap_per_minute,
                0.0,
                600.0,
            ),
            (
                "gate.preset_win_tolerance",
                self.preset_win_tolerance,
                0.0,
                1.0,
            ),
            (
                "gate.hand_shield_forward_metres",
                self.hand_shield_forward_metres,
                -20.0,
                20.0,
            ),
            (
                "gate.hand_archer_back_metres",
                self.hand_archer_back_metres,
                -20.0,
                20.0,
            ),
            (
                "gate.hand_warrior_out_metres",
                self.hand_warrior_out_metres,
                -20.0,
                20.0,
            ),
        ] {
            if !(min..=max).contains(&value) {
                return Err(format!(
                    "tuning: {name} is {value}, but must be from {min} to {max}"
                ));
            }
        }
        for (name, value) in [
            ("gate.contact_minute_ticks", self.contact_minute_ticks),
            ("gate.spam_cadence_ticks", self.spam_cadence_ticks),
            ("gate.committed_cadence_ticks", self.committed_cadence_ticks),
            ("gate.script_cadence_ticks", self.script_cadence_ticks),
            ("gate.decision_debounce_ticks", self.decision_debounce_ticks),
        ] {
            if value == 0 || value > 36000 {
                return Err(format!(
                    "tuning: {name} is {value}, but must be from 1 to 36000"
                ));
            }
        }
        Ok(())
    }
}

/// How execution quality reads without an aura (M6 part 5). The aura
/// channels multiply these; none of them chooses a purpose.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExecutionTuning {
    /// Share of target choices that break policy for the nearest enemy,
    /// before the discipline channel divides it.
    pub off_policy_share: f32,
    /// Dressed-slot correction pace unaided, as a share of walk speed.
    /// The correction channel multiplies it, capped at full pace.
    pub correction_rate: f32,
    /// Metres from its dressed slot a holding soldier will step out to
    /// meet an enemy. Past it, the enemy is not theirs to chase.
    pub leash_metres: f32,
}

impl Default for ExecutionTuning {
    fn default() -> Self {
        Self {
            off_policy_share: 0.25,
            correction_rate: 0.5,
            leash_metres: 5.0,
        }
    }
}

impl ExecutionTuning {
    fn validate(&self) -> Result<(), String> {
        for (name, value, min, max) in [
            (
                "execution.off_policy_share",
                self.off_policy_share,
                0.0,
                1.0,
            ),
            ("execution.correction_rate", self.correction_rate, 0.0, 1.0),
            ("execution.leash_metres", self.leash_metres, 0.0, 50.0),
        ] {
            if !(min..=max).contains(&value) {
                return Err(format!(
                    "tuning: {name} is {value}, but must be from {min} to {max}"
                ));
            }
        }
        Ok(())
    }
}

fn recovery_off() -> f32 {
    10.0
}

fn full_share() -> f32 {
    1.0
}

fn anywhere() -> f32 {
    99.0
}

fn one_arrow() -> u16 {
    1
}

fn default_multishot_spread() -> f32 {
    0.06
}

impl Tuning {
    /// One class's numbers.
    pub fn class(&self, kind: crate::troops::TroopKind) -> &ClassTuning {
        match kind {
            crate::troops::TroopKind::Shield => &self.classes.shield,
            crate::troops::TroopKind::Warrior => &self.classes.warrior,
            crate::troops::TroopKind::Archer => &self.classes.archer,
        }
    }

    /// The bow a type carries, if it carries one.
    pub fn bow(&self, kind: crate::troops::TroopKind) -> Option<BowTuning> {
        crate::troops::troop(kind)
            .has_bow
            .then(|| self.class(kind).bow)
    }
}

impl Default for Tuning {
    // The plan's tables, with the M1 decisions of 2026-12-29.
    fn default() -> Self {
        Tuning {
            max_health: 100.0,
            max_guard: 100.0,
            max_stamina: 100.0,
            walk_speed: 3.0,
            guard_speed: 1.5,
            body_radius: 0.35,
            dodge_speed: 7.0,
            dodge_steps: 12,
            dodge_safe_steps: 8,
            dodge_stamina: 20.0,
            stagger_steps: 12,
            turn_rate: 720.0,
            target_stickiness: 1.0,
            guard_arc_deg: 120.0,
            guard_regen: 20.0,
            guard_regen_delay: 60,
            stamina_regen: 18.0,
            stamina_regen_delay: 30,
            broken_steps: 60,
            broken_damage_mult: 2.0,
            guard_after_break: 0.5,
            stagger_threshold: 0.20,
            press_memory_steps: 10,
            pin_steps: 60,
            knockback_distance: 1.5,
            knockback_steps: 10,
            pin_immune_steps: 90,
            quick: AttackTuning {
                windup: 14,
                active: 3,
                recovery: 16,
                reach: 1.6,
                arc_deg: 70.0,
                guard_damage: 25.0,
                health_damage: 25.0,
                stamina: 12.0,
                max_targets: 1,
                splash_share: 1.0,
                splash_radius: 99.0,
                block_recoil: 8,
                block_stagger: 0,
            },
            heavy: AttackTuning {
                windup: 42,
                active: 4,
                recovery: 26,
                reach: 1.8,
                arc_deg: 90.0,
                guard_damage: 60.0,
                health_damage: 50.0,
                stamina: 25.0,
                max_targets: 3,
                splash_share: 1.0,
                splash_radius: 99.0,
                block_recoil: 0,
                block_stagger: 24,
            },
            shove: AttackTuning {
                windup: 10,
                active: 3,
                recovery: 20,
                reach: 1.0,
                arc_deg: 70.0,
                guard_damage: 0.0,
                health_damage: 0.0,
                stamina: 15.0,
                max_targets: 1,
                splash_share: 1.0,
                splash_radius: 99.0,
                block_recoil: 0,
                block_stagger: 0,
            },
            friendly_damage: 0.5,
            arrow_knockback: 0.3,
            arrow_slow_speed: 0.6,
            arrow_slow_steps: 60,
            arrow_vs_guard_mult: 1.0,
            guard_raise_stamina: 2.0,
            guard_hold_drain: 4.0,
            guard_block_stamina: 3.0,
            guard_perfect_steps: 20,
            guard_recovery_steps: 18,
            guard_exhausted_steps: 36,
            guard_arrow_arc_share: 0.65,
            arrow_replenish_floor: 4,
            arrow_replenish_steps: 360,
            arrow_replenish_total: 6,
            multishot_count: 1,
            multishot_spread: 0.06,
            classes: default_classes(),
            nerve: default_nerve(),
            engagement: default_engagement(),
            // The M5 ground rules, on: a blocked quick costs 5 breath,
            // a blocked heavy 12; backwards is half speed; above 70% of
            // own walk speed neither pool recovers.
            blocked_quick_stamina: 5.0,
            blocked_heavy_stamina: 12.0,
            backward_speed_share: 0.5,
            recovery_max_speed_share: 0.7,
            verbs: crate::combat::VerbTuning::default(),
            aura: crate::stats::aura::AuraTuning::default(),
            execution: ExecutionTuning::default(),
            orders: OrdersTuning::default(),
            archery: ArcheryTuning::default(),
            gate: GateTuning::default(),
            terrain: default_terrain(),
        }
    }
}

impl Tuning {
    /// Reads and validates a tuning file's text. The error says what is wrong.
    pub fn from_ron(text: &str) -> Result<Tuning, String> {
        // RON gives a line and column; the line itself says which number is wrong.
        let tuning: Tuning = ron::from_str(text).map_err(|e| {
            let line = text.lines().nth(e.span.start.line.saturating_sub(1));
            format!("tuning: {e}, in line `{}`", line.unwrap_or_default().trim())
        })?;
        tuning.validate()?;
        Ok(tuning)
    }

    #[expect(
        clippy::expect_used,
        reason = "writing a struct of plain numbers to a string has nothing that can fail"
    )]
    pub fn to_ron(&self) -> String {
        // The same line endings on every machine.
        let layout = PrettyConfig::new().new_line("\n");
        ron::ser::to_string_pretty(self, layout).expect("tuning serializes")
    }

    /// Refuses a value outside its field's range, a heavy no slower or cheaper than a quick,
    /// or an action costing more stamina than anyone has.
    pub fn validate(&self) -> Result<(), String> {
        for field in &FIELDS {
            let value = (field.get)(self);
            // NaN is inside no range, so this refuses it too.
            if !(field.min..=field.max).contains(&value) {
                return Err(format!(
                    "tuning: {} is {value}, but must be from {} to {}",
                    field.name, field.min, field.max
                ));
            }
        }
        if self.heavy.windup <= self.quick.windup {
            return Err(format!(
                "tuning: heavy.windup is {}, but must be longer than quick.windup ({})",
                self.heavy.windup, self.quick.windup
            ));
        }
        // A quick held into a heavy pays the difference, which must not be a refund.
        if self.heavy.stamina < self.quick.stamina {
            return Err(format!(
                "tuning: heavy.stamina is {}, but must be at least quick.stamina ({})",
                self.heavy.stamina, self.quick.stamina
            ));
        }
        self.verbs.validate()?;
        self.aura.validate()?;
        self.execution.validate()?;
        self.orders.validate()?;
        self.archery.validate()?;
        self.gate.validate()?;
        self.terrain.validate()?;
        for (name, cost) in [
            ("quick.stamina", self.quick.stamina),
            ("verbs.dash_stamina", self.verbs.dash_stamina),
            ("verbs.brace_stamina", self.verbs.brace_stamina),
            ("verbs.lane_stamina", self.verbs.lane_stamina),
            ("heavy.stamina", self.heavy.stamina),
            ("shove.stamina", self.shove.stamina),
            ("dodge_stamina", self.dodge_stamina),
        ] {
            if cost > self.max_stamina {
                return Err(format!(
                    "tuning: {name} is {cost}, but must be at most max_stamina ({})",
                    self.max_stamina
                ));
            }
        }
        Ok(())
    }

    /// Steps a knock takes. No step is longer than a body's radius, so that no knock
    /// jumps past whoever stands behind.
    pub(crate) fn knock_steps(&self) -> u16 {
        let needed = (self.knockback_distance / self.body_radius).ceil();
        self.knockback_steps.max(to_count(needed))
    }

    /// Every number, in the order of the file.
    pub fn fields() -> &'static [Field] {
        &FIELDS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        let defaults = Tuning::default();
        assert_eq!(Tuning::from_ron(&defaults.to_ron()).unwrap(), defaults);
        let mut tuned = Tuning {
            walk_speed: 2.3,
            ..Tuning::default()
        };
        tuned.heavy.windup = 51;
        assert_eq!(Tuning::from_ron(&tuned.to_ron()).unwrap(), tuned);
    }

    #[test]
    fn shipped_file_matches_defaults() {
        assert_eq!(
            Tuning::from_ron(include_str!("../../../../content/tuning.ron")).unwrap(),
            Tuning::default()
        );
    }

    #[test]
    fn malformed_file_is_an_error_not_a_panic() {
        assert!(Tuning::from_ron("(max_health: ").is_err());
    }

    #[test]
    fn a_misspelled_field_is_an_error() {
        let text = Tuning::default()
            .to_ron()
            .replacen("(", "(walk_sped: 9.0,", 1);
        assert!(Tuning::from_ron(&text).unwrap_err().contains("walk_sped"));
    }

    #[test]
    fn a_loaded_file_is_validated() {
        let t = Tuning {
            walk_speed: -1.0,
            ..Tuning::default()
        };
        let error = Tuning::from_ron(&t.to_ron()).unwrap_err();
        assert!(error.contains("walk_speed"), "{error}");
    }

    #[test]
    fn impossible_value_names_the_field() {
        let t = Tuning {
            walk_speed: -1.0,
            ..Tuning::default()
        };
        assert!(t.validate().unwrap_err().contains("walk_speed"));
    }

    #[test]
    fn a_value_that_is_not_a_number_is_refused() {
        let mut t = Tuning::default();
        t.quick.reach = f32::NAN;
        assert!(t.validate().unwrap_err().contains("quick.reach"));
    }

    #[test]
    fn a_heavy_no_slower_than_a_quick_is_refused() {
        let mut t = Tuning::default();
        t.heavy.windup = t.quick.windup;
        assert!(t.validate().unwrap_err().contains("heavy.windup"));
    }

    #[test]
    fn a_heavy_cheaper_than_a_quick_is_refused() {
        let mut t = Tuning::default();
        t.heavy.stamina = t.quick.stamina - 1.0;
        assert!(t.validate().unwrap_err().contains("heavy.stamina"));
    }

    #[test]
    fn a_cost_no_one_can_pay_is_refused() {
        let max = Tuning::default().max_stamina;
        for name in [
            "quick.stamina",
            "heavy.stamina",
            "shove.stamina",
            "dodge_stamina",
        ] {
            let mut t = Tuning {
                max_stamina: max / 2.0,
                ..Tuning::default()
            };
            let field = Tuning::fields().iter().find(|f| f.name == name).unwrap();
            (field.set)(&mut t, max);
            // A heavy may not be cheaper than a quick, which is another refusal.
            if name == "quick.stamina" {
                t.heavy.stamina = max;
            }
            let error = t.validate().unwrap_err();
            assert!(error.contains(name), "{error}");
        }
    }

    #[test]
    fn a_value_of_the_wrong_kind_names_the_field() {
        for bad in ["-1", "1.5", "70000"] {
            let text = Tuning::default().to_ron().replacen(
                "dodge_steps: 12",
                &format!("dodge_steps: {bad}"),
                1,
            );
            let error = Tuning::from_ron(&text).unwrap_err();
            assert!(error.contains("dodge_steps"), "{bad}: {error}");
        }
    }

    #[test]
    fn every_field_default_is_inside_its_slider_range() {
        let t = Tuning::default();
        for f in Tuning::fields() {
            let v = (f.get)(&t);
            assert!(v >= f.min && v <= f.max, "{}", f.name);
        }
    }

    #[test]
    fn every_number_in_the_file_has_its_own_field() {
        let before = Tuning::default().to_ron();
        // Aura recipes carry end-condition lists and a banner flag
        // beside their numbers; those lines are not numbers and have
        // no field. Every numeric line does.
        let numbers = before
            .lines()
            .filter(|line| {
                line.split_once(':').is_some_and(|(_, value)| {
                    value.trim().trim_end_matches(',').parse::<f32>().is_ok()
                })
            })
            .count();
        assert_eq!(Tuning::fields().len(), numbers);

        let mut changed_lines = Vec::new();
        for f in Tuning::fields() {
            let mut t = Tuning::default();
            let new = if (f.get)(&t) < f.max { f.max } else { f.min };
            (f.set)(&mut t, new);
            assert_eq!((f.get)(&t), new, "{}", f.name);
            let after = t.to_ron();
            let changed: Vec<usize> = before
                .lines()
                .zip(after.lines())
                .enumerate()
                .filter(|(_, (a, b))| a != b)
                .map(|(i, _)| i)
                .collect();
            assert_eq!(changed.len(), 1, "{}", f.name);
            let key = f.name.rsplit('.').next().unwrap();
            let line = after.lines().nth(changed[0]).unwrap().trim();
            assert!(
                line.starts_with(&format!("{key}:")),
                "{} set {line}",
                f.name
            );
            changed_lines.push(changed[0]);
        }
        changed_lines.sort_unstable();
        changed_lines.dedup();
        assert_eq!(changed_lines.len(), Tuning::fields().len());
    }

    #[test]
    fn setting_a_step_count_rounds_it() {
        let mut t = Tuning::default();
        let windup = Tuning::fields()
            .iter()
            .find(|f| f.name == "quick.windup")
            .unwrap();
        (windup.set)(&mut t, 19.6);
        assert_eq!(t.quick.windup, 20);
    }
}
