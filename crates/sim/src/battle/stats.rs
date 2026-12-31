//! Adding fights up: parties, places, peers, and the plain statistics the
//! anomaly checks in `super::anomalies` judge against.

use super::{
    Anomaly, ENOUGH_FIGHTS, ENOUGH_FOR_STANDOUTS, Fought, Odd, PLACE_ALPHA, Showing, TIE, Why,
};

/// The standout bar, in spreads of the middle half over the median.
const FENCE_AT: f32 = 2.0;
const FENCE_PER_LN: f32 = 0.75;
use crate::fighter::{FighterId, Side};

#[derive(Clone, Copy, Default)]
pub(super) struct Sides {
    pub(super) output: f32,
    pub(super) points: f32,
    pub(super) fighters: f32,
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

    pub(super) fn of<'a>(fighters: impl Iterator<Item = &'a Showing>, fights: usize) -> Party {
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

pub(super) fn places(fights: &[Fought]) -> Vec<Place> {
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
pub(super) fn peers(places: &[Place]) -> Vec<Vec<&Place>> {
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

pub(super) fn most_best(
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
pub(super) fn often_best(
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

pub(super) fn too_few_usable(needs: usize) -> Why {
    Why::FewerUsable(u32::try_from(needs).unwrap_or(u32::MAX))
}

/// The chance of `hits` or more in `trials` at `p` each.
pub(super) fn binomial_tail(hits: usize, trials: usize, p: f64) -> f64 {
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

pub(super) fn top_spread(fights: &[Fought]) -> Option<Top> {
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

pub(super) fn count_of(fights: &[Fought], is: impl Fn(&Fought) -> bool) -> u32 {
    u32::try_from(fights.iter().filter(|f| is(f)).count()).unwrap_or(u32::MAX)
}

/// The middle one, or the mean of the middle two.
pub(super) fn median(mut values: Vec<f32>) -> Option<f32> {
    values.sort_unstable_by(f32::total_cmp);
    let upper = *values.get(values.len() / 2)?;
    let lower = *values.get((values.len() - 1) / 2)?;
    Some(f32::midpoint(lower, upper))
}

pub(super) fn index(side: Side) -> usize {
    match side {
        Side::Blue => 0,
        Side::Red => 1,
    }
}

pub(super) fn ids() -> impl Iterator<Item = FighterId> {
    (0u32..).map(FighterId)
}

/// Where a fighter is in a list of them all. An id that fits no list is past
/// the end of every one.
pub(super) fn position(id: FighterId) -> usize {
    usize::try_from(id.0).unwrap_or(usize::MAX)
}

pub(super) fn at<T>(list: &[T], id: FighterId) -> Option<&T> {
    list.get(position(id))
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
    pub(super) fn of(fights: &[Fought]) -> Picks {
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
