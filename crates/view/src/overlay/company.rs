//! The command seat's picture and placement maths (M6 part 6), split
//! from `overlay.rs` for the code-size cap. Same ownership: marks and
//! anchors are computed from the snapshot, never rules.

use bevy::prelude::*;
use sim::company::{AdoptionEvent, AdoptionKind, CompanySnapshot, SquadId, SquadOrder};
use sim::fighter::{Fighter, FighterId, Side};

use crate::SimState;
use crate::draw::to_pixels;

use super::placement::{Drag, order_label, slot_positions};

/// The command seat's tweakable numbers (M6 part 6). Data, not rules:
/// changing one moves where the prototype places and picks, never who
/// wins. A later part may read these from tuning data; the shape is the
/// contract.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CommandTuning {
    /// Metres between neighbouring dressed slots.
    pub slot_spacing: f32,
    /// Metres between ranks, behind the facing.
    pub rank_gap: f32,
    /// How near a click must be to a squad anchor or member to pick it.
    pub pick_radius: f32,
    /// Narrowest and widest a dragged anchor may dress, in metres.
    pub min_width: f32,
    pub max_width: f32,
    /// Ticks an adoption stays marked after it happens.
    pub adoption_show_ticks: u32,
}

impl Default for CommandTuning {
    fn default() -> Self {
        Self {
            slot_spacing: 1.2,
            rank_gap: 1.2,
            pick_radius: 2.5,
            min_width: 1.2,
            max_width: 30.0,
            adoption_show_ticks: 180,
        }
    }
}

/// Which seat the person is in. Derived from who is possessed, so the
/// sandbox's Tab and V can never disagree with the command UI: nobody
/// possessed is the command seat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seat {
    Command,
    Possessed(FighterId),
}

impl Seat {
    pub fn of(possessed: Option<FighterId>) -> Seat {
        possessed.map_or(Seat::Command, Seat::Possessed)
    }
}

/// What a mark in the company overlay is, for colour and for tests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkKind {
    Anchor,
    Slot,
    Target,
    Aura,
    Adoption,
    Selected,
    Drag,
}

/// One thing the company overlay draws, in metres. The view renders
/// these and holds no rules: every position comes from the snapshot,
/// the fighters, or the drag in hand.
#[derive(Clone, Debug, PartialEq)]
pub enum OverlayMark {
    Line {
        from: Vec2,
        to: Vec2,
        kind: MarkKind,
        side: Side,
    },
    Circle {
        at: Vec2,
        radius: f32,
        kind: MarkKind,
        side: Side,
    },
    Label {
        at: Vec2,
        text: String,
    },
}

/// The whole company overlay as marks: each squad's anchor line and
/// facing tick, its dressed slots, member target lines, aura sources
/// and the troops they reach, recent adoptions, the strategem-order
/// label with its commitment tick, and the drag being placed.
pub fn company_marks(
    snapshot: &CompanySnapshot,
    fighters: &[Fighter],
    tick: u32,
    selected: Option<SquadId>,
    drag: Option<&Drag>,
    tuning: &CommandTuning,
) -> Vec<OverlayMark> {
    let fighter = |id: FighterId| fighters.iter().find(|f| f.id == id);
    let mut marks = Vec::new();
    for squad in &snapshot.squads {
        let anchor = if drag.is_some_and(|d| d.squad == squad.id) {
            drag.map_or(squad.anchor, Drag::current)
        } else {
            squad.anchor
        };
        let forward = anchor.facing.normalize_or_zero();
        let forward = if forward == Vec2::ZERO {
            Vec2::X
        } else {
            forward
        };
        let across = forward.perp();
        let half = across * (anchor.width / 2.0);
        marks.push(OverlayMark::Line {
            from: anchor.pos - half,
            to: anchor.pos + half,
            kind: MarkKind::Anchor,
            side: squad.side,
        });
        marks.push(OverlayMark::Line {
            from: anchor.pos,
            to: anchor.pos + forward * 1.5,
            kind: MarkKind::Anchor,
            side: squad.side,
        });
        if selected == Some(squad.id) {
            marks.push(OverlayMark::Circle {
                at: anchor.pos,
                radius: anchor.width / 2.0 + 0.6,
                kind: MarkKind::Selected,
                side: squad.side,
            });
        }
        for slot in slot_positions(anchor, squad.members.len(), tuning) {
            marks.push(OverlayMark::Line {
                from: slot - forward * 0.3,
                to: slot + forward * 0.3,
                kind: MarkKind::Slot,
                side: squad.side,
            });
        }
        for &member in &squad.members {
            if let Some(f) = fighter(member)
                && let Some(target) = f.target.and_then(fighter)
            {
                marks.push(OverlayMark::Line {
                    from: f.pos,
                    to: target.pos,
                    kind: MarkKind::Target,
                    side: squad.side,
                });
            }
        }
        marks.push(OverlayMark::Label {
            at: anchor.pos + Vec2::new(0.0, 1.2),
            text: format!(
                "S{} {} · commit {}",
                squad.id.0,
                order_label(squad.order),
                squad.commitment_until
            ),
        });
    }
    for aura in &snapshot.auras {
        marks.push(OverlayMark::Circle {
            at: aura.pos,
            radius: aura.radius,
            kind: MarkKind::Aura,
            side: aura.side,
        });
    }
    for field in &snapshot.affected {
        if let Some(f) = fighter(field.fighter) {
            marks.push(OverlayMark::Circle {
                at: f.pos,
                radius: 0.55,
                kind: MarkKind::Aura,
                side: f.side,
            });
        }
    }
    for event in &snapshot.adoptions {
        if tick < event.tick || tick - event.tick > tuning.adoption_show_ticks {
            continue;
        }
        let Some(squad) = snapshot.squads.iter().find(|s| s.id == event.squad) else {
            continue;
        };
        marks.push(OverlayMark::Circle {
            at: squad.anchor.pos,
            radius: 1.2,
            kind: MarkKind::Adoption,
            side: squad.side,
        });
        if let AdoptionKind::FactAdopted { who, target } = event.kind
            && let (Some(who), Some(target)) = (fighter(who), fighter(target))
        {
            marks.push(OverlayMark::Line {
                from: who.pos,
                to: target.pos,
                kind: MarkKind::Adoption,
                side: squad.side,
            });
        }
    }
    if let Some(drag) = drag {
        let anchor = drag.current();
        marks.push(OverlayMark::Label {
            at: anchor.pos + Vec2::new(0.0, 2.0),
            text: format!("placing S{}", drag.squad.0),
        });
    }
    marks
}

