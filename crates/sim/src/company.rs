//! M6 The company: the contracts every later part compiles against.
//!
//! Part 1 lands shapes only: no behavior, no hash movement. Orders are
//! the only command language (player, squad AI and army AI all speak
//! [`SquadOrder`]), a squad is a command grouping and nothing else, and
//! an aura source is a data recipe emitting one execution-quality field,
//! whoever or whatever emits it. The rules that move troops live in the
//! parts that follow; a shape here gains a field only by a sequenced
//! contract part.

use glam::Vec2;
use serde::{Deserialize, Serialize};

use crate::fighter::{FighterId, Side};
use crate::skills::Skill;

/// A squad's identity within one fight, assigned in spawn order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SquadId(pub u16);

/// How a squad dresses around its anchor. Line is the dragged rank;
/// wedge puts one soldier at the point and widening ranks behind;
/// column dresses two abreast for moving through a gap.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Formation {
    #[default]
    Line,
    Wedge,
    Column,
}

impl Formation {
    /// The next shape in the command seat's F cycle.
    pub fn next(self) -> Self {
        match self {
            Self::Line => Self::Wedge,
            Self::Wedge => Self::Column,
            Self::Column => Self::Line,
        }
    }

    /// Short label for controls and banners.
    pub fn label(self) -> &'static str {
        match self {
            Self::Line => "line",
            Self::Wedge => "wedge",
            Self::Column => "column",
        }
    }
}

/// Where a squad stands, which way it faces, and how wide it dresses,
/// in metres. Placement is the commander's composition decision; there
/// are no role slots to fill.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Anchor {
    /// Centre of the squad's front rank; further ranks dress behind
    /// the facing (see [`Anchor::dressed_slot`]).
    pub pos: Vec2,
    /// Which way the squad faces, of any length. Zero keeps the facing.
    pub facing: Vec2,
    /// Width of the dressed line, in metres.
    pub width: f32,
    /// Dressing shape; absent in old data means line.
    #[serde(default)]
    pub shape: Formation,
}

impl Default for Anchor {
    fn default() -> Self {
        Self {
            pos: Vec2::ZERO,
            facing: Vec2::X,
            width: 0.0,
            shape: Formation::Line,
        }
    }
}

impl Anchor {
    /// A line anchor: the common case, without spelling the shape.
    pub fn line(pos: Vec2, facing: Vec2, width: f32) -> Self {
        Self {
            pos,
            facing,
            width,
            shape: Formation::Line,
        }
    }

    /// A line anchor at `pos` facing `target`.
    pub fn toward(pos: Vec2, target: Vec2, width: f32) -> Self {
        Self::line(pos, target - pos, width)
    }

    /// Metres between neighbouring dressed slots abreast. The one
    /// spacing the preview, placement, execution and compliance all
    /// dress by, so a dragged line and the troops who take it up are
    /// the same picture.
    pub const SLOT_SPACING: f32 = 1.2;
    /// Metres between ranks, behind the facing.
    pub const RANK_GAP: f32 = 1.2;

    /// How many stand abreast in the front rank for `count` troops:
    /// as many as the width holds at slot spacing, never more than
    /// there are troops. A narrow line dresses deep, a wide one
    /// shallow; the width and the count together decide the depth.
    pub fn files(&self, count: usize) -> usize {
        if count == 0 {
            return 0;
        }
        let width = if self.width.is_finite() {
            self.width.max(0.0)
        } else {
            0.0
        };
        // The hair of tolerance: 13.2 / 1.2 is 10.999… in f32, and a
        // line drawn exactly wide enough for twelve must hold twelve.
        ((width / Self::SLOT_SPACING + 0.0001).floor() as usize)
            .saturating_add(1)
            .clamp(1, count)
    }

