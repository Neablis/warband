//! Skill choices as data. Archer paths spend the same points on opposite
//! resources: Deadeye buys stillness, hold and one enormous arrow;
//! Skirmisher buys rate, movement and stamina rhythm. Synergy is within a
//! path, so a hybrid pays full price for parts that do not compound.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Skill {
    SteadyHands,
    QuickFingers,
    PiercingShot,
    MovingDraw,
    Patience,
    Rhythm,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArcherPath {
    None,
    Deadeye,
    Skirmisher,
    Hybrid,
}

#[derive(Clone, Copy, Debug)]
pub struct SkillData {
    pub skill: Skill,
    pub name: &'static str,
    pub tier_level: u8,
    pub points: f32,
    pub path: ArcherPath,
}

pub const SKILLS: [SkillData; 6] = [
    SkillData {
        skill: Skill::SteadyHands,
        name: "Steady Hands",
        tier_level: 3,
        points: 1.08,
        path: ArcherPath::Deadeye,
    },
    SkillData {
        skill: Skill::QuickFingers,
        name: "Quick Fingers",
        tier_level: 3,
        points: 1.08,
        path: ArcherPath::Skirmisher,
    },
    SkillData {
        skill: Skill::PiercingShot,
        name: "Piercing Shot",
        tier_level: 5,
        points: 1.12,
        path: ArcherPath::Deadeye,
    },
    SkillData {
        skill: Skill::MovingDraw,
        name: "Moving Draw",
        tier_level: 5,
        points: 1.12,
        path: ArcherPath::Skirmisher,
    },
    SkillData {
        skill: Skill::Patience,
        name: "Patience",
        tier_level: 7,
        points: 1.15,
        path: ArcherPath::Deadeye,
    },
    SkillData {
        skill: Skill::Rhythm,
        name: "Rhythm",
        tier_level: 7,
        points: 1.15,
        path: ArcherPath::Skirmisher,
    },
];

impl Skill {
    pub fn data(self) -> &'static SkillData {
        &SKILLS[self as usize]
    }
    pub fn from_name(name: &str) -> Option<Skill> {
        SKILLS
            .iter()
            .find(|d| d.name == name || format!("{:?}", d.skill) == name)
            .map(|d| d.skill)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ArcherProfile {
    pub path: ArcherPath,
    pub draw_steps: u16,
    pub recover_steps: u16,
    pub full_damage_mult: f32,
    /// Damage share at zero draw; partial value rises to full.
    pub partial_floor: f32,
    pub hold_drain_per_step: f32,
    pub move_draw_share: f32,
    pub arrows: u16,
    /// Share of a stopping guard's arrow that reaches health.
    pub pierce_share: f32,
    pub stamina_refund_on_hit: f32,
    pub spread_mult: f32,
    /// Multiplier on the arcing scatter circle: the late-game accuracy
    /// upgrade. Deadeye's far circle stays tight; Skirmisher's is loose.
    pub arc_scatter_mult: f32,
    /// Steps for the arc ring to sweep minimum to maximum range.
    pub arc_sweep_steps: u16,
    pub synergy: f32,
    points: f32,
}

impl ArcherProfile {
    pub fn points(&self) -> f32 {
        self.points
    }
    pub fn has(&self, _skill: Skill) -> bool {
        false
    }
}

pub fn profile(skills: &[Skill], level: u8) -> ArcherProfile {
    let active: Vec<Skill> = skills
        .iter()
        .copied()
        .filter(|s| level >= s.data().tier_level)
        .collect();
    let dead = active
        .iter()
        .filter(|s| s.data().path == ArcherPath::Deadeye)
        .count();
    let skir = active
        .iter()
        .filter(|s| s.data().path == ArcherPath::Skirmisher)
        .count();
    let path = match (dead, skir) {
        (0, 0) => ArcherPath::None,
        (_, 0) => ArcherPath::Deadeye,
        (0, _) => ArcherPath::Skirmisher,
        _ => ArcherPath::Hybrid,
    };
    let focused = dead.max(skir);
    let synergy = if path == ArcherPath::Hybrid {
        0.82
    } else {
        1.0 + 0.08 * focused.saturating_sub(1) as f32
    };
    let mut p = ArcherProfile {
        path,
        draw_steps: 75,
        recover_steps: 75,
        full_damage_mult: 1.0,
        partial_floor: 0.35,
        hold_drain_per_step: 0.22,
        move_draw_share: 0.18,
        arrows: 20,
        pierce_share: 0.0,
        stamina_refund_on_hit: 0.0,
        spread_mult: 1.0,
        arc_scatter_mult: 1.0,
        arc_sweep_steps: 150,
        synergy,
        points: active
            .iter()
            .map(|s| s.data().points)
            .product::<f32>()
            .max(1.0),
    };
    for skill in skills.iter().filter(|s| level >= s.data().tier_level) {
        match skill {
            Skill::SteadyHands => {
                p.hold_drain_per_step *= 0.35;
                p.spread_mult *= 0.18;
                p.arc_scatter_mult *= 0.45;
                p.arc_sweep_steps = 165;
                p.draw_steps = 72;
            }
            Skill::QuickFingers => {
                p.partial_floor = 0.68;
                p.draw_steps = 52;
                p.recover_steps = 46;
                p.full_damage_mult *= 0.58;
                p.arc_scatter_mult *= 1.15;
                p.arc_sweep_steps = 105;
            }
            Skill::PiercingShot => {
                p.pierce_share = 0.55;
                p.full_damage_mult *= 1.65;
                p.draw_steps = p.draw_steps.max(78);
                p.arrows = 12;
                p.move_draw_share = 0.08;
            }
            Skill::MovingDraw => {
                p.move_draw_share = 0.78;
                p.arc_sweep_steps = p.arc_sweep_steps.min(90);
                p.draw_steps = p.draw_steps.min(42);
                p.recover_steps = p.recover_steps.min(30);
                p.full_damage_mult *= 0.82;
            }
            Skill::Patience => {
                p.full_damage_mult *= 1.9;
                p.hold_drain_per_step *= 0.45;
                p.arc_scatter_mult *= 0.7;
                p.arc_sweep_steps = p.arc_sweep_steps.max(180);
                p.arrows = 8;
                p.recover_steps = 58;
            }
            Skill::Rhythm => {
                p.stamina_refund_on_hit = 9.0;
                p.recover_steps = 34;
                p.arrows = 40;
                p.full_damage_mult *= 0.9;
            }
        }
    }
    if path == ArcherPath::Hybrid {
        // Anti-synergy: stillness kit and movement kit fight each other.
        p.full_damage_mult *= 0.88;
        p.recover_steps = (f32::from(p.recover_steps) * 1.18) as u16;
    } else {
        p.full_damage_mult *= synergy;
    }
    p
}

pub fn validate(skills: &[Skill], level: u8) -> Result<(), String> {
    let mut tiers = [false; 3];
    for skill in skills {
        let d = skill.data();
        if level < d.tier_level {
            return Err(format!("{} needs level {}", d.name, d.tier_level));
        }
        let i = match d.tier_level {
            3 => 0,
            5 => 1,
            _ => 2,
        };
        if tiers[i] {
            return Err(format!("two level {} choices", d.tier_level));
        }
        tiers[i] = true;
    }
    Ok(())
}
