//! What the rules see, drawn over the fight: how far and how wide each attack
//! reaches, what a guard covers, and what each AI means to do.

use std::collections::HashSet;
use std::f32::consts::FRAC_PI_2;

use bevy::prelude::*;
use sim::ai::Intent;
use sim::company::{CompanySnapshot, SquadId};
use sim::fighter::{AttackKind, Fighter, FighterId, Stance};

use crate::draw::{AIM_HEIGHT, Zoom, feet, snapped, to_pixels};
use crate::{Blend, SimState};

/// Art pixels above the feet that an intent is written.
const INTENT_HEIGHT: f32 = 24.0;

/// How much helper drawing is on screen. The defaults are the quiet
/// picture a player needs: the selected squad outlined under its
/// members, subtle ground arrows for the rest, bars only under your
/// own soldier, the objective ring, and a possessed archer's aim.
/// `debug` (O) is the old everything-at-once view, for working on
/// the game: reach and guard arcs, aura circles, target lines and
/// the floating squad summary all live there now.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Overlays {
    /// Every arc, intent word, aura, label and bar, for everyone.
    pub debug: bool,
    /// Bars under everyone standing, not just your own soldier.
    pub all_bars: bool,
    /// Faint anchor-and-facing arrows and aggregated summary pips
    /// for squads that are not selected.
    pub ground_arrows: bool,
}
impl Default for Overlays {
    fn default() -> Self {
        Overlays {
            debug: false,
            all_bars: false,
            ground_arrows: true,
        }
    }
}

mod company;
mod placement;
mod summary;

pub use company::{
    CommandTuning, CommandUi, MarkKind, MarkView, OverlayMark, Seat, company_marks, focus_squad,
};
pub(crate) use company::{company, company_marks_in_seat};
pub(crate) use placement::is_standing;
pub use placement::{
    ClickPress, Drag, DragMode, OrderKey, Preset, PresetRow, click_press, fighter_of, order_label,
    place_pre_battle, planned_marks, preset_anchors, preset_rows, preset_slots, slot_positions,
    standing, toggled_order,
};
pub use summary::{SquadSummary, squad_label, squad_summary};

/// The words over one fighter's head.
#[derive(Component)]
pub(crate) struct IntentText(FighterId);

/// The rotation that centres an arc of `arc` radians on `facing`. Bevy starts an
/// arc straight up and runs it anticlockwise.
fn arc_start(facing: Vec2, arc: f32) -> f32 {
    facing.to_angle() - FRAC_PI_2 - arc / 2.0
}

fn words(intent: Intent) -> &'static str {
    match intent {
        Intent::Approach => "approach",
        Intent::Circle => "circle",
        Intent::BackOff => "back off",
        Intent::Block => "block",
        Intent::Dodge => "dodge",
        Intent::Strike => "strike",
        Intent::Punish => "punish",
        Intent::Feint => "feint",
        Intent::HangBack => "hang back",
        Intent::Shove => "shove",
    }
}

/// Which attack's arc to show: the one under way, or else the quick.
fn shown(f: &Fighter) -> AttackKind {
    match f.stance {
        Stance::WindUp { kind, .. } | Stance::Active { kind, .. } => kind,
        Stance::Ready
        | Stance::Guarding
        | Stance::Recovery { .. }
        | Stance::Staggered { .. }
        | Stance::Dodging { .. }
        | Stance::Broken { .. }
        | Stance::Drawing { .. }
        | Stance::Down => AttackKind::Quick,
    }
}

fn arc(gizmos: &mut Gizmos, centre: Vec2, facing: Vec2, degrees: f32, radius: f32, colour: Color) {
    let angle = degrees.to_radians();
    let start = arc_start(facing, angle);
    gizmos.arc_2d(
        Isometry2d::new(centre, Rot2::radians(start)),
        angle,
        radius,
        colour,
    );
    // The sides, unless it goes all the way round.
    if degrees < 360.0 {
        for turn in [-0.5, 0.5] {
            let edge = Vec2::from_angle(facing.to_angle() + turn * angle);
            gizmos.line_2d(centre, centre + edge * radius, colour);
        }
    }
}

