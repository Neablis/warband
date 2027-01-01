//! The army's part of the account: the orders squads were given, and what
//! became of every soldier.

use std::fmt::Write as _;

use sim::casualties::{Fate, GivenOrder, SoldierRecord, Tally};
use sim::company::{SquadId, SquadOrder};
use sim::fighter::Side;
use sim::world::World;

use super::replay::seconds;

/// Each order with the step it was given before.
pub(super) fn orders(given: &[(u32, GivenOrder)], world: &World) -> Vec<(u32, String)> {
    given
        .iter()
        .map(|(step, given)| {
            let said = match given {
                GivenOrder::Ordered { squad, order } => {
                    format!("{} ordered to {}", named(*squad, world), order_name(*order))
                }
                GivenOrder::Placed { squad, anchor } => format!(
                    "{} placed at ({:.1}, {:.1})",
                    named(*squad, world),
                    anchor.pos.x,
                    anchor.pos.y
                ),
            };
            (*step, said)
        })
        .collect()
}

fn named(squad: SquadId, world: &World) -> String {
    let side = world.squad(squad).map_or("unknown", |s| side_name(s.side));
    format!("{side} squad {}", squad.0)
}

fn side_name(side: Side) -> &'static str {
    match side {
        Side::Blue => "blue",
        Side::Red => "red",
    }
}

fn order_name(order: SquadOrder) -> String {
    match order {
        SquadOrder::MoveTo(anchor) => {
            format!("move to ({:.1}, {:.1})", anchor.pos.x, anchor.pos.y)
        }
        SquadOrder::HoldRank => "hold rank".to_owned(),
        SquadOrder::Advance => "advance".to_owned(),
        SquadOrder::FallBack => "fall back".to_owned(),
        SquadOrder::Charge => "charge".to_owned(),
        SquadOrder::FireAtWill => "fire at will".to_owned(),
        SquadOrder::HoldFire => "hold fire".to_owned(),
        SquadOrder::ShieldWall(true) => "lock shields".to_owned(),
        SquadOrder::ShieldWall(false) => "loosen shields".to_owned(),
    }
}

/// Both sides' totals, and a line for each soldier something happened to.
pub(super) fn soldiers(records: &[SoldierRecord]) -> Result<String, std::fmt::Error> {
    let mut out = String::from("\nSoldiers, as the steps stopped:\n");
    for side in [Side::Blue, Side::Red] {
        let t = Tally::of(records, side);
        writeln!(
            out,
            "  {}: {} of {} fighting, {} killed, {} wounded, {} ran ({} already away); \
             {} broke in the fight, {} rallied",
            side_name(side),
            t.fighting,
            t.total,
            t.killed,
            t.wounded,
            t.ran,
            t.escaped,
            t.broke,
            t.rallied,
        )?;
    }
    for record in records {
        if let Some(said) = soldier(record) {
            writeln!(out, "    {said}")?;
        }
    }
    Ok(out)
}

/// `None` for one who came through untouched and never broke.
fn soldier(r: &SoldierRecord) -> Option<String> {
    let mut parts = Vec::new();
    match r.fate {
        Fate::Fighting => {}
        Fate::Running => parts.push("running".to_owned()),
        Fate::Escaped { step } => parts.push(format!("got away at {}", seconds(step))),
        Fate::Killed { step, by } => {
            let by = by.map_or(String::new(), |by| format!(" by #{}", by.0));
            parts.push(format!("killed at {}{by}", seconds(step)));
        }
    }
    if r.wounded() {
        parts.push(format!(
            "wounded, {:.0} of {:.0} health",
            r.health, r.max_health
        ));
    }
    if let Some(step) = r.first_broke {
        parts.push(format!(
            "broke {}x, first at {}, rallied {}x",
            r.times_broke,
            seconds(step),
            r.times_rallied
        ));
    }
    (!parts.is_empty()).then(|| {
        format!(
            "#{} {} {:?}: {}",
            r.who.0,
            side_name(r.side),
            r.troop,
            parts.join("; ")
        )
    })
}
