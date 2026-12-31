//! The command seat's input (M6 part 6), split from `gather.rs` for
//! the code-size cap. Same ownership: orders issued to the sim and
//! possession changes, no rules.

use bevy::prelude::*;
use sim::company::{SquadId, SquadOrder};
use sim::fighter::{Fighter, FighterId, Side, Stance};
use sim::troops::TroopKind;

use crate::SimState;
use crate::overlay::{
    CommandUi, Drag, DragMode, OrderKey, Preset, Seat, preset_anchors, toggled_order,
};

/// The squad a command click picks: nearest anchor, or nearest member
/// when the click is on a soldier rather than the line. Within the
/// tuning's pick radius of either, or nothing.
fn pick_squad(sim: &SimState, at: Vec2, radius: f32) -> Option<SquadId> {
    let snapshot = sim.world.company_snapshot();
    snapshot
        .squads
        .iter()
        .map(|squad| {
            let anchor = squad.anchor.pos.distance(at);
            let member = squad
                .members
                .iter()
                .filter_map(|id| sim.world.fighters.iter().find(|f| f.id == *id))
                .map(|f| f.pos.distance(at))
                .fold(f32::MAX, f32::min);
            (squad.id, anchor.min(member))
        })
        .filter(|(_, near)| *near <= radius)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id)
}

/// A squad's type, from its first member: squads start as one type.
fn kind_of(fighters: &[Fighter], squad: &sim::company::Squad) -> Option<TroopKind> {
    squad
        .members
        .first()
        .and_then(|id| fighters.iter().find(|f| f.id == *id).map(|f| f.troop))
}

/// Issues one squad order and records it, if the sim took it.
fn issue(sim: &mut SimState, ui: &mut CommandUi, squad: SquadId, order: SquadOrder) {
    if sim.world.issue_squad_order(squad, order) {
        ui.record(squad, order);
    }
}

/// The command seat (M6 part 6), read before the latch: Q swaps seats,
/// and in the command seat clicks select and drag squads, order keys
/// and presets emit `SquadOrder`s the sim already understands, and
/// Alt+click or Enter possesses a soldier. The view holds no rules:
/// every effect is a squad order issued to the sim or a change of who
/// is possessed, and orders stand across seat changes. Returns whether
/// the command seat owns this frame's clicks and order keys.
#[allow(clippy::too_many_arguments)]
pub(super) fn command_seat(
    keys: &ButtonInput<KeyCode>,
    mouse: &ButtonInput<MouseButton>,
    cursor: Option<Vec2>,
    over_panel: bool,
    sim: &mut SimState,
    ui: &mut CommandUi,
    was_possessed: &mut Option<FighterId>,
) -> bool {
    swap_seat(keys, sim, ui, was_possessed);
    if Seat::of(sim.driver.possessed) != Seat::Command {
        ui.drag = None;
        return false;
    }
    let snapshot = sim.world.company_snapshot();
    // The command side is the selected squad's, else Blue's: the
    // prototype commands one company.
    let side = snapshot
        .squads
        .iter()
        .find(|s| Some(s.id) == ui.selected)
        .map_or(Side::Blue, |s| s.side);
    if !snapshot.squads.iter().any(|s| Some(s.id) == ui.selected) {
        ui.selected = snapshot
            .squads
            .iter()
            .find(|s| s.side == side)
            .map(|s| s.id);
    }
    for (key, kind) in [
        (KeyCode::Digit1, TroopKind::Shield),
        (KeyCode::Digit2, TroopKind::Warrior),
        (KeyCode::Digit3, TroopKind::Archer),
    ] {
        if keys.just_pressed(key)
            && let Some(squad) = snapshot
                .squads
                .iter()
                .find(|s| s.side == side && kind_of(&sim.world.fighters, s) == Some(kind))
        {
            ui.selected = Some(squad.id);
        }
    }
    if !command_keys(keys, sim, ui, was_possessed, &snapshot, side) {
        return false;
    }
    command_mouse(
        keys,
        mouse,
        cursor,
        over_panel,
        sim,
        ui,
        was_possessed,
        &snapshot,
    )
}

/// The command seat's keys for the selected squad: order toggles,
/// presets, and Enter to possess its next soldier. False when
/// possession changed hands.
#[allow(clippy::too_many_arguments)]
fn command_keys(
    keys: &ButtonInput<KeyCode>,
    sim: &mut SimState,
    ui: &mut CommandUi,
    was_possessed: &mut Option<FighterId>,
    snapshot: &sim::company::CompanySnapshot,
    side: Side,
) -> bool {
    if let Some(selected) = ui.selected {
        for (key, order_key) in [
            (KeyCode::KeyZ, OrderKey::Hold),
            (KeyCode::KeyX, OrderKey::Advance),
            (KeyCode::KeyC, OrderKey::FallBack),
            (KeyCode::KeyB, OrderKey::Charge),
            (KeyCode::KeyG, OrderKey::Fire),
            (KeyCode::KeyH, OrderKey::ShieldWall),
        ] {
            if keys.just_pressed(key) {
                let order = toggled_order(
                    order_key,
                    sim.world.hold_fire(selected),
                    sim.world.shield_wall(selected),
                );
                issue(sim, ui, selected, order);
            }
        }
        for (key, preset) in [
            (KeyCode::Digit7, Preset::Mixed),
            (KeyCode::Digit8, Preset::ShieldArcher),
            (KeyCode::Digit9, Preset::ArchersHold),
        ] {
            if keys.just_pressed(key)
                && let Some(anchor) = snapshot
                    .squads
                    .iter()
                    .find(|s| s.id == selected)
                    .map(|s| s.anchor)
            {
                let squads: Vec<(SquadId, TroopKind, usize)> = snapshot
                    .squads
                    .iter()
                    .filter(|s| s.side == side)
                    .filter_map(|s| {
                        kind_of(&sim.world.fighters, s).map(|kind| (s.id, kind, s.members.len()))
                    })
                    .collect();
                for (squad, placed) in
                    preset_anchors(preset, anchor.pos, anchor.facing, &squads, &ui.tuning)
                {
                    issue(sim, ui, squad, SquadOrder::MoveTo(placed));
                }
            }
        }
        if keys.just_pressed(KeyCode::Enter) {
            // Possess the selected squad's next standing soldier.
            let members: Vec<FighterId> = snapshot
                .squads
                .iter()
                .find(|s| s.id == selected)
                .map(|s| {
                    s.members
                        .iter()
                        .copied()
                        .filter(|id| {
                            sim.world
                                .fighters
                                .iter()
                                .any(|f| f.id == *id && f.stance != Stance::Down)
                        })
                        .collect()
                })
                .unwrap_or_default();
            let next = ui
                .last_possessed
                .and_then(|last| members.iter().position(|id| *id == last))
                .map_or(0, |at| (at + 1) % members.len().max(1));
            if let Some(&who) = members.get(next) {
                sim.driver.possessed = Some(who);
                ui.began_possessing(who, sim.world.adoption_events().len());
                *was_possessed = Some(who);
                return false;
            }
        }
    }
    true
}