/// The command UI's state, shared by input and overlay. Inserted by
/// input on its first frame (the view plugin's resource list is not
/// this part's to edit); absent means nobody has commanded yet.
#[derive(Resource, Debug, Default)]
pub struct CommandUi {
    pub tuning: CommandTuning,
    pub selected: Option<SquadId>,
    pub drag: Option<Drag>,
    /// The soldier to return to from the command seat.
    pub last_possessed: Option<FighterId>,
    /// Adoptions already seen when the current possession began, so
    /// coming back can show what the AI adopted meanwhile.
    pub adoptions_at_possess: usize,
    pub returned_adoptions: Vec<AdoptionEvent>,
    /// Orders this UI has issued, newest last: the prototype's record.
    pub issued: Vec<(SquadId, SquadOrder)>,
}

impl CommandUi {
    /// Records an issued order, keeping the record bounded.
    pub fn record(&mut self, squad: SquadId, order: SquadOrder) {
        self.issued.push((squad, order));
        if self.issued.len() > 64 {
            self.issued.remove(0);
        }
    }

    /// Possession begins: remember the soldier and how much adoption
    /// had already happened. Orders are not touched.
    pub fn began_possessing(&mut self, who: FighterId, adoptions_seen: usize) {
        self.last_possessed = Some(who);
        self.adoptions_at_possess = adoptions_seen;
    }

    /// Back in the command seat: what was adopted meanwhile, for the
    /// overlay and the controls tab to show. Orders stand as they were.
    pub fn returned_to_command(&mut self, adoptions: &[AdoptionEvent]) {
        self.returned_adoptions = adoptions
            .get(self.adoptions_at_possess..)
            .unwrap_or_default()
            .to_vec();
        self.drag = None;
    }
}

fn mark_colour(kind: MarkKind, side: Side) -> Color {
    match kind {
        MarkKind::Anchor => match side {
            Side::Blue => Color::srgba(0.45, 0.7, 1.0, 0.95),
            Side::Red => Color::srgba(1.0, 0.45, 0.4, 0.95),
        },
        MarkKind::Slot => Color::srgba(0.9, 0.9, 0.9, 0.55),
        MarkKind::Target => Color::srgba(1.0, 0.3, 0.25, 0.35),
        MarkKind::Aura => Color::srgba(1.0, 0.8, 0.3, 0.6),
        MarkKind::Adoption => Color::srgba(0.4, 1.0, 0.55, 0.9),
        MarkKind::Selected => Color::srgba(0.3, 0.95, 1.0, 0.9),
        MarkKind::Drag => Color::srgba(1.0, 0.95, 0.4, 0.95),
    }
}

/// Draws the company overlay's lines and circles. Always on: it is the
/// command seat's picture, not a debug view. Labels are `intents`' job.
pub(crate) fn company(sim: &SimState, ui: Option<&CommandUi>, gizmos: &mut Gizmos) {
    let snapshot = sim.world.company_snapshot();
    if snapshot.is_empty() {
        return;
    }
    let (selected, drag, tuning) = match ui {
        Some(ui) => (ui.selected, ui.drag.as_ref(), &ui.tuning),
        None => (None, None, &CommandTuning::default()),
    };
    let marks = company_marks(
        &snapshot,
        &sim.world.fighters,
        sim.world.tick,
        selected,
        drag,
        tuning,
    );
    for mark in marks {
        match mark {
            OverlayMark::Line {
                from,
                to,
                kind,
                side,
            } => {
                gizmos.line_2d(to_pixels(from), to_pixels(to), mark_colour(kind, side));
            }
            OverlayMark::Circle {
                at,
                radius,
                kind,
                side,
            } => {
                gizmos.circle_2d(
                    to_pixels(at),
                    radius * crate::figure::PIXELS_PER_METRE,
                    mark_colour(kind, side),
                );
            }
            OverlayMark::Label { .. } => {}
        }
    }
}
