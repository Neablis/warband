//! Pooling fights into measures, split from `fun` for the code-size ratchet.

use super::*;

/// The fights and the same seeds with the passive player, added up.
#[derive(Default)]
pub(super) struct Pool {
    pub(super) fights: f64,
    pub(super) live: f64,
    pub(super) dead: f64,
    pub(super) contact_steps: f64,
    pub(super) actions: [f64; 5],
    pub(super) mop_up: f64,
    pub(super) to_contact: f64,
    pub(super) contacts: f64,
    pub(super) lull: f64,
    pub(super) outcome: f64,
    pub(super) passive: f64,
    pub(super) draws: f64,
    pub(super) margin: f64,
    pub(super) moments: Vec<u32>,
    pub(super) openings: f64,
    pub(super) used: f64,
    pub(super) created: f64,
    pub(super) caddied: f64,
    pub(super) kills: f64,
    pub(super) kills_on_openings: f64,
    pub(super) deaths: f64,
    pub(super) unseen_deaths: f64,
    pub(super) burst_deaths: f64,
    pub(super) damage: f64,
    pub(super) unseen_damage: f64,
    pub(super) own_damage: f64,
    pub(super) warned: f64,
    pub(super) warned_steps: f64,
    pub(super) too_tired: f64,
    pub(super) still: f64,
    pub(super) verb_switches: f64,
    pub(super) spread_sum: f64,
    pub(super) spread_samples: f64,
    pub(super) ally_damage: f64,
    pub(super) ally_damage_top: f64,
    pub(super) moments_total: f64,
    pub(super) command_actions: f64,
    pub(super) overrides: f64,
    pub(super) adoptions: f64,
    pub(super) phase_agency: [f64; 3],
    pub(super) phase_live: [f64; 3],
    pub(super) raw_damage: f64,
    pub(super) capped_damage: f64,
    pub(super) ally_arrow_damage: f64,
    pub(super) ally_arrow_on_adopted: f64,
    pub(super) adopted_fights: f64,
    pub(super) aura_latency_sum: f64,
    pub(super) aura_correction_sum: f64,
    pub(super) aura_samples: f64,
}

impl Pool {
    pub(super) fn add(&mut self, f: &Facts, passive: &Facts) {
        let n = f64::from;
        self.fights += 1.0;
        self.live += n(f.live);
        self.dead += n(f.dead);
        self.contact_steps += n(f.contact_steps);
        for (all, one) in self.actions.iter_mut().zip(f.actions) {
            *all += n(one);
        }
        self.mop_up += f64::from(f.mop_up);
        if let Some(steps) = f.to_contact {
            self.contacts += 1.0;
            self.to_contact += n(steps);
        }
        self.lull = self.lull.max(n(f.longest_lull));
        self.outcome += f64::from(f.outcome);
        self.passive += f64::from(passive.outcome);
        self.draws += f64::from(u8::from((f.outcome - 0.5).abs() < 0.25));
        self.margin += f64::from(f.margin) - f64::from(passive.margin);
        self.moments.push(f.moments);
        self.openings += n(f.openings);
        self.used += n(f.used);
        self.created += n(f.created);
        self.caddied += n(f.caddied);
        self.kills += n(f.kills);
        self.kills_on_openings += n(f.kills_on_openings);
        self.deaths += n(f.deaths);
        self.unseen_deaths += n(f.unseen_deaths);
        self.burst_deaths += n(f.burst_deaths);
        self.damage += f64::from(f.damage);
        self.unseen_damage += f64::from(f.unseen_damage);
        self.own_damage += f64::from(f.own_damage);
        self.warned += n(f.warned);
        self.warned_steps += n(f.warned_steps);
        self.too_tired += n(f.too_tired);
        self.still += n(f.still);
        self.verb_switches += n(f.verb_switches);
        self.spread_sum += f64::from(f.spread_sum);
        self.spread_samples += n(f.spread_samples);
        self.ally_damage += f64::from(f.ally_damage);
        self.ally_damage_top += f64::from(f.ally_damage_top);
        self.moments_total += n(f.moments);
        self.command_actions += n(f.command_actions);
        self.overrides += n(f.overrides);
        self.adoptions += n(f.adoptions);
        for i in 0..3 {
            self.phase_agency[i] += n(f.phase_agency[i]);
            self.phase_live[i] += n(f.phase_live[i]);
        }
        self.raw_damage += f64::from(f.raw_damage);
        self.capped_damage += f64::from(f.capped_damage);
        self.ally_arrow_damage += f64::from(f.ally_arrow_damage);
        self.ally_arrow_on_adopted += f64::from(f.ally_arrow_on_adopted);
        self.adopted_fights += f64::from(u8::from(f.has_adopted));
        self.aura_latency_sum += f64::from(f.aura_latency_sum);
        self.aura_correction_sum += f64::from(f.aura_correction_sum);
        self.aura_samples += n(f.aura_samples);
    }

