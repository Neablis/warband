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
/// The standout bar, in spreads of the middle half over the median.
const FENCE_AT: f32 = 2.0;
const FENCE_PER_LN: f32 = 0.75;
/// This share of all its side's work is domination wherever that is far from
/// ordinary: at least twice the median and `FAR_SPREADS` spreads over it.
const ALL_OF_IT: f32 = 0.95;
const FAR_SPREADS: f32 = 5.0;
/// How unlikely by chance a place must be to be named, all places together.
const PLACE_ALPHA: f64 = 0.01;
/// A level is named when its return is under this share of the others'.
const LOW_RETURN: f64 = 0.8;
/// And it took down less than this share of what it could have.
const NEARLY_ALL: f64 = 0.9;
/// And past that share by this many standard errors, one time in 200 by luck
/// for a level just at it.
const LEVEL_Z: f64 = 2.58;
/// Standard errors between the two colours' wins at which colour matters.
const COLOUR_Z: f64 = 2.58;
/// Draws on time are named above this share of the fights.
const ODD_DRAWS: f64 = 0.01;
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
    fn best_of(&self, among: &[usize]) -> Vec<usize> {
        let output = |&i: &usize| self.fighters.get(i).map_or(0.0, |f| f.output);
        let most = among.iter().map(output).fold(0.0, f32::max);
        if most <= 0.0 {
            return Vec::new();
        }
        let tied = among.iter().copied();
        tied.filter(|i| output(i) >= most - TIE).collect()
    }
}

#[derive(Clone, Copy, Default)]
struct Sides {
    output: f32,
    points: f32,
    fighters: f32,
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

/// A side, a group or a level: the means of one fight.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Party {
    pub fighters: f32,
    /// Its input.
    pub points: f32,
    /// Mean AI skill, which has no price in points.
    pub skill: f32,
    pub output: f32,
    /// Damage to its own side, in points.
    pub own: f32,
}

impl Party {
    /// Output over input, `None` for no input.
    pub fn returned(&self) -> Option<f32> {
        (self.points > 0.0).then_some(self.output / self.points)
    }

    fn of<'a>(fighters: impl Iterator<Item = &'a Showing>, fights: usize) -> Party {
        let mut party = Party::default();
        for f in fighters.filter(|f| !f.absent) {
            party.fighters += 1.0;
            party.points += f.points;
            party.skill += f.ai_skill;
            party.output += f.output;
            party.own += f.own;
        }
        let each = party.fighters.max(1.0);
        let fights = fights.max(1) as f32;
        Party {
            fighters: party.fighters / fights,
            points: party.points / fights,
            skill: party.skill / each,
            output: party.output / fights,
            own: party.own / fights,
        }
    }
}

/// One starting place over all the fights.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub id: FighterId,
    pub side: Side,
    /// Empty for a scenario with no groups named.
    pub group: String,
    pub level: u8,
    /// Its means.
    pub all: Party,
    /// Fights it took down the most of everyone in, a tie shared out.
    pub best: f32,
    /// Fights it was never in contact.
    pub untouched: u32,
}

/// The spread, over the fights, of the best fighter's return against its side's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Top {
    pub median: f32,
    pub p99: f32,
    pub most: f32,
    /// The fight of the most.
    pub seed: u64,
    /// The bar a fight must pass to stand out, given enough fights.
    pub fence: Option<f32>,
}

/// The same seeds with the two armies' colours exchanged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colours {
    pub fights: u32,
    /// Wins of the army that is Blue as written, while it is Blue.
    pub as_blue: u32,
    /// The same army's wins while it is Red.
    pub as_red: u32,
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

/// One fight as written, to be played again by its seed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pick {
    pub seed: u64,
    pub steps: u32,
}

