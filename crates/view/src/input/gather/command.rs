//! The command seat's input (M6 part 6), split from `gather.rs` for
//! the code-size cap. Same ownership: orders issued to the sim and
//! possession changes, no rules.

use bevy::prelude::*;
use sim::company::{SquadId, SquadOrder};
use sim::fighter::{Fighter, FighterId, Side, Stance};
use sim::troops::TroopKind;

use crate::SimState;
use crate::overlay::{
    ClickPress, CommandUi, Drag, OrderKey, Preset, Seat, click_press, preset_anchors, standing,
    toggled_order,
};

/// The squad a command click picks: nearest anchor, or nearest member
/// when the click is on a soldier rather than the line. Within the
/// tuning's pick radius of either, or nothing.
fn pick_squad(sim: &SimState, at: Vec2, radius: f32) -> Option<SquadId> {
    let snapshot = sim.world.company_snapshot();
    snapshot
        .squads
        .iter()
        // A dead squad is not selectable: neither its anchor nor its
        // fallen members answer a click.
        .filter(|squad| standing(squad, &sim.world.fighters) > 0)
        .map(|squad| {
            let anchor = squad.anchor.pos.distance(at);
            let member = squad
                .members
                .iter()
                .filter_map(|id| sim.world.fighters.iter().find(|f| f.id == *id))
                .filter(|f| f.stance != Stance::Down)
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
    // Before the battle a MoveTo places instantly through the sim API:
    // troops dress at the anchor now, nothing is queued for start.
    if ui.pre_battle && sim.world.tick == 0 {
        if let SquadOrder::MoveTo(anchor) = order {
            if sim.world.place_squad_before_battle(squad, anchor) {
                ui.record(squad, order);
                ui.planned.retain(|(id, _)| *id != squad);
            }
            return;
        }
    }
    if sim.world.issue_squad_order(squad, order) {
        ui.record(squad, order);
        // Ghost preview: where the squad was told to dress, shown
        // until it gets there. While paused this is the plan on the
        // ground; on unpause the order lands and troops move to it.
        if let SquadOrder::MoveTo(anchor) = order {
            ui.planned.retain(|(id, _)| *id != squad);
            ui.planned.push((squad, anchor));
        }
    }
}

/// The next squad of `side` after `current` in spawn order, wrapping;
/// `back` walks the other way. With nothing selected, the first.
fn cycled(
    snapshot: &sim::company::CompanySnapshot,
    fighters: &[Fighter],
    side: Side,
    current: Option<SquadId>,
    back: bool,
) -> Option<SquadId> {
    // Dead squads are skipped: E never lands on one.
    let squads: Vec<SquadId> = snapshot
        .squads
        .iter()
        .filter(|s| s.side == side && standing(s, fighters) > 0)
        .map(|s| s.id)
        .collect();
    if squads.is_empty() {
        return None;
    }
    let at = current.and_then(|id| squads.iter().position(|s| *s == id));
    let next = match at {
        None => 0,
        Some(at) if back => (at + squads.len() - 1) % squads.len(),
        Some(at) => (at + 1) % squads.len(),
    };
    squads.get(next).copied()
}

/// The command seat (M6 part 6), read before the latch: Q swaps seats,
/// and in the command seat clicks select and drag squads, order keys
/// and presets emit `SquadOrder`s the sim already understands, and
/// Alt+click or Enter possesses a soldier. The view holds no rules:
/// every effect is a squad order issued to the sim or a change of who
/// is possessed, and orders stand across seat changes. Returns whether
/// the command seat owns this frame's clicks and order keys.
#[derive(Clone, Copy, Default)]
pub(super) struct PadCommand {
    pub north: bool,
    pub prev: bool,
    pub next: bool,
    pub stick: Vec2,
    pub place: bool,
    pub cycle_order: bool,
    pub fire: bool,
}
#[allow(clippy::too_many_arguments)]
pub(super) fn command_seat(
    pad: PadCommand,
    keys: &ButtonInput<KeyCode>,
    mouse: &ButtonInput<MouseButton>,
    cursor: Option<Vec2>,
    over_panel: bool,
    sim: &mut SimState,
    ui: &mut CommandUi,
    was_possessed: &mut Option<FighterId>,
) -> bool {
    if sim.world.winner().is_some() {
        // The fight is over: command overlays, ghosts and selection
        // are undrawn, not carried into whatever comes next.
        if ui.selected.is_some() || ui.drag.is_some() || !ui.planned.is_empty() {
            ui.clear_for_new_fight();
            ui.pre_battle = false;
        }
        // Own the clicks: a finished fight takes no orders and no blows.
        return true;
    }
    swap_seat(keys, pad.north, sim, ui, was_possessed);
    // E changes the selected squad in either seat, so the squad you
    // mean to command can be picked before Q, and Q then E is the
    // whole selection story. Shift+E walks back. Tab stays the
    // next-fighter key it has always been.
    if keys.just_pressed(KeyCode::KeyE) || pad.next || pad.prev {
        let snapshot = sim.world.company_snapshot();
        let side = sim
            .driver
            .possessed
            .and_then(|who| sim.world.fighters.iter().find(|f| f.id == who))
            .map_or(Side::Blue, |f| f.side);
        let back =
            pad.prev || keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
        if let Some(next) = cycled(&snapshot, &sim.world.fighters, side, ui.selected, back) {
            ui.selected = Some(next);
        }
    }
    if Seat::of(sim.driver.possessed) != Seat::Command {
        ui.drag = None;
        return false;
    }
    let snapshot = sim.world.company_snapshot();
    ui.planned.retain(|(id, anchor)| {
        snapshot
            .squads
            .iter()
            .find(|s| s.id == *id)
            .is_some_and(|s| {
                standing(s, &sim.world.fighters) > 0
                    && (s.anchor.pos.distance(anchor.pos) > 0.5
                        || (s.anchor.width - anchor.width).abs() > 0.6)
            })
    });
    let side = keep_selection_living(&snapshot, &sim.world.fighters, ui);
    select_by_kind(keys, &snapshot, &sim.world.fighters, side, ui);
    if !command_keys(keys, sim, ui, was_possessed, &snapshot, side) {
        return false;
    }
    // Controller relative command: stick nudges a placement ghost
    // relative to the selected squad, bottom button places there,
    // right button cycles the order, select toggles fire.
    if let Some(selected) = ui.selected {
        if pad.stick != Vec2::ZERO {
            let base = ui
                .planned
                .iter()
                .find(|(id, _)| *id == selected)
                .map(|(_, a)| *a)
                .or_else(|| {
                    snapshot
                        .squads
                        .iter()
                        .find(|s| s.id == selected)
                        .map(|s| s.anchor)
                });
            if let Some(mut anchor) = base {
                anchor.pos += Vec2::new(pad.stick.x, -pad.stick.y) * 0.25;
                ui.planned.retain(|(id, _)| *id != selected);
                ui.planned.push((selected, anchor));
            }
        }
        if pad.place
            && let Some((_, anchor)) = ui.planned.iter().find(|(id, _)| *id == selected).copied()
        {
            issue(sim, ui, selected, SquadOrder::MoveTo(anchor));
        }
        if pad.cycle_order {
            let cur = snapshot
                .squads
                .iter()
                .find(|s| s.id == selected)
                .map(|s| s.order);
            let next = match cur {
                Some(SquadOrder::HoldRank) => SquadOrder::Advance,
                Some(SquadOrder::Advance) => SquadOrder::FallBack,
                Some(SquadOrder::FallBack) => SquadOrder::Charge,
                _ => SquadOrder::HoldRank,
            };
            issue(sim, ui, selected, next);
        }
        if pad.fire {
            let order = toggled_order(
                OrderKey::Fire,
                sim.world.hold_fire(selected),
                sim.world.shield_wall(selected),
            );
            issue(sim, ui, selected, order);
        }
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

/// The command side is the selected squad's, else Blue's: the
/// prototype commands one company. A squad that died while selected
/// hands selection to the next living squad of its side, or to
/// nobody, and any drag of it ends.
fn keep_selection_living(
    snapshot: &sim::company::CompanySnapshot,
    fighters: &[Fighter],
    ui: &mut CommandUi,
) -> Side {
    let side = snapshot
        .squads
        .iter()
        .find(|s| Some(s.id) == ui.selected)
        .map_or(Side::Blue, |s| s.side);
    let selected_living = snapshot
        .squads
        .iter()
        .any(|s| Some(s.id) == ui.selected && standing(s, fighters) > 0);
    if !selected_living {
        ui.selected = snapshot
            .squads
            .iter()
            .find(|s| s.side == side && standing(s, fighters) > 0)
            .map(|s| s.id);
        ui.drag = None;
    }
    side
}

/// 1/2/3 select a shield / warrior / archer squad; pressing again
/// walks to the next living squad of that type, so a second warrior
/// squad is reachable from the keys too. Dead squads never answer.
fn select_by_kind(
    keys: &ButtonInput<KeyCode>,
    snapshot: &sim::company::CompanySnapshot,
    fighters: &[Fighter],
    side: Side,
    ui: &mut CommandUi,
) {
    for (key, kind) in [
        (KeyCode::Digit1, TroopKind::Shield),
        (KeyCode::Digit2, TroopKind::Warrior),
        (KeyCode::Digit3, TroopKind::Archer),
    ] {
        if keys.just_pressed(key) {
            let of_kind: Vec<SquadId> = snapshot
                .squads
                .iter()
                .filter(|s| {
                    s.side == side
                        && standing(s, fighters) > 0
                        && kind_of(fighters, s) == Some(kind)
                })
                .map(|s| s.id)
                .collect();
            if !of_kind.is_empty() {
                let at = ui
                    .selected
                    .and_then(|id| of_kind.iter().position(|s| *s == id));
                ui.selected = of_kind
                    .get(at.map_or(0, |at| (at + 1) % of_kind.len()))
                    .copied();
            }
        }
    }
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
                    .filter(|s| s.side == side && standing(s, &sim.world.fighters) > 0)
                    .filter_map(|s| {
                        kind_of(&sim.world.fighters, s)
                            .map(|kind| (s.id, kind, standing(s, &sim.world.fighters)))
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
    pad_north: bool,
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
    if keys.just_pressed(KeyCode::KeyQ) || pad_north {
        match sim.driver.possessed {
            Some(who) => {
                // The squad you just left is the one selected, so the
                // banner and the order keys start where you were.
                if let Some(squad) = sim.world.squad_of(who) {
                    ui.selected = Some(squad);
                }
                sim.driver.possessed = None;
                ui.returned_to_command(sim.world.adoption_events());
            }
            None => {
                let standing = |id: &FighterId| {
                    sim.world
                        .fighters
                        .iter()
                        .any(|f| f.id == *id && f.stance != Stance::Down)
                };
                let who = ui
                    .last_possessed
                    .filter(standing)
                    .or_else(|| {
                        let snapshot = sim.world.company_snapshot();
                        snapshot
                            .squads
                            .iter()
                            .find(|s| Some(s.id) == ui.selected)
                            .and_then(|s| s.members.iter().copied().find(standing))
                    })
                    // Watching, with nobody last possessed and nothing
                    // selected, Q still does something plain: into the
                    // first standing blue soldier.
                    .or_else(|| {
                        sim.world
                            .fighters
                            .iter()
                            .find(|f| f.side == Side::Blue && f.stance != Stance::Down)
                            .map(|f| f.id)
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
    // Right-click only selects the squad clicked, never moves it.
    if mouse.just_pressed(MouseButton::Right) {
        if let Some(squad) = pick_squad(sim, at, ui.tuning.pick_radius) {
            ui.selected = Some(squad);
        }
        ui.drag = None;
        return true;
    }
    if keys.just_pressed(KeyCode::Escape) {
        ui.drag = None;
        return true;
    }
    // Left press (Mitchell, 2026-12-31): clicking a squad selects it
    // and nothing else, whether or not another squad was selected, so
    // the selecting click never moves anyone. Clicking open ground
    // places the selected squad centred there. Dragging draws the
    // combat line (ends, width, facing), including a drag that starts
    // on the selected squad itself; that press alone orders nothing.
    if mouse.just_pressed(MouseButton::Left) {
        let picked = pick_squad(sim, at, ui.tuning.pick_radius).filter(|squad| {
            snapshot
                .squads
                .iter()
                .any(|s| s.id == *squad && standing(s, &sim.world.fighters) > 0)
        });
        match click_press(ui.selected, picked) {
            ClickPress::Select(squad) => {
                ui.selected = Some(squad);
                ui.drag = None;
            }
            ClickPress::Place(selected) => {
                if let Some(anchor) = snapshot
                    .squads
                    .iter()
                    .find(|s| s.id == selected)
                    .map(|s| s.anchor)
                {
                    // Open ground: the click itself is the order.
                    // On the selected squad: only a drag counts.
                    ui.drag = Some(Drag::begin_line(selected, anchor, at, picked.is_none()));
                }
            }
            ClickPress::Nothing => ui.drag = None,
        }
    }
    if mouse.pressed(MouseButton::Left)
        && let Some(drag) = &mut ui.drag
    {
        let tuning = ui.tuning;
        drag.update(at, &tuning);
    }
    if mouse.just_released(MouseButton::Left)
        && let Some(drag) = ui.drag.take()
        && drag.moved()
    {
        let (squad, order) = drag.finish();
        issue(sim, ui, squad, order);
    }
    true
}
