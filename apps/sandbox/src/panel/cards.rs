//! The bottom strip: one card per friendly squad. The start /
//! resume / pause button lives at the top of the screen instead
//! (Mitchell, 2026-12-31): in the strip it sat behind the cards
//! and blocked planning, and its PAUSED headline said nothing the
//! button did not. A card is the
//! squad at a glance (Mitchell, 2026-12-31): its name and type, a
//! health bar, its nerve in a colour and a word, and the order it
//! follows in one short phrase. No percentages, no compliance.
//! Clicking a card selects that squad, through the session's
//! selection request (the panels hold no command UI to mutate).
//! A wiped-out squad stays on show, greyed, and cannot be selected.

use bevy_egui::egui;
use sim::company::{CompanySnapshot, Formation, Squad, SquadId, SquadOrder};
use sim::fighter::{Fighter, Side};
use view::overlay::squad_summary;

use super::PanelView;
use super::layout::panel_layout;
use crate::stage::Action;

/// How close a squad is to breaking, in the words the card shows.
/// Colour alone never carries it: every state is also a word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NerveState {
    Safe,
    CloseToRouted,
    Routed,
    WipedOut,
}

impl NerveState {
    fn word(self) -> &'static str {
        match self {
            NerveState::Safe => "Nerve safe",
            NerveState::CloseToRouted => "Close to routed",
            NerveState::Routed => "Routed",
            NerveState::WipedOut => "Wiped out",
        }
    }

    fn colour(self) -> egui::Color32 {
        match self {
            NerveState::Safe => egui::Color32::from_rgb(0x7d, 0xd8, 0x7d),
            NerveState::CloseToRouted => egui::Color32::from_rgb(0xff, 0xb0, 0x40),
            NerveState::Routed => egui::Color32::from_rgb(0xff, 0x50, 0x40),
            NerveState::WipedOut => egui::Color32::from_rgb(0x8a, 0x8a, 0x8a),
        }
    }
}

/// Nerve under this share reads as close to breaking: the same
/// line the ground warning uses (`squad_warning` in the view), so
/// the card and the fight never disagree about a squad.
const NERVE_CLOSE: f32 = 0.3;

/// One friendly squad as its card reads it. Pure data, built from
/// the snapshot, so the words and states are testable with no egui.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Card {
    pub(crate) id: SquadId,
    /// "Shields", "Warriors 2": the type, numbered only when the
    /// friendly side fields more than one squad of that type.
    pub(crate) title: String,
    pub(crate) standing: usize,
    pub(crate) total: usize,
    /// Health pool left, 0..1, fallen members' share gone.
    pub(crate) health: f32,
    /// Mean nerve of those standing, 0..1.
    pub(crate) nerve: f32,
    pub(crate) routed: usize,
    pub(crate) state: NerveState,
    pub(crate) selected: bool,
    /// The order it is following, one short phrase ("Advance",
    /// "Hold · wedge"): the only top-banner info that moved here.
    pub(crate) order: String,
}

impl Card {
    /// A wiped-out squad is shown but never selectable: there is
    /// nobody left to give an order to.
    pub(crate) fn selectable(&self) -> bool {
        self.standing > 0
    }

    /// The nerve line under the health bar: state word first, then
    /// the number behind it.
    fn nerve_line(&self) -> &'static str {
        // The word only: percentages were more info than a glance
        // can use.
        self.state.word()
    }
}

/// The type name a card is titled with, plural: "shield" the troop
/// becomes "Shields" the squad.
fn card_type(troop_name: &str) -> String {
    let mut chars = troop_name.chars();
    match chars.next() {
        Some(first) => format!("{}{}s", first.to_uppercase(), chars.as_str()),
        None => "Squad".to_owned(),
    }
}

/// A squad's order in one short phrase for its card.
fn order_phrase(squad: &Squad) -> String {
    let word = match squad.order {
        SquadOrder::MoveTo(_) | SquadOrder::HoldRank => "Hold",
        SquadOrder::Advance => "Advance",
        SquadOrder::FallBack => "Fall back",
        SquadOrder::Charge => "Charge",
        SquadOrder::FireAtWill => "Fire at will",
        SquadOrder::HoldFire => "Hold fire",
        SquadOrder::ShieldWall(true) => "Shield wall",
        SquadOrder::ShieldWall(false) => "Wall loose",
    };
    match squad.anchor.shape {
        Formation::Line => word.to_owned(),
        Formation::Wedge => format!("{word} · wedge"),
        Formation::Column => format!("{word} · column"),
    }
}

