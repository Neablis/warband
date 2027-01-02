//! Aura field sources (M6 part 4): execution quality as a field emitted by data, not
//! a veteran command layer. A source is a recipe row made live: charisma scaled by
//! level, level past a threshold (the veteran recipe, not by class), a named skill,
//! or a banner item. The field is kind-blind (source-swap test); a new way to inspire
//! troops is a new row, never private code (invariant 5). Starting rows: full within
//! 8 m, zero at 16 m; latency 72 ticks toward 24; correction 2x, discipline 1.5x,
//! nerve +50%, recovery +5% max (never damage/health); stacking strongest + 25% of
//! the rest, capped 1.5x, one group; source loss one capped dip + 120-tick spike,
//! never chaining. This hangs off `stats`; nerve is spent in `line.rs`.

use glam::Vec2;
use serde::{Deserialize, Serialize};

use crate::company::{
    AuraChannels, AuraEmitter, AuraEnd, AuraField, AuraSnapshot, AuraSource, AuraSourceId,
    AuraSourceKind, ItemId,
};
use crate::fighter::{FighterId, Side};
use crate::skills::{Known, in_book};

pub type TroopAt = (FighterId, Vec2, Side);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AuraRecipe {
    pub radius: f32,
    pub falloff: f32,
    pub channels: AuraChannels,
    pub stacking_group: u16,
    pub end: Vec<AuraEnd>,
}