/// Whether the fight is paused, for the planned-placement ghosts:
/// the blend stops advancing (`per_tick` 0 while paused or held)
/// and the tick has stood still for a few drawn frames, so a brief
/// hit-stop hold does not flash the ghosts into a running fight.
/// Returns the verdict and the still-frame count to carry on.
pub(crate) fn paused_still(per_tick: f32, last_tick: u32, tick: u32, still: u32) -> (bool, u32) {
    let still = if tick == last_tick {
        still.saturating_add(1)
    } else {
        0
    };
    (per_tick == 0.0 && still >= 8, still)
}

pub(crate) fn arcs(
    on: Res<Overlays>,
    sim: Res<SimState>,
    ui: Option<Res<CommandUi>>,
    (time, zoom, blend): (Res<Time<Fixed>>, Res<Zoom>, Res<Blend>),
    mut still: Local<(u32, u32)>,
    mut gizmos: Gizmos,
) {
    let (paused, frames) = paused_still(blend.per_tick, still.0, sim.world.tick, still.1);
    *still = (sim.world.tick, frames);
    company(&sim, ui.as_deref(), *on, paused, &mut gizmos);
    // Reach and guard arcs are debug (O) only: in play the red and
    // yellow arcs around every guard were clutter, and the one arc
    // that is feedback — a possessed soldier's timed guard — is
    // drawn by `aim_indicator` either way.
    if !on.debug {
        return;
    }
    let tuning = &sim.world.tuning;
    for f in &sim.world.fighters {
        if f.stance == Stance::Down {
            continue;
        }
        // Around the body's middle on screen, where aim is taken from.
        let at = snapped(feet(f, time.overstep_fraction()), *zoom);
        let centre = at + Vec2::new(0.0, AIM_HEIGHT);
        let numbers = match shown(f) {
            AttackKind::Quick => &tuning.quick,
            AttackKind::Heavy => &tuning.heavy,
            AttackKind::Shove | AttackKind::Arrow => &tuning.shove,
        };
        // A blow lands on a body whose edge is inside this.
        let reach = to_pixels(Vec2::new(numbers.reach, 0.0)).x;
        arc(
            &mut gizmos,
            centre,
            f.facing,
            numbers.arc_deg,
            reach,
            Color::srgb(1.0, 0.35, 0.25),
        );
        let near = to_pixels(Vec2::new(tuning.body_radius * 2.0, 0.0)).x;
        let yellow = if f.stance == Stance::Guarding {
            Color::srgb(1.0, 0.9, 0.2)
        } else {
            Color::srgba(1.0, 0.9, 0.2, 0.25)
        };
        arc(
            &mut gizmos,
            centre,
            f.facing,
            tuning.guard_arc_deg,
            near,
            yellow,
        );
    }
}

