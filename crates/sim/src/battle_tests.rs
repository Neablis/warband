use super::stats::binomial_tail;
use super::*;

fn fought(seed: u64, winner: Option<Side>, left: f32, steps: u32) -> Fought {
    Fought {
        seed,
        winner,
        draw: winner.is_none().then_some(Draw::NoBlows),
        steps,
        fighters: Vec::new(),
        groups: Vec::new(),
        winner_left: winner.map(|_| left),
        lead_changes: 0,
        decided: None,
    }
}

#[test]
fn a_check_not_made_is_named_with_why() {
    let unjudged = Unjudged {
        check: Check::Colour,
        why: Why::Fewer(30),
        like: None,
    };
    let name = |place: FighterId| format!("fighter {}", place.0);
    assert_eq!(
        unjudged.said(name),
        "one colour winning more: needs 30 fights"
    );
    let one_class = Unjudged {
        like: Some(FighterId(3)),
        ..unjudged
    };
    assert_eq!(
        one_class.said(name),
        "one colour winning more among those like fighter 3: needs 30 fights"
    );
}

#[test]
fn the_fights_to_play_are_the_closest_shortest_longest_and_upset() {
    let (blue, red) = (Some(Side::Blue), Some(Side::Red));
    let fights = [
        fought(1, blue, 0.5, 300),
        fought(2, blue, 0.1, 200),
        fought(3, red, 0.2, 400),
        fought(4, red, 0.6, 500),
        fought(5, None, 0.0, 900),
        fought(6, blue, 0.9, 100),
        fought(7, blue, 0.1, 100),
    ];
    let picks = Picks::of(&fights);
    let seed = |pick: Option<Pick>| pick.map(|p| p.seed);
    assert_eq!(seed(picks.closest), Some(2), "closest");
    assert_eq!(seed(picks.shortest), Some(6), "shortest");
    assert_eq!(seed(picks.longest), Some(5), "longest");
    assert_eq!(seed(picks.upset), Some(4), "upset");
    // Of equals, the first.
    let twice: Vec<Fought> = [(8, blue), (9, red), (10, red), (11, blue), (12, blue)]
        .map(|(seed, winner)| fought(seed, winner, 0.3, 400))
        .into();
    let equal = Picks::of(&twice);
    assert_eq!(seed(equal.longest), Some(8), "longest of equals");
    assert_eq!(seed(equal.upset), Some(9), "upset of equals in size");
    // Either colour can be the underdog.
    let picks = Picks::of(&[fights[0].clone(), fights[2].clone(), fights[3].clone()]);
    assert_eq!(seed(picks.upset), Some(1), "Blue as underdog");
    // Level sides have no underdog.
    assert_eq!(Picks::of(&fights[1..3]).upset, None, "upset of equals");
}

#[test]
fn the_binomial_tail_is_the_textbooks() {
    assert!((binomial_tail(0, 10, 0.5) - 1.0).abs() < 1e-12);
    assert!((binomial_tail(8, 10, 0.5) - 56.0 / 1024.0).abs() < 1e-12);
    // Past where the first term by itself is too small to hold.
    assert!((binomial_tail(1000, 2000, 0.5) - 0.508_92).abs() < 1e-4);
}
