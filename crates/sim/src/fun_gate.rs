//! M6 part 7: the agency gate's measuring arms. One scripted fight
//! runner that can set an ablation, a seat, a scripted commander, order
//! spam, a naive baseline and hand placement, all on the same seeds, so
//! the gate table compares arms and not anecdotes. Numbers here are
//! proxies beside Mitchell's playtest; nothing here ticks his boxes.
//! Every bar and cadence is a `gate.*` tuning row.

use crate::command::Command;
use crate::company::SquadOrder;
use crate::driver::Driver;
use crate::fight::{self, FightResult};
use crate::fighter::{FighterId, Side, Stance};
use crate::scenario::Scenario;
use crate::scenario_file::ScenarioFile;
use crate::trace::{StepView, Trace};
use crate::troops::TroopKind;
use crate::tuning::Tuning;
use crate::world::World;

pub use super::gate_swap::{per_minute, phase_agency, preset_anchor, source_swap_max_diff};
use super::{Facts, facts};

/// Whose minute is measured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seat {
    Warrior,
    Shield,
    Archer,
    /// Above the fight: a scripted commander issuing squad orders at
    /// the gate cadence; the measured soldier is the first blue.
    Command,
}

impl Seat {
    pub fn name(self) -> &'static str {
        match self {
            Seat::Warrior => "warrior",
            Seat::Shield => "shield",
            Seat::Archer => "archer",
            Seat::Command => "command",
        }
    }
    fn kind(self) -> Option<TroopKind> {
        match self {
            Seat::Warrior => Some(TroopKind::Warrior),
            Seat::Shield => Some(TroopKind::Shield),
            Seat::Archer => Some(TroopKind::Archer),
            Seat::Command => None,
        }
    }
}

/// One measuring arm. Exactly one thing differs from `AllOn` per arm.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arm {
    AllOn,
    AdoptionOff,
    PolicyOff,
    FormationOff,
    AuraOff,
    /// Sources stand, their channels are neutral: presence without field.
    SourcePresentFieldZeroed,
    /// Blue shields only face and guard; no orders, no execution.
    NaiveBaseline,
    /// Re-issue alternating orders at the spam cadence.
    OrderSpam,
    /// Re-issue at the committed cadence.
    CommittedOrders,
    /// The scenario as shipped: the preset placement.
    PresetPlacement,
    /// Scripted hand placement: shields forward, archers back,
    /// warriors out, by the `gate.hand_*` rows.
    HandPlacement,
    /// Rookies alone: every blue level 1, no aura source among them.
    RookiesAlone,
    /// Rookies with one veteran source standing among them.
    RookiesWithSource,
    /// Every blue a veteran.
    AllVeterans,
}

impl Arm {
    pub fn name(self) -> &'static str {
        match self {
            Arm::AllOn => "all-on",
            Arm::AdoptionOff => "adoption-off",
            Arm::PolicyOff => "policy-off",
            Arm::FormationOff => "formation-off",
            Arm::AuraOff => "aura-off",
            Arm::SourcePresentFieldZeroed => "source-present-field-zeroed",
            Arm::NaiveBaseline => "naive-baseline",
            Arm::OrderSpam => "order-spam",
            Arm::CommittedOrders => "committed-orders",
            Arm::PresetPlacement => "preset-placement",
            Arm::HandPlacement => "hand-placement",
            Arm::RookiesAlone => "rookies-alone",
            Arm::RookiesWithSource => "rookies-with-source",
            Arm::AllVeterans => "all-veterans",
        }
    }
    /// The ablation arms the gate table always runs.
    pub const ABLATIONS: [Arm; 6] = [
        Arm::AllOn,
        Arm::AdoptionOff,
        Arm::PolicyOff,
        Arm::FormationOff,
        Arm::AuraOff,
        Arm::SourcePresentFieldZeroed,
    ];
}

/// What one arm over its seeds gives the gate table.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ArmResult {
    pub fights: u32,
    /// Blue win rate, draw half.
    pub win_rate: f64,
    pub win_low: f64,
    pub win_high: f64,
    /// Blue dead share and casualty exchange (red dead per blue dead).
    pub blue_dead_share: f64,
    pub exchange: f64,
    pub median_seconds: f64,
    /// Mean executed order changes per blue squad per fight.
    pub executed_order_changes: f64,
    /// Order latency ticks the scripted commander actually paid, mean.
    pub order_latency_ticks: f64,
    pub facts: Facts,
}

