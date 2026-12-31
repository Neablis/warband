//! What counts as odd, judged against the statistics in `super::stats`.
//! The rules and their bars are described in the module docs of `super`.

use super::stats::{at, binomial_tail, count_of, index, position, too_few_usable};
use super::{
    Anomaly, Colours, ENOUGH_FIGHTS, ENOUGH_FOR_STANDOUTS, Fought, Odd, PLACE_ALPHA, Party, Place,
    Showing, TIE, Top, Why,
};
use crate::fight::Draw;
use crate::fighter::{FighterId, Side};

/// This share of all its side's work is domination wherever that is far from
/// ordinary: at least twice the median and `FAR_SPREADS` spreads over it.
const ALL_OF_IT: f32 = 0.95;
const FAR_SPREADS: f32 = 5.0;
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

/// Names each place that passed its bar, with its worst fight. Says why none
/// could have, where that is so.
pub(super) fn standouts(
    fights: &[Fought],
    top: Option<Top>,
    odd: &mut Vec<Anomaly>,
) -> Option<Why> {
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
pub(super) fn level_returns(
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

pub(super) fn untouched(fights: &[Fought], places: &[Place], odd: &mut Vec<Anomaly>) {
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

pub(super) fn colours(fights: &[Fought], swapped: &[Fought]) -> Option<Colours> {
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
pub(super) fn colour_matters(
    fights: &[Fought],
    swapped: &[Fought],
    colours: Colours,
    odd: &mut Vec<Anomaly>,
) {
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

pub(super) fn timed_out(fights: &[Fought], odd: &mut Vec<Anomaly>) {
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