/// Every friendly squad's card, in snapshot order. `side` is the
/// person's side (the possessed fighter's, Blue commanding), so
/// the enemy never gets a card and a possessed Red soldier sees
/// Red cards, matching the E cycle.
pub(crate) fn friendly_cards(
    squads: &[Squad],
    fighters: &[Fighter],
    side: Side,
    selected: Option<SquadId>,
) -> Vec<Card> {
    // Not `company_snapshot`: that drops squads with nobody
    // standing, and a wiped-out squad's card is exactly the one
    // that must stay, greyed. The summary still reads a snapshot
    // built from the full list.
    let snapshot = CompanySnapshot {
        squads: squads.to_vec(),
        ..CompanySnapshot::empty()
    };
    let friendly: Vec<_> = squads
        .iter()
        .filter(|squad| squad.side == side && !squad.members.is_empty())
        .collect();
    let kind_of = |squad: &sim::company::Squad| {
        squad
            .members
            .iter()
            .filter_map(|member| fighters.iter().find(|f| f.id == *member))
            .next()
            .map_or("squad", |f| sim::troops::troop(f.troop).name)
    };
    let mut seen: Vec<(&str, usize)> = Vec::new();
    friendly
        .iter()
        .filter_map(|squad| {
            let summary = squad_summary(&snapshot, fighters, squad.id)?;
            let kind = kind_of(squad);
            let of_kind = friendly
                .iter()
                .filter(|other| kind_of(other) == kind)
                .count();
            let entry = seen.iter_mut().find(|(name, _)| *name == kind);
            let number = match entry {
                Some((_, count)) => {
                    *count += 1;
                    *count
                }
                None => {
                    seen.push((kind, 1));
                    1
                }
            };
            let title = if of_kind > 1 {
                format!("{} {number}", card_type(kind))
            } else {
                card_type(kind)
            };
            let state = if summary.standing == 0 {
                NerveState::WipedOut
            } else if summary.routed >= summary.standing {
                NerveState::Routed
            } else if summary.routed > 0 || summary.nerve < NERVE_CLOSE {
                NerveState::CloseToRouted
            } else {
                NerveState::Safe
            };
            Some(Card {
                id: squad.id,
                title,
                standing: summary.standing,
                total: summary.total,
                health: summary.health,
                nerve: summary.nerve,
                routed: summary.routed,
                state,
                // A dead squad keeps no highlight: it cannot be
                // commanded, whatever selection still points at it.
                selected: selected == Some(squad.id) && summary.standing > 0,
                order: order_phrase(squad),
            })
        })
        .collect()
}

/// What the top button asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BannerPress {
    Start,
    TogglePause,
}

/// The start / resume / pause button at the top of the screen:
/// just the button, no headline. `None` when the battle is over
/// and the outcome banner owns the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Banner {
    pub(crate) button: (&'static str, BannerPress),
    pub(crate) paused: bool,
}

pub(crate) fn battle_banner(waiting: bool, paused: bool, tick: u32, over: bool) -> Option<Banner> {
    if over {
        return None;
    }
    if waiting {
        Some(Banner {
            button: ("\u{25b6} Start battle (P)", BannerPress::Start),
            paused: true,
        })
    } else if paused && tick == 0 {
        Some(Banner {
            button: ("\u{25b6} Start battle (P)", BannerPress::TogglePause),
            paused: true,
        })
    } else if paused {
        Some(Banner {
            button: ("\u{25b6} Resume (P)", BannerPress::TogglePause),
            paused: true,
        })
    } else {
        Some(Banner {
            button: ("Pause (P)", BannerPress::TogglePause),
            paused: false,
        })
    }
}

/// The health bar's colour: green while the squad is whole, amber
/// hurt, red nearly gone, grey wiped out.
fn health_colour(card: &Card) -> egui::Color32 {
    if !card.selectable() {
        egui::Color32::from_rgb(0x55, 0x55, 0x55)
    } else if card.health > 0.5 {
        egui::Color32::from_rgb(0x5c, 0xc8, 0x5c)
    } else if card.health > 0.25 {
        egui::Color32::from_rgb(0xff, 0xb0, 0x40)
    } else {
        egui::Color32::from_rgb(0xff, 0x50, 0x40)
    }
}

