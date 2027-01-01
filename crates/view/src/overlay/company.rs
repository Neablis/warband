//! The command seat's picture and placement maths (M6 part 6), split
//! from `overlay.rs` for the code-size cap. Same ownership: marks and
//! anchors are computed from the snapshot, never rules.

use bevy::prelude::*;
use sim::company::{AdoptionEvent, AdoptionKind, CompanySnapshot, SquadId, SquadOrder};
use sim::fighter::{Fighter, FighterId, Side};
use sim::scenario::Objective;

use crate::SimState;
use crate::draw::to_pixels;

use super::placement::{Drag, order_label, planned_marks, slot_positions, standing};
use super::summary::{
    SUMMARY_MIN, mark_colour, objective_shares, squad_label, squad_summary, summary_marks,
};

/// The command seat's tweakable numbers (M6 part 6). Data, not rules:
/// changing one moves where the prototype places and picks, never who
/// wins. A later part may read these from tuning data; the shape is the
/// contract.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CommandTuning {
    /// Metres between neighbouring preset slots. Dressed slots
    /// themselves are the sim's geometry (`Anchor::SLOT_SPACING`);
    /// this only spaces the preset composition that proposes an
    /// anchor, and defaults to the same number.
    pub slot_spacing: f32,
    /// Metres between preset ranks, behind the facing.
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
            slot_spacing: sim::company::Anchor::SLOT_SPACING,
            rank_gap: sim::company::Anchor::RANK_GAP,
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
    /// One filled-or-empty pip of a squad summary row: the squad's
    /// health pool, its nerve (routed-red while anyone is routed),
    /// and how far it is obeying its order. Aggregated over the
    /// squad, so the command seat can react without a bar per troop.
    Health,
    Nerve,
    Obey,
    Routed,
    Objective,
}

/// One thing the company overlay draws, in metres. The view renders
/// these and holds no rules: every position comes from the snapshot,
/// the fighters, or the drag in hand. `faint` marks the quiet picture:
/// a ground arrow you can see if you look, not one that shouts.
#[derive(Clone, Debug, PartialEq)]
pub enum OverlayMark {
    Line {
        from: Vec2,
        to: Vec2,
        kind: MarkKind,
        side: Side,
        faint: bool,
    },
    Circle {
        at: Vec2,
        radius: f32,
        kind: MarkKind,
        side: Side,
        faint: bool,
    },
    Label {
        squad: SquadId,
        at: Vec2,
        text: String,
    },
}

/// How much of the company picture to draw. Quiet (the default) is the
/// focus squad in full and faint ground arrows for the rest; debug is
/// every squad, slot, target line, aura and label at once.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MarkView {
    /// The squad in full: the selected one while commanding, your own
    /// while possessed (your personal order indicator, nobody else's).
    pub focus: Option<SquadId>,
    pub debug: bool,
    pub ground_arrows: bool,
}
impl Default for MarkView {
    fn default() -> Self {
        MarkView {
            focus: None,
            debug: false,
            ground_arrows: true,
        }
    }
}

/// Which squad gets the full picture: your own while you are in a
/// soldier, the selected one in the command seat.
pub fn focus_squad(sim: &SimState, ui: Option<&CommandUi>) -> Option<SquadId> {
    match sim.driver.possessed {
        Some(who) => sim.world.squad_of(who),
        None => ui.and_then(|ui| ui.selected),
    }
}

/// The whole company overlay as marks: each squad's anchor line and
/// facing tick, the selected squad outlined under its members, its
/// dressed slots, recent adoptions, and the drag being placed. The
/// aggregated health/nerve/obeying summary, member target lines,
/// aura sources and the strategem-order label are debug (O) only:
/// in play the squad cards carry the summary, and the field stays
/// clear. This is the command seat's picture;
/// `company_marks_in_seat` is the same marks from inside a soldier.
pub fn company_marks(
    snapshot: &CompanySnapshot,
    fighters: &[Fighter],
    tick: u32,
    selected: Option<SquadId>,
    drag: Option<&Drag>,
    tuning: &CommandTuning,
    view: MarkView,
) -> Vec<OverlayMark> {
    company_marks_in_seat(snapshot, fighters, tick, selected, drag, tuning, view, true)
}