    pub(super) fn median_moments(&mut self) -> Option<f64> {
        self.moments.sort_unstable();
        let middle = self.moments.len() / 2;
        let upper = f64::from(*self.moments.get(middle)?);
        if !self.moments.len().is_multiple_of(2) {
            return Some(upper);
        }
        let lower = f64::from(*self.moments.get(middle.checked_sub(1)?)?);
        Some((lower + upper) / 2.0)
    }

    /// The most used action and how many times it was started.
    pub(super) fn top_action(&self) -> Option<(&'static str, f64)> {
        ACTIONS
            .into_iter()
            .zip(self.actions)
            .filter(|&(_, count)| count > 0.0)
            .reduce(|top, next| if next.1 > top.1 { next } else { top })
    }

    /// For each of `values` that is a share of events counted one by one, those
    /// counted and all of them.
    pub(super) fn counted(&self) -> [Option<(f64, f64)>; 34] {
        let mut counted = [None; 34];
        let started = self.actions.iter().sum();
        counted[2] = self.top_action().map(|(_, count)| (count, started));
        counted[12] = Some((self.used, self.openings));
        counted[13] = Some((self.kills_on_openings, self.kills));
        counted[14] = Some((self.unseen_deaths, self.deaths));
        counted
    }

    /// The ranged measures, in the order of the fields of `Raw`.
    pub(super) fn values(&mut self) -> [Option<f64>; 34] {
        let seconds = f64::from(SECOND);
        let started: f64 = self.actions.iter().sum();
        let median_moments = self.median_moments();
        let per_fight = |total: f64| ratio(total, self.fights);
        [
            ratio(self.dead, self.live),
            ratio(started * 60.0 * seconds, self.contact_steps),
            self.top_action()
                .and_then(|(_, count)| ratio(count, started)),
            per_fight(self.mop_up),
            ratio(self.to_contact / seconds, self.contacts),
            per_fight(self.outcome),
            per_fight(self.passive),
            per_fight(self.outcome - self.passive),
            per_fight(self.margin),
            per_fight(self.draws),
            median_moments,
            ratio(
                self.openings * 60.0 * seconds / f64::from(SAMPLE_EVERY),
                self.live,
            ),
            ratio(self.used, self.openings),
            ratio(self.kills_on_openings, self.kills),
            ratio(self.unseen_deaths, self.deaths),
            ratio(self.unseen_damage, self.damage),
            ratio(self.warned_steps, self.warned),
            per_fight(self.too_tired),
            per_fight(self.own_damage),
            ratio(
                self.moments_total * 60.0 * seconds / f64::from(SAMPLE_EVERY),
                self.live,
            ),
            ratio(self.still, self.live),
            ratio(
                self.verb_switches * 60.0 * seconds / f64::from(SAMPLE_EVERY),
                self.live,
            ),
            ratio(self.spread_sum, self.spread_samples),
            ratio(self.ally_damage_top, self.ally_damage),
            ratio(
                self.phase_agency[1] * 60.0 * seconds / f64::from(SAMPLE_EVERY),
                self.phase_live[1],
            ),
            ratio(
                self.phase_agency[0] * 60.0 * seconds / f64::from(SAMPLE_EVERY),
                self.phase_live[0],
            ),
            ratio(
                self.phase_agency[2] * 60.0 * seconds / f64::from(SAMPLE_EVERY),
                self.phase_live[2],
            ),
            ratio(
                self.command_actions * 60.0 * seconds / f64::from(SAMPLE_EVERY),
                self.live,
            ),
            ratio(
                self.overrides * 60.0 * seconds / f64::from(SAMPLE_EVERY),
                self.live,
            ),
            ratio(
                self.adoptions * 60.0 * seconds / f64::from(SAMPLE_EVERY),
                self.live,
            ),
            ratio(self.raw_damage - self.capped_damage, self.raw_damage),
            if self.adopted_fights > 0.0 {
                ratio(self.ally_arrow_on_adopted, self.ally_arrow_damage)
            } else {
                None
            },
            ratio(self.aura_latency_sum, self.aura_samples),
            ratio(self.aura_correction_sum, self.aura_samples),
        ]
    }
}

pub(super) fn resampled(pairs: &[(&Facts, &Facts)]) -> [Vec<f64>; 34] {
    // The same draws every time, so the same fights give the same ranges.
    let mut dice = Dice::new(1);
    let mut drawn: [Vec<f64>; 34] = std::array::from_fn(|_| Vec::new());
    let n = pairs.len();
    for _ in 0..RESAMPLES {
        let mut pool = Pool::default();
        for _ in 0..n {
            let at = dice.range(0.0, n as f32) as usize;
            if let Some((f, p)) = pairs.get(at.min(n - 1)) {
                pool.add(f, p);
            }
        }
        for (list, value) in drawn.iter_mut().zip(pool.values()) {
            list.extend(value);
        }
    }
    drawn
}