/// Notices seat changes made elsewhere (Tab, V, a fall) and swaps
/// seats on Q, so returning always shows what was adopted meanwhile
/// and orders stand across the swap.
fn swap_seat(
    keys: &ButtonInput<KeyCode>,
    sim: &mut SimState,
    ui: &mut CommandUi,
    was_possessed: &mut Option<FighterId>,
) {
    // Seat changes made elsewhere (Tab, V, a fall) are noticed here so
    // returning always shows what was adopted meanwhile.
    let possessed = sim.driver.possessed;
    if possessed != *was_possessed {
        match possessed {
            Some(who) => ui.began_possessing(who, sim.world.adoption_events().len()),
            None => ui.returned_to_command(sim.world.adoption_events()),
        }
        *was_possessed = possessed;
    }
    if keys.just_pressed(KeyCode::KeyQ) {
        match sim.driver.possessed {
            Some(_) => {
                sim.driver.possessed = None;
                ui.returned_to_command(sim.world.adoption_events());
            }
            None => {
                let who = ui
                    .last_possessed
                    .filter(|id| {
                        sim.world
                            .fighters
                            .iter()
                            .any(|f| f.id == *id && f.stance != Stance::Down)
                    })
                    .or_else(|| {
                        let snapshot = sim.world.company_snapshot();
                        snapshot
                            .squads
                            .iter()
                            .find(|s| Some(s.id) == ui.selected)
                            .and_then(|s| s.members.first().copied())
                    });
                if let Some(who) = who {
                    sim.driver.possessed = Some(who);
                    ui.began_possessing(who, sim.world.adoption_events().len());
                }
            }
        }
        *was_possessed = sim.driver.possessed;
    }
}

/// The command seat's mouse: Alt+click possesses, click selects and
/// drags. False when possession changed hands, so this frame's clicks
/// belong to the soldier again.
#[allow(clippy::too_many_arguments)]
fn command_mouse(
    keys: &ButtonInput<KeyCode>,
    mouse: &ButtonInput<MouseButton>,
    cursor: Option<Vec2>,
    over_panel: bool,
    sim: &mut SimState,
    ui: &mut CommandUi,
    was_possessed: &mut Option<FighterId>,
    snapshot: &sim::company::CompanySnapshot,
) -> bool {
    if over_panel {
        return true;
    }
    let Some(at) = cursor else {
        return true;
    };
    let alt = keys.pressed(KeyCode::AltLeft) || keys.pressed(KeyCode::AltRight);
    if alt && mouse.just_pressed(MouseButton::Left) {
        // Possess the soldier clicked, of either side: every seat is
        // reachable, and the squad's order stands while you are away.
        let who = sim
            .world
            .fighters
            .iter()
            .filter(|f| f.stance != Stance::Down)
            .map(|f| (f.id, f.pos.distance(at)))
            .filter(|(_, near)| *near <= ui.tuning.pick_radius)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(id, _)| id);
        if let Some(who) = who {
            sim.driver.possessed = Some(who);
            ui.began_possessing(who, sim.world.adoption_events().len());
            *was_possessed = Some(who);
            return false;
        }
        return true;
    }
    for (button, mode) in [
        (MouseButton::Left, DragMode::Move),
        (MouseButton::Right, DragMode::FaceWidth),
    ] {
        if mouse.just_pressed(button)
            && let Some(squad) = pick_squad(sim, at, ui.tuning.pick_radius)
            && let Some(anchor) = snapshot
                .squads
                .iter()
                .find(|s| s.id == squad)
                .map(|s| s.anchor)
        {
            ui.selected = Some(squad);
            ui.drag = Some(Drag::begin(squad, anchor, at, mode));
        }
        if mouse.pressed(button)
            && let Some(drag) = &mut ui.drag
            && drag.mode == mode
        {
            let tuning = ui.tuning;
            drag.update(at, &tuning);
        }
        if mouse.just_released(button)
            && ui.drag.is_some_and(|drag| drag.mode == mode)
            && let Some(drag) = ui.drag.take()
        {
            let (squad, order) = drag.finish();
            issue(sim, ui, squad, order);
        }
    }
    true
}