/// Fights worth playing, all as written. Of equals, the first seed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Picks {
    /// The winner had the least of its strength left.
    pub closest: Option<Pick>,
    pub shortest: Option<Pick>,
    pub longest: Option<Pick>,
    /// The side that wins less often won, with the most left. `None` when
    /// neither side wins less often, or it never won.
    pub upset: Option<Pick>,
}

impl Picks {
    fn of(fights: &[Fought]) -> Picks {
        let first = |better: &dyn Fn(&Fought, &Fought) -> bool, of: &dyn Fn(&Fought) -> bool| {
            let found = fights.iter().filter(|f| of(f));
            found
                .reduce(|a, b| if better(b, a) { b } else { a })
                .map(|f| Pick {
                    seed: f.seed,
                    steps: f.steps,
                })
        };
        let wins = [Side::Blue, Side::Red].map(|side| count_of(fights, |f| f.winner == Some(side)));
        let under = match wins {
            [blue, red] if blue < red => Some(Side::Blue),
            [blue, red] if red < blue => Some(Side::Red),
            _ => None,
        };
        Picks {
            closest: first(&|a, b| a.winner_left < b.winner_left, &|f| {
                f.winner.is_some()
            }),
            shortest: first(&|a, b| a.steps < b.steps, &|_| true),
            longest: first(&|a, b| a.steps > b.steps, &|_| true),
            upset: first(&|a, b| a.winner_left > b.winner_left, &|f| {
                under.is_some() && f.winner == under
            }),
        }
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
            for like in often_best(fights, &peers, &mut odd) {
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
        if returns && let Some(why) = level_returns(fights, &places, &levels, &mut odd) {
            skip(Check::Return, why);
        }
        if contact {
            untouched(fights, &places, &mut odd);
        }
        if colour && let Some(colours) = colours {
            colour_matters(fights, swapped, colours, &mut odd);
        }
        if time {
            timed_out(fights, &mut odd);
        }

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

/// Those who were there, so a place's id is not always its position here.
fn places(fights: &[Fought]) -> Vec<Place> {
    let Some(first) = fights.first() else {
        return Vec::new();
    };
    let mut places: Vec<Place> = ids()
        .zip(&first.fighters)
        .enumerate()
        .filter(|(_, (_, f))| !f.absent)
        .map(|(i, (id, f))| {
            let here = || {
                fights
                    .iter()
                    .filter_map(move |fought| fought.fighters.get(i))
            };
            Place {
                id,
                side: f.side,
                group: first.groups.get(i).cloned().unwrap_or_default(),
                level: f.level,
                all: Party::of(here(), fights.len()),
                best: 0.0,
                untouched: u32::try_from(here().filter(|f| !f.in_contact).count())
                    .unwrap_or(u32::MAX),
            }
        })
        .collect();
    let everyone: Vec<usize> = places.iter().map(|p| position(p.id)).collect();
    for fought in fights {
        let best = fought.best_of(&everyone);
        let share = 1.0 / best.len().max(1) as f32;
        for i in best {
            if let Some(place) = places.iter_mut().find(|p| position(p.id) == i) {
                place.best += share;
            }
        }
    }
    places
}

/// The places that may be compared: those of one side, group and level.
fn peers(places: &[Place]) -> Vec<Vec<&Place>> {
    let mut classes: Vec<Vec<&Place>> = Vec::new();
    let alike = |a: &Place, b: &Place| (a.side, &a.group, a.level) == (b.side, &b.group, b.level);
    for place in places {
        let class = classes
            .iter_mut()
            .find(|class| class.first().is_some_and(|p| alike(p, place)));
        match class {
            Some(class) => class.push(place),
            None => classes.push(vec![place]),
        }
    }
    classes
}

fn most_best(
    fights: &[Fought],
    places: &[Place],
    peers: &[Vec<&Place>],
) -> Option<(FighterId, f32, bool)> {
    let shared: f32 = places.iter().map(|p| p.best).sum();
    let place = places
        .iter()
        .reduce(|a, b| if b.best > a.best { b } else { a })?;
    let has_peer = peers
        .iter()
        .any(|class| class.len() > 1 && class.iter().any(|p| p.id == place.id));
    // Each fight with a best shares one out among those who tied.
    let with_best = shared.round().min(fights.len() as f32);
    (with_best > 0.0).then_some((place.id, place.best / with_best, has_peer))
}

/// By chance each of `k` peers is the best of them in one fight in `k`. A place
/// is named for twice that (or halfway from it to always, when twice is more
/// than that), and only if chance would not give it. Each place is a comparison
/// of its own, so each must pass `PLACE_ALPHA` divided by their number. Places
/// are not quite alike even in a mirror, so luck must also not give it to one
/// that truly takes halfway from its share to that bar. Returns the classes not
/// judged, each by one of its places, or one `None` when none was judged.
fn often_best(
    fights: &[Fought],
    peers: &[Vec<&Place>],
    odd: &mut Vec<Anomaly>,
) -> Vec<Option<FighterId>> {
    let classes = || peers.iter().filter(|class| class.len() > 1);
    let compared: usize = classes().map(Vec::len).sum();
    let bar = PLACE_ALPHA / compared.max(1) as f64;
    let mut unjudged = Vec::new();
    for class in classes() {
        let members: Vec<usize> = class.iter().map(|p| position(p.id)).collect();
        let mut bests = vec![0.0f32; members.len()];
        let mut decided = 0;
        for fought in fights {
            let best = fought.best_of(&members);
            decided += usize::from(!best.is_empty());
            let share = 1.0 / best.len().max(1) as f32;
            for (i, total) in members.iter().zip(&mut bests) {
                if best.contains(i) {
                    *total += share;
                }
            }
        }
        if decided < ENOUGH_FIGHTS {
            unjudged.extend(class.first().map(|p| Some(p.id)));
            continue;
        }
        let expected = 1.0 / members.len() as f32;
        let far = (2.0 * expected).min(f32::midpoint(expected, 1.0));
        for (place, best) in class.iter().zip(bests) {
            let share = best / decided as f32;
            // Whole fights only, so that shared ones count against the claim.
            let hits = best.floor() as usize;
            let little = f64::from(f32::midpoint(expected, far));
            if share < far
                || binomial_tail(hits, decided, f64::from(expected)) >= bar
                || binomial_tail(hits, decided, little) >= PLACE_ALPHA
            {
                continue;
            }
            let i = position(place.id);
            let out = |f: &Fought| f.fighters.get(i).map_or(0.0, |f| f.output);
            let Some(watch) = fights
                .iter()
                .reduce(|a, b| if out(b) > out(a) { b } else { a })
            else {
                continue;
            };
            odd.push(Anomaly {
                odd: Odd::OftenBest { share, expected },
                fighter: place.id,
                seed: watch.seed,
            });
        }
    }
    if !unjudged.is_empty() && unjudged.len() == classes().count() {
        return vec![None];
    }
    unjudged
}

fn too_few_usable(needs: usize) -> Why {
    Why::FewerUsable(u32::try_from(needs).unwrap_or(u32::MAX))
}

/// The chance of `hits` or more in `trials` at `p` each.
fn binomial_tail(hits: usize, trials: usize, p: f64) -> f64 {
    if hits == 0 || p >= 1.0 {
        return 1.0;
    }
    if p <= 0.0 {
        return 0.0;
    }
    // The logarithm of each term from the one before, so that none underflows
    // on the way.
    let mut term = trials as f64 * libm::log1p(-p);
    let odds = libm::log(p) - libm::log1p(-p);
    let mut tail = 0.0;
    for i in 0..=trials {
        if i >= hits {
            tail += libm::exp(term);
        }
        term += libm::log((trials - i) as f64 / (i + 1) as f64) + odds;
    }
    tail
}

fn top_spread(fights: &[Fought]) -> Option<Top> {
    let tops: Vec<(f32, u64)> = fights
        .iter()
        .filter_map(|f| f.top().map(|(_, ratio)| (ratio, f.seed)))
        .collect();
    let mut ratios: Vec<f32> = tops.iter().map(|&(ratio, _)| ratio).collect();
    ratios.sort_unstable_by(f32::total_cmp);
    let &(most, seed) = tops.iter().max_by(|a, b| a.0.total_cmp(&b.0))?;
    let at = |percent: usize| {
        let rank = (ratios.len() * percent).div_ceil(100);
        ratios.get(rank.saturating_sub(1)).copied()
    };
    let median = median(ratios.clone())?;
    let spread = at(75)? - at(25)?;
    // With no spread the bar would be the median, which fights a little over the
    // usual pass as often as they happen.
    let fence = (ratios.len() >= ENOUGH_FOR_STANDOUTS && spread > TIE)
        .then(|| median + spread * (FENCE_AT + FENCE_PER_LN * libm::logf(ratios.len() as f32)));
    Some(Top {
        p99: at(99)?,
        median,
        most,
        seed,
        fence,
    })
}

/// Names each place that passed its bar, with its worst fight. Says why none
/// could have, where that is so.
fn standouts(fights: &[Fought], top: Option<Top>, odd: &mut Vec<Anomaly>) -> Option<Why> {
    let with_best = fights.iter().filter(|f| f.top().is_some()).count();
    if with_best < ENOUGH_FOR_STANDOUTS {
        return Some(too_few_usable(ENOUGH_FOR_STANDOUTS));
    }
    let Some(Top {
        median,
        fence: Some(fence),
        ..
    }) = top
    else {
        return Some(Why::NoSpread);
    };
    let mut ratios: Vec<f32> = fights
        .iter()
        .filter_map(|f| f.top().map(|(_, ratio)| ratio))
        .collect();
    ratios.sort_unstable_by(f32::total_cmp);
    let quartile = |n: usize| ratios.get((ratios.len() * n).div_ceil(4).saturating_sub(1));
    let spread = quartile(3).zip(quartile(1)).map_or(0.0, |(h, l)| h - l);
    // What doing all of its side's work would score, and the bar for one who can.
    let all = |fought: &Fought, f: &Showing| fought.sides()[index(f.side)].points / f.points;
    let far = (median + FAR_SPREADS * spread).max(2.0 * median);
    let bar = |all: f32| {
        if all >= far {
            fence.min(ALL_OF_IT * all)
        } else {
            fence
        }
    };
    let could = fights.first().is_some_and(|fought| {
        let present = fought.fighters.iter().filter(|f| !f.absent);
        present
            .map(|f| all(fought, f))
            .any(|all| all > bar(all) + TIE)
    });
    // By fighter: the fights, the most and its seed.
    let mut named: Vec<(FighterId, u32, f32, u64, f32)> = Vec::new();
    for fought in fights {
        let Some((fighter, ratio)) = fought.top() else {
            continue;
        };
        let Some(f) = at(&fought.fighters, fighter) else {
            continue;
        };
        let bar = bar(all(fought, f));
        if ratio <= bar + TIE {
            continue;
        }
        match named.iter_mut().find(|n| n.0 == fighter) {
            Some(n) => {
                n.1 += 1;
                if ratio > n.2 {
                    (n.2, n.3, n.4) = (ratio, fought.seed, bar);
                }
            }
            None => named.push((fighter, 1, ratio, fought.seed, bar)),
        }
    }
    named.sort_by(|a, b| b.1.cmp(&a.1).then(b.2.total_cmp(&a.2)));
    for (fighter, fights, ratio, seed, fence) in named {
        odd.push(Anomaly {
            odd: Odd::Standout {
                ratio,
                fence,
                fights,
            },
            fighter,
            seed,
        });
    }
    (!could).then_some(Why::SmallSides)
}

/// Each level against all the others in the same fights. Of two levels only the
/// one that came out under is named; of more, one far over the rest is too.
fn level_returns(
    fights: &[Fought],
    places: &[Place],
    levels: &[(u8, Party)],
    odd: &mut Vec<Anomaly>,
) -> Option<Why> {
    let usable = fights
        .iter()
        .filter(|fought| fought.fighters.iter().any(|f| f.output > 0.0))
        .count();
    if usable < ENOUGH_FIGHTS {
        return Some(too_few_usable(ENOUGH_FIGHTS));
    }
    // What was there for a level to take down: its points, or where its side
    // brought more than the enemy, that share of them.
    let reach = |of: &dyn Fn(u8) -> bool| -> (f64, f64) {
        let mut sum = (0.0, 0.0);
        for fought in fights {
            let sides = fought.sides();
            for f in fought.fighters.iter().filter(|f| !f.absent && of(f.level)) {
                let ours = sides[index(f.side)].points;
                let theirs = sides[1 - index(f.side)].points;
                sum.0 += f64::from(f.output);
                sum.1 += f64::from(f.points * (theirs / ours).min(1.0));
            }
        }
        sum
    };
    let share = |(output, reachable): (f64, f64)| output / reachable.max(f64::EPSILON);
    for &(level, party) in levels {
        let others = || levels.iter().filter(|&&(l, _)| l != level).map(|(_, p)| p);
        let input: f32 = others().map(|p| p.points).sum();
        let rest = f64::from(others().map(|p| p.output).sum::<f32>() / input);
        let Some(returned) = party.returned().filter(|_| rest > 0.0) else {
            continue;
        };
        let ratio = f64::from(returned) / rest;
        let reached = share(reach(&|l| l == level));
        let under = ratio < LOW_RETURN && reached < NEARLY_ALL;
        let over = levels.len() > 2
            && ratio > 1.0 / LOW_RETURN
            && share(reach(&|l| l != level)) < NEARLY_ALL;
        if !under && !over {
            continue;
        }
        // How far each fight's output was from the odd share of what the others'
        // return in that fight would give.
        let line = if under { LOW_RETURN } else { 1.0 / LOW_RETURN };
        let short: Vec<f64> = fights
            .iter()
            .map(|fought| {
                let sum = |ours: bool| -> (f64, f64) {
                    let present = fought.fighters.iter().filter(|f| !f.absent);
                    let members = present.filter(|f| (f.level == level) == ours);
                    members.fold((0.0, 0.0), |(output, points), f| {
                        (output + f64::from(f.output), points + f64::from(f.points))
                    })
                };
                let ((output, points), (others, their_points)) = (sum(true), sum(false));
                output - line * others / their_points.max(f64::EPSILON) * points
            })
            .collect();
        let n = short.len() as f64;
        let mean = short.iter().sum::<f64>() / n;
        let spread = short.iter().map(|x| (x - mean) * (x - mean)).sum::<f64>() / (n - 1.0);
        let past = if under { -mean } else { mean };
        if past <= LEVEL_Z * (spread / n).sqrt() {
            continue;
        }
        let low = under;
        let further = |a: f32, b: f32| if low { b < a } else { b > a };
        let ours = places.iter().filter(|p| p.level == level);
        let Some(place) = ours.reduce(|a, b| {
            if further(a.all.output, b.all.output) {
                b
            } else {
                a
            }
        }) else {
            continue;
        };
        let i = position(place.id);
        let out = |f: &Fought| f.fighters.get(i).map_or(0.0, |f| f.output);
        let Some(watch) = fights
            .iter()
            .reduce(|a, b| if further(out(a), out(b)) { b } else { a })
        else {
            continue;
        };
        odd.push(Anomaly {
            odd: Odd::Return {
                level,
                returned,
                rest: rest as f32,
                reached: reached as f32,
            },
            fighter: place.id,
            seed: watch.seed,
        });
    }
    None
}

fn untouched(fights: &[Fought], places: &[Place], odd: &mut Vec<Anomaly>) {
    for place in places {
        let i = position(place.id);
        let missed_most = 2 * place.untouched as usize > fights.len();
        let bar = PLACE_ALPHA / places.len().max(1) as f64;
        if !missed_most || binomial_tail(place.untouched as usize, fights.len(), 0.5) >= bar {
            continue;
        }
        let missed = |f: &&Fought| f.fighters.get(i).is_some_and(|f| !f.in_contact);
        if let Some(watch) = fights.iter().find(missed) {
            odd.push(Anomaly {
                odd: Odd::Untouched {
                    fights: place.untouched,
                },
                fighter: place.id,
                seed: watch.seed,
            });
        }
    }
}

fn colours(fights: &[Fought], swapped: &[Fought]) -> Option<Colours> {
    let pairs = || fights.iter().zip(swapped);
    let won = |yes: bool| u32::from(yes);
    (!swapped.is_empty()).then(|| Colours {
        fights: u32::try_from(pairs().count()).unwrap_or(u32::MAX),
        as_blue: pairs()
            .map(|(a, _)| won(a.winner == Some(Side::Blue)))
            .sum(),
        as_red: pairs().map(|(_, b)| won(b.winner == Some(Side::Red))).sum(),
    })
}

/// Only the seeds the two disagree on say anything (McNemar's test).
fn colour_matters(fights: &[Fought], swapped: &[Fought], colours: Colours, odd: &mut Vec<Anomaly>) {
    let favours = if colours.as_blue >= colours.as_red {
        Side::Blue
    } else {
        Side::Red
    };
    let flipped = |a: &Fought, b: &Fought| {
        let (blue, red) = (a.winner == Some(Side::Blue), b.winner == Some(Side::Red));
        (blue != red).then_some(blue == (favours == Side::Blue))
    };
    let pairs = || fights.iter().zip(swapped);
    let differing = pairs().filter(|(a, b)| flipped(a, b).is_some()).count();
    let gap = f64::from(colours.as_blue.abs_diff(colours.as_red));
    if differing == 0 || gap <= COLOUR_Z * (differing as f64).sqrt() {
        return;
    }
    // A fight the favoured colour won, that the other colour did not repeat.
    // Watched as written, which is the only way round the sandbox plays it.
    let shows =
        |(a, b): &(&Fought, &Fought)| flipped(a, b) == Some(true) && a.winner == Some(favours);
    let any = |(a, b): &(&Fought, &Fought)| flipped(a, b) == Some(true);
    let Some((watch, _)) = pairs().find(shows).or_else(|| pairs().find(any)) else {
        return;
    };
    if let Some(fighter) = watch.leader() {
        odd.push(Anomaly {
            odd: Odd::Colour { favours },
            fighter,
            seed: watch.seed,
        });
    }
}

fn timed_out(fights: &[Fought], odd: &mut Vec<Anomaly>) {
    for draw in [Draw::NoBlows, Draw::TimeUp] {
        let times = count_of(fights, |f| f.draw == Some(draw));
        let many = f64::from(times) > ODD_DRAWS * fights.len() as f64;
        if !many || binomial_tail(times as usize, fights.len(), ODD_DRAWS) >= PLACE_ALPHA {
            continue;
        }
        let Some(watch) = fights.iter().find(|f| f.draw == Some(draw)) else {
            continue;
        };
        // With nothing taken down there is no best, so the first place stands in.
        let fighter = watch.leader().unwrap_or(FighterId(0));
        odd.push(Anomaly {
            odd: Odd::TimedOut {
                draw,
                fights: times,
            },
            fighter,
            seed: watch.seed,
        });
    }
}

fn count_of(fights: &[Fought], is: impl Fn(&Fought) -> bool) -> u32 {
    u32::try_from(fights.iter().filter(|f| is(f)).count()).unwrap_or(u32::MAX)
}

/// The middle one, or the mean of the middle two.
fn median(mut values: Vec<f32>) -> Option<f32> {
    values.sort_unstable_by(f32::total_cmp);
    let upper = *values.get(values.len() / 2)?;
    let lower = *values.get((values.len() - 1) / 2)?;
    Some(f32::midpoint(lower, upper))
}

fn index(side: Side) -> usize {
    match side {
        Side::Blue => 0,
        Side::Red => 1,
    }
}

fn ids() -> impl Iterator<Item = FighterId> {
    (0u32..).map(FighterId)
}

/// Where a fighter is in a list of them all. An id that fits no list is past
/// the end of every one.
fn position(id: FighterId) -> usize {
    usize::try_from(id.0).unwrap_or(usize::MAX)
}

fn at<T>(list: &[T], id: FighterId) -> Option<&T> {
    list.get(position(id))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fought(seed: u64, winner: Option<Side>, left: f32, steps: u32) -> Fought {
        Fought {
            seed,
            winner,
            draw: winner.is_none().then_some(Draw::NoBlows),
            steps,
            fighters: Vec::new(),
            groups: Vec::new(),
            winner_left: winner.map(|_| left),
            lead_changes: 0,
            decided: None,
        }
    }

    #[test]
    fn a_check_not_made_is_named_with_why() {
        let unjudged = Unjudged {
            check: Check::Colour,
            why: Why::Fewer(30),
            like: None,
        };
        let name = |place: FighterId| format!("fighter {}", place.0);
        assert_eq!(
            unjudged.said(name),
            "one colour winning more: needs 30 fights"
        );
        let one_class = Unjudged {
            like: Some(FighterId(3)),
            ..unjudged
        };
        assert_eq!(
            one_class.said(name),
            "one colour winning more among those like fighter 3: needs 30 fights"
        );
    }

    #[test]
    fn the_fights_to_play_are_the_closest_shortest_longest_and_upset() {
        let (blue, red) = (Some(Side::Blue), Some(Side::Red));
        let fights = [
            fought(1, blue, 0.5, 300),
            fought(2, blue, 0.1, 200),
            fought(3, red, 0.2, 400),
            fought(4, red, 0.6, 500),
            fought(5, None, 0.0, 900),
            fought(6, blue, 0.9, 100),
            fought(7, blue, 0.1, 100),
        ];
        let picks = Picks::of(&fights);
        let seed = |pick: Option<Pick>| pick.map(|p| p.seed);
        assert_eq!(seed(picks.closest), Some(2), "closest");
        assert_eq!(seed(picks.shortest), Some(6), "shortest");
        assert_eq!(seed(picks.longest), Some(5), "longest");
        assert_eq!(seed(picks.upset), Some(4), "upset");
        // Of equals, the first.
        let twice: Vec<Fought> = [(8, blue), (9, red), (10, red), (11, blue), (12, blue)]
            .map(|(seed, winner)| fought(seed, winner, 0.3, 400))
            .into();
        let equal = Picks::of(&twice);
        assert_eq!(seed(equal.longest), Some(8), "longest of equals");
        assert_eq!(seed(equal.upset), Some(9), "upset of equals in size");
        // Either colour can be the underdog.
        let picks = Picks::of(&[fights[0].clone(), fights[2].clone(), fights[3].clone()]);
        assert_eq!(seed(picks.upset), Some(1), "Blue as underdog");
        // Level sides have no underdog.
        assert_eq!(Picks::of(&fights[1..3]).upset, None, "upset of equals");
    }

    #[test]
    fn the_binomial_tail_is_the_textbooks() {
        assert!((binomial_tail(0, 10, 0.5) - 1.0).abs() < 1e-12);
        assert!((binomial_tail(8, 10, 0.5) - 56.0 / 1024.0).abs() < 1e-12);
        // Past where the first term by itself is too small to hold.
        assert!((binomial_tail(1000, 2000, 0.5) - 0.508_92).abs() < 1e-4);
    }
}
