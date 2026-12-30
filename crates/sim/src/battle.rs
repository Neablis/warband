//! The whole battle, not one fighter: how even it was, what each side got for the
//! points it brought, and what was odd about it. It gives no verdict on fun.
//!
//! "Output" is the points of enemy a fighter took down, with damage counted as a
//! share of the victim's health and so of the victim's points. "Return" is output
//! over the points brought.

use crate::fight::{self, Control, Draw, FightResult, MAX_STEPS, PerSeed, Stopped, Swapped};
use crate::fighter::{FighterId, Side};
use crate::trace::Trace;
use crate::tuning::Tuning;
use crate::world::STEPS_PER_SECOND;

/// The share of all the strength standing that a lead must stay over to have
/// decided a fight.
const DECIDED_LEAD: f32 = 0.05;
/// Fights needed before a place's or a level's figures are judged.
const ENOUGH_FIGHTS: usize = 30;
/// How unlikely by chance a place must be to be named, all places together.
const PLACE_ALPHA: f64 = 0.01;
/// A level is named when its return is under this share of the others', or over
/// one over it.
const LOW_RETURN: f64 = 0.8;
/// And that far from theirs by this many standard errors.
const LEVEL_Z: f64 = 3.29;
/// Standard errors between the two colours' wins at which colour matters.
const COLOUR_Z: f64 = 2.58;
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
        let mut sides = [(0.0f32, 0.0f32); 2];
        for f in &self.fighters {
            let side = &mut sides[index(f.side)];
            side.0 += f.output;
            side.1 += f.points;
        }
        let mut top: Option<(FighterId, f32)> = None;
        for (id, f) in ids().zip(&self.fighters).filter(|(_, f)| !f.absent) {
            let (output, points) = sides[index(f.side)];
            if output > 0.0 {
                let ratio = (f.output / f.points) / (output / points);
                if top.is_none_or(|(_, most)| ratio > most) {
                    top = Some((id, ratio));
                }
            }
        }
        top
    }

    /// Those who took down the most, all of them when they tie.
    fn best(&self) -> Vec<usize> {
        let most = self.fighters.iter().map(|f| f.output).fold(0.0, f32::max);
        if most <= 0.0 {
            return Vec::new();
        }
        let tied = self.fighters.iter().enumerate();
        tied.filter(|(_, f)| f.output >= most - TIE)
            .map(|(i, _)| i)
            .collect()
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
    /// Fights it took down the most in, a tie shared out.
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
    /// This place takes down the most far more often than its points would have it.
    OftenBest { share: f32, expected: f32 },
    /// One fight's best fighter, far beyond the other fights'.
    Standout { ratio: f32, p99: f32 },
    /// A level whose return is far from the others'.
    Return { level: u8, returned: f32, rest: f32 },
    /// This place was never in contact in most fights.
    Untouched { fights: u32 },
    /// One army wins more as this colour.
    Colour { favours: Side },
    /// Draws because time ran out.
    TimedOut { draw: Draw, fights: u32 },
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
    pub odd: Vec<Anomaly>,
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

        let mut odd = Vec::new();
        often_best(fights, &places, &mut odd);
        standouts(fights, top, &mut odd);
        level_returns(fights, &places, &levels, &mut odd);
        untouched(fights, &places, &mut odd);
        if let Some(colours) = colours {
            colour_matters(fights, swapped, colours, &mut odd);
        }
        timed_out(fights, &mut odd);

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
            lead_changes: fights.iter().map(|f| f.lead_changes as f32).sum::<f32>()
                / count.max(1) as f32,
            decided: median(fights.iter().filter_map(|f| f.decided).collect()),
            sides,
            groups: by_group,
            levels,
            places,
            top,
            colours,
            odd,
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
    for fought in fights {
        let best = fought.best();
        let share = 1.0 / best.len().max(1) as f32;
        for i in best {
            if let Some(place) = places.iter_mut().find(|p| position(p.id) == i) {
                place.best += share;
            }
        }
    }
    places
}