/// `company_marks` with the seat named. The seat no longer changes
/// the summary (debug shows every squad's, play shows none); it is
/// kept so callers name which seat they draw from.
#[allow(clippy::too_many_arguments)]
pub(crate) fn company_marks_in_seat(
    snapshot: &CompanySnapshot,
    fighters: &[Fighter],
    tick: u32,
    selected: Option<SquadId>,
    drag: Option<&Drag>,
    tuning: &CommandTuning,
    view: MarkView,
    _command_seat: bool,
) -> Vec<OverlayMark> {
    let fighter = |id: FighterId| fighters.iter().find(|f| f.id == id);
    let mut marks = Vec::new();
    for squad in &snapshot.squads {
        let living = standing(squad, fighters);
        if living == 0 && !view.debug {
            // A dead squad leaves no anchor, slots or selection ring
            // on the battlefield.
            continue;
        }
        let dragged = drag.is_some_and(|d| d.squad == squad.id);
        let anchor = if dragged {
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
        // Quiet: only the focus squad is drawn. Other squads get no
        // ground lines at all; their cards carry their state.
        let full = view.debug || view.focus == Some(squad.id);
        if !full {
            continue;
        }
        // The aggregated summary is debug-only now (the squad cards
        // carry it in play): no floating HP/nerve/obey bars or text
        // over a squad in the quiet picture, dragged or not.
        if view.debug
            && living > 0
            && let Some(summary) = squad_summary(snapshot, fighters, squad.id)
            && summary.total >= SUMMARY_MIN
        {
            summary_marks(
                &summary,
                squad.id,
                squad.side,
                squad.commitment_until > tick,
                false,
                &mut marks,
            );
        }
        if dragged {
            // The drag ghost draws this squad's line and one circle
            // per living member; drawing the anchor, slot ticks and
            // selection ring here too is the duplicate-ghost clutter.
            continue;
        }
        // The anchor line across the formation is debug only: in
        // play it read as a blue box nobody could decode.
        if view.debug {
            marks.push(OverlayMark::Line {
                from: anchor.pos - half,
                to: anchor.pos + half,
                kind: MarkKind::Anchor,
                side: squad.side,
                faint: false,
            });
            marks.push(OverlayMark::Line {
                from: anchor.pos,
                to: anchor.pos + forward * 1.5,
                kind: MarkKind::Anchor,
                side: squad.side,
                faint: false,
            });
        }
        if selected == Some(squad.id) {
            selected_outline(squad, fighters, &mut marks);
        }
        // Formation preview: a circle per slot with a short tick
        // the way they will face off it. No lines joining them.
        for slot in slot_positions(anchor, living) {
            marks.push(OverlayMark::Circle {
                at: slot,
                radius: 0.35,
                kind: MarkKind::Slot,
                side: squad.side,
                faint: !view.debug,
            });
            marks.push(OverlayMark::Line {
                from: slot,
                to: slot + forward * 0.55,
                kind: MarkKind::Slot,
                side: squad.side,
                faint: !view.debug,
            });
        }
        // Member target lines are debug-only: in play the only aim
        // line is a possessed archer's own (`aim_indicator`), plus
        // the arc landing ring there is to dodge.
        if view.debug {
            for &member in &squad.members {
                if let Some(f) = fighter(member)
                    && let Some(target) = f.target.and_then(fighter)
                {
                    marks.push(OverlayMark::Line {
                        from: f.pos,
                        to: target.pos,
                        kind: MarkKind::Target,
                        side: squad.side,
                        faint: false,
                    });
                }
            }
        }
        // The ground label duplicates the top banner in quiet mode;
        // it is debug-only now. The drag label below still shows.
        if view.debug {
            let label = squad_label(snapshot, fighters, squad.id)
                .unwrap_or_else(|| order_label(squad.order).to_owned());
            marks.push(OverlayMark::Label {
                squad: squad.id,
                at: anchor.pos + Vec2::new(0.0, 1.2),
                text: format!("{label} · commit {}", squad.commitment_until),
            });
        }
    }
    aura_and_adoption_marks(snapshot, fighters, tick, tuning, view, &mut marks);
    marks
}

/// The selection, clear on the ground under the members
/// themselves — not one big ring around the anchor they were
/// ordered to, which they may be nowhere near. One circle per
/// living member, at the member.
fn selected_outline(
    squad: &sim::company::Squad,
    fighters: &[Fighter],
    marks: &mut Vec<OverlayMark>,
) {
    for &member in &squad.members {
        if let Some(f) = fighters.iter().find(|f| f.id == member)
            && f.stance != sim::fighter::Stance::Down
        {
            marks.push(OverlayMark::Circle {
                at: f.pos,
                radius: 0.6,
                kind: MarkKind::Selected,
                side: squad.side,
                faint: false,
            });
        }
    }
}

/// Aura circles (debug only) and recent adoption marks (focus squad
/// or debug), appended to the squad marks.
fn aura_and_adoption_marks(
    snapshot: &CompanySnapshot,
    fighters: &[Fighter],
    tick: u32,
    tuning: &CommandTuning,
    view: MarkView,
    marks: &mut Vec<OverlayMark>,
) {
    let fighter = |id: FighterId| fighters.iter().find(|f| f.id == id);
    // No aura circles in play, not even faint ones: the ring and
    // its pip were clutter, and who is steadied is the cards' and
    // debug's to say. The debug drawing below is kept whole.
    if view.debug {
        for aura in &snapshot.auras {
            marks.push(OverlayMark::Circle {
                at: aura.pos,
                radius: aura.radius,
                kind: MarkKind::Aura,
                side: aura.side,
                faint: false,
            });
        }
        for field in &snapshot.affected {
            if let Some(f) = fighter(field.fighter) {
                marks.push(OverlayMark::Circle {
                    at: f.pos,
                    radius: 0.55,
                    kind: MarkKind::Aura,
                    side: f.side,
                    faint: false,
                });
            }
        }
    }
    for event in &snapshot.adoptions {
        if tick < event.tick || tick - event.tick > tuning.adoption_show_ticks {
            continue;
        }
        // Adoption marks (the green target lines) are debug only:
        // in play they read as archer target lines and meant
        // nothing at a glance.
        if !view.debug {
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
            faint: false,
        });
        if let AdoptionKind::FactAdopted { who, target } = event.kind
            && let (Some(who), Some(target)) = (fighter(who), fighter(target))
        {
            marks.push(OverlayMark::Line {
                from: who.pos,
                to: target.pos,
                kind: MarkKind::Adoption,
                side: squad.side,
                faint: false,
            });
        }
    }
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
    /// Planned placements not yet dressed at: ghost lines on the
    /// ground, the pause-planning preview.
    pub planned: Vec<(SquadId, sim::company::Anchor)>,
    /// Before the battle starts (waiting/paused at tick 0, as the
    /// sandbox reports it): placement orders teleport the troops to
    /// the preview instead of leaving a ghost to walk to.
    pub pre_battle: bool,
}