/// Draws the bottom strip: banner over the card row, one anchored
/// area so the two never drift apart or cover more than the strip.
pub(crate) fn draw(context: &egui::Context, view: &PanelView<'_>, actions: &mut Vec<Action>) {
    let sim = view.sim;
    let side = sim
        .driver
        .possessed
        .and_then(|id| sim.world.fighters.iter().find(|f| f.id == id))
        .map_or(Side::Blue, |f| f.side);
    // A card clicked this frame highlights at once, before the
    // stage applies the request to the command selection. Once
    // the selection matches the request, however it got there,
    // the request is satisfied and cleared, so it cannot stick
    // the highlight against a later E cycle.
    let pending = view.session.pending_select_squad();
    if pending.is_some() && pending == view.selected {
        view.session.take_select_squad_request();
    }
    let selected = pending.or(view.selected);
    let cards = friendly_cards(sim.world.squads(), &sim.world.fighters, side, selected);
    let over = view.fallen.is_some() || sim.world.winner().is_some();
    let banner = battle_banner(
        view.waiting.waiting(),
        view.session.paused,
        sim.world.tick,
        over,
    );
    if let Some(banner) = banner {
        start_button(context, banner, actions);
    }
    if cards.is_empty() {
        return;
    }
    let rect = context.content_rect();
    let layout = panel_layout(rect.width(), rect.height());
    egui::Area::new(egui::Id::new("squad-cards"))
        .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -8.0])
        .show(context, |ui| {
            egui::Frame::new()
                .fill(egui::Color32::from_rgba_unmultiplied(14, 18, 26, 228))
                .stroke(egui::Stroke::new(
                    1.0,
                    egui::Color32::from_rgba_unmultiplied(120, 140, 170, 120),
                ))
                .corner_radius(8.0)
                .inner_margin(egui::Margin::symmetric(8, 6))
                .show(ui, |ui| {
                    ui.set_max_width(layout.cards_max_width);
                    super::notice::order_strip(ui, view);
                    if !cards.is_empty() {
                        // More squads than fit scroll sideways; the
                        // strip never grows taller or wider than
                        // its cap on a laptop window.
                        egui::ScrollArea::horizontal()
                            .max_width(layout.cards_max_width)
                            .max_height(layout.card_height + 14.0)
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    for card in &cards {
                                        if card_widget(
                                            ui,
                                            card,
                                            layout.card_width,
                                            layout.card_height,
                                        ) {
                                            view.session.request_select_squad(card.id);
                                        }
                                    }
                                });
                            });
                    }
                });
        });
}

/// The start / resume / pause button, top-centre where it blocks
/// nothing being planned at the bottom. Just the button: the
/// PAUSED headline that used to sit in the card strip is gone.
fn start_button(context: &egui::Context, banner: Banner, actions: &mut Vec<Action>) {
    let (label, press) = banner.button;
    egui::Area::new(egui::Id::new("start-battle"))
        .anchor(egui::Align2::CENTER_TOP, [0.0, 10.0])
        .show(context, |ui| {
            let colour = if banner.paused {
                egui::Color32::from_rgb(0xff, 0xc8, 0x5a)
            } else {
                egui::Color32::from_rgb(0x7d, 0xd8, 0x7d)
            };
            let button =
                egui::Button::new(egui::RichText::new(label).size(16.0).strong().color(colour));
            if ui.add_sized([220.0, 40.0], button).clicked() {
                actions.push(match press {
                    BannerPress::Start => Action::Start,
                    BannerPress::TogglePause => Action::Pause,
                });
            }
        });
}

