//! The bottom strip: one card per friendly squad. The start /
//! resume / pause button lives at the top of the screen instead
//! (Mitchell, 2026-12-31): in the strip it sat behind the cards
//! and blocked planning, and its PAUSED headline said nothing the
//! button did not. A card is the
//! squad at a glance (Mitchell, 2026-12-31): its name, what is in it, a
//! health bar, its morale as one coloured square at the top
//! right (green good, yellow shaky, red broken; Mitchell,
//! 2026-12-31), and the order it follows in one short phrase.
//! No percentages, no compliance, no morale word on the card.
//! Clicking a card selects that squad, through the session's
//! selection request (the panels hold no command UI to mutate).
//! A wiped-out squad stays on show, greyed, and cannot be selected.

use std::cmp::Reverse;

use bevy_egui::egui;
use sim::company::{CompanySnapshot, Formation, Squad, SquadId, SquadOrder};
use sim::fighter::{Fighter, Side};
use sim::troops::TroopKind;
use view::overlay::{squad_summary, weapons_standing};

use super::PanelView;
use super::layout::panel_layout;
use crate::stage::Action;

/// How close a squad is to breaking: the morale square's colour.
/// The word lives in the hover text, not on the card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MoraleState {
    Good,
    Shaky,
    Broken,
    WipedOut,
}

impl MoraleState {
    fn word(self) -> &'static str {
        match self {
            MoraleState::Good => "good",
            MoraleState::Shaky => "shaky",
            MoraleState::Broken => "broken",
            MoraleState::WipedOut => "wiped out",
        }
    }

    fn colour(self) -> egui::Color32 {
        match self {
            MoraleState::Good => egui::Color32::from_rgb(0x5c, 0xc8, 0x5c),
            MoraleState::Shaky => egui::Color32::from_rgb(0xff, 0xd2, 0x3c),
            MoraleState::Broken => egui::Color32::from_rgb(0xff, 0x50, 0x40),
            MoraleState::WipedOut => egui::Color32::from_rgb(0x8a, 0x8a, 0x8a),
        }
    }
}

/// Morale under this share reads as shaky: the same line the
/// ground warning uses (`squad_warning` in the view), so the
/// card and the fight never disagree about a squad.
const MORALE_SHAKY: f32 = 0.3;

/// One friendly squad as its card reads it. Pure data, built from
/// the snapshot, so the words and states are testable with no egui.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Card {
    pub(crate) id: SquadId,
    /// The squad's name, numbered only when two friendly squads share it,
    /// as the halves of a split do.
    pub(crate) title: String,
    /// "3 swords, 1 shield": who is still standing, most first.
    pub(crate) contents: String,
    pub(crate) standing: usize,
    pub(crate) total: usize,
    /// Health pool left, 0..1, fallen members' share gone.
    pub(crate) health: f32,
    /// Mean morale of those standing, 0..1.
    pub(crate) morale: f32,
    pub(crate) routed: usize,
    pub(crate) state: MoraleState,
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
}

