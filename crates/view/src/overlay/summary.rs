//! One squad aggregated for the command seat (M7 part C): health,
//! nerve and obeying as labelled bars and words, plus the hold-ground
//! objective's banked shares. Split from `company.rs` for the
//! code-size cap; same ownership: read-only display, no rules.

use bevy::prelude::*;
use sim::company::{CompanySnapshot, Squad, SquadId};
use sim::fighter::{Fighter, Side, Stance};
use sim::troops::TroopKind;

use super::company::{MarkKind, OverlayMark};
use super::placement::{fighter_of, order_label};

/// One squad aggregated for the command seat: what is left of it,
/// whether it is about to break, and whether it is doing what it was
/// told. Shares are 0..1. Health is the pool left of the whole
/// squad, fallen members' share included as gone, so losses read at
/// a glance; nerve and obeying are means over those still standing
/// (a routed member obeys nothing and drags both down), because
/// those two answer "what happens next", not "what is left".
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SquadSummary {
    pub standing: usize,
    pub total: usize,
    pub routed: usize,
    pub health: f32,
    pub nerve: f32,
    pub obey: f32,
    /// Where the squad's standing, unrouted body of troops is, for
    /// bars and warnings to ride over the troops rather than the
    /// anchor they were ordered to.
    pub at: Vec2,
}