/// One card, painted whole so the click target is the card, not a
/// button inside it. True when clicked; a wiped-out card takes no
/// click at all.
fn card_widget(ui: &mut egui::Ui, card: &Card, width: f32, height: f32) -> bool {
    let sense = if card.selectable() {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), sense);
    let response = if card.selectable() {
        response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(format!("Select {} (E cycles squads)", card.title))
    } else {
        response.on_hover_text(format!("{} wiped out: cannot select", card.title))
    };
    let painter = ui.painter();
    let (fill, stroke, title_colour) = if !card.selectable() {
        (
            egui::Color32::from_rgb(0x1c, 0x1c, 0x1e),
            egui::Stroke::new(1.0, egui::Color32::from_rgb(0x44, 0x44, 0x44)),
            egui::Color32::from_rgb(0x8a, 0x8a, 0x8a),
        )
    } else if card.selected {
        (
            egui::Color32::from_rgb(0x26, 0x34, 0x54),
            egui::Stroke::new(2.5, egui::Color32::from_rgb(0xff, 0xc8, 0x5a)),
            egui::Color32::WHITE,
        )
    } else if response.hovered() {
        (
            egui::Color32::from_rgb(0x2a, 0x32, 0x42),
            egui::Stroke::new(1.0, egui::Color32::from_rgb(0x9a, 0xb4, 0xd4)),
            egui::Color32::WHITE,
        )
    } else {
        (
            egui::Color32::from_rgb(0x1e, 0x24, 0x30),
            egui::Stroke::new(1.0, egui::Color32::from_rgb(0x5a, 0x6a, 0x80)),
            egui::Color32::from_rgb(0xe8, 0xec, 0xf2),
        )
    };
    painter.rect(rect, 6.0, fill, stroke, egui::StrokeKind::Inside);
    if card.selected && card.selectable() {
        // A gold edge as well as the gold border: selected reads
        // at a glance, not only on inspection.
        let edge = egui::Rect::from_min_size(rect.min, egui::vec2(4.0, height));
        painter.rect_filled(edge, 2.0, egui::Color32::from_rgb(0xff, 0xc8, 0x5a));
    }
    let left = rect.left() + 9.0;
    let right = rect.right() - 8.0;
    let title = format!("{} {}/{}", card.title, card.standing, card.total);
    painter.text(
        egui::pos2(left, rect.top() + 7.0),
        egui::Align2::LEFT_TOP,
        title,
        egui::FontId::proportional(14.0),
        title_colour,
    );
    painter.text(
        egui::pos2(left, rect.top() + 27.0),
        egui::Align2::LEFT_TOP,
        &card.order,
        egui::FontId::proportional(11.0),
        egui::Color32::from_rgb(255, 224, 150),
    );
    // The health bar: a dark track, the pool left filled over it.
    let bar = egui::Rect::from_min_max(
        egui::pos2(left, rect.bottom() - 34.0),
        egui::pos2(right, rect.bottom() - 26.0),
    );
    painter.rect_filled(bar, 2.0, egui::Color32::from_rgb(0x10, 0x12, 0x16));
    if card.health > 0.0 {
        let filled = egui::Rect::from_min_size(
            bar.min,
            egui::vec2(bar.width() * card.health.clamp(0.0, 1.0), bar.height()),
        );
        painter.rect_filled(filled, 2.0, health_colour(card));
    }
    // Nerve: a coloured square and the word, so neither has to be
    // decoded from the other.
    let nerve_y = rect.bottom() - 21.0;
    let square = egui::Rect::from_min_size(egui::pos2(left, nerve_y + 3.0), egui::vec2(8.0, 8.0));
    painter.rect_filled(square, 1.0, card.state.colour());
    painter.text(
        egui::pos2(left + 13.0, nerve_y),
        egui::Align2::LEFT_TOP,
        card.nerve_line(),
        egui::FontId::proportional(12.0),
        card.state.colour(),
    );
    response.clicked() && card.selectable()
}

#[cfg(test)]
mod tests {
    use sim::fighter::Stance;
    use sim::tuning::Tuning;
    use sim::world::World as Fight;

    use super::*;

