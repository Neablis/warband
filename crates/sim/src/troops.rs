//! The basic troop types, as data. No type gets private code: a type is numbers,
//! actions it may take, and a default behavior the AI reads from the same table.
//!
//! Numbers are the starting values of `docs/specs/2026-12-29-basic-troops-design.md`
//! section 8. Where M3's tuning and that table differ, M3's tuning is the baseline
//! and these values scale from it (Mitchell, 2026-12-30: assume M3's numbers, tune
//! at the end). The warrior *is* the M1/M3 fighter, so its row is the tuning itself.

use serde::{Deserialize, Serialize};

/// Which basic type a fighter is. `Warrior` is the fighter of M1-M3, so old
/// scenarios fight exactly as they did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TroopKind {
    Shield,
    #[default]
    Warrior,
    Archer,
}

impl TroopKind {
    pub const ALL: [TroopKind; 3] = [TroopKind::Shield, TroopKind::Warrior, TroopKind::Archer];

    pub fn name(self) -> &'static str {
        troop(self).name
    }

    /// Its place in per-type tables, such as a side's orders.
    pub fn index(self) -> usize {
        match self {
            TroopKind::Shield => 0,
            TroopKind::Warrior => 1,
            TroopKind::Archer => 2,
        }
    }
}

/// The smallest orders set: each goes to every soldier of one type on one side.
/// `None` set means the type's default behavior.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Order {
    Hold,
    Advance,
    FallBack,
    Reserve,
    Commit,
}

/// A bow, as data. Any type carrying one shoots the same way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bow {
    /// Steps drawing before the arrow leaves: half the time per shot.
    pub draw_steps: u16,
    /// Steps after loosing before the next draw may start.
    pub recover_steps: u16,
    pub damage: f32,
    /// Taken from a guard that stops arrows.
    pub guard_damage: f32,
    pub flat_range: f32,
    pub flat_speed: f32,
    pub arc_min_range: f32,
    pub arc_max_range: f32,
    pub arc_flight_steps: u16,
    /// Steps of holding an arcing draw for its ring to sweep from minimum
    /// range to maximum. The aim caps where the sweep stops.
    pub arc_sweep_steps: u16,
    /// Scatter radius at 30 m; the circle grows faster than range, so a
    /// near arc lands tight and a far arc lands somewhere in a big circle.
    pub scatter_at_30: f32,
    pub arrows: u16,
}

/// One basic type. Health, guard and damage are at level 1 against the shipped
/// tuning; combat scales them by the tuning in force and by level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TroopType {
    pub name: &'static str,
    pub health: f32,
    pub guard: f32,
    pub guard_arc_deg: f32,
    /// A property of the guard, not the class: any special troop with a shield
    /// has it.
    pub guard_stops_arrows: bool,
    pub walk_speed: f32,
    /// Health, then guard, damage of a quick attack.
    pub quick_health: f32,
    pub quick_guard: f32,
    /// Health, then guard, damage of a heavy attack. `None`: no heavy.
    pub heavy: Option<(f32, f32)>,
    pub bow: Option<Bow>,
}

const BOW: Bow = Bow {
    draw_steps: 75,
    recover_steps: 75,
    damage: 25.0,
    guard_damage: 5.0,
    flat_range: 20.0,
    flat_speed: 30.0,
    arc_min_range: 12.0,
    arc_max_range: 40.0,
    arc_flight_steps: 72,
    arc_sweep_steps: 150,
    scatter_at_30: 1.2,
    arrows: 20,
};

const SHIELD: TroopType = TroopType {
    name: "shield",
    health: 100.0,
    guard: 150.0,
    guard_arc_deg: 160.0,
    guard_stops_arrows: true,
    walk_speed: 2.4,
    quick_health: 15.0,
    quick_guard: 20.0,
    heavy: Some((25.0, 35.0)),
    bow: None,
};

const WARRIOR: TroopType = TroopType {
    name: "warrior",
    health: 100.0,
    guard: 100.0,
    guard_arc_deg: 120.0,
    guard_stops_arrows: false,
    walk_speed: 3.0,
    quick_health: 25.0,
    quick_guard: 25.0,
    heavy: Some((50.0, 60.0)),
    bow: None,
};

const ARCHER: TroopType = TroopType {
    name: "archer",
    health: 80.0,
    guard: 60.0,
    guard_arc_deg: 120.0,
    guard_stops_arrows: false,
    walk_speed: 3.0,
    quick_health: 15.0,
    quick_guard: 15.0,
    heavy: None,
    bow: Some(BOW),
};

/// The data of one type.
pub fn troop(kind: TroopKind) -> &'static TroopType {
    match kind {
        TroopKind::Shield => &SHIELD,
        TroopKind::Warrior => &WARRIOR,
        TroopKind::Archer => &ARCHER,
    }
}