fn seat_fighter(scenario: &Scenario, seat: Seat) -> Option<FighterId> {
    let blue = scenario
        .spawns
        .iter()
        .enumerate()
        .filter(|(_, s)| s.side == Side::Blue);
    let at = match seat.kind() {
        Some(kind) => blue
            .clone()
            .find(|(_, s)| s.troop == kind)
            .map(|(i, _)| i)
            .or_else(|| blue.map(|(i, _)| i).next()),
        None => scenario
            .player
            .filter(|&i| scenario.spawns.get(i).is_some_and(|s| s.side == Side::Blue))
            .or_else(|| blue.map(|(i, _)| i).next()),
    }?;
    u32::try_from(at).ok().map(FighterId)
}

fn prepare(scenario: &mut Scenario, tuning: &mut Tuning, arm: Arm) {
    match arm {
        Arm::SourcePresentFieldZeroed => {
            let mut sourced = false;
            for spawn in &mut scenario.spawns {
                if spawn.side == Side::Blue {
                    spawn.level = if sourced { 1 } else { 9 };
                    sourced = true;
                }
            }
            let neutral = crate::company::AuraChannels::NEUTRAL;
            tuning.aura.charisma.channels = neutral;
            tuning.aura.level.channels = neutral;
            tuning.aura.item.channels = neutral;
            for (_, recipe) in &mut tuning.aura.skills {
                recipe.channels = neutral;
            }
        }
        Arm::NaiveBaseline => {
            for spawn in &mut scenario.spawns {
                if spawn.side == Side::Blue {
                    spawn.stands = spawn.troop == TroopKind::Shield;
                    spawn.order = None;
                }
            }
        }
        Arm::HandPlacement => {
            let gate = tuning.gate;
            for spawn in &mut scenario.spawns {
                if spawn.side != Side::Blue {
                    continue;
                }
                match spawn.troop {
                    TroopKind::Shield => spawn.pos.x += gate.hand_shield_forward_metres,
                    TroopKind::Archer => spawn.pos.x -= gate.hand_archer_back_metres,
                    TroopKind::Warrior => {
                        let out = if spawn.pos.y < 0.0 { -1.0 } else { 1.0 };
                        spawn.pos.y += gate.hand_warrior_out_metres * out;
                    }
                }
            }
        }
        Arm::RookiesAlone => {
            for spawn in &mut scenario.spawns {
                if spawn.side == Side::Blue {
                    spawn.level = 1;
                }
            }
        }
        // Aura arms carry a source, or there is no field to ablate:
        // the shipped compositions are all rookies with no source.
        Arm::AuraOff | Arm::RookiesWithSource => {
            let mut sourced = false;
            for spawn in &mut scenario.spawns {
                if spawn.side == Side::Blue {
                    spawn.level = if sourced { 1 } else { 9 };
                    sourced = true;
                }
            }
        }
        Arm::AllVeterans => {
            for spawn in &mut scenario.spawns {
                if spawn.side == Side::Blue {
                    spawn.level = 9;
                }
            }
        }
        _ => {}
    }
}