/// A share held to 0..1, with anything non-finite reading as none.
fn share(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// The aggregate reading of one squad, or `None` if there is no such
/// squad. Display only: every number is read off the fighters, and
/// no rule is decided here.
pub fn squad_summary(
    snapshot: &CompanySnapshot,
    fighters: &[Fighter],
    id: SquadId,
) -> Option<SquadSummary> {
    let squad = snapshot.squads.iter().find(|s| s.id == id)?;
    let members: Vec<&Fighter> = squad
        .members
        .iter()
        .filter_map(|m| fighter_of(fighters, *m))
        .collect();
    let standing: Vec<&Fighter> = members
        .iter()
        .copied()
        .filter(|f| f.stance != Stance::Down)
        .collect();
    let pool: f32 = members.iter().map(|f| f.stats.max_health.max(0.0)).sum();
    let health = if pool > 0.0 {
        share(standing.iter().map(|f| f.health.max(0.0)).sum::<f32>() / pool)
    } else {
        0.0
    };
    let mean = |of: &dyn Fn(&Fighter) -> f32| {
        if standing.is_empty() {
            0.0
        } else {
            share(standing.iter().map(|f| share(of(f))).sum::<f32>() / standing.len() as f32)
        }
    };
    let nerve = mean(&|f| {
        if f.stats.nerve > 0.0 {
            f.nerve / f.stats.nerve
        } else {
            0.0
        }
    });
    let obey = mean(&|f| f.order_compliance);
    let routed = standing.iter().filter(|f| f.routed).count();
    let body: Vec<&Fighter> = {
        let unrouted: Vec<&Fighter> = standing.iter().copied().filter(|f| !f.routed).collect();
        if unrouted.is_empty() {
            standing.clone()
        } else {
            unrouted
        }
    };
    let at = if body.is_empty() {
        squad.anchor.pos
    } else {
        body.iter().map(|f| f.pos).sum::<Vec2>() / body.len() as f32
    };
    Some(SquadSummary {
        standing: standing.len(),
        total: squad.members.len(),
        routed,
        health,
        nerve,
        obey,
        at,
    })
}

/// How many of the squad still standing hold each weapon, in the order of
/// `TroopKind::ALL`.
pub fn weapons_standing(fighters: &[Fighter], squad: &Squad) -> [(TroopKind, usize); 3] {
    TroopKind::ALL.map(|kind| {
        let holding = squad
            .members
            .iter()
            .filter_map(|m| fighter_of(fighters, *m))
            .filter(|f| f.stance != Stance::Down && f.troop == kind)
            .count();
        (kind, holding)
    })
}

/// Squads smaller than this get no summary: a summary of one or
/// two troops is a health bar by another name, and bars are off by
/// default except your own soldier's.
pub(crate) const SUMMARY_MIN: usize = 3;

/// Half-width of one summary bar, in metres.
const BAR_HALF: f32 = 0.8;

/// The three summary bars over a squad's troops, debug (O) only —
/// in play the squad cards carry this, and nothing floats over a
/// squad. Top to bottom:
/// health, nerve, obeying — the order the label above them names
/// them in, in words with percentages, so no colour or circle has
/// to be decoded (Mitchell, 2026-12-31: the pip circles meant
/// nothing to him). Each bar is a faint full track with the share
/// left filled over it. The nerve bar is routed-red while anyone
/// is routed, and the obeying bar is dimmed whole while the order
/// is still landing (issued, commitment not yet reached).
pub(crate) fn summary_bars(
    summary: &SquadSummary,
    side: Side,
    order_landing: bool,
    marks: &mut Vec<OverlayMark>,
) {
    let rows = [
        (MarkKind::Health, summary.health, false),
        (
            if summary.routed > 0 {
                MarkKind::Routed
            } else {
                MarkKind::Nerve
            },
            summary.nerve,
            false,
        ),
        (MarkKind::Obey, summary.obey, order_landing),
    ];
    for (row, (kind, share, dimmed)) in rows.into_iter().enumerate() {
        let y = 1.9 - row as f32 * 0.32;
        let left = summary.at + Vec2::new(-BAR_HALF, y);
        marks.push(OverlayMark::Line {
            from: left,
            to: summary.at + Vec2::new(BAR_HALF, y),
            kind,
            side,
            faint: true,
        });
        if share > 0.0 {
            marks.push(OverlayMark::Line {
                from: left,
                to: left + Vec2::new(2.0 * BAR_HALF * share, 0.0),
                kind,
                side,
                faint: dimmed,
            });
        }
    }
}

/// The warning a squad earns in words, if any: routed first, then
/// nerve near breaking. `None` is the quiet picture staying quiet.
pub(crate) fn squad_warning(summary: &SquadSummary) -> Option<String> {
    if summary.routed > 0 && summary.routed >= summary.standing {
        Some("! SQUAD ROUTED".to_owned())
    } else if summary.routed > 0 {
        Some(format!("! ROUTED {}", summary.routed))
    } else if summary.standing > 0 && summary.nerve < 0.3 {
        Some("! morale breaking".to_owned())
    } else {
        None
    }
}

/// A squad's summary marks together: the bars, and the label in
/// words when `warn` — quiet mode only, since in debug and while
/// dragging the standing label already carries the routed count,
/// and one label per squad is all the screen holds.
pub(crate) fn summary_marks(
    summary: &SquadSummary,
    squad: SquadId,
    side: Side,
    order_landing: bool,
    warn: bool,
    marks: &mut Vec<OverlayMark>,
) {
    summary_bars(summary, side, order_landing, marks);
    if warn {
        // The bars in words, so the picture never needs decoding;
        // a warning rides on the same label, one per squad.
        let mut text = format!(
            "HP {:.0}% · morale {:.0}% · obey {:.0}%",
            summary.health * 100.0,
            summary.nerve * 100.0,
            summary.obey * 100.0
        );
        if let Some(warning) = squad_warning(summary) {
            text.push_str(&format!(" · {warning}"));
        }
        marks.push(OverlayMark::Label {
            squad,
            at: summary.at + Vec2::new(0.0, 2.35),
            text,
        });
    }
}

/// Banked hold-ground time as shares of the ask, blue then red:
/// what the objective ring's arcs draw.
pub(crate) fn objective_shares(hold_ticks: [u32; 2], hold_steps: u32) -> (f32, f32) {
    if hold_steps == 0 {
        return (0.0, 0.0);
    }
    (
        share(hold_ticks[0] as f32 / hold_steps as f32),
        share(hold_ticks[1] as f32 / hold_steps as f32),
    )
}

/// A squad in plain words: "Ash Company · hold rank · 5 of 6
/// standing · HP 58% · nerve 80% · obey 80% · ! ROUTED 1". The one
/// label the banner, the ground and the controls all share, so a
/// squad is never "S3" to the person commanding it, and the selected
/// squad's state is in the banner without opening anything. Small
/// squads keep the short form: their state is their own bars'.
pub fn squad_label(
    snapshot: &CompanySnapshot,
    fighters: &[Fighter],
    id: SquadId,
) -> Option<String> {
    let squad = snapshot.squads.iter().find(|s| s.id == id)?;
    let summary = squad_summary(snapshot, fighters, id)?;
    let mut label = format!(
        "{} · {} · {} of {} standing",
        squad.name,
        order_label(squad.order),
        summary.standing,
        summary.total
    );
    if summary.total >= SUMMARY_MIN {
        label.push_str(&format!(
            " · HP {:.0}% · morale {:.0}% · obey {:.0}%",
            summary.health * 100.0,
            summary.nerve * 100.0,
            summary.obey * 100.0
        ));
        if summary.routed > 0 {
            label.push_str(&format!(" · ! ROUTED {}", summary.routed));
        }
    }
    Some(label)
}

pub(super) fn mark_colour(kind: MarkKind, side: Side, faint: bool) -> Color {
    let colour = match kind {
        MarkKind::Anchor => match side {
            Side::Blue => Color::srgba(0.45, 0.7, 1.0, 0.85),
            Side::Red => Color::srgba(1.0, 0.45, 0.4, 0.85),
        },
        MarkKind::Slot => Color::srgba(0.9, 0.9, 0.9, 0.5),
        MarkKind::Target => Color::srgba(1.0, 0.3, 0.25, 0.3),
        MarkKind::Aura => Color::srgba(1.0, 0.8, 0.3, 0.6),
        MarkKind::Adoption => Color::srgba(0.4, 1.0, 0.55, 0.9),
        MarkKind::Selected => Color::srgba(0.3, 0.95, 1.0, 0.9),
        MarkKind::Drag => Color::srgba(1.0, 0.95, 0.4, 0.95),
        // Summary rows keep the bars' own colours where they have
        // them: health red, nerve purple, routed bright red.
        MarkKind::Health => Color::srgba(0.85, 0.28, 0.25, 0.9),
        MarkKind::Nerve => Color::srgba(0.59, 0.43, 0.86, 0.9),
        MarkKind::Obey => Color::srgba(0.98, 0.85, 0.45, 0.9),
        MarkKind::Routed => Color::srgba(1.0, 0.25, 0.2, 0.95),
        MarkKind::Wall => Color::srgba(0.35, 0.95, 1.0, 1.0),
        MarkKind::Objective => Color::srgba(0.95, 0.95, 0.9, 0.55),
    };
    if faint {
        colour.with_alpha(colour.alpha() * 0.28)
    } else {
        colour
    }
}

#[cfg(test)]
mod summary_tests {
    use sim::scenario::by_name;
    use sim::tuning::Tuning;
    use sim::world::World as Fight;

    use sim::company::SquadId;

    use super::super::company::{CommandTuning, MarkView, company_marks, company_marks_in_seat};
    use super::*;

    fn practice() -> Fight {
        let path = std::path::Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../content/scenarios/company-practice.ron"
        ));
        let file = sim::scenario_file::ScenarioFile::load(path).expect("practice loads");
        Fight::new(&file.expand(7), Tuning::default(), 7)
    }

    /// The blue shields, hurt: one down, three at half health, one
    /// routed with no nerve, the rest obeying in full.
    fn hurt_shields(fight: &mut Fight) -> SquadId {
        let snapshot = fight.company_snapshot();
        let shields = snapshot.squads[0].clone();
        for (at, id) in shields.members.iter().enumerate() {
            let f = fight
                .fighters
                .iter_mut()
                .find(|f| f.id == *id)
                .expect("shield");
            f.order_compliance = 1.0;
            match at {
                0 => f.stance = sim::fighter::Stance::Down,
                1..=3 => f.health = f.stats.max_health / 2.0,
                4 => {
                    f.routed = true;
                    f.nerve = 0.0;
                    f.order_compliance = 0.0;
                }
                _ => {}
            }
        }
        shields.id
    }

    /// (filled share, bar count) for one kind: the non-faint line
    /// over its faint track, as a share of the track's width.
    fn bar(marks: &[OverlayMark], kind: MarkKind) -> (f32, usize) {
        let mut filled = 0.0;
        let mut tracks = 0;
        for m in marks {
            if let OverlayMark::Line {
                from,
                to,
                kind: k,
                faint,
                ..
            } = m
                && *k == kind
            {
                if *faint && (to.x - from.x - 1.6).abs() < 0.01 {
                    tracks += 1;
                } else if !*faint {
                    filled = (to.x - from.x) / 1.6;
                }
            }
        }
        (filled, tracks)
    }

    /// Debug draws every squad's bars; keep only the ones over
    /// `id`'s troops, so `bar` reads that squad and no later one.
    fn own_bars(
        marks: &[OverlayMark],
        snapshot: &CompanySnapshot,
        fighters: &[Fighter],
        id: SquadId,
    ) -> Vec<OverlayMark> {
        let at = squad_summary(snapshot, fighters, id).expect("summary").at + Vec2::new(0.0, 1.58);
        marks
            .iter()
            .filter(|m| match m {
                OverlayMark::Line { from, to, .. } => {
                    let mid = (*from + *to) / 2.0;
                    (mid.x - at.x).abs() < 1.0 && (mid.y - at.y).abs() < 0.4
                }
                _ => false,
            })
            .cloned()
            .collect()
    }

    #[test]
    fn a_squad_summary_aggregates_health_nerve_and_obeying() {
        let mut fight = practice();
        let id = hurt_shields(&mut fight);
        let snapshot = fight.company_snapshot();
        let summary = squad_summary(&snapshot, &fight.fighters, id).expect("summary");
        assert_eq!((summary.standing, summary.total, summary.routed), (5, 6, 1));
        // Health is the pool left of the whole squad: the fallen
        // member's share is gone, not averaged away.
        assert!((summary.health - 3.5 / 6.0).abs() < 0.02, "{summary:?}");
        // Nerve and obeying are means over those still standing, the
        // routed member dragging both.
        assert!((summary.nerve - 0.8).abs() < 0.02, "{summary:?}");
        assert!((summary.obey - 0.8).abs() < 0.02, "{summary:?}");
        let label = squad_label(&snapshot, &fight.fighters, id).expect("label");
        assert!(label.contains("HP 58%"), "{label}");
        assert!(label.contains("morale 80%"), "{label}");
        assert!(label.contains("obey 80%"), "{label}");
        assert!(label.contains("ROUTED 1"), "{label}");
    }

    #[test]
    fn a_squad_is_labelled_by_its_name_not_a_weapon() {
        let fight = practice();
        let snapshot = fight.company_snapshot();
        let squad = &snapshot.squads[0];
        let label = squad_label(&snapshot, &fight.fighters, squad.id).expect("label");
        assert!(label.starts_with("Oak Company · hold rank · "), "{label}");
    }

    #[test]
    fn quiet_marks_carry_no_floating_summary_and_debug_keeps_the_bars() {
        let mut fight = practice();
        let id = hurt_shields(&mut fight);
        let snapshot = fight.company_snapshot();
        // Quiet play: no floating HP/nerve/obey bars or text over
        // any squad, focus or not — the cards carry the summary.
        let quiet = company_marks(
            &snapshot,
            &fight,
            50,
            Some(id),
            None,
            &CommandTuning::default(),
            MarkView {
                focus: Some(id),
                debug: false,
                ground_arrows: true,
            },
        );
        assert_eq!(bar(&quiet, MarkKind::Health), (0.0, 0), "{quiet:?}");
        assert_eq!(bar(&quiet, MarkKind::Routed), (0.0, 0), "{quiet:?}");
        assert_eq!(bar(&quiet, MarkKind::Obey), (0.0, 0), "{quiet:?}");
        assert!(
            !quiet.iter().any(|m| matches!(m, OverlayMark::Label { .. })),
            "floating squad text in play: {quiet:?}"
        );
        // Debug (O) keeps the bars, over the hurt squad among others.
        let marks = company_marks(
            &snapshot,
            &fight,
            50,
            Some(id),
            None,
            &CommandTuning::default(),
            MarkView {
                focus: Some(id),
                debug: true,
                ground_arrows: false,
            },
        );
        let own = own_bars(&marks, &snapshot, &fight.fighters, id);
        assert!(
            (bar(&own, MarkKind::Health).0 - 3.5 / 6.0).abs() < 0.02,
            "{own:?}"
        );
        // The nerve bar turns routed-red while anyone is routed.
        assert!(
            (bar(&own, MarkKind::Routed).0 - 0.8).abs() < 0.02,
            "{own:?}"
        );
        assert!((bar(&own, MarkKind::Obey).0 - 0.8).abs() < 0.02, "{own:?}");
        // No circles: the summary is bars and words, nothing to decode.
        assert!(
            !marks.iter().any(|m| matches!(
                m,
                OverlayMark::Circle {
                    kind: MarkKind::Health | MarkKind::Nerve | MarkKind::Obey | MarkKind::Routed,
                    ..
                }
            )),
            "summary circles back: {marks:?}"
        );
        let warning = marks.iter().find_map(|m| match m {
            OverlayMark::Label { text, .. } if text.contains("ROUTED") => Some(text.clone()),
            _ => None,
        });
        assert!(warning.is_some(), "no routed warning in debug: {marks:?}");
    }

    #[test]
    fn a_pending_order_dims_the_obey_row_until_it_lands() {
        let mut fight = practice();
        let id = hurt_shields(&mut fight);
        let mut snapshot = fight.company_snapshot();
        snapshot.squads[0].commitment_until = 100;
        let view = MarkView {
            focus: Some(id),
            debug: true,
            ground_arrows: false,
        };
        let pending = company_marks(
            &snapshot,
            &fight,
            50,
            Some(id),
            None,
            &CommandTuning::default(),
            view,
        );
        let pending = own_bars(&pending, &snapshot, &fight.fighters, id);
        assert_eq!(bar(&pending, MarkKind::Obey).0, 0.0, "not dimmed");
        let landed = company_marks(
            &snapshot,
            &fight,
            100,
            Some(id),
            None,
            &CommandTuning::default(),
            view,
        );
        let landed = own_bars(&landed, &snapshot, &fight.fighters, id);
        assert!(
            (bar(&landed, MarkKind::Obey).0 - 0.8).abs() < 0.02,
            "still dimmed"
        );
    }

    #[test]
    fn one_or_two_troops_get_no_summary() {
        // A summary of one is a health bar by another name, and bars
        // are off by default except your own soldier's.
        let scenario = by_name("duel").expect("duel");
        let fight = Fight::new(&scenario, Tuning::default(), 7);
        let snapshot = fight.company_snapshot();
        let marks = company_marks(
            &snapshot,
            &fight,
            10,
            None,
            None,
            &CommandTuning::default(),
            MarkView::default(),
        );
        assert_eq!(bar(&marks, MarkKind::Health), (0.0, 0), "{marks:?}");
        assert!(
            !marks.iter().any(|m| matches!(m, OverlayMark::Label { .. })),
            "quiet duel labelled: {marks:?}"
        );
    }

    #[test]
    fn objective_shares_are_banked_time_over_the_ask() {
        assert_eq!(objective_shares([900, 0], 1800), (0.5, 0.0));
        assert_eq!(objective_shares([0, 450], 1800), (0.0, 0.25));
        assert_eq!(objective_shares([9999, 9999], 1800), (1.0, 1.0));
        assert_eq!(objective_shares([10, 10], 0), (0.0, 0.0));
    }
    #[test]
    fn no_seat_gets_a_floating_summary_in_play() {
        // Commanding or possessed, quiet play floats no summary
        // over any squad; debug shows every squad's from either
        // seat. The cards are the in-play summary.
        let mut fight = practice();
        let id = hurt_shields(&mut fight);
        let snapshot = fight.company_snapshot();
        let quiet = MarkView {
            focus: Some(id),
            debug: false,
            ground_arrows: true,
        };
        for command_seat in [true, false] {
            let marks = company_marks_in_seat(
                &snapshot,
                &fight,
                50,
                Some(id),
                None,
                &CommandTuning::default(),
                quiet,
                command_seat,
            );
            assert_eq!(
                bar(&marks, MarkKind::Health),
                (0.0, 0),
                "seat {command_seat}: {marks:?}"
            );
        }
        let debug = company_marks_in_seat(
            &snapshot,
            &fight,
            50,
            Some(id),
            None,
            &CommandTuning::default(),
            MarkView {
                debug: true,
                ..quiet
            },
            false,
        );
        assert_eq!(bar(&debug, MarkKind::Health).1, 4, "four squads in debug");
    }

    #[test]
    fn quiet_play_has_no_aura_or_target_lines_and_the_selection_outlines_members() {
        use sim::company::{AuraSnapshot, AuraSourceId, AuraSourceKind};
        use sim::fighter::Side;

        let mut fight = practice();
        let snapshot0 = fight.company_snapshot();
        let squad = snapshot0.squads[0].clone();
        let enemy = snapshot0.squads[1].members[0];
        // Every member has a target, and an aura source stands here:
        // both drew in play before the declutter.
        for f in &mut fight.fighters {
            if squad.members.contains(&f.id) {
                f.target = Some(enemy);
            }
        }
        let mut snapshot = fight.company_snapshot();
        snapshot.auras.push(AuraSnapshot {
            source: AuraSourceId(99),
            kind: AuraSourceKind::Level,
            pos: squad.anchor.pos,
            radius: 8.0,
            side: Side::Blue,
        });
        let kinds = |marks: &[OverlayMark], kind: MarkKind| {
            marks
                .iter()
                .filter(|m| match m {
                    OverlayMark::Line { kind: k, .. } | OverlayMark::Circle { kind: k, .. } => {
                        *k == kind
                    }
                    OverlayMark::Label { .. } => false,
                })
                .count()
        };
        let view = |debug: bool| MarkView {
            focus: Some(squad.id),
            debug,
            ground_arrows: true,
        };
        let quiet = company_marks(
            &snapshot,
            &fight,
            50,
            Some(squad.id),
            None,
            &CommandTuning::default(),
            view(false),
        );
        assert_eq!(kinds(&quiet, MarkKind::Aura), 0, "aura in play: {quiet:?}");
        assert_eq!(
            kinds(&quiet, MarkKind::Anchor),
            0,
            "anchor lines in play: {quiet:?}"
        );
        assert_eq!(
            kinds(&quiet, MarkKind::Adoption),
            0,
            "green adoption lines in play: {quiet:?}"
        );
        assert_eq!(
            kinds(&quiet, MarkKind::Target),
            0,
            "target lines in play: {quiet:?}"
        );
        // The selection is one clear ground circle under each living
        // member, at the member — not a ring around the anchor.
        let outlines: Vec<Vec2> = quiet
            .iter()
            .filter_map(|m| match m {
                OverlayMark::Circle {
                    at,
                    kind: MarkKind::Selected,
                    faint: false,
                    ..
                } => Some(*at),
                _ => None,
            })
            .collect();
        let members: Vec<Vec2> = squad
            .members
            .iter()
            .filter_map(|m| fight.fighters.iter().find(|f| f.id == *m))
            .map(|f| f.pos)
            .collect();
        assert_eq!(outlines, members, "selection not under the members");
        let debug = company_marks(
            &snapshot,
            &fight,
            50,
            Some(squad.id),
            None,
            &CommandTuning::default(),
            view(true),
        );
        assert!(kinds(&debug, MarkKind::Aura) > 0, "no aura in debug");
        assert!(kinds(&debug, MarkKind::Target) > 0, "no targets in debug");
    }

    #[test]
    fn planned_ghosts_are_paused_only_and_the_drag_always_shows() {
        use super::super::company::{CommandUi, ghost_marks};
        use super::super::placement::{Drag, DragMode};

        let fight = practice();
        let snapshot = fight.company_snapshot();
        let squad = snapshot.squads[0].clone();
        // Planned ghosts: paused only. The drag in hand always shows.
        let anchor = sim::company::Anchor {
            pos: Vec2::new(3.0, 4.0),
            facing: Vec2::X,
            width: 3.6,
            shape: Default::default(),
        };
        let planned = CommandUi {
            planned: vec![(squad.id, anchor)],
            ..CommandUi::default()
        };
        let circles = |marks: &[OverlayMark]| {
            marks
                .iter()
                .filter(|m| {
                    matches!(
                        m,
                        OverlayMark::Circle {
                            kind: MarkKind::Drag,
                            ..
                        }
                    )
                })
                .count()
        };
        assert_eq!(
            circles(&ghost_marks(&planned, &fight, false)),
            0,
            "planned ghost in a running fight"
        );
        assert_eq!(
            circles(&ghost_marks(&planned, &fight, true)),
            squad.members.len(),
            "no planned ghost while paused"
        );
        let dragging = CommandUi {
            drag: Some(Drag::begin(squad.id, anchor, anchor.pos, DragMode::Move)),
            ..CommandUi::default()
        };
        assert_eq!(
            circles(&ghost_marks(&dragging, &fight, false)),
            squad.members.len(),
            "the drag in hand went invisible while running"
        );
        // Preview is circles with a facing tick each: one short
        // line per circle, no label. The bar of a wall is its own kind.
        let ghost = ghost_marks(&planned, &fight, true);
        let lines = ghost
            .iter()
            .filter(|m| {
                matches!(
                    m,
                    OverlayMark::Line {
                        kind: MarkKind::Drag,
                        ..
                    }
                )
            })
            .count();
        assert_eq!(lines, circles(&ghost), "preview lines: {ghost:?}");
        assert!(
            !ghost.iter().any(|m| matches!(m, OverlayMark::Label { .. })),
            "preview label: {ghost:?}"
        );
    }
}