/// The leading indicator for the person's own draw: where the arrow will
/// land, from the sim's own preview sums, so aiming an arcing shot is a
/// choice rather than a guess. Always shown, overlays or not: it is part of
/// playing an archer, not a debug view.
pub(crate) fn aim_indicator(sim: Res<SimState>, mut gizmos: Gizmos) {
    let Some(who) = sim.driver.possessed else {
        return;
    };
    // Possessed guard arc, always: intercepting is facing plus timing.
    // Bright inside the timed window, dim while merely holding.
    if let Some(f) = sim.world.fighters.iter().find(|f| f.id == who)
        && f.stance == Stance::Guarding
    {
        let centre = to_pixels(f.pos) + Vec2::new(0.0, AIM_HEIGHT);
        let timed = f.guard_age <= sim.world.tuning.guard_perfect_steps;
        let colour = if timed {
            Color::srgba(1.0, 0.95, 0.4, 0.95)
        } else {
            Color::srgba(1.0, 0.9, 0.2, 0.4)
        };
        let arc_deg = f.stats.guard_arc_deg * sim.world.tuning.guard_arrow_arc_share;
        arc(&mut gizmos, centre, f.facing, arc_deg, 14.0, colour);
    }
    let Some(shot) = sim::arrows::preview_shot(&sim.world, who) else {
        return;
    };
    let start = to_pixels(shot.start) + Vec2::new(0.0, AIM_HEIGHT);
    let landing = to_pixels(shot.landing);
    if shot.arcing {
        let gold = Color::srgba(1.0, 0.72, 0.2, 0.95);
        // Trajectory dots along the arc the arrow will fly, height as drawn
        // in flight, so the eye can follow it to the ring.
        let span = shot.start.distance(shot.landing);
        for dot in 1..=12 {
            let part = dot as f32 / 13.0;
            let at = to_pixels(shot.start.lerp(shot.landing, part));
            let height = span * part * (1.0 - part);
            gizmos.circle_2d(
                at + Vec2::new(
                    0.0,
                    AIM_HEIGHT + height * crate::figure::PIXELS_PER_METRE * 0.6,
                ),
                1.8,
                Color::srgba(1.0, 0.8, 0.35, 0.85),
            );
        }
        // Landing ring sized to the scatter, centre marked, cross for the eye.
        // Exactly the scatter circle: near tight, far wide, growing live
        // as the hold sweeps the ring out.
        let ring = shot.scatter * crate::figure::PIXELS_PER_METRE;
        gizmos.circle_2d(landing, ring, gold);
        gizmos.circle_2d(landing, 2.0, gold);
        gizmos.line_2d(
            landing - Vec2::new(ring, 0.0),
            landing + Vec2::new(ring, 0.0),
            gold,
        );
        gizmos.line_2d(
            landing - Vec2::new(0.0, ring),
            landing + Vec2::new(0.0, ring),
            gold,
        );
    } else {
        // Flat: a pale lane line and reticle at range, brightening with draw.
        let alpha = 0.35 + 0.6 * shot.fraction;
        let pale = Color::srgba(0.94, 0.9, 0.78, alpha);
        let end = landing + Vec2::new(0.0, AIM_HEIGHT);
        gizmos.line_2d(start, end, pale);
        gizmos.circle_2d(end, 5.0, pale);
        gizmos.circle_2d(end, 1.5, pale);
    }
}

/// What the overlay needs of the company: auras and adoptions are shown by
/// debug alone, and are not worked out without it.
fn shown_company(sim: &SimState, overlays: Overlays) -> CompanySnapshot {
    if overlays.debug {
        sim.world.company_snapshot()
    } else {
        sim.world.squads_snapshot()
    }
}

/// The person's own warning, in words over their head, debug or
/// not: their squad can rout around them, they cannot, and that
/// difference must read at a glance instead of feeling like the
/// controls stopped working (M7 playtest).
fn pc_routing_warning(sim: &SimState) -> Option<String> {
    sim.driver.possessed.and_then(|me| {
        let squad = sim.world.squad_of(me).and_then(|id| sim.world.squad(id))?;
        let routed = squad
            .members
            .iter()
            .filter(|m| **m != me)
            .filter_map(|m| fighter_of(&sim.world.fighters, *m))
            .filter(|f| f.routed && f.stance != Stance::Down)
            .count();
        (routed > 0).then(|| format!("! your squad is routing ({routed}) - you stand"))
    })
}

/// Letters are drawn at screen size, not at the size of the art.
fn screen_scale(camera: &Projection) -> f32 {
    match camera {
        Projection::Orthographic(projection) => projection.scale,
        Projection::Perspective(_) | Projection::Custom(_) => 1.0,
    }
}

