//! Placement maths for the command seat (M6 part 6): presets, dressed
//! slots, drags and order toggles. Pure functions of anchors and data
//! rows; the sim decides what an order does.

use bevy::prelude::*;
use sim::company::{Anchor, CompanySnapshot, Squad, SquadId, SquadOrder};
use sim::fighter::{Fighter, FighterId, Side, Stance};
use sim::troops::TroopKind;

use super::CommandTuning;
use super::company::{MarkKind, OverlayMark};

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
                        shape: Default::default(),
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
                    shape: Default::default(),
                },
            )
        })
        .collect()
}

/// Dressed slot positions along an anchor: the sim's own slots,
/// evenly across its width and wrapping into ranks behind the facing
/// when the width is too narrow to hold the count abreast. The
/// preview promises exactly where the sim will dress them; there is
/// no second geometry here to drift from it.
pub fn slot_positions(anchor: Anchor, count: usize) -> Vec<Vec2> {
    anchor.dressed_slots(count)
}

/// Where a squad's living members belong now: each shield of a formed wall
/// at its place in that, and everyone else dressed along the anchor.
pub(super) fn places(squad: &Squad, anchor: Anchor, fighters: &[Fighter]) -> Vec<Vec2> {
    let living = || {
        let members = squad.members.iter();
        members.filter_map(|m| fighter_of(fighters, *m).filter(|f| f.stance != Stance::Down))
    };
    living()
        .zip(slot_positions(anchor, living().count()))
        .map(|(f, dressed)| f.wall.map_or(dressed, |place| place.slot))
        .collect()
}

/// How a drag edits an anchor. Left-drag places it; right-drag faces
/// and widens it together: direction is the facing, distance from the
/// anchor is half the width.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragMode {
    Move,
    FaceWidth,
    /// Click anywhere, drag the combat line itself: press and cursor
    /// are the line's ends. Release without dragging centres the
    /// squad on the click, keeping its facing and width.
    Line,
}

/// What a left press in the command seat means (Mitchell, 2026-12-31):
/// clicking a squad selects it and nothing else, so the first click
/// never moves the squad it picks; clicking open ground places the
/// selected squad there; pressing on the selected squad itself may
/// become a formation drag, but the click alone orders nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClickPress {
    /// Select this squad; issue no order and start no drag.
    Select(SquadId),
    /// Begin placing this squad: a click on open ground centres it
    /// there, a drag draws its formation line.
    Place(SquadId),
    /// Nothing selected and nothing clicked: no-op.
    Nothing,
}

/// The press decision from the selection and the squad under the
/// cursor, if any.
pub fn click_press(selected: Option<SquadId>, picked: Option<SquadId>) -> ClickPress {
    match picked {
        Some(picked) if Some(picked) != selected => ClickPress::Select(picked),
        _ => match selected {
            Some(selected) => ClickPress::Place(selected),
            None => ClickPress::Nothing,
        },
    }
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
    /// Furthest the cursor has travelled from the grab, in metres.
    travelled: f32,
    /// Whether releasing without dragging is itself the order (a
    /// click on open ground centres the squad there). False when the
    /// press landed on the selected squad: only a real drag counts.
    click_moves: bool,
}

impl Drag {
    pub fn begin(squad: SquadId, anchor: Anchor, grab: Vec2, mode: DragMode) -> Drag {
        Self::begin_line(squad, anchor, grab, mode == DragMode::Line).with_mode(mode)
    }

    /// A combat-line drag. `click_moves` is true for a press on open
    /// ground, false for a press on the selected squad itself.
    pub fn begin_line(squad: SquadId, anchor: Anchor, grab: Vec2, click_moves: bool) -> Drag {
        let current = if click_moves {
            Anchor {
                pos: grab,
                ..anchor
            }
        } else {
            anchor
        };
        Drag {
            squad,
            mode: DragMode::Line,
            start: anchor,
            grab,
            current,
            travelled: 0.0,
            click_moves,
        }
    }

    fn with_mode(mut self, mode: DragMode) -> Drag {
        self.mode = mode;
        if mode != DragMode::Line {
            self.current = self.start;
            self.click_moves = false;
        }
        self
    }