    fn fight(name: &str) -> Fight {
        let path = std::path::Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../content/scenarios"
        ))
        .join(format!("{name}.ron"));
        let file = sim::scenario_file::ScenarioFile::load(&path).expect("scenario loads");
        Fight::new(&file.expand(7), Tuning::default(), 7)
    }

    fn cards_of(fight: &Fight, selected: Option<SquadId>) -> Vec<Card> {
        friendly_cards(fight.squads(), &fight.fighters, Side::Blue, selected)
    }

    #[test]
    fn cards_are_the_friendly_squads_named_by_type() {
        let fight = fight("company-mixed");
        let cards = cards_of(&fight, None);
        // Blue only, no red card. Squads spawn one per side and
        // type, so mixed fields three blue cards.
        let titles: Vec<&str> = cards.iter().map(|card| card.title.as_str()).collect();
        assert_eq!(titles, ["Shields", "Warriors", "Archers"]);
        assert!(cards.iter().all(|card| card.selectable()));
        assert!(cards.iter().all(|card| card.state == NerveState::Safe));
        assert!(cards.iter().all(|card| card.health > 0.99));
    }

    #[test]
    fn split_squads_of_one_type_are_numbered() {
        // Split/merge can leave two squads of one type; their cards
        // are numbered so each click target has its own name.
        let fight = fight("company-practice");
        let mut squads = fight.squads().to_vec();
        let warriors = squads
            .iter()
            .position(|squad| squad.side == Side::Blue && squad.members.len() > 2)
            .expect("a blue squad to split");
        let half = squads[warriors].members.split_off(3);
        let mut split = squads[warriors].clone();
        split.id = SquadId(99);
        split.members = half;
        squads.push(split);
        let cards = friendly_cards(&squads, &fight.fighters, Side::Blue, None);
        let titles: Vec<&str> = cards.iter().map(|card| card.title.as_str()).collect();
        assert_eq!(titles, ["Shields 1", "Warriors", "Archers", "Shields 2"]);
    }

    #[test]
    fn nerve_reads_safe_close_routed_and_wiped_out() {
        let mut fight = fight("company-practice");
        let blue: Vec<SquadId> = fight
            .squads()
            .iter()
            .filter(|squad| squad.side == Side::Blue)
            .map(|squad| squad.id)
            .collect();
        assert_eq!(blue.len(), 3);
        let members = |fight: &Fight, id: SquadId| {
            fight
                .squads()
                .iter()
                .find(|squad| squad.id == id)
                .expect("squad")
                .members
                .clone()
        };
        // Shields: nerve nearly gone, nobody routed yet.
        for member in members(&fight, blue[0]) {
            let fighter = fight
                .fighters
                .iter_mut()
                .find(|f| f.id == member)
                .expect("fighter");
            fighter.nerve = fighter.stats.nerve * 0.1;
        }
        // Warriors: every standing member routed.
        for member in members(&fight, blue[1]) {
            let fighter = fight
                .fighters
                .iter_mut()
                .find(|f| f.id == member)
                .expect("fighter");
            fighter.routed = true;
            fighter.nerve = 0.0;
        }
        // Archers: wiped out, and selected besides.
        for member in members(&fight, blue[2]) {
            let fighter = fight
                .fighters
                .iter_mut()
                .find(|f| f.id == member)
                .expect("fighter");
            fighter.stance = Stance::Down;
            fighter.health = 0.0;
        }
        let cards = cards_of(&fight, Some(blue[2]));
        assert_eq!(cards[0].state, NerveState::CloseToRouted);
        assert!(cards[0].nerve_line().starts_with("Close to routed"));
        assert_eq!(cards[1].state, NerveState::Routed);
        assert!(cards[1].nerve_line().starts_with("Routed"));
        assert_eq!(cards[2].state, NerveState::WipedOut);
        assert!(!cards[2].selectable(), "a wiped-out squad was selectable");
        assert!(!cards[2].selected, "a wiped-out squad kept the highlight");
        assert_eq!(cards[2].health, 0.0);
    }

    #[test]
    fn one_routed_member_is_close_to_routed_not_routed() {
        let mut fight = fight("company-practice");
        let first_blue = fight
            .squads()
            .iter()
            .find(|squad| squad.side == Side::Blue)
            .expect("blue squad")
            .members[0];
        let fighter = fight
            .fighters
            .iter_mut()
            .find(|f| f.id == first_blue)
            .expect("fighter");
        fighter.routed = true;
        fighter.nerve = 0.0;
        let cards = cards_of(&fight, None);
        assert_eq!(cards[0].state, NerveState::CloseToRouted);
        assert_eq!(cards[0].routed, 1);
    }

    #[test]
    fn the_selected_card_is_the_one_highlighted() {
        let fight = fight("company-practice");
        let cards = cards_of(&fight, None);
        let chosen = cards[1].id;
        let cards = cards_of(&fight, Some(chosen));
        let highlighted: Vec<SquadId> = cards
            .iter()
            .filter(|card| card.selected)
            .map(|card| card.id)
            .collect();
        assert_eq!(highlighted, [chosen]);
    }

    #[test]
    fn the_top_button_starts_resumes_and_pauses_with_no_headline() {
        // Just the button at the top: no PAUSED headline in the
        // card strip (Mitchell, 2026-12-31).
        let waiting = battle_banner(true, false, 0, false).expect("waiting banner");
        assert_eq!(waiting.button.0, "\u{25b6} Start battle (P)");
        assert_eq!(waiting.button.1, BannerPress::Start);
        assert!(waiting.paused);

        let paused = battle_banner(false, true, 600, false).expect("paused banner");
        assert_eq!(paused.button.0, "\u{25b6} Resume (P)");
        assert_eq!(paused.button.1, BannerPress::TogglePause);

        let running = battle_banner(false, false, 600, false).expect("running banner");
        assert_eq!(running.button.0, "Pause (P)");
        assert!(!running.paused);

        assert_eq!(
            battle_banner(false, true, 600, true),
            None,
            "banner over the outcome"
        );
    }
}
