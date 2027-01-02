//! The character sheet and examine panel as text: the sandbox draws
//! these lines, the words and sums live here where they are tested
//! without a window.

use super::{StatField, StatModifier};
use crate::fighter::Fighter;
use crate::tuning::Tuning;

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
            "draw {}  aim {}  refire {}  targeting {}  reaction {}  spread x{:.2}  arc x{:.2}",
            d.draw_steps,
            d.aim_steps,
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
    /// 0..1 of the 1..30 scale, for a bar. A higher score fills it.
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
        fill: (f32::from(score) / 30.0).min(1.0),
        moves,
    };
    let skills = if f.skills.is_empty() {
        "no skills".to_owned()
    } else {
        f.skills
            .iter()
            .filter_map(|&id| tuning.library.skills.get(id))
            .map(|s| s.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    };
    // Reference opponents at level 1 under this tuning, for translations.
    let shield_guard = tuning.classes.shield.guard * tuning.max_guard / 100.0;
    let warrior_quick = tuning.classes.warrior.quick_health * tuning.quick.health_damage / 25.0;
    let warrior_heavy_guard = tuning.classes.warrior.heavy_guard * tuning.heavy.guard_damage / 60.0;
    let bow = tuning.bow(f.troop);
    // The fully aimed sizes, unpressed: the cone, and the circle 25 m out.
    let full_cone = tuning.archery.aim.full_cone * d.flat_spread_mult;
    let circle_25 = bow.map_or(0.0, |b| {
        b.scatter_at_30 * d.arc_scatter_mult * tuning.archery.arc_scatter_mult * 25.0 / 30.0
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
            proxy("STR", a.str_, "melee damage"),
            proxy("DEX", a.dex, "arrow damage, blow, draw and reload speed"),
            proxy("CON", a.con, "health, guard"),
            proxy("INT", a.int, "nothing yet"),
            proxy("WIS", a.wis, "nothing yet"),
            proxy("CHA", a.cha, "nerve, aura, command radius"),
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
                            format!("full aim in {}", seconds(d.aim_steps)),
                            format!(
                                "a {full_cone:.1}° cone; arcing shots land in a {circle_25:.1} m circle at 25 m"
                            ),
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