    pub fn update(&mut self, cursor: Vec2, tuning: &CommandTuning) {
        self.travelled = self.travelled.max(cursor.distance(self.grab));
        self.current = match self.mode {
            DragMode::Line => {
                if self.travelled <= 0.4 {
                    if self.click_moves {
                        Anchor {
                            pos: self.grab,
                            ..self.start
                        }
                    } else {
                        self.start
                    }
                } else {
                    let span = cursor - self.grab;
                    // The line faces across its span, on the side the
                    // squad already faced, so drawing left-to-right or
                    // right-to-left never flips the wall's back.
                    let mut facing = span.normalize_or_zero().perp();
                    if facing.dot(self.start.facing) < 0.0 {
                        facing = -facing;
                    }
                    if facing == Vec2::ZERO {
                        facing = self.start.facing;
                    }
                    Anchor {
                        pos: (self.grab + cursor) / 2.0,
                        facing,
                        width: span.length().clamp(tuning.min_width, tuning.max_width),
                        // The set formation is the formation sent:
                        // dragging a wedge places a wedge, it does
                        // not silently become a line.
                        shape: self.start.shape,
                    }
                }
            }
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
                    shape: self.start.shape,
                }
            }
        };
    }

    pub fn current(&self) -> Anchor {
        self.current
    }

    /// Whether this was a drag rather than a selecting click: the
    /// cursor travelled, and the anchor actually changed.
    pub fn moved(&self) -> bool {
        // A line click on open ground is itself the order: release
        // centres the squad there even with no drag travel. A press
        // on the selected squad orders nothing until it drags.
        if self.mode == DragMode::Line && self.click_moves {
            return self.current.pos.distance(self.start.pos) > 0.3
                || (self.current.width - self.start.width).abs() > 0.6
                || self.current.facing.dot(self.start.facing) < 0.995;
        }
        self.travelled > 0.4
            && (self.current.pos.distance(self.start.pos) > 0.3
                || (self.current.width - self.start.width).abs() > 0.6
                || self.current.facing.dot(self.start.facing) < 0.995)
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

/// How many of a squad are still standing. Ghost slots, selection
/// and the overlay all count the living, never the roster: a fallen
/// member keeps no slot, and a squad with none standing is gone.
pub fn standing(squad: &sim::company::Squad, fighters: &[Fighter]) -> usize {
    squad
        .members
        .iter()
        .filter(|m| is_standing(fighters, **m))
        .count()
}

/// One fighter of a fight's whole list. Their id is their place in it, so a
/// squad's members are found without reading everyone for each of them.
pub fn fighter_of(fighters: &[Fighter], id: FighterId) -> Option<&Fighter> {
    let place = usize::try_from(id.0).ok()?;
    fighters.get(place).filter(|f| f.id == id)
}

/// Whether this fighter is there and not down.
pub(crate) fn is_standing(fighters: &[Fighter], id: FighterId) -> bool {
    fighter_of(fighters, id).is_some_and(|f| f.stance != Stance::Down)
}

/// Planned-placement ghost marks, appended by the caller that knows
/// the plan; kept separate so `company_marks` stays snapshot-only.
/// One ghost circle per living member of the squad — never a fixed
/// count, and nothing at all for a squad that is gone or dead.
pub fn planned_marks(
    planned: &[(SquadId, sim::company::Anchor)],
    snapshot: &CompanySnapshot,
    fighters: &[Fighter],
) -> Vec<OverlayMark> {
    let mut marks = Vec::new();
    for (squad, anchor) in planned {
        let Some(living) = snapshot
            .squads
            .iter()
            .find(|s| s.id == *squad)
            .map(|s| standing(s, fighters))
            .filter(|living| *living > 0)
        else {
            continue;
        };
        let forward = anchor.facing.normalize_or_zero();
        let forward = if forward == Vec2::ZERO {
            Vec2::X
        } else {
            forward
        };
        // Circles with a short facing tick off each: where they
        // will stand and which way they will face, nothing else.
        // No line across the formation, no label.
        for slot in slot_positions(*anchor, living) {
            marks.push(OverlayMark::Circle {
                at: slot,
                radius: 0.35,
                kind: MarkKind::Drag,
                side: Side::Blue,
                faint: true,
            });
            marks.push(OverlayMark::Line {
                from: slot,
                to: slot + forward * 0.55,
                kind: MarkKind::Drag,
                side: Side::Blue,
                faint: false,
            });
        }
    }
    marks
}

/// Before the battle, a placement order puts the squad there at
/// once: every living member teleports to its dressed slot (preview
/// and troops are the same picture), facing the anchor's way. This
/// is deployment, not a combat rule — it only runs before tick 0's
/// fight starts, and the sim still gets the same `MoveTo` order.
/// Returns how many troops were placed.
pub fn place_pre_battle(
    fighters: &mut [Fighter],
    snapshot: &CompanySnapshot,
    squad: SquadId,
    anchor: sim::company::Anchor,
) -> usize {
    let Some(squad) = snapshot.squads.iter().find(|s| s.id == squad) else {
        return 0;
    };
    let living: Vec<FighterId> = squad
        .members
        .iter()
        .copied()
        .filter(|m| is_standing(fighters, *m))
        .collect();
    let slots = slot_positions(anchor, living.len());
    let facing = anchor.facing.normalize_or_zero();
    let mut placed = 0;
    for (member, slot) in living.iter().zip(&slots) {
        if let Some(f) = fighters.iter_mut().find(|f| f.id == *member) {
            f.pos = *slot;
            f.prev_pos = *slot;
            if facing != Vec2::ZERO {
                f.facing = facing;
            }
            placed += 1;
        }
    }
    placed
}
