//! The whole battle, not one fighter: how even it was, what each side got for the
//! points it brought, and what was odd about it. It gives no verdict on fun.
//!
//! "Output" is the points of enemy a fighter took down, with damage counted as a
//! share of the victim's health and so of the victim's points. "Return" is output
//! over the points brought.
//!
//! # What counts as odd
//!
//! A check must hold up when nothing is wrong: in mirror matches the whole report
//! raises a false alarm in about 5% of runs at most, however many fights it has.
//! So every rule asks for a large effect, not only one unlikely by chance, or has
//! a bar that rises with the number of fights. Where the rule names a size of
//! effect, luck is measured from that size, not from no effect at all. A check
//! with too few fights to judge, or too few in which anything happened that it
//! could judge, is listed as not judged.
//!
//! - **A standout fight.** The best fighter of each fight is scored by its return
//!   over its side's. The bar is the median plus `FENCE_AT + FENCE_PER_LN * ln n`
//!   times the middle half's spread, over `n` fights. The tail of that score
//!   falls off about exponentially, so the logarithm holds the chance that any of
//!   `n` ordinary fights passes it. The median and quartiles barely move when a
//!   few fights in a hundred are dominated. Where one fighter doing all its
//!   side's work would be far from ordinary, the bar is never above
//!   `ALL_OF_IT` of that, so domination is seen wherever there is a bar. A fight in which a side
//!   took down less than one of its own fighters' worth has no best fighter.
//!   Where the middle half of best fighters did exactly the same, there is no
//!   spread to set a bar by, and it is not judged, domination included: with one
//!   enemy, one of three doing all the work can be ordinary.
//! - **Often best.** A place is compared only with its peers: those of its side,
//!   group and level. A champion with no peer is never odd for being best. A
//!   place is named for twice its share of the bests, when luck would not give
//!   that to a place which truly takes half again its share.
//! - **A level under its points.** Its return is under `LOW_RETURN` of the other
//!   levels' by more than luck gives, and it took down less than `NEARLY_ALL` of
//!   what was there for it: a side cannot take down more points than the enemy
//!   brought.
//! - **Never in contact** in more than half the fights, **one colour winning
//!   more**, and **draws on time** in more than `ODD_DRAWS` of fights, each also
//!   past what chance would give.

mod anomalies;
mod stats;

use anomalies::{colour_matters, colours, level_returns, standouts, timed_out, untouched};
pub use stats::{Colours, Party, Pick, Picks, Place, Top};
use stats::{
    Sides, at, count_of, ids, index, median, most_best, often_best, peers, places, too_few_usable,
    top_spread,
};

use crate::fight::{self, Control, Draw, FightResult, MAX_STEPS, PerSeed, Stopped, Swapped};
use crate::fighter::{FighterId, Side};
use crate::trace::Trace;
use crate::tuning::Tuning;
use crate::world::STEPS_PER_SECOND;

/// The share of all the strength still standing that a lead must stay over to
/// have decided a fight.
const DECIDED_LEAD: f32 = 0.05;
/// Fights needed before a place, a level, contact, colour or draws are judged.
const ENOUGH_FIGHTS: usize = 30;
/// Fights needed before the spread of best fighters means anything.
const ENOUGH_FOR_STANDOUTS: usize = 100;
/// How unlikely by chance a place must be to be named, all places together.
const PLACE_ALPHA: f64 = 0.01;
/// A level is named when its return is under this share of the others'.
/// Outputs this close are a tie, being sums of the same blows in another order.
const TIE: f32 = 1e-3;

/// One fighter's part in one fight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Showing {
    pub side: Side,
    pub level: u8,
    /// Taken out before the fight: it holds its place in the list and counts for
    /// nothing.
    pub absent: bool,
    pub ai_skill: f32,
    pub points: f32,
    /// Points of enemy taken down.
    pub output: f32,
    /// Points of its own side taken down.
    pub own: f32,
    /// Whether any blow passed between it and an enemy.
    pub in_contact: bool,
}