/// A place's chance of being best is taken to be its share of all the points.
/// Each place is a comparison of its own, so each must pass `PLACE_ALPHA` divided
/// by their number.
fn often_best(fights: &[Fought], places: &[Place], odd: &mut Vec<Anomaly>) {
    let decided = fights.iter().filter(|f| !f.best().is_empty()).count();
    if decided < ENOUGH_FIGHTS {
        return;
    }
    let total: f32 = places.iter().map(|p| p.all.points).sum();
    let bar = PLACE_ALPHA / places.len().max(1) as f64;
    for place in places {
        let i = position(place.id);
        let expected = place.all.points / total;
        let share = place.best / decided as f32;
        // Twice chance, or for one that chance favours, halfway from it to always.
        let far = (2.0 * expected).min(f32::midpoint(expected, 1.0));
        // Whole fights only, so that shared ones count against the claim.
        let hits = place.best.floor() as usize;
        if share < far || binomial_tail(hits, decided, f64::from(expected)) >= bar {
            continue;
        }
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
    let rank = (ratios.len() * 99).div_ceil(100);
    let &(most, seed) = tops.iter().max_by(|a, b| a.0.total_cmp(&b.0))?;
    Some(Top {
        p99: *ratios.get(rank.saturating_sub(1))?,
        median: median(ratios)?,
        most,
        seed,
    })
}

/// One fight in a hundred is past the 99th percentile whatever it is like, so to
/// be named it must be as far past it again as the percentile is past the median.
fn standouts(fights: &[Fought], top: Option<Top>, odd: &mut Vec<Anomaly>) {
    let Some(Top { median, p99, .. }) = top else {
        return;
    };
    let fence = p99 + (p99 - median);
    for fought in fights {
        if let Some((fighter, ratio)) = fought.top()
            && ratio > fence + TIE
        {
            odd.push(Anomaly {
                odd: Odd::Standout { ratio, p99 },
                fighter,
                seed: fought.seed,
            });
        }
    }
}

/// Each level against all the others in the same fights.
fn level_returns(
    fights: &[Fought],
    places: &[Place],
    levels: &[(u8, Party)],
    odd: &mut Vec<Anomaly>,
) {
    if fights.len() < ENOUGH_FIGHTS || levels.len() < 2 {
        return;
    }
    for &(level, party) in levels {
        let others = || levels.iter().filter(|&&(l, _)| l != level).map(|(_, p)| p);
        let input: f32 = others().map(|p| p.points).sum();
        let rest = f64::from(others().map(|p| p.output).sum::<f32>() / input);
        let Some(returned) = party.returned().filter(|_| rest > 0.0) else {
            continue;
        };
        let ratio = f64::from(returned) / rest;
        if (LOW_RETURN..=1.0 / LOW_RETURN).contains(&ratio) {
            continue;
        }
        // How far each fight's output was from what the others' return would give.
        let short: Vec<f64> = fights
            .iter()
            .map(|fought| {
                let ours = fought.fighters.iter();
                let ours = ours.filter(|f| f.level == level && !f.absent);
                ours.map(|f| f64::from(f.output) - rest * f64::from(f.points))
                    .sum()
            })
            .collect();
        let n = short.len() as f64;
        let mean = short.iter().sum::<f64>() / n;
        let spread = short.iter().map(|x| (x - mean) * (x - mean)).sum::<f64>() / (n - 1.0);
        if mean.abs() <= LEVEL_Z * (spread / n).sqrt() {
            continue;
        }
        let low = ratio < 1.0;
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
            },
            fighter: place.id,
            seed: watch.seed,
        });
    }
}

fn untouched(fights: &[Fought], places: &[Place], odd: &mut Vec<Anomaly>) {
    for place in places {
        let i = position(place.id);
        if 2 * place.untouched as usize <= fights.len() {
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
    let Some((a, b)) = pairs().find(|(a, b)| flipped(a, b) == Some(true)) else {
        return;
    };
    let watch = if favours == Side::Blue { a } else { b };
    if let Some((fighter, _)) = watch.top() {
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
        let Some(watch) = fights.iter().find(|f| f.draw == Some(draw)) else {
            continue;
        };
        // With nothing taken down there is no best, so the first place stands in.
        let fighter = watch.top().map_or(FighterId(0), |(id, _)| id);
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

    #[test]
    fn the_binomial_tail_is_the_textbooks() {
        assert!((binomial_tail(0, 10, 0.5) - 1.0).abs() < 1e-12);
        assert!((binomial_tail(8, 10, 0.5) - 56.0 / 1024.0).abs() < 1e-12);
        // Past where the first term by itself is too small to hold.
        assert!((binomial_tail(1000, 2000, 0.5) - 0.508_92).abs() < 1e-4);
    }
}
