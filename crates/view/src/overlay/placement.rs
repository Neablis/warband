//! Placement maths for the command seat (M6 part 6): presets, dressed
//! slots, drags and order toggles. Pure functions of anchors and data
//! rows; the sim decides what an order does.

use bevy::prelude::*;
use sim::company::{Anchor, SquadId, SquadOrder};
use sim::fighter::FighterId;
use sim::troops::TroopKind;

use super::CommandTuning;

/// One placement preset: a composition placed in one drag's worth of
/// decision. Presets place by position only; there are no role slots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    Mixed,
    ShieldArcher,
    ArchersHold,
}

/// One row of a preset: where a type stands relative to the preset
/// centre, along the facing. `depth` is metres forward, `ends` puts the
/// type beyond the shield line's ends instead of across the middle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PresetRow {
    pub kind: TroopKind,
    pub depth: f32,
    pub ranks: usize,
    pub ends: bool,
}

/// The preset tables. Tweakable data: shields front, archers behind,
/// warriors at the ends because that is where they are placed.
pub fn preset_rows(preset: Preset) -> &'static [PresetRow] {
    const MIXED: &[PresetRow] = &[
        PresetRow {
            kind: TroopKind::Shield,
            depth: 2.2,
            ranks: 1,
            ends: false,
        },
        PresetRow {
            kind: TroopKind::Warrior,
            depth: 2.2,
            ranks: 1,
            ends: true,
        },
        PresetRow {
            kind: TroopKind::Archer,
            depth: -2.2,
            ranks: 1,
            ends: false,
        },
    ];
    const SHIELD_ARCHER: &[PresetRow] = &[
        PresetRow {
            kind: TroopKind::Shield,
            depth: 2.2,
            ranks: 1,
            ends: false,
        },
        PresetRow {
            kind: TroopKind::Archer,
            depth: -2.2,
            ranks: 1,
            ends: false,
        },
    ];
    const ARCHERS_HOLD: &[PresetRow] = &[
        PresetRow {
            kind: TroopKind::Shield,
            depth: 2.2,
            ranks: 1,
            ends: false,
        },
        PresetRow {
            kind: TroopKind::Archer,
            depth: -2.2,
            ranks: 2,
            ends: false,
        },
    ];
    match preset {
        Preset::Mixed => MIXED,
        Preset::ShieldArcher => SHIELD_ARCHER,
        Preset::ArchersHold => ARCHERS_HOLD,
    }
}

/// Where each member stands under a preset centred at `centre` facing
/// `facing`. Members of a type the preset has no row for keep the centre
/// line behind the rest, so a preset never loses a soldier.
pub fn preset_slots(
    preset: Preset,
    centre: Vec2,
    facing: Vec2,
    members: &[(FighterId, TroopKind)],
    tuning: &CommandTuning,
) -> Vec<(FighterId, Vec2)> {
    let forward = facing.normalize_or_zero();
    let forward = if forward == Vec2::ZERO {
        Vec2::X
    } else {
        forward
    };
    let across = forward.perp();
    let rows = preset_rows(preset);
    let count_of = |kind: TroopKind| members.iter().filter(|(_, k)| *k == kind).count();
    // The shield line's half width is what the ends start beyond.
    let shield_half = {
        let shields = count_of(TroopKind::Shield);
        if shields > 1 {
            (shields - 1) as f32 * tuning.slot_spacing / 2.0
        } else {
            0.0
        }
    };
    let mut seen: [(TroopKind, usize); 3] = [
        (TroopKind::Shield, 0),
        (TroopKind::Warrior, 0),
        (TroopKind::Archer, 0),
    ];
    members
        .iter()
        .map(|&(id, kind)| {
            let at = seen
                .iter_mut()
                .find(|(k, _)| *k == kind)
                .map(|(_, n)| {
                    let was = *n;
                    *n += 1;
                    was
                })
                .unwrap_or(0);
            let total = count_of(kind).max(1);
            let row = rows.iter().find(|r| r.kind == kind);
            let (depth, lateral) = match row {
                Some(row) if row.ends => {
                    // Half at each end, filling outward from the shield
                    // line so the middle stays the shields'.
                    let north = total.div_ceil(2);
                    let (side, step) = if at < north {
                        (1.0, at)
                    } else {
                        (-1.0, at - north)
                    };
                    let lateral = side * (shield_half + tuning.slot_spacing * (step + 1) as f32);
                    (row.depth, lateral)
                }
                Some(row) => {
                    let files = total.div_ceil(row.ranks.max(1)).max(1);
                    let (rank, file) = (at / files, at % files);
                    let lateral = (file as f32 - (files - 1) as f32 / 2.0) * tuning.slot_spacing;
                    (row.depth - rank as f32 * tuning.rank_gap, lateral)
                }
                None => (-2.2 - tuning.rank_gap, 0.0),
            };
            (id, centre + forward * depth + across * lateral)
        })
        .collect()
}