/// What one fight comes to.
#[derive(Clone, Debug, PartialEq)]
pub struct Fought {
    pub seed: u64,
    pub winner: Option<Side>,
    pub draw: Option<Draw>,
    pub steps: u32,
    /// Each at its id, which is its starting place.
    pub fighters: Vec<Showing>,
    /// Each one's scenario group, empty for a fight from no file.
    pub groups: Vec<String>,
    /// What the winner has standing, as a share of what it brought.
    pub winner_left: Option<f32>,
    pub lead_changes: u32,
    /// The share of the fight gone when the winner's lead last rose over
    /// `DECIDED_LEAD` and stayed there.
    pub decided: Option<f32>,
}

impl Fought {
    pub fn of(seed: u64, result: &FightResult, trace: &Trace) -> Fought {
        let mut fighters: Vec<Showing> = trace
            .fighters
            .iter()
            .map(|f| Showing {
                side: f.side,
                level: f.level,
                absent: f.absent,
                ai_skill: f.ai_skill,
                points: f.points(),
                output: 0.0,
                own: 0.0,
                in_contact: trace.first_contact(f.id).is_some(),
            })
            .collect();
        // Blue's and Red's standing points times health.
        let mut standing = [0.0f32; 2];
        for f in &fighters {
            standing[index(f.side)] += f.points;
        }
        let brought = standing;
        let mut lead = Lead::new(result.winner, standing);
        let damage = trace.damage();
        for step in damage.chunk_by(|a, b| a.tick == b.tick) {
            for blow in step {
                let Some((side, worth)) = at(&trace.fighters, blow.who)
                    .map(|v| (v.side, v.points() * blow.amount / v.max_health))
                else {
                    continue;
                };
                standing[index(side)] -= worth;
                let by = usize::try_from(blow.by.0).ok();
                if let Some(by) = by.and_then(|i| fighters.get_mut(i)) {
                    if by.side == side {
                        by.own += worth;
                    } else {
                        by.output += worth;
                    }
                }
            }
            if let Some(tick) = step.first().map(|d| d.tick) {
                lead.after(tick, standing);
            }
        }
        let winner_left = result
            .winner
            .map(|side| (standing[index(side)] / brought[index(side)]).max(0.0));
        let decided = lead
            .since
            .map(|tick| tick as f32 / result.steps.max(1) as f32);
        let groups = trace
            .fighters
            .iter()
            .map(|f| trace.group(f.id).unwrap_or_default().to_owned())
            .collect();
        Fought {
            groups,
            seed,
            winner: result.winner,
            draw: result.draw,
            steps: result.steps,
            fighters,
            winner_left,
            lead_changes: lead.changes,
            decided,
        }
    }

    /// The fighter with the most output against its own side's mean return, and
    /// how many times that it is. `None` when nobody took anything down.
    fn top(&self) -> Option<(FighterId, f32)> {
        let sides = self.sides();
        let mut top: Option<(FighterId, f32)> = None;
        for (id, f) in ids().zip(&self.fighters).filter(|(_, f)| !f.absent) {
            let Sides {
                output,
                points,
                fighters,
            } = sides[index(f.side)];
            if output > 0.0 && output >= points / fighters - TIE {
                let ratio = (f.output / f.points) / (output / points);
                if top.is_none_or(|(_, most)| ratio > most) {
                    top = Some((id, ratio));
                }
            }
        }
        top
    }

    /// One of those who took down the most, for a fight to watch.
    fn leader(&self) -> Option<FighterId> {
        let everyone: Vec<usize> = (0..self.fighters.len()).collect();
        let first = self.best_of(&everyone).first().copied()?;
        u32::try_from(first).ok().map(FighterId)
    }

    /// Each side's output, points and fighters who were there.
    fn sides(&self) -> [Sides; 2] {
        let mut sides = [Sides::default(); 2];
        for f in self.fighters.iter().filter(|f| !f.absent) {
            let side = &mut sides[index(f.side)];
            side.output += f.output;
            side.points += f.points;
            side.fighters += 1.0;
        }
        sides
    }