/// One fight of one arm. The scripted commander (command seat, spam and
/// committed arms) and the adoption report (soldier seats) are the same
/// script in every arm; only the arm's one difference changes.
pub fn run_one(
    file: &ScenarioFile,
    tuning: &Tuning,
    seed: u64,
    arm: Arm,
    seat: Seat,
) -> (FightResult, Trace, f64, f64) {
    let mut scenario = file.expand(seed);
    let mut tuning = tuning.clone();
    prepare(&mut scenario, &mut tuning, arm);
    let watched = seat_fighter(&scenario, seat);
    scenario.player = watched.and_then(|id| usize::try_from(id.0).ok());
    let mut world = World::new(&scenario, tuning.clone(), seed);
    match arm {
        Arm::AdoptionOff => world.ablations.adoption = false,
        Arm::PolicyOff => world.ablations.policy = false,
        Arm::FormationOff => world.ablations.formation = false,
        Arm::AuraOff => world.ablations.aura = false,
        _ => {}
    }
    let blue_squads: Vec<_> = world
        .squads()
        .iter()
        .filter(|s| s.side == Side::Blue)
        .map(|s| s.id)
        .collect();
    // A non-Nearest policy stands in every arm, or policy-off and
    // adoption have nothing to differ from.
    for squad in &blue_squads {
        world.set_target_policy(*squad, crate::company::TargetPolicy::Weakest);
    }
    let mut driver = Driver::new(&world, seed);
    let mut trace = Trace::default();
    let groups = file.group_of_each();
    let group_refs: Vec<&str> = groups.clone();
    trace.observe(&StepView {
        world: &world,
        events: &[],
        player: watched,
        command: Command::default(),
        groups: &group_refs,
    });
    let cadence = match arm {
        Arm::OrderSpam => tuning.gate.spam_cadence_ticks,
        Arm::CommittedOrders => tuning.gate.committed_cadence_ticks,
        _ => tuning.gate.script_cadence_ticks,
    }
    .max(1);
    let commanding = arm != Arm::NaiveBaseline
        && (seat == Seat::Command || matches!(arm, Arm::OrderSpam | Arm::CommittedOrders));
    let mut events = Vec::new();
    let mut last_blow = 0u32;
    let mut scripted = 0u32;
    let mut latency_sum = 0f64;
    let mut latency_count = 0f64;
    while !world.is_over() && world.tick < fight::MAX_STEPS {
        if scenario.stalemate_draw && world.tick - last_blow >= 20 * 60 && world.tick > 0 {
            break;
        }
        let mut latency = (latency_sum, latency_count);
        let synthetic = script_tick(
            &mut world,
            arm,
            commanding,
            watched,
            &blue_squads,
            cadence,
            &mut scripted,
            &mut latency,
        );
        (latency_sum, latency_count) = latency;
        events.clear();
        let chosen = driver.step_watched(&mut world, watched, &mut events);
        if events.iter().any(|e| {
            matches!(
                e,
                crate::combat::Event::Hurt { .. } | crate::combat::Event::Fell { .. }
            )
        }) {
            last_blow = world.tick;
        }
        // The trace reads the seat's command; a scripted command action
        // rides on it so command/override counts see the script.
        let mut command = chosen;
        if synthetic.squad_order.is_some() {
            command.squad_order = synthetic.squad_order;
        }
        if synthetic.adopt_target.is_some() {
            command.adopt_target = synthetic.adopt_target;
        }
        trace.observe(&StepView {
            world: &world,
            events: &events,
            player: watched,
            command,
            groups: &group_refs,
        });
    }
    let standing = [Side::Blue, Side::Red].map(|side| {
        world
            .fighters
            .iter()
            .filter(|f| f.side == side && f.stance != Stance::Down)
            .count() as u32
    });
    let result = FightResult {
        winner: world.winner(),
        draw: None,
        steps: world.tick,
        standing,
        state_hash: world.state_hash(),
    };
    let executed = if blue_squads.is_empty() {
        0.0
    } else {
        blue_squads
            .iter()
            .map(|s| f64::from(world.executed_order_changes(*s)))
            .sum::<f64>()
            / blue_squads.len() as f64
    };
    let latency = if latency_count > 0.0 {
        latency_sum / latency_count
    } else {
        0.0
    };
    (result, trace, executed, latency)
}

#[allow(clippy::too_many_arguments)]
fn script_tick(
    world: &mut World,
    arm: Arm,
    commanding: bool,
    watched: Option<FighterId>,
    blue_squads: &[crate::company::SquadId],
    cadence: u32,
    scripted: &mut u32,
    latency: &mut (f64, f64),
) -> Command {
    let mut synthetic = Command::default();
    if world.tick > 0 && world.tick.is_multiple_of(cadence) {
        *scripted = scripted.saturating_add(1);
        if commanding {
            // Spam/committed alternate advance and hold. The plain
            // command seat decides once (advance) and then lets
            // commitment stand: useful actions, not clicking.
            let order = if matches!(arm, Arm::OrderSpam | Arm::CommittedOrders) {
                if scripted.is_multiple_of(2) {
                    SquadOrder::HoldRank
                } else {
                    SquadOrder::Advance
                }
            } else {
                SquadOrder::Advance
            };
            if !matches!(arm, Arm::OrderSpam | Arm::CommittedOrders) && *scripted > 1 {
                // No further order: the decision stands.
            } else {
                for squad in blue_squads {
                    let before = world.squad(*squad).map(|s| s.commitment_until);
                    if world.issue_squad_order(*squad, order) {
                        synthetic.squad_order = Some((*squad, order));
                        if let (Some(_), Some(s)) = (before, world.squad(*squad))
                            && s.issued_tick == world.tick
                        {
                            latency.0 += f64::from(s.commitment_until - s.issued_tick);
                            latency.1 += 1.0;
                        }
                    }
                }
            }
        } else if let Some(me) = watched {
            // The possessed soldier's chosen target, reported as
            // fact for the squad to account for (adoption on) or
            // dropped (adoption off): the ablation's whole point.
            let own = world.fighters.iter().find(|f| f.id == me);
            if let Some(own) = own.filter(|f| f.stance != Stance::Down) {
                let target = world
                    .fighters
                    .iter()
                    .filter(|f| f.side != own.side && f.stance != Stance::Down)
                    .min_by(|a, b| own.pos.distance(a.pos).total_cmp(&own.pos.distance(b.pos)))
                    .map(|f| f.id);
                if let Some(target) = target {
                    world.adopt_fact(me, target);
                    synthetic.adopt_target = Some(target);
                    synthetic.verb = Some(crate::company::Verb::PersonalShot {
                        target: Some(target),
                        arcing: false,
                    });
                }
            }
        }
    }
    synthetic
}