    /// Where the `index`-th of `count` standing members dresses, in
    /// member order: across the front rank first, then rank by rank
    /// behind the facing. `pos` is the front rank's centre.
    pub fn dressed_slot(&self, index: usize, count: usize) -> Vec2 {
        let files = self.files(count);
        if files == 0 {
            return self.pos;
        }
        let forward = self.facing.normalize_or_zero();
        let forward = if forward == Vec2::ZERO {
            Vec2::X
        } else {
            forward
        };
        let width = if self.width.is_finite() {
            self.width.max(0.0)
        } else {
            0.0
        };
        match self.shape {
            Formation::Wedge => {
                // Ranks of 1, 2, 3... behind the point at `pos`. A
                // wide drag spreads the files so the widest rank
                // fills the dragged width, as a line does; a narrow
                // one keeps slot spacing.
                let mut rank = 0usize;
                let mut before = 0usize;
                while before + rank < index {
                    before += rank + 1;
                    rank += 1;
                }
                let file = index - before;
                // Widest rank has `ranks` files; spread them over
                // the dragged width, never under slot spacing.
                let ranks = (((8 * count + 1) as f32).sqrt() - 1.0) / 2.0;
                let spacing = (width / (ranks.ceil() - 1.0).max(1.0)).max(Self::SLOT_SPACING);
                let lateral = (file as f32 - rank as f32 / 2.0) * spacing;
                return self.pos + forward.perp() * lateral
                    - forward * (rank as f32 * Self::RANK_GAP);
            }
            Formation::Column => {
                // Two files fill the dragged width between them,
                // never closer than slot spacing.
                let (rank, file) = (index / 2, index % 2);
                let lateral = (file as f32 - 0.5) * width.max(Self::SLOT_SPACING);
                return self.pos + forward.perp() * lateral
                    - forward * (rank as f32 * Self::RANK_GAP);
            }
            Formation::Line => {}
        }
        let (rank, file) = (index / files, index % files);
        let lateral = if files > 1 {
            -width / 2.0 + width * file as f32 / (files - 1) as f32
        } else {
            0.0
        };
        self.pos + forward.perp() * lateral - forward * (rank as f32 * Self::RANK_GAP)
    }

    /// Every dressed slot for `count` standing members, in member
    /// order. What a placement preview promises is exactly this.
    pub fn dressed_slots(&self, count: usize) -> Vec<Vec2> {
        (0..count)
            .map(|index| self.dressed_slot(index, count))
            .collect()
    }
}

/// Who a squad's soldiers prefer to fight. A default the individual may
/// break at a positional price, never a cage.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TargetPolicy {
    /// The closest enemy each soldier can reach.
    #[default]
    Nearest,
    /// One named enemy for the whole squad.
    Focus(FighterId),
    /// The enemy closest to falling.
    Weakest,
    /// Enemy shooters before enemy blades.
    RangedFirst,
}

/// The only command language: player, squad AI and army AI all speak it.
/// The old per-type `Order` in `troops.rs` is migrated onto this by
/// part 2, not kept as a second language.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum SquadOrder {
    /// Dress at this anchor: place, facing and width together.
    MoveTo(Anchor),
    /// Stay dressed at the current anchor. The order a squad starts
    /// under, so no order never means inventing a purpose.
    #[default]
    HoldRank,
    /// Move toward the enemy, keeping the dressed line.
    Advance,
    /// Give ground toward the squad's own side, keeping the line.
    FallBack,
    /// Close and fight: charge, then chase what breaks.
    Charge,
    /// Shooters loose as targets present.
    FireAtWill,
    /// Shooters hold their draw until told otherwise.
    HoldFire,
    /// Shields locked (`true`) or loosened (`false`).
    ShieldWall(bool),
}

/// A command grouping and nothing else: membership, anchor, current
/// order, target policy. No leader field that commands; a veteran in
/// the squad is an aura source, not a rung.
#[derive(Clone, Debug, PartialEq)]
pub struct Squad {
    pub id: SquadId,
    pub side: Side,
    pub name: String, // Shown. No fight rule reads it, and it is not hashed.
    /// Members in spawn order. A fighter is in at most one squad.
    pub members: Vec<FighterId>,
    pub anchor: Anchor,
    pub order: SquadOrder,
    pub target_policy: TargetPolicy,
    /// Tick the current order was issued.
    pub issued_tick: u32,
    /// Tick from which the current order is executed. Until then the
    /// squad executes the order it already had: commitment is what
    /// makes re-issuing cost time instead of being free.
    pub commitment_until: u32,
}

impl Squad {
    /// A squad at its anchor, holding rank under the default policy,
    /// with no order yet committed.
    pub fn new(id: SquadId, side: Side, members: Vec<FighterId>, anchor: Anchor) -> Self {
        Self {
            id,
            side,
            name: String::new(),
            members,
            anchor,
            order: SquadOrder::default(),
            target_policy: TargetPolicy::default(),
            issued_tick: 0,
            commitment_until: 0,
        }
    }
}

/// What kind of adoption happened. Adoption itself is a rule in part 2;
/// the event is how the overlay and the metrics see it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AdoptionKind {
    /// A captain's order taken wholesale by the squad.
    OrderAdopted,
    /// A soldier's chosen target accounted for, not copied: the squad
    /// knows that target is claimed and does not all chase it.
    FactAdopted {
        /// The soldier whose choice was adopted, usually the possessed one.
        who: FighterId,
        /// The target they chose.
        target: FighterId,
    },
}

/// One adoption, stamped with the tick and squad it belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AdoptionEvent {
    pub tick: u32,
    pub squad: SquadId,
    pub kind: AdoptionKind,
}