    /// Those of `among` who took down the most, all of them when they tie.
    pub(super) fn best_of(&self, among: &[usize]) -> Vec<usize> {
        let output = |&i: &usize| self.fighters.get(i).map_or(0.0, |f| f.output);
        let most = among.iter().map(output).fold(0.0, f32::max);
        if most <= 0.0 {
            return Vec::new();
        }
        let tied = among.iter().copied();
        tied.filter(|i| output(i) >= most - TIE).collect()
    }
}

/// Follows who is ahead, and since when the winner has stayed ahead.
struct Lead {
    winner: Option<Side>,
    ahead: Option<Side>,
    changes: u32,
    since: Option<u32>,
}

impl Lead {
    fn new(winner: Option<Side>, standing: [f32; 2]) -> Lead {
        let mut lead = Lead {
            winner,
            ahead: None,
            changes: 0,
            since: None,
        };
        lead.after(0, standing);
        lead
    }

    fn after(&mut self, tick: u32, [blue, red]: [f32; 2]) {
        let ahead = if blue - red > TIE {
            Some(Side::Blue)
        } else if red - blue > TIE {
            Some(Side::Red)
        } else {
            None
        };
        // A level moment between two leaders is not itself a change.
        if ahead.is_some() {
            if self.ahead.is_some() && self.ahead != ahead {
                self.changes += 1;
            }
            self.ahead = ahead;
        }
        let Some(winner) = self.winner else {
            return;
        };
        let margin = match winner {
            Side::Blue => blue - red,
            Side::Red => red - blue,
        };
        if margin > DECIDED_LEAD * (blue + red) {
            self.since.get_or_insert(tick);
        } else {
            self.since = None;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Odd {
    /// This place takes down the most of its peers far more often than one of
    /// them would by chance.
    OftenBest { share: f32, expected: f32 },
    /// In `fights` fights this place did far more than any best fighter should.
    /// `ratio` is its most, and `fence` the bar it passed.
    Standout { ratio: f32, fence: f32, fights: u32 },
    /// A level whose return is far from the others'. `reached` is the share it
    /// took down of what was there for it.
    Return {
        level: u8,
        returned: f32,
        rest: f32,
        reached: f32,
    },
    /// This place was never in contact in most fights.
    Untouched { fights: u32 },
    /// One army wins more as this colour.
    Colour { favours: Side },
    /// Draws because time ran out.
    TimedOut { draw: Draw, fights: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Check {
    OftenBest,
    Standout,
    Return,
    Untouched,
    Colour,
    TimedOut,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// It needs this many fights.
    Fewer(u32),
    /// Enough fights ran, but fewer than this many had anything to go on: a
    /// best fighter, or anything taken down.
    FewerUsable(u32),
    /// The middle half of best fighters did exactly the same, so there is no
    /// usual spread to hold a fight against.
    NoSpread,
    /// No fighter has another like it to be compared with.
    NoPeers,
    /// One fighter doing all of its side's work is ordinary here.
    SmallSides,
}

/// A check that was not made, which is not the same as finding nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unjudged {
    pub check: Check,
    pub why: Why,
    /// The one class of places it is about, by one of them, when others were
    /// judged. `None` for the whole check.
    pub like: Option<FighterId>,
}

impl Unjudged {
    /// The check and why it was not made, said the same by every reader of a
    /// report. `name` is how the reader names the place in `like`.
    pub fn said(&self, name: impl FnOnce(FighterId) -> String) -> String {
        let check = match self.check {
            Check::OftenBest => "one place often being best",
            Check::Standout => "a fight where one fighter did far more than usual",
            Check::Return => "a level taking down little for its points",
            Check::Untouched => "a fighter never in the fighting",
            Check::Colour => "one colour winning more",
            Check::TimedOut => "too many fights running out of time",
        };
        let why = match self.why {
            Why::Fewer(needs) => format!("needs {needs} fights"),
            Why::FewerUsable(needs) => {
                format!("needs {needs} fights in which enough was taken down")
            }
            Why::NoSpread => "most best fighters did exactly the same".to_owned(),
            Why::NoPeers => "no two fighters are alike".to_owned(),
            Why::SmallSides => {
                "the sides are so small that one fighter doing everything is ordinary".to_owned()
            }
        };
        let like = self.like.map_or_else(String::new, |place| {
            format!(" among those like {}", name(place))
        });
        format!("{check}{like}: {why}")
    }
}

/// Something worth a look, with a fighter to watch and the fight to watch it in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Anomaly {
    pub odd: Odd,
    pub fighter: FighterId,
    pub seed: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    pub first_seed: u64,
    pub fights: u32,
    /// Why fewer fights ran than were asked for.
    pub stopped: Option<Stopped>,
    /// Blue's, then Red's.
    pub wins: [u32; 2],
    pub draws: u32,
    pub no_blows: u32,
    pub time_ups: u32,
    pub median_seconds: f32,
    /// Median share of its points the winner has standing.
    pub winner_left: Option<f32>,
    /// Mean for each fight.
    pub lead_changes: f32,
    /// Median share of the fight gone when it was decided.
    pub decided: Option<f32>,
    /// Blue, then Red.
    pub sides: [Party; 2],
    /// In the order of the scenario's groups.
    pub groups: Vec<(String, Party)>,
    /// From the lowest.
    pub levels: Vec<(u8, Party)>,
    /// Each at its id.
    pub places: Vec<Place>,
    pub top: Option<Top>,
    pub colours: Option<Colours>,
    /// The place that was best of everyone most often, its share of the fights
    /// with a best, and whether it has any peer. A plain fact, not an oddity.
    pub most_best: Option<(FighterId, f32, bool)>,
    pub picks: Picks,
    pub odd: Vec<Anomaly>,
    pub unjudged: Vec<Unjudged>,
}

/// Fights `count` seeds from `first_seed` as written and again with the colours
/// exchanged, `2 * count` fights in all, and reports on them.
pub fn run(
    scenario: &(impl PerSeed + Sync),
    tuning: &Tuning,
    first_seed: u64,
    count: u32,
    control: &Control,
) -> Report {
    let (both, stopped) = fight::in_order(count.saturating_mul(2), control, |i| {
        let seed = first_seed.wrapping_add(u64::from(i / 2));
        let (result, trace) = if i % 2 == 0 {
            Trace::of(scenario, tuning, seed, MAX_STEPS)
        } else {
            Trace::of(&Swapped(scenario), tuning, seed, MAX_STEPS)
        };
        (Fought::of(seed, &result, &trace), result.steps)
    });
    let mut written = Vec::new();
    let mut swapped = Vec::new();
    for (i, fought) in both.into_iter().enumerate() {
        if i % 2 == 0 {
            written.push(fought);
        } else {
            swapped.push(fought);
        }
    }
    // A run cut short can hold one seed fought only as written.
    written.truncate(swapped.len());
    let mut report = Report::of(&written, &swapped);
    report.first_seed = first_seed;
    report.stopped = stopped;
    report
}

/// Every oddity check that has enough fights to judge, and why the rest
/// were not judged. Order matters: `odd` and `unjudged` are read as written.
#[allow(clippy::too_many_arguments)]
fn oddities(
    fights: &[Fought],
    swapped: &[Fought],
    places: &[Place],
    levels: &[(u8, Party)],
    top: Option<Top>,
    colours: Option<Colours>,
    peers: &[Vec<&Place>],
) -> (Vec<Anomaly>, Vec<Unjudged>) {
    let count = fights.len();
    let mut odd = Vec::new();
    let mut unjudged = Vec::new();
    let mut judged = |check, needs: usize| {
        let enough = count >= needs;
        if !enough {
            let why = Why::Fewer(u32::try_from(needs).unwrap_or(u32::MAX));
            unjudged.push(Unjudged {
                check,
                why,
                like: None,
            });
        }
        enough
    };
    let often = judged(Check::OftenBest, ENOUGH_FIGHTS);
    let standout = judged(Check::Standout, ENOUGH_FOR_STANDOUTS);
    let returns = levels.len() > 1 && judged(Check::Return, ENOUGH_FIGHTS);
    let contact = judged(Check::Untouched, ENOUGH_FIGHTS);
    let colour = colours.is_some() && judged(Check::Colour, ENOUGH_FIGHTS);
    let time = judged(Check::TimedOut, ENOUGH_FIGHTS);
    if often {
        if peers.iter().all(|class| class.len() < 2) {
            unjudged.push(Unjudged {
                check: Check::OftenBest,
                why: Why::NoPeers,
                like: None,
            });
        }
        for like in often_best(fights, peers, &mut odd) {
            unjudged.push(Unjudged {
                check: Check::OftenBest,
                why: too_few_usable(ENOUGH_FIGHTS),
                like,
            });
        }
    }
    let mut skip = |check, why| {
        unjudged.push(Unjudged {
            check,
            why,
            like: None,
        });
    };
    if standout && let Some(why) = standouts(fights, top, &mut odd) {
        skip(Check::Standout, why);
    }
    if returns && let Some(why) = level_returns(fights, places, levels, &mut odd) {
        skip(Check::Return, why);
    }
    if contact {
        untouched(fights, places, &mut odd);
    }
    if colour && let Some(colours) = colours {
        colour_matters(fights, swapped, colours, &mut odd);
    }
    if time {
        timed_out(fights, &mut odd);
    }

    (odd, unjudged)
}

impl Report {
    /// Adds up fights of one scenario. `swapped` holds the same seeds with the
    /// colours exchanged, in the same order, or nothing.
    pub fn of(fights: &[Fought], swapped: &[Fought]) -> Report {
        let count = fights.len();
        let places = places(fights);
        let all = || fights.iter().flat_map(|f| &f.fighters);
        let sides =
            [Side::Blue, Side::Red].map(|side| Party::of(all().filter(|f| f.side == side), count));
        let mut names: Vec<&String> = Vec::new();
        for place in &places {
            if !place.group.is_empty() && !names.contains(&&place.group) {
                names.push(&place.group);
            }
        }
        let by_group = names
            .into_iter()
            .map(|name| {
                let members = fights.iter().flat_map(|fought| {
                    let pairs = fought.fighters.iter().zip(&fought.groups);
                    pairs.filter(|(_, g)| *g == name).map(|(f, _)| f)
                });
                (name.clone(), Party::of(members, count))
            })
            .collect();
        let mut levels: Vec<u8> = places.iter().map(|p| p.level).collect();
        levels.sort_unstable();
        levels.dedup();
        let levels: Vec<(u8, Party)> = levels
            .into_iter()
            .map(|level| {
                let members = all().filter(|f| f.level == level);
                (level, Party::of(members, count))
            })
            .collect();
        let drawn = |draw| count_of(fights, |f| f.draw == Some(draw));
        let top = top_spread(fights);
        let colours = colours(fights, swapped);
        let peers = peers(&places);
        let most_best = most_best(fights, &places, &peers);

        let (odd, unjudged) = oddities(fights, swapped, &places, &levels, top, colours, &peers);

        Report {
            first_seed: fights.first().map_or(0, |f| f.seed),
            fights: u32::try_from(count).unwrap_or(u32::MAX),
            stopped: None,
            wins: [Side::Blue, Side::Red].map(|side| count_of(fights, |f| f.winner == Some(side))),
            draws: count_of(fights, |f| f.winner.is_none()),
            no_blows: drawn(Draw::NoBlows),
            time_ups: drawn(Draw::TimeUp),
            median_seconds: median(fights.iter().map(|f| f.steps as f32).collect())
                .map_or(0.0, |steps| steps / f32::from(STEPS_PER_SECOND)),
            winner_left: median(fights.iter().filter_map(|f| f.winner_left).collect()),
            // From 0.0: an empty sum of floats is -0.0.
            lead_changes: fights
                .iter()
                .fold(0.0, |sum, f| sum + f.lead_changes as f32)
                / count.max(1) as f32,
            decided: median(fights.iter().filter_map(|f| f.decided).collect()),
            sides,
            groups: by_group,
            levels,
            places,
            top,
            colours,
            most_best,
            picks: Picks::of(fights),
            odd,
            unjudged,
        }
    }
}

#[cfg(test)]
#[path = "../battle_tests.rs"]
mod tests;