impl CommandUi {
    /// A new fight (restart, scenario change) or a finished one:
    /// nothing commanded in the last fight is drawn in this one.
    /// Selection, drag, ghosts and the issued record all go; the
    /// tuning stays, and the next fight is pre-battle again.
    pub fn clear_for_new_fight(&mut self) {
        self.selected = None;
        self.drag = None;
        self.last_possessed = None;
        self.adoptions_at_possess = 0;
        self.returned_adoptions.clear();
        self.issued.clear();
        self.planned.clear();
        self.pre_battle = true;
    }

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

/// Squad position ghosts. A planned placement is a pause-planning
/// preview, so it draws only while paused — in a running fight the
/// standing ghost circles were clutter over ground the squad is
/// already walking to. The drag in hand always draws: it is the
/// cursor's own feedback, gone on release. One ghost per squad:
/// while a squad is being dragged its drag ghost replaces any
/// older planned ghost for it.
pub(crate) fn ghost_marks(
    ui: &CommandUi,
    snapshot: &CompanySnapshot,
    fighters: &[Fighter],
    paused: bool,
) -> Vec<OverlayMark> {
    let mut marks = Vec::new();
    if paused {
        let planned: Vec<(SquadId, sim::company::Anchor)> = ui
            .planned
            .iter()
            .copied()
            .filter(|(id, _)| ui.drag.as_ref().is_none_or(|d| d.squad != *id))
            .collect();
        marks.extend(planned_marks(&planned, snapshot, fighters));
    }
    if let Some(drag) = &ui.drag {
        marks.extend(planned_marks(
            &[(drag.squad, drag.current())],
            snapshot,
            fighters,
        ));
    }
    marks
}

/// Draws the company overlay's lines and circles: the focus squad in
/// full, faint ground arrows for the rest, everything in debug.
/// Labels are `intents`' job.
pub(crate) fn company(
    sim: &SimState,
    ui: Option<&CommandUi>,
    overlays: super::Overlays,
    paused: bool,
    gizmos: &mut Gizmos,
) {
    if sim.world.winner().is_some() {
        return;
    }
    // The objective, drawn where it is: the hold ring itself, with
    // each side's banked time as an arc just outside it (blue
    // inner, red outer), so who is winning the ground and by how
    // much reads without a panel. Display only; the sim banks the
    // time and calls the winner.
    if let Objective::HoldGround {
        center,
        radius,
        hold_steps,
    } = sim.world.objective
    {
        let centre = to_pixels(center);
        let px = crate::figure::PIXELS_PER_METRE;
        gizmos.circle_2d(
            centre,
            radius * px,
            mark_colour(MarkKind::Objective, Side::Blue, false),
        );
        let (blue, red) = objective_shares(sim.world.hold_ticks, hold_steps);
        for (share, out, colour) in [
            (blue, 0.35, Color::srgba(0.45, 0.7, 1.0, 0.95)),
            (red, 0.7, Color::srgba(1.0, 0.45, 0.4, 0.95)),
        ] {
            if share > 0.0 {
                gizmos.arc_2d(
                    Isometry2d::new(centre, Rot2::radians(0.0)),
                    share * std::f32::consts::TAU,
                    (radius + out) * px,
                    colour,
                );
            }
        }
    }
    let snapshot = sim.world.company_snapshot();
    if snapshot.is_empty() {
        return;
    }
    let (selected, drag, tuning) = match ui {
        Some(ui) => (ui.selected, ui.drag.as_ref(), &ui.tuning),
        None => (None, None, &CommandTuning::default()),
    };
    let mut marks = company_marks_in_seat(
        &snapshot,
        &sim.world.fighters,
        sim.world.tick,
        selected,
        drag,
        tuning,
        MarkView {
            focus: focus_squad(sim, ui),
            debug: overlays.debug,
            ground_arrows: overlays.ground_arrows,
        },
        sim.driver.possessed.is_none(),
    );
    if let Some(ui) = ui {
        marks.extend(ghost_marks(ui, &snapshot, &sim.world.fighters, paused));
    }
    for mark in marks {
        match mark {
            OverlayMark::Line {
                from,
                to,
                kind,
                side,
                faint,
            } => {
                gizmos.line_2d(
                    to_pixels(from),
                    to_pixels(to),
                    mark_colour(kind, side, faint),
                );
            }
            OverlayMark::Circle {
                at,
                radius,
                kind,
                side,
                faint,
            } => {
                gizmos.circle_2d(
                    to_pixels(at),
                    radius * crate::figure::PIXELS_PER_METRE,
                    mark_colour(kind, side, faint),
                );
            }
            OverlayMark::Label { .. } => {}
        }
    }
}