/// A timed individual action. Verbs ride on `Command` beside movement
/// and attack (part 2 wires the field), so AI troops use the same verbs
/// the player does (invariant 3). Each is a shared primitive with data
/// costs, never a private class system (invariant 5). Archer aim keeps
/// the existing `aim` offset field on `Command`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Verb {
    /// Close distance fast and strike on arrival.
    DashStrike {
        /// Direction of the dash, of any length.
        dir: Vec2,
    },
    /// A timed shield action against a volley or a charge.
    BracePulse,
    /// Shove a lane open, or shut, for archers and flankers.
    LaneShove {
        /// Direction of the shove, of any length.
        dir: Vec2,
    },
    /// The possessed archer's own shot: her target, her arc, her moment,
    /// within the same draw and ammo rules AI archers use.
    PersonalShot {
        /// The named target, or `None` to shoot by policy.
        target: Option<FighterId>,
        /// Lobbed over what is in the lane, rather than flat through it.
        arcing: bool,
    },
}

/// The execution-quality channels an aura field carries. Each is a plain
/// multiplier the execution layer reads; `1.0` is unaided. Recovery is
/// capped in data at +5% and never touches damage or health.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct AuraChannels {
    /// Order latency multiplier: below 1.0, orders land sooner.
    pub latency: f32,
    /// Formation correction rate multiplier.
    pub correction: f32,
    /// Target discipline: above 1.0, fewer off-policy target swaps.
    pub discipline: f32,
    /// Nerve recovery rate multiplier.
    pub nerve: f32,
    /// Stamina and guard recovery multiplier, capped at
    /// [`AuraChannels::RECOVERY_CAP`].
    pub recovery: f32,
}

impl AuraChannels {
    /// Unaided execution: every channel at 1.0.
    pub const NEUTRAL: Self = Self {
        latency: 1.0,
        correction: 1.0,
        discipline: 1.0,
        nerve: 1.0,
        recovery: 1.0,
    };

    /// The data ceiling on recovery: +5%, never more, from any recipe.
    pub const RECOVERY_CAP: f32 = 1.05;

    /// Channels from a recipe row, with recovery held to its ceiling.
    /// A non-finite recovery reads as unaided rather than as the cap:
    /// bad data must not hand out the bonus.
    pub fn new(latency: f32, correction: f32, discipline: f32, nerve: f32, recovery: f32) -> Self {
        Self {
            latency,
            correction,
            discipline,
            nerve,
            recovery,
        }
        .capped()
    }

    /// The same channels with recovery held to its ceiling. Serde reads
    /// fields directly, so a row read from tuning data is capped by
    /// calling this, not by the constructor.
    pub fn capped(self) -> Self {
        let recovery = if self.recovery.is_finite() {
            self.recovery.min(Self::RECOVERY_CAP)
        } else {
            1.0
        };
        Self { recovery, ..self }
    }
}

impl Default for AuraChannels {
    fn default() -> Self {
        Self::NEUTRAL
    }
}

/// An aura source's identity within one fight.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct AuraSourceId(pub u32);

/// A carried or planted thing's identity within one fight: a banner, a
/// standard. Picking one up makes the picker its bearer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ItemId(pub u32);

/// What emits an aura field. The field does not care which: swapping the
/// emitter for the same recipe row gives the same field.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AuraEmitter {
    /// A soldier: their charisma, level or skill is the recipe.
    Troop(FighterId),
    /// A thing: a banner carried, dropped or planted.
    Item(ItemId),
    /// A place: a planted standard, a held point.
    Point { pos: Vec2, side: Side },
}

/// Which recipe row a source came from. Recipes are tuning data rows
/// keyed by this kind; a new way to inspire troops is a new row, never
/// private code for one kind (invariant 5). The kind is kept on the
/// source so the overlay can say why, and measurement can split by it,
/// while the field itself stays kind-blind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AuraSourceKind {
    /// Charisma scaled by level.
    Charisma,
    /// The veteran recipe: past a level/experience threshold, not by class.
    Level,
    /// A named skill the bearer has.
    Skill(Skill),
    /// An item such as a banner or standard.
    Item,
}

/// What can end an aura source. A source names every condition that
/// applies to it; part 4 owns the transitions, including a carried
/// banner being planted, dropped, destroyed or captured.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AuraEnd {
    /// The bearer goes down.
    BearerDown,
    /// The item leaves the bearer's hands.
    ItemDropped,
    /// The item is planted and stops moving with a bearer.
    Planted,
    /// The item is destroyed.
    Destroyed,
    /// The other side takes the item or the point.
    Captured,
    /// The skill's condition stops holding.
    SkillLapses,
}