pub(crate) fn intents(
    mut commands: Commands,
    on: Res<Overlays>,
    sim: Res<SimState>,
    (time, zoom): (Res<Time<Fixed>>, Res<Zoom>),
    camera: Single<&Projection, With<Camera2d>>,
    mut texts: Query<(
        Entity,
        &IntentText,
        &mut Text2d,
        &mut Transform,
        &mut Visibility,
    )>,
) {
    let scale = screen_scale(&camera);
    let pc_warning = pc_routing_warning(&sim);
    // Words cost something even when hidden, so only those with a use have any.
    let has_use = |who: FighterId| {
        let place = usize::try_from(who.0).unwrap_or(usize::MAX);
        let warned = pc_warning.is_some() && sim.driver.possessed == Some(who);
        place < sim.world.fighters.len() && (on.debug || warned)
    };
    let have: HashSet<FighterId> = texts.iter().map(|(_, text, ..)| text.0).collect();
    for f in &sim.world.fighters {
        if has_use(f.id) && !have.contains(&f.id) {
            commands.spawn((
                IntentText(f.id),
                Text2d::default(),
                TextFont::from_font_size(14.0),
                Transform::default(),
                Visibility::Hidden,
            ));
        }
    }
    for (entity, IntentText(who), mut text, mut transform, mut visibility) in &mut texts {
        if !has_use(*who) {
            commands.entity(entity).despawn();
            continue;
        }
        let index = usize::try_from(who.0).ok();
        let f = index.and_then(|i| sim.world.fighters.get(i));
        let mind = index.and_then(|i| sim.driver.minds.get(i));
        // The person's own fighter has no intent of the AI's.
        let (Some(f), Some(mind)) = (f, mind) else {
            *visibility = Visibility::Hidden;
            continue;
        };
        if sim.driver.possessed == Some(*who) {
            // Only the squad-routing warning rides over the person.
            let Some(said) = pc_warning.as_deref() else {
                *visibility = Visibility::Hidden;
                continue;
            };
            if f.stance == Stance::Down || sim.world.winner().is_some() {
                *visibility = Visibility::Hidden;
                continue;
            }
            *visibility = Visibility::Inherited;
            if text.0 != said {
                said.clone_into(&mut text.0);
            }
            let at = snapped(feet(f, time.overstep_fraction()), *zoom);
            let at = at + Vec2::new(0.0, INTENT_HEIGHT + 10.0);
            transform.translation = at.extend(602.0);
            transform.scale = Vec3::splat(scale);
            continue;
        }
        // With no enemy left, the last intent is still on the mind but means nothing.
        if !on.debug
            || sim.world.winner().is_some()
            || f.stance == Stance::Down
            || mind.target.is_none()
        {
            *visibility = Visibility::Hidden;
            continue;
        }
        *visibility = Visibility::Inherited;
        // Writing the same words again would lay them out again.
        let said = words(mind.intent);
        if text.0 != said {
            said.clone_into(&mut text.0);
        }
        // Letters between screen pixels lose their shapes as the fighter walks.
        let at = snapped(feet(f, time.overstep_fraction()), *zoom);
        let at = at + Vec2::new(0.0, INTENT_HEIGHT);
        transform.translation = at.extend(600.0);
        transform.scale = Vec3::splat(scale);
    }
}

/// Order labels over every squad's anchor, in debug (O) only: in play the
/// squad cards say whose order stands.
pub(crate) fn squad_labels(
    mut commands: Commands,
    (sim, on, zoom): (Res<SimState>, Res<Overlays>, Res<Zoom>),
    camera: Single<&Projection, With<Camera2d>>,
    mut squad_texts: Query<(&SquadText, &mut Text2d, &mut Transform, &mut Visibility)>,
    ui: Option<Res<CommandUi>>,
    mut written_squads: Local<usize>,
) {
    let scale = screen_scale(&camera);
    let snapshot = shown_company(&sim, *on);
    for squad in snapshot.squads.iter().skip(*written_squads) {
        commands.spawn((
            SquadText(squad.id),
            Text2d::default(),
            TextFont::from_font_size(14.0),
            Transform::default(),
            Visibility::Hidden,
        ));
    }
    *written_squads = (*written_squads).max(snapshot.squads.len());
    let tuning = ui
        .as_ref()
        .map_or_else(CommandTuning::default, |ui| ui.tuning);
    // Only debug writes any, so nothing is marked out to find none.
    let marks = if on.debug && sim.world.winner().is_none() {
        company_marks_in_seat(
            &snapshot,
            &sim.world.fighters,
            sim.world.tick,
            ui.as_ref().and_then(|ui| ui.selected),
            ui.as_ref().and_then(|ui| ui.drag.as_ref()),
            &tuning,
            MarkView {
                focus: focus_squad(&sim, ui.as_deref()),
                debug: on.debug,
                ground_arrows: on.ground_arrows,
            },
            sim.driver.possessed.is_none(),
        )
    } else {
        Vec::new()
    };
    let labels: Vec<(SquadId, Vec2, String)> = marks
        .into_iter()
        .filter_map(|m| match m {
            OverlayMark::Label { squad, at, text } => Some((squad, at, text)),
            _ => None,
        })
        .collect();
    for (SquadText(who), mut text, mut transform, mut visibility) in &mut squad_texts {
        let Some(squad) = snapshot.squads.iter().find(|s| s.id == *who) else {
            *visibility = Visibility::Hidden;
            continue;
        };
        // The squad's own label is the one nearest its anchor; the drag
        // label rides above it.
        let Some((_, at, said)) = labels
            .iter()
            .filter(|(squad_id, _, _)| squad_id == who)
            .min_by(|a, b| {
                a.1.distance_squared(squad.anchor.pos)
                    .total_cmp(&b.1.distance_squared(squad.anchor.pos))
            })
        else {
            *visibility = Visibility::Hidden;
            continue;
        };
        *visibility = Visibility::Inherited;
        if text.0 != *said {
            said.clone_into(&mut text.0);
        }
        let at = snapped(to_pixels(*at), *zoom);
        transform.translation = at.extend(601.0);
        transform.scale = Vec3::splat(scale);
    }
}

