//! Raw measure types, split from `fun` for the code-size ratchet.

/// A raw measure, and the 95% range of it over fights like these.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measure {
    pub value: f64,
    pub low: f64,
    pub high: f64,
}

/// The measures over all the fights. A share or rate of nothing is `None`: no body
/// in the slot, or nothing of the kind happened.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Raw {
    pub dead_share: Option<Measure>,
    pub decisions_a_minute: Option<Measure>,
    /// The share of the actions started that were `Raw::top_action`.
    pub top_action_share: Option<Measure>,
    pub mop_up_share: Option<Measure>,
    pub seconds_to_contact: Option<Measure>,
    pub win_rate: Option<Measure>,
    pub passive_win_rate: Option<Measure>,
    /// The win rate less the passive player's on the same seeds: what the player's
    /// choices change. A draw is half a win.
    pub win_over_passive: Option<Measure>,
    pub margin_over_passive: Option<Measure>,
    pub draw_share: Option<Measure>,
    pub median_moments: Option<Measure>,
    pub openings_a_minute: Option<Measure>,
    pub openings_used_share: Option<Measure>,
    pub opening_kill_share: Option<Measure>,
    pub unseen_death_share: Option<Measure>,
    pub unseen_damage_share: Option<Measure>,
    pub warning_steps: Option<Measure>,
    pub too_tired_a_fight: Option<Measure>,
    pub own_damage_a_fight: Option<Measure>,
    /// Moments caused a live minute: decisions that changed something.
    pub consequential_a_minute: Option<Measure>,
    /// Share of live samples barely moving.
    pub turret_share: Option<Measure>,
    pub verb_switches_a_minute: Option<Measure>,
    /// Mean ally spread, metres: squad coherence proxy.
    pub ally_spread_metres: Option<Measure>,
    /// Share of ally damage on the most-hit enemy: focus concentration.
    pub focus_share: Option<Measure>,
    /// M6 part 7 agency proxy in the contact minute: verb switches plus
    /// command actions plus overrides, a live minute of that window.
    /// A proxy beside Mitchell's playtest, never instead of it.
    pub contact_agency_a_minute: Option<Measure>,
    /// The same proxy in the approach minute (before first contact).
    pub approach_agency_a_minute: Option<Measure>,
    /// The same proxy after the contact minute.
    pub resolution_agency_a_minute: Option<Measure>,
    /// Useful command actions (squad orders, policies, splits, merges,
    /// legacy orders) a live minute, whole fight.
    pub command_actions_a_minute: Option<Measure>,
    /// Overrides a live minute: adopted-target reports and squad orders
    /// that replace a standing order.
    pub overrides_a_minute: Option<Measure>,
    /// Adoption events a live minute.
    pub adoptions_a_minute: Option<Measure>,
    /// Share of the player's side's raw damage that overshot health left.
    pub overkill_share: Option<Measure>,
    /// Share of ally arrow damage landing on targets the player had
    /// adopted as fact. None when no target was adopted.
    pub bows_on_player_target_share: Option<Measure>,
    /// Mean aura latency / correction channel on the player, sampled.
    pub aura_latency_mean: Option<Measure>,
    pub aura_correction_mean: Option<Measure>,
    /// The most used of `ACTIONS`, the first of them on a tie.
    pub top_action: Option<&'static str>,
    pub longest_lull_seconds: f64,
    pub openings: u32,
    pub openings_used: u32,
    pub openings_created: u32,
    pub caddied: u32,
    pub deaths: u32,
    pub unseen_deaths: u32,
    pub burst_deaths: u32,
}