/// One arm over `count` seeds from `first_seed`.
pub fn run_arm(
    file: &ScenarioFile,
    tuning: &Tuning,
    first_seed: u64,
    count: u32,
    arm: Arm,
    seat: Seat,
) -> ArmResult {
    let mut wins = 0f64;
    let mut blue_down = 0f64;
    let mut blue_all = 0f64;
    let mut red_down = 0f64;
    let mut seconds: Vec<f64> = Vec::new();
    let mut executed = 0f64;
    let mut latency = 0f64;
    let mut latency_fights = 0f64;
    let mut pooled = Facts::default();
    for i in 0..count {
        let seed = first_seed.wrapping_add(u64::from(i));
        let (result, trace, exec, lat) = run_one(file, tuning, seed, arm, seat);
        wins += match result.winner {
            Some(Side::Blue) => 1.0,
            Some(Side::Red) => 0.0,
            None => 0.5,
        };
        for entrant in &trace.fighters {
            if entrant.absent {
                continue;
            }
            if entrant.side == Side::Blue {
                blue_all += 1.0;
            }
        }
        let down = |side: Side| {
            trace
                .events
                .iter()
                .filter(|t| {
                    matches!(t.event, crate::combat::Event::Fell { who, .. }
                        if trace.fighters.get(usize::try_from(who.0).unwrap_or(usize::MAX))
                            .is_some_and(|f| f.side == side))
                })
                .count() as f64
        };
        blue_down += down(Side::Blue);
        red_down += down(Side::Red);
        seconds.push(f64::from(result.steps) / 60.0);
        executed += exec;
        if lat > 0.0 {
            latency += lat;
            latency_fights += 1.0;
        }
        let f = facts(&trace, &result, Side::Blue, tuning);
        pool(&mut pooled, &f);
    }
    let n = f64::from(count.max(1));
    seconds.sort_unstable_by(f64::total_cmp);
    let median = seconds.get(seconds.len() / 2).copied().unwrap_or(0.0);
    let (low, high) = fight::wilson(wins.round() as u32, count).unwrap_or((0.0, 1.0));
    ArmResult {
        fights: count,
        win_rate: wins / n,
        win_low: low,
        win_high: high,
        blue_dead_share: if blue_all > 0.0 {
            blue_down / blue_all
        } else {
            0.0
        },
        exchange: if blue_down > 0.0 {
            red_down / blue_down
        } else {
            red_down
        },
        median_seconds: median,
        executed_order_changes: executed / n,
        order_latency_ticks: if latency_fights > 0.0 {
            latency / latency_fights
        } else {
            0.0
        },
        facts: pooled,
    }
}

fn pool(into: &mut Facts, f: &Facts) {
    into.present |= f.present;
    into.live += f.live;
    into.dead += f.dead;
    into.contact_steps += f.contact_steps;
    for i in 0..5 {
        into.actions[i] += f.actions[i];
    }
    into.mop_up += f.mop_up;
    into.longest_lull = into.longest_lull.max(f.longest_lull);
    into.outcome += f.outcome;
    into.margin += f.margin;
    into.moments += f.moments;
    into.openings += f.openings;
    into.used += f.used;
    into.created += f.created;
    into.caddied += f.caddied;
    into.kills += f.kills;
    into.kills_on_openings += f.kills_on_openings;
    into.deaths += f.deaths;
    into.unseen_deaths += f.unseen_deaths;
    into.burst_deaths += f.burst_deaths;
    into.damage += f.damage;
    into.unseen_damage += f.unseen_damage;
    into.own_damage += f.own_damage;
    into.warned += f.warned;
    into.warned_steps += f.warned_steps;
    into.too_tired += f.too_tired;
    into.still += f.still;
    into.verb_switches += f.verb_switches;
    into.spread_sum += f.spread_sum;
    into.spread_samples += f.spread_samples;
    into.ally_damage += f.ally_damage;
    into.ally_damage_top += f.ally_damage_top;
    into.command_actions += f.command_actions;
    into.overrides += f.overrides;
    into.adoptions += f.adoptions;
    for i in 0..3 {
        into.phase_agency[i] += f.phase_agency[i];
        into.phase_live[i] += f.phase_live[i];
        into.phase_ticks[i] += f.phase_ticks[i];
    }
    into.steps += f.steps;
    into.raw_damage += f.raw_damage;
    into.capped_damage += f.capped_damage;
    into.ally_arrow_damage += f.ally_arrow_damage;
    into.ally_arrow_on_adopted += f.ally_arrow_on_adopted;
    into.has_adopted |= f.has_adopted;
    into.aura_latency_sum += f.aura_latency_sum;
    into.aura_correction_sum += f.aura_correction_sum;
    into.aura_samples += f.aura_samples;
}