/// The words over one squad's anchor.
#[derive(Component)]
pub(crate) struct SquadText(SquadId);

#[cfg(test)]
mod tests {
    use sim::driver::Driver;
    use sim::scenario::by_name;
    use sim::tuning::Tuning;
    use sim::world::World as Fight;

    use super::*;

    /// A fight a few steps in, watched with the overlays on.
    fn watched() -> Result<(World, Schedule), &'static str> {
        let scenario = by_name("duel").ok_or("no duel")?;
        let mut fight = Fight::new(&scenario, Tuning::default(), 7);
        let mut driver = Driver::new(&fight, 7);
        for _ in 0..30 {
            driver.step(
                &mut fight,
                sim::command::Command::default(),
                &mut Vec::new(),
            );
        }
        let mut world = World::new();
        world.insert_resource(SimState {
            world: fight,
            driver,
            events: Vec::new(),
        });
        world.insert_resource(Overlays {
            debug: true,
            ..Overlays::default()
        });
        world.init_resource::<Time<Fixed>>();
        world.init_resource::<Zoom>();
        world.spawn((Camera2d, Projection::default()));
        let mut schedule = Schedule::default();
        schedule.add_systems(intents);
        // The words are made in the first run and filled in by the second.
        schedule.run(&mut world);
        schedule.run(&mut world);
        Ok((world, schedule))
    }

    #[test]
    fn an_ai_with_no_enemy_says_nothing() -> Result<(), &'static str> {
        let (mut world, mut schedule) = watched()?;
        let mut shown = world.query::<(&IntentText, &Visibility)>();
        let visible = |world: &World, shown: &mut QueryState<(&IntentText, &Visibility)>| {
            shown
                .iter(world)
                .filter(|(_, v)| **v != Visibility::Hidden)
                .count()
        };
        assert_eq!(visible(&world, &mut shown), 2, "intents are not shown");
        for mind in &mut world.resource_mut::<SimState>().driver.minds {
            mind.target = None;
        }
        schedule.run(&mut world);
        assert_eq!(visible(&world, &mut shown), 0, "a stale intent is shown");
        Ok(())
    }

    #[test]
    fn nobody_keeps_words_once_debug_is_off() -> Result<(), &'static str> {
        let (mut world, mut schedule) = watched()?;
        let mut texts = world.query::<&IntentText>();
        assert_eq!(texts.iter(&world).count(), 2);
        world.resource_mut::<Overlays>().debug = false;
        schedule.run(&mut world);
        assert_eq!(texts.iter(&world).count(), 0, "hidden words are kept");
        Ok(())
    }

    #[test]
    fn unchanged_words_are_not_written_again() -> Result<(), &'static str> {
        let (mut world, mut schedule) = watched()?;
        let mut texts = world.query_filtered::<Entity, With<IntentText>>();
        let texts: Vec<Entity> = texts.iter(&world).collect();
        let written = |world: &World| -> Vec<u32> {
            texts
                .iter()
                .filter_map(|&e| world.entity(e).get_change_ticks::<Text2d>())
                .map(|t| t.changed.get())
                .collect()
        };
        let before = written(&world);
        assert_eq!(before.len(), 2);
        schedule.run(&mut world);
        assert_eq!(
            written(&world),
            before,
            "the same words were laid out again"
        );
        Ok(())
    }

    #[test]
    fn intents_are_written_on_whole_pixels() -> Result<(), &'static str> {
        let (mut world, mut schedule) = watched()?;
        // Between screen pixels both ways, as a soldier part way through a walk is.
        let at = Vec2::new(1.0137, 0.0213);
        for f in &mut world.resource_mut::<SimState>().world.fighters {
            (f.pos, f.prev_pos) = (at, at);
        }
        schedule.run(&mut world);
        let scale = world.resource::<Zoom>().scale();
        let mut texts = world.query_filtered::<&Transform, With<IntentText>>();
        for transform in texts.iter(&world) {
            let screen = transform.translation.truncate() * scale;
            assert!(
                screen.distance(screen.round()) < 1e-3,
                "written at screen pixel {screen}"
            );
        }
        Ok(())
    }

    #[test]
    fn debug_still_has_the_auras_and_play_does_not() -> Result<(), String> {
        let path = std::path::Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../content/scenarios/company-mixed.ron"
        ));
        let file = sim::scenario_file::ScenarioFile::load(path)?;
        let fight = Fight::new(&file.expand(7), Tuning::default(), 7);
        let driver = Driver::new(&fight, 7);
        let sim = SimState {
            world: fight,
            driver,
            events: Vec::new(),
        };
        let quiet = shown_company(&sim, Overlays::default());
        let debug = shown_company(
            &sim,
            Overlays {
                debug: true,
                ..Overlays::default()
            },
        );
        assert!(!debug.auras.is_empty() && !debug.affected.is_empty());
        assert!(quiet.auras.is_empty() && quiet.affected.is_empty());
        assert_eq!(quiet.squads, debug.squads, "play lost a squad");
        Ok(())
    }

    #[test]
    fn a_fighter_is_found_by_id_as_a_search_would() -> Result<(), &'static str> {
        let scenario = by_name("duel").ok_or("no duel")?;
        let mut fight = Fight::new(&scenario, Tuning::default(), 7);
        for f in &fight.fighters {
            assert_eq!(fighter_of(&fight.fighters, f.id).map(|f| f.id), Some(f.id));
        }
        // Nobody by that id, and somebody else in that id's place.
        assert!(fighter_of(&fight.fighters, FighterId(99)).is_none());
        fight.fighters.reverse();
        assert!(fighter_of(&fight.fighters, FighterId(0)).is_none());
        Ok(())
    }

    #[test]
    fn ghosts_wait_for_a_real_pause_not_a_hit_stop() {
        // Running: the blend advances, however long the tick stands.
        assert_eq!(paused_still(1.0, 10, 10, 99), (false, 100));
        // A hit-stop hold: blend stopped, tick still, briefly.
        assert_eq!(paused_still(0.0, 10, 10, 2), (false, 3));
        // Paused: blend stopped and the tick has stood a while.
        assert_eq!(paused_still(0.0, 10, 10, 7), (true, 8));
        // Resuming moves the tick and the ghosts go at once.
        assert_eq!(paused_still(0.0, 10, 11, 99), (false, 0));
    }

    #[test]
    fn an_arc_is_centred_on_the_facing() {
        for facing in [Vec2::X, Vec2::NEG_X, Vec2::new(0.6, -0.8)] {
            let arc = 2.0;
            // Where Bevy puts the middle of an arc started at this rotation.
            let middle = Vec2::from_angle(arc_start(facing, arc) + arc / 2.0).rotate(Vec2::Y);
            assert!(
                middle.distance(facing) < 1e-5,
                "the arc for {facing} is centred on {middle}"
            );
        }
    }
}