/// One aura source: a recipe row made live in a fight. Sources are data;
/// `veteran` is one recipe among several.
#[derive(Clone, Debug, PartialEq)]
pub struct AuraSource {
    pub id: AuraSourceId,
    pub kind: AuraSourceKind,
    pub emitter: AuraEmitter,
    /// Outer reach in metres: strength is zero at and past this. The
    /// starting recipe reaches 16 m.
    pub radius: f32,
    /// Width of the fade band inside `radius`, in metres: full strength
    /// within `radius - falloff`, fading linearly to zero at `radius`.
    /// The starting recipe fades over 8 m, so full within 8 m, half at
    /// 12 m, zero at 16 m.
    pub falloff: f32,
    /// The channels at full strength, before falloff and stacking.
    pub channels: AuraChannels,
    /// Sources in one group stack under one cap instead of adding up.
    /// Group 0 is the default: one group, so a banner does not double a
    /// veteran for free.
    pub stacking_group: u16,
    /// Every condition that can end this source.
    pub end: Vec<AuraEnd>,
}

/// One fighter's aura snapshot: total channels after falloff and
/// stacking, plus the sources contributing, so the overlay and examine
/// panel can say why a rookie is suddenly competent, and the
/// source-swap test can compare fields directly.
#[derive(Clone, Debug, PartialEq)]
pub struct AuraField {
    pub fighter: FighterId,
    pub channels: AuraChannels,
    /// Contributing sources, in source-id order.
    pub sources: Vec<AuraSourceId>,
}

impl AuraField {
    /// No source reaches this fighter: neutral channels, no sources.
    pub fn unaided(fighter: FighterId) -> Self {
        Self {
            fighter,
            channels: AuraChannels::NEUTRAL,
            sources: Vec::new(),
        }
    }
}

/// One aura as the overlay draws it: where it is centred and how far it
/// reaches, with the emitter already resolved to a place, so the view
/// renders it and holds no rules.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AuraSnapshot {
    pub source: AuraSourceId,
    pub kind: AuraSourceKind,
    pub pos: Vec2,
    /// Outer reach in metres, as on [`AuraSource::radius`].
    pub radius: f32,
    pub side: Side,
}

/// The role unlock a compliant fighter has live.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrderUnlock {
    ShieldWall,
    Volley,
    Lunge,
}

/// One fighter's personal order compliance, read-only for the UI:
/// the own-orders indicator and nothing about anyone else's orders
/// beyond their squad's coherence. The unlock name is tuning data,
/// present only while the buff is live; disobeying loses the buff
/// and nothing else.
#[derive(Clone, Debug, PartialEq)]
pub struct OrderCompliance {
    pub who: FighterId,
    pub squad: Option<SquadId>,
    pub order: Option<SquadOrder>,
    pub compliance: f32,
    pub anchor_score: f32,
    pub role_score: f32,
    pub order_score: f32,
    pub buff_active: bool,
    pub squad_coherence: f32,
    pub unlock: Option<OrderUnlock>,
    pub unlock_name: Option<String>,
    pub shield_wall_locked: bool,
    pub arc_cooldown_left: u16,
    pub lunge_cooldown_left: u16,
    pub nerve: f32,
    pub routed: bool,
    pub escaped: bool,
}

/// Everything the command overlay shows, read-only: squads with anchor,
/// order, target policy and commitment state, recent adoption events,
/// aura radii and affected troops. The view renders it and holds no
/// rules (invariant 2).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CompanySnapshot {
    pub squads: Vec<Squad>,
    /// Recent adoption events, oldest first.
    pub adoptions: Vec<AdoptionEvent>,
    pub auras: Vec<AuraSnapshot>,
    /// Per-fighter fields for troops a source reaches.
    pub affected: Vec<AuraField>,
}

impl CompanySnapshot {
    /// The snapshot of an empty world: nothing in any list.
    pub fn empty() -> Self {
        Self::default()
    }

    /// Whether there is nothing to show.
    pub fn is_empty(&self) -> bool {
        self.squads.is_empty()
            && self.adoptions.is_empty()
            && self.auras.is_empty()
            && self.affected.is_empty()
    }
}

/// Measurement arms, settable from tuning/scenario data. An ablation
/// switch is a measuring instrument, not a gameplay option: all on is
/// the game, one off is an experiment. A partial data row names only
/// the arm it turns off.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Ablations {
    #[serde(default = "on")]
    pub adoption: bool,
    #[serde(default = "on")]
    pub policy: bool,
    #[serde(default = "on")]
    pub formation: bool,
    #[serde(default = "on")]
    pub aura: bool,
}

/// The serde default for an ablation arm: on, unless data says off.
fn on() -> bool {
    true
}

impl Default for Ablations {
    fn default() -> Self {
        Self {
            adoption: true,
            policy: true,
            formation: true,
            aura: true,
        }
    }
}

#[cfg(test)]
#[path = "company_tests.rs"]
mod tests;