impl AuraRecipe {
    fn starting(end: Vec<AuraEnd>) -> Self {
        Self {
            radius: 16.0,
            falloff: 8.0,
            channels: AuraChannels::new(24.0 / 72.0, 2.0, 1.5, 1.5, 1.05),
            stacking_group: 0,
            end,
        }
    }
    pub fn source(
        &self,
        id: AuraSourceId,
        kind: AuraSourceKind,
        emitter: AuraEmitter,
        potency: f32,
    ) -> AuraSource {
        AuraSource {
            id,
            kind,
            emitter,
            radius: self.radius,
            falloff: self.falloff,
            channels: scaled_channels(self.channels, potency),
            stacking_group: self.stacking_group,
            end: self.end.clone(),
        }
    }
    fn valid(&self) -> bool {
        let c = self.channels;
        let channels = [c.latency, c.correction, c.discipline, c.nerve, c.recovery];
        (0.0..=200.0).contains(&self.radius)
            && (0.0..=self.radius).contains(&self.falloff)
            && channels.iter().all(|v| (0.0..=10.0).contains(v))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AuraTuning {
    pub rookie_latency_ticks: u32,
    pub charisma: AuraRecipe,
    pub level: AuraRecipe,
    pub item: AuraRecipe,
    pub skills: Vec<(String, AuraRecipe)>,
    pub cha_threshold: i16,
    pub cha_full: i16,
    pub cha_level_floor: f32,
    pub cha_level_full: u8,
    pub level_threshold: u8,
    pub level_full: u8,
    pub second_share: f32,
    pub stacking_cap: f32,
    pub shock_nerve_dip: f32,
    pub shock_dip_cap: f32,
    pub shock_latency_ticks: u32,
    pub shock_latency_add_ticks: u32,
    pub banner_emits_when_dropped: bool,
}

impl Default for AuraTuning {
    fn default() -> Self {
        use AuraEnd::{BearerDown, Captured, Destroyed, ItemDropped, Planted, SkillLapses};
        Self {
            rookie_latency_ticks: 72,
            charisma: AuraRecipe::starting(vec![BearerDown]),
            level: AuraRecipe::starting(vec![BearerDown]),
            item: AuraRecipe::starting(vec![ItemDropped, Planted, Destroyed, Captured]),
            skills: vec![(
                "SteadyHands".to_owned(),
                AuraRecipe::starting(vec![BearerDown, SkillLapses]),
            )],
            cha_threshold: 12,
            cha_full: 20,
            cha_level_floor: 0.75,
            cha_level_full: 5,
            level_threshold: 5,
            level_full: 9,
            second_share: 0.25,
            stacking_cap: 1.5,
            shock_nerve_dip: 8.0,
            shock_dip_cap: 8.0,
            shock_latency_ticks: 120,
            shock_latency_add_ticks: 48,
            banner_emits_when_dropped: true,
        }
    }
}

impl AuraTuning {
    pub fn validate(&self) -> Result<(), String> {
        let recipes = [&self.charisma, &self.level, &self.item];
        let ranged = [
            (self.cha_level_floor, 0.0, 1.0),
            (self.second_share, 0.0, 1.0),
            (self.stacking_cap, 1.0, 4.0),
            (self.shock_nerve_dip, 0.0, 1000.0),
            (self.shock_dip_cap, 0.0, 1000.0),
        ];
        let ok = recipes.iter().all(|r| r.valid())
            && self.skills.iter().all(|(k, r)| r.valid() && in_book(k))
            && ranged.iter().all(|&(v, lo, hi)| (lo..=hi).contains(&v))
            && (1..=3600).contains(&self.rookie_latency_ticks)
            && self.cha_full > self.cha_threshold
            && self.level_full >= self.level_threshold;
        if ok {
            Ok(())
        } else {
            Err("aura tuning row out of range".into())
        }
    }
    pub fn shock_dip(&self) -> f32 {
        if self.shock_nerve_dip.is_finite() {
            self.shock_nerve_dip.min(self.shock_dip_cap).max(0.0)
        } else {
            0.0
        }
    }
}

fn deviations(c: AuraChannels) -> [f32; 5] {
    // Latency deviates as speed (1/latency - 1; full is 2.0): scaling
    // the multiplier would drive stacked latency through zero.
    let sane = |v: f32| if v.is_finite() { v - 1.0 } else { 0.0 };
    let speed = if c.latency > 0.0 {
        1.0 / c.latency - 1.0
    } else {
        0.0
    };
    [
        speed,
        sane(c.correction),
        sane(c.discipline),
        sane(c.nerve),
        sane(c.recovery),
    ]
}

fn channels_from(d: [f32; 5]) -> AuraChannels {
    AuraChannels::new(
        1.0 / (1.0 + d[0]).max(0.05),
        1.0 + d[1],
        1.0 + d[2],
        1.0 + d[3],
        1.0 + d[4],
    )
}

pub fn scaled_channels(channels: AuraChannels, strength: f32) -> AuraChannels {
    let strength = if strength.is_finite() {
        strength.clamp(0.0, 1.0)
    } else {
        0.0
    };
    channels_from(deviations(channels).map(|d| d * strength))
}

pub fn strength_at(distance: f32, radius: f32, falloff: f32) -> f32 {
    if !distance.is_finite() || !radius.is_finite() || radius <= 0.0 || distance >= radius {
        return 0.0;
    }
    let full_within = (radius - falloff.max(0.0)).max(0.0);
    if distance <= full_within {
        1.0
    } else {
        ((radius - distance) / (radius - full_within)).clamp(0.0, 1.0)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedAura {
    pub source: AuraSource,
    pub pos: Vec2,
    pub side: Side,
}

pub fn field_for(
    fighter: FighterId,
    pos: Vec2,
    side: Side,
    sources: &[ResolvedAura],
    tuning: &AuraTuning,
) -> AuraField {
    let mut reaching: Vec<(&ResolvedAura, f32)> = sources
        .iter()
        .filter(|s| s.side == side)
        .map(|s| {
            (
                s,
                strength_at(pos.distance(s.pos), s.source.radius, s.source.falloff),
            )
        })
        .filter(|(_, strength)| *strength > 0.0)
        .collect();
    reaching.sort_by_key(|(s, _)| s.source.id);
    if reaching.is_empty() {
        return AuraField::unaided(fighter);
    }
    let mut groups: Vec<u16> = reaching
        .iter()
        .map(|(s, _)| s.source.stacking_group)
        .collect();
    groups.sort_unstable();
    groups.dedup();
    let mut total = [0.0f32; 5];
    for group in groups {
        let members: Vec<_> = reaching
            .iter()
            .copied()
            .filter(|(s, _)| s.source.stacking_group == group)
            .collect();
        for (channel, slot) in total.iter_mut().enumerate() {
            // (contribution, full-strength deviation, id), strongest first.
            let mut parts: Vec<(f32, f32, AuraSourceId)> = members
                .iter()
                .map(|(s, strength)| {
                    let full = deviations(s.source.channels)[channel];
                    (full * strength, full, s.source.id)
                })
                .collect();
            parts.sort_by(|a, b| b.0.abs().total_cmp(&a.0.abs()).then_with(|| a.2.cmp(&b.2)));
            let Some((strongest, rest)) = parts.split_first() else {
                continue;
            };
            let stacked = strongest.0 + tuning.second_share * rest.iter().map(|c| c.0).sum::<f32>();
            let cap = tuning.stacking_cap * parts.iter().map(|c| c.1.abs()).fold(0.0f32, f32::max);
            *slot += stacked.clamp(-cap, cap);
        }
    }
    AuraField {
        fighter,
        channels: channels_from(total),
        sources: reaching.iter().map(|(s, _)| s.source.id).collect(),
    }
}

pub fn overlay(
    sources: &[ResolvedAura],
    troops: &[TroopAt],
    tuning: &AuraTuning,
) -> (Vec<AuraSnapshot>, Vec<AuraField>) {
    let auras = sources
        .iter()
        .map(|s| AuraSnapshot {
            source: s.source.id,
            kind: s.source.kind,
            pos: s.pos,
            radius: s.source.radius,
            side: s.side,
        })
        .collect();
    let affected = troops
        .iter()
        .map(|(id, pos, side)| field_for(*id, *pos, *side, sources, tuning))
        .filter(|f| !f.sources.is_empty())
        .collect();
    (auras, affected)
}

pub fn latency_ticks(field: &AuraField, tuning: &AuraTuning) -> u32 {
    let raw = field.channels.latency;
    let latency = if raw.is_finite() { raw.max(0.0) } else { 1.0 };
    ((tuning.rookie_latency_ticks as f32 * latency).round() as u32).max(1)
}

pub fn correction_rate(base: f32, field: &AuraField) -> f32 {
    base * field.channels.correction
}

pub fn discipline_swap_share(base: f32, field: &AuraField) -> f32 {
    if field.channels.discipline > 0.0 {
        base / field.channels.discipline
    } else {
        base
    }
}

pub fn nerve_recovery(base: f32, field: &AuraField) -> f32 {
    base * field.channels.nerve
}

pub fn recovery_rate(base: f32, field: &AuraField) -> f32 {
    base * field.channels.capped().recovery
}

pub fn charisma_potency(cha: i16, level: u8, tuning: &AuraTuning) -> f32 {
    let cha_share = (f32::from(cha - tuning.cha_threshold)
        / f32::from(tuning.cha_full - tuning.cha_threshold))
    .clamp(0.0, 1.0);
    let level_share = if tuning.cha_level_full <= 1 {
        1.0
    } else {
        (f32::from(level.saturating_sub(1)) / f32::from(tuning.cha_level_full - 1)).clamp(0.0, 1.0)
    };
    cha_share * (tuning.cha_level_floor + (1.0 - tuning.cha_level_floor) * level_share)
}

pub fn level_potency(level: u8, tuning: &AuraTuning) -> f32 {
    if level < tuning.level_threshold {
        0.0
    } else if tuning.level_full <= tuning.level_threshold {
        1.0
    } else {
        (f32::from(level - tuning.level_threshold + 1)
            / f32::from(tuning.level_full - tuning.level_threshold + 1))
        .clamp(0.0, 1.0)
    }
}

pub fn troop_source(
    id: AuraSourceId,
    fighter: FighterId,
    cha: i16,
    level: u8,
    known: Known,
    tuning: &AuraTuning,
) -> Option<AuraSource> {
    type Best<'a> = Option<(f32, AuraSourceKind, &'a AuraRecipe)>;
    fn consider<'a>(
        best: &mut Best<'a>,
        potency: f32,
        kind: AuraSourceKind,
        recipe: &'a AuraRecipe,
    ) {
        if potency > 0.0 && best.is_none_or(|(p, _, _)| potency > p) {
            *best = Some((potency, kind, recipe));
        }
    }
    let mut best: Best<'_> = None;
    consider(
        &mut best,
        level_potency(level, tuning),
        AuraSourceKind::Level,
        &tuning.level,
    );
    consider(
        &mut best,
        charisma_potency(cha, level, tuning),
        AuraSourceKind::Charisma,
        &tuning.charisma,
    );
    for (key, recipe) in &tuning.skills {
        if let Some(skill) = known.awake(key) {
            consider(&mut best, 1.0, AuraSourceKind::Skill(skill), recipe);
        }
    }
    best.map(|(potency, kind, recipe)| {
        recipe.source(id, kind, AuraEmitter::Troop(fighter), potency)
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BannerState {
    Carried { by: FighterId },
    Dropped { pos: Vec2 },
    Planted { pos: Vec2 },
    Destroyed,
    Captured { by: Side },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Banner {
    pub item: ItemId,
    pub source_id: AuraSourceId,
    pub side: Side,
    pub state: BannerState,
}

impl Banner {
    pub fn carried(item: ItemId, source_id: AuraSourceId, side: Side, by: FighterId) -> Self {
        Self {
            item,
            source_id,
            side,
            state: BannerState::Carried { by },
        }
    }
    pub fn bearer_down(&mut self, pos: Vec2) {
        self.drop_at(pos);
    }
    pub fn drop_at(&mut self, pos: Vec2) {
        if matches!(self.state, BannerState::Carried { .. }) {
            self.state = BannerState::Dropped { pos };
        }
    }
    pub fn plant(&mut self, pos: Vec2) {
        if matches!(
            self.state,
            BannerState::Carried { .. } | BannerState::Dropped { .. }
        ) {
            self.state = BannerState::Planted { pos };
        }
    }
    pub fn pickup(&mut self, by: FighterId, side: Side) {
        if matches!(
            self.state,
            BannerState::Dropped { .. } | BannerState::Planted { .. }
        ) {
            self.state = if side == self.side {
                BannerState::Carried { by }
            } else {
                BannerState::Captured { by: side }
            };
        }
    }
    pub fn destroy(&mut self) {
        self.state = BannerState::Destroyed;
    }
    pub fn capture(&mut self, by: Side) {
        self.state = BannerState::Captured { by };
    }
    pub fn is_ended(&self) -> bool {
        matches!(
            self.state,
            BannerState::Destroyed | BannerState::Captured { .. }
        )
    }
    pub fn resolved(&self, bearer_pos: Option<Vec2>, tuning: &AuraTuning) -> Option<ResolvedAura> {
        let (emitter, pos) = match self.state {
            BannerState::Carried { .. } => (AuraEmitter::Item(self.item), bearer_pos?),
            BannerState::Dropped { pos } if tuning.banner_emits_when_dropped => {
                (AuraEmitter::Item(self.item), pos)
            }
            BannerState::Planted { pos } => (
                AuraEmitter::Point {
                    pos,
                    side: self.side,
                },
                pos,
            ),
            BannerState::Dropped { .. } | BannerState::Destroyed | BannerState::Captured { .. } => {
                return None;
            }
        };
        Some(ResolvedAura {
            source: tuning
                .item
                .source(self.source_id, AuraSourceKind::Item, emitter, 1.0),
            pos,
            side: self.side,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct AuraUpdate {
    pub fields: Vec<AuraField>,
    pub ended: Vec<AuraSourceId>,
    pub shocks_started: Vec<(FighterId, f32)>,
}

#[derive(Clone, Debug)]
pub struct AuraEngine {
    tuning: AuraTuning,
    live: Vec<AuraSourceId>,
    previous: Vec<AuraField>,
    shocks: Vec<(FighterId, u32)>,
}

impl AuraEngine {
    pub fn new(tuning: AuraTuning) -> Self {
        Self {
            tuning,
            live: Vec::new(),
            previous: Vec::new(),
            shocks: Vec::new(),
        }
    }
    pub fn update(
        &mut self,
        tick: u32,
        sources: &[ResolvedAura],
        troops: &[TroopAt],
    ) -> AuraUpdate {
        let mut live: Vec<AuraSourceId> = sources.iter().map(|s| s.source.id).collect();
        live.sort_unstable();
        live.dedup();
        let ended: Vec<_> = self
            .live
            .iter()
            .copied()
            .filter(|id| !live.contains(id))
            .collect();
        self.shocks.retain(|(_, until)| tick < *until);
        let mut shocks_started = Vec::new();
        for field in &self.previous {
            // A troop no longer passed in (the down) is owed no shock.
            if !troops.iter().any(|(id, _, _)| *id == field.fighter) {
                self.shocks.retain(|(id, _)| *id != field.fighter);
                continue;
            }
            let stood_in_ended = field.sources.iter().any(|id| ended.contains(id));
            let already = self.shocks.iter().any(|(id, _)| *id == field.fighter);
            if stood_in_ended && !already {
                self.shocks
                    .push((field.fighter, tick + self.tuning.shock_latency_ticks));
                shocks_started.push((field.fighter, self.tuning.shock_dip()));
            }
        }
        let fields: Vec<_> = troops
            .iter()
            .map(|(id, pos, side)| field_for(*id, *pos, *side, sources, &self.tuning))
            .collect();
        self.live = live;
        self.previous = fields.clone();
        AuraUpdate {
            fields,
            ended,
            shocks_started,
        }
    }
    /// Fighters in source-loss shock and when each spike ends, for hashing.
    pub fn shocks(&self) -> &[(FighterId, u32)] {
        &self.shocks
    }
    pub fn latency_ticks_for(&self, fighter: FighterId, field: &AuraField, tick: u32) -> u32 {
        let spiked = self
            .shocks
            .iter()
            .any(|(id, until)| *id == fighter && tick < *until);
        latency_ticks(field, &self.tuning)
            + if spiked {
                self.tuning.shock_latency_add_ticks
            } else {
                0
            }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct AuraExamineSource {
    pub source: AuraSourceId,
    pub kind: AuraSourceKind,
    pub strength: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AuraExamine {
    pub fighter: FighterId,
    pub channels: AuraChannels,
    pub latency_ticks: u32,
    pub rookie_latency_ticks: u32,
    pub sources: Vec<AuraExamineSource>,
}

pub fn examine(
    field: &AuraField,
    sources: &[ResolvedAura],
    pos: Vec2,
    tuning: &AuraTuning,
) -> AuraExamine {
    AuraExamine {
        fighter: field.fighter,
        channels: field.channels,
        latency_ticks: latency_ticks(field, tuning),
        rookie_latency_ticks: tuning.rookie_latency_ticks,
        sources: sources
            .iter()
            .filter(|s| field.sources.contains(&s.source.id))
            .map(|s| AuraExamineSource {
                source: s.source.id,
                kind: s.source.kind,
                strength: strength_at(pos.distance(s.pos), s.source.radius, s.source.falloff),
            })
            .collect(),
    }
}

#[cfg(test)]
#[path = "aura_tests.rs"]
mod tests;