/// The anchor each squad dresses at under a preset: the centroid and
/// span of its members' preset slots, facing the asked way. One
/// `MoveTo` per squad is the whole preset.
pub fn preset_anchors(
    preset: Preset,
    centre: Vec2,
    facing: Vec2,
    squads: &[(SquadId, TroopKind, usize)],
    tuning: &CommandTuning,
) -> Vec<(SquadId, Anchor)> {
    let forward = facing.normalize_or_zero();
    let forward = if forward == Vec2::ZERO {
        Vec2::X
    } else {
        forward
    };
    let across = forward.perp();
    // Preset slots are placed per composition, so every squad's members
    // go in together and come back out by squad.
    let mut members: Vec<(FighterId, TroopKind)> = Vec::new();
    let mut owner: Vec<SquadId> = Vec::new();
    for &(squad, kind, count) in squads {
        for _ in 0..count {
            members.push((FighterId(members.len() as u32), kind));
            owner.push(squad);
        }
    }
    let slots = preset_slots(preset, centre, facing, &members, tuning);
    squads
        .iter()
        .map(|&(squad, _, _)| {
            let mine: Vec<Vec2> = slots
                .iter()
                .zip(&owner)
                .filter(|(_, o)| **o == squad)
                .map(|(s, _)| s.1)
                .collect();
            if mine.is_empty() {
                return (
                    squad,
                    Anchor {
                        pos: centre,
                        facing: forward,
                        width: tuning.min_width,
                    },
                );
            }
            let pos = mine.iter().sum::<Vec2>() / mine.len() as f32;
            let lateral: Vec<f32> = mine.iter().map(|p| (*p - pos).dot(across)).collect();
            let width = lateral.iter().copied().fold(f32::MIN, f32::max)
                - lateral.iter().copied().fold(f32::MAX, f32::min);
            (
                squad,
                Anchor {
                    pos,
                    facing: forward,
                    width: width.clamp(tuning.min_width, tuning.max_width),
                },
            )
        })
        .collect()
}

/// Dressed slot positions along an anchor: evenly across its width,
/// wrapping into ranks behind the facing when the width is too narrow
/// for the spacing. What the overlay ticks and a placement promises.
pub fn slot_positions(anchor: Anchor, count: usize, tuning: &CommandTuning) -> Vec<Vec2> {
    if count == 0 {
        return Vec::new();
    }
    let forward = anchor.facing.normalize_or_zero();
    let forward = if forward == Vec2::ZERO {
        Vec2::X
    } else {
        forward
    };
    let across = forward.perp();
    let files = ((anchor.width / tuning.slot_spacing).floor() as usize + 1).clamp(1, count);
    (0..count)
        .map(|i| {
            let (rank, file) = (i / files, i % files);
            let lateral = if files > 1 {
                -anchor.width / 2.0 + anchor.width * file as f32 / (files - 1) as f32
            } else {
                0.0
            };
            anchor.pos + across * lateral - forward * (rank as f32 * tuning.rank_gap)
        })
        .collect()
}

/// How a drag edits an anchor. Left-drag places it; right-drag faces
/// and widens it together: direction is the facing, distance from the
/// anchor is half the width.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragMode {
    Move,
    FaceWidth,
}

/// One placement drag. Updating it issues nothing; finishing it is
/// exactly one `MoveTo`, however many frames the drag took.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drag {
    pub squad: SquadId,
    pub mode: DragMode,
    start: Anchor,
    grab: Vec2,
    current: Anchor,
}

impl Drag {
    pub fn begin(squad: SquadId, anchor: Anchor, grab: Vec2, mode: DragMode) -> Drag {
        Drag {
            squad,
            mode,
            start: anchor,
            grab,
            current: anchor,
        }
    }

    pub fn update(&mut self, cursor: Vec2, tuning: &CommandTuning) {
        self.current = match self.mode {
            DragMode::Move => Anchor {
                pos: self.start.pos + (cursor - self.grab),
                ..self.start
            },
            DragMode::FaceWidth => {
                let out = cursor - self.start.pos;
                // Too short to read a direction: keep the facing the
                // drag had, so a click never spins a squad.
                let facing = if out.length() > 0.25 {
                    out.normalize()
                } else {
                    self.current.facing
                };
                Anchor {
                    pos: self.start.pos,
                    facing,
                    width: (2.0 * out.length()).clamp(tuning.min_width, tuning.max_width),
                }
            }
        };
    }

    pub fn current(&self) -> Anchor {
        self.current
    }

    /// The one order the whole drag emits.
    pub fn finish(self) -> (SquadId, SquadOrder) {
        (self.squad, SquadOrder::MoveTo(self.current))
    }
}

/// The order keys of the command seat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrderKey {
    Hold,
    Advance,
    FallBack,
    Charge,
    Fire,
    ShieldWall,
}

/// The one `SquadOrder` a key emits, given the squad's standing toggle
/// state as the sim reports it. Nothing else rides along.
pub fn toggled_order(key: OrderKey, hold_fire: bool, shield_wall: bool) -> SquadOrder {
    match key {
        OrderKey::Hold => SquadOrder::HoldRank,
        OrderKey::Advance => SquadOrder::Advance,
        OrderKey::FallBack => SquadOrder::FallBack,
        OrderKey::Charge => SquadOrder::Charge,
        OrderKey::Fire => {
            if hold_fire {
                SquadOrder::FireAtWill
            } else {
                SquadOrder::HoldFire
            }
        }
        OrderKey::ShieldWall => SquadOrder::ShieldWall(!shield_wall),
    }
}

/// An order in words, for the strategem-order label over a squad.
pub fn order_label(order: SquadOrder) -> &'static str {
    match order {
        SquadOrder::MoveTo(_) => "move to",
        SquadOrder::HoldRank => "hold rank",
        SquadOrder::Advance => "advance",
        SquadOrder::FallBack => "fall back",
        SquadOrder::Charge => "charge",
        SquadOrder::FireAtWill => "fire at will",
        SquadOrder::HoldFire => "hold fire",
        SquadOrder::ShieldWall(true) => "shield wall",
        SquadOrder::ShieldWall(false) => "wall loosened",
    }
}