/// What is in a squad now, the weapon most hold first.
fn contents(fighters: &[Fighter], squad: &Squad) -> String {
    let mut held = weapons_standing(fighters, squad);
    // Stable, so equals stay in the order of the keys.
    held.sort_by_key(|(_, holding)| Reverse(*holding));
    let words: Vec<String> = held
        .into_iter()
        .filter(|(_, holding)| *holding > 0)
        .map(|(kind, holding)| {
            let word = match kind {
                TroopKind::Shield => "shield",
                TroopKind::Warrior => "sword",
                TroopKind::Archer => "bow",
            };
            let many = if holding == 1 { "" } else { "s" };
            format!("{holding} {word}{many}")
        })
        .collect();
    if words.is_empty() {
        "nobody standing".to_owned()
    } else {
        words.join(", ")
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
    let mut seen: Vec<&str> = Vec::new();
    friendly
        .iter()
        .filter_map(|squad| {
            let summary = squad_summary(&snapshot, fighters, squad.id)?;
            let name = squad.name.as_str();
            seen.push(name);
            let shared = friendly.iter().filter(|other| other.name == name).count() > 1;
            let title = if shared {
                let number = seen.iter().filter(|other| **other == name).count();
                format!("{name} {number}")
            } else {
                name.to_owned()
            };
            let state = if summary.standing == 0 {
                MoraleState::WipedOut
            } else if summary.routed >= summary.standing {
                MoraleState::Broken
            } else if summary.routed > 0 || summary.nerve < MORALE_SHAKY {
                MoraleState::Shaky
            } else {
                MoraleState::Good
            };
            Some(Card {
                id: squad.id,
                title,
                contents: contents(fighters, squad),
                standing: summary.standing,
                total: summary.total,
                health: summary.health,
                morale: summary.nerve,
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

/// Room left of a card's words, and right of them: the title's also holds the
/// morale square.
const CARD_LEFT: f32 = 9.0;
const TITLE_RIGHT: f32 = 24.0;
const LINE_RIGHT: f32 = 8.0;

/// A card's width: the layout's, or wider where a long name or a mixed squad's
/// contents would run under the morale square or out of the card.
fn widened(base: f32, title: f32, contents: f32) -> f32 {
    base.max(CARD_LEFT + title + TITLE_RIGHT)
        .max(CARD_LEFT + contents + LINE_RIGHT)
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
    let title = format!("{} {}/{}", card.title, card.standing, card.total);
    let wide = |text: &str, size: f32| {
        let font = egui::FontId::proportional(size);
        let colour = egui::Color32::WHITE;
        ui.painter()
            .layout_no_wrap(text.to_owned(), font, colour)
            .size()
            .x
    };
    let width = widened(width, wide(&title, 14.0), wide(&card.contents, 11.0));
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), sense);
    let response = if card.selectable() {
        response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(format!(
                "Select {} (E cycles squads) · morale {}",
                card.title,
                card.state.word()
            ))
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
    let left = rect.left() + CARD_LEFT;
    let right = rect.right() - 8.0;
    painter.text(
        egui::pos2(left, rect.top() + 7.0),
        egui::Align2::LEFT_TOP,
        title,
        egui::FontId::proportional(14.0),
        title_colour,
    );
    painter.text(
        egui::pos2(left, rect.top() + 24.0),
        egui::Align2::LEFT_TOP,
        &card.contents,
        egui::FontId::proportional(11.0),
        title_colour,
    );
    painter.text(
        egui::pos2(left, rect.top() + 38.0),
        egui::Align2::LEFT_TOP,
        &card.order,
        egui::FontId::proportional(11.0),
        egui::Color32::from_rgb(255, 224, 150),
    );
    // The health bar: a dark track, the pool left filled over it.
    let bar = egui::Rect::from_min_max(
        egui::pos2(left, rect.bottom() - 19.0),
        egui::pos2(right, rect.bottom() - 11.0),
    );
    painter.rect_filled(bar, 2.0, egui::Color32::from_rgb(0x10, 0x12, 0x16));
    if card.health > 0.0 {
        let filled = egui::Rect::from_min_size(
            bar.min,
            egui::vec2(bar.width() * card.health.clamp(0.0, 1.0), bar.height()),
        );
        painter.rect_filled(filled, 2.0, health_colour(card));
    }
    // Morale: one coloured square at the top right, no word on
    // the card (the hover text names it).
    let square = egui::Rect::from_min_size(
        egui::pos2(rect.right() - 18.0, rect.top() + 9.0),
        egui::vec2(10.0, 10.0),
    );
    painter.rect_filled(square, 1.0, card.state.colour());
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
    fn cards_name_each_friendly_squad_and_say_what_is_in_it() {
        let fight = fight("company-mixed");
        let cards = cards_of(&fight, None);
        // Blue only, no red card. No group is named, so there is a
        // squad for each weapon.
        let titles: Vec<&str> = cards.iter().map(|card| card.title.as_str()).collect();
        assert_eq!(titles, ["Oak Company", "Grey Wolves", "River Guard"]);
        let contents: Vec<&str> = cards.iter().map(|card| card.contents.as_str()).collect();
        assert_eq!(contents, ["4 shields", "4 swords", "6 bows"]);
        assert!(cards.iter().all(|card| card.selectable()));
        assert!(cards.iter().all(|card| card.state == MoraleState::Good));
        assert!(cards.iter().all(|card| card.health > 0.99));
    }

    #[test]
    fn a_mixed_squads_card_counts_who_is_still_standing_most_first() {
        let file = sim::scenario_file::ScenarioFile::from_ron(
            r#"(version: 1, groups: [
                (id: "s", side: Blue, count: 2, class: Shield, at: (-5.0, 0.0), squad: Some("Ash Company")),
                (id: "w", side: Blue, count: 3, class: Warrior, at: (-5.0, 4.0), squad: Some("Ash Company")),
                (id: "r", side: Red, count: 1, at: (5.0, 0.0)),
            ])"#,
        )
        .expect("loads");
        let mut fight = Fight::new(&file.expand(1), Tuning::default(), 1);
        let cards = cards_of(&fight, None);
        assert_eq!(cards[0].title, "Ash Company");
        assert_eq!(cards[0].contents, "3 swords, 2 shields");
        fight.fighters[0].stance = Stance::Down;
        assert_eq!(cards_of(&fight, None)[0].contents, "3 swords, 1 shield");
        for fighter in &mut fight.fighters {
            fighter.stance = Stance::Down;
        }
        assert_eq!(cards_of(&fight, None)[0].contents, "nobody standing");
    }

    #[test]
    fn a_card_never_prints_a_weapon_as_the_squads_name() {
        let weapons = ["shield", "warrior", "sword", "archer", "bow"];
        for name in [
            "company-mixed",
            "company-practice",
            "mixed-40",
            "mixed-army",
        ] {
            let fight = fight(name);
            for side in [Side::Blue, Side::Red] {
                for card in friendly_cards(fight.squads(), &fight.fighters, side, None) {
                    let title = card.title.to_lowercase();
                    let weapon = title
                        .split_whitespace()
                        .find(|word| weapons.contains(&word.trim_end_matches('s')));
                    assert_eq!(weapon, None, "{name}: {}", card.title);
                }
            }
        }
    }

    #[test]
    fn squads_that_share_a_name_are_numbered() {
        // A split leaves both halves the name; the cards are numbered so
        // each click target has its own.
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
        assert_eq!(
            titles,
            [
                "Oak Company 1",
                "Grey Wolves",
                "River Guard",
                "Oak Company 2"
            ]
        );
    }

    #[test]
    fn morale_reads_good_shaky_broken_and_wiped_out() {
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
        // Shields: morale nearly gone, nobody routed yet.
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
        assert_eq!(cards[0].state, MoraleState::Shaky);
        assert_eq!(cards[0].state.word(), "shaky");
        assert_eq!(cards[1].state, MoraleState::Broken);
        assert_eq!(cards[1].state.word(), "broken");
        assert_eq!(cards[2].state, MoraleState::WipedOut);
        assert!(!cards[2].selectable(), "a wiped-out squad was selectable");
        assert!(!cards[2].selected, "a wiped-out squad kept the highlight");
        assert_eq!(cards[2].health, 0.0);
        assert_eq!(cards[2].state.word(), "wiped out");
        assert_eq!(
            cards[2].state.colour(),
            egui::Color32::from_rgb(0x8a, 0x8a, 0x8a),
            "a wiped-out squad's morale square is grey"
        );
    }

    #[test]
    fn one_routed_member_is_shaky_not_broken() {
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
        assert_eq!(cards[0].state, MoraleState::Shaky);
        assert_eq!(cards[0].routed, 1);
    }

    #[test]
    fn a_card_widens_for_words_that_would_not_fit_it() {
        assert_eq!(widened(136.0, 80.0, 100.0), 136.0);
        // The title keeps clear of the morale square, at the top right.
        assert_eq!(widened(136.0, 130.0, 100.0), 163.0);
        assert_eq!(widened(136.0, 80.0, 140.0), 157.0);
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
