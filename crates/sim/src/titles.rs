//! What a soldier has become, in words (ADR-005). Read, never chosen or
//! stored, and no fight rule reads it.

use crate::leveling::{Attribute, grown};
use crate::library::Library;
use crate::skills;
use crate::soldier::Soldier;
use crate::troops::TroopKind;

/// One word for the attribute that grew most, if it grew enough and is alone in
/// front, and one for the tree with most skills that work now.
pub fn title(soldier: &Soldier, library: &Library) -> String {
    let words = &library.growth.titles;
    let most = Attribute::ALL.map(|a| grown(soldier, a));
    let top = most.into_iter().max().unwrap_or(0);
    let mut in_front = Attribute::ALL
        .into_iter()
        .zip(most)
        .filter(|&(_, n)| n == top);
    let attribute = match (in_front.next(), in_front.next()) {
        (Some((a, _)), None) if top >= i32::from(words.grown) => Some(match a {
            Attribute::Str => &words.str_,
            Attribute::Dex => &words.dex,
            Attribute::Con => &words.con,
            Attribute::Int => &words.int,
            Attribute::Wis => &words.wis,
            Attribute::Cha => &words.cha,
        }),
        _ => None,
    };

    let book = &library.skills;
    let working: Vec<&str> = soldier
        .skills
        .iter()
        .filter_map(|key| book.id(key))
        .filter(|&id| skills::usable(book, id, soldier.kit))
        .filter_map(|id| book.get(id))
        .map(|skill| skill.tree.as_str())
        .collect();
    // The first in the file of those with most.
    let tree = book
        .trees()
        .iter()
        .map(|t| (t, working.iter().filter(|&&key| key == t.key).count()))
        .filter(|&(_, n)| n > 0)
        .min_by_key(|&(_, n)| std::cmp::Reverse(n))
        .map(|(t, _)| &t.name);

    let bare = match soldier.kit {
        TroopKind::Shield => &words.shield,
        TroopKind::Warrior => &words.warrior,
        TroopKind::Archer => &words.archer,
    };
    match (attribute, tree) {
        (Some(attribute), Some(tree)) => format!("{attribute} {tree}"),
        (Some(attribute), None) => format!("{attribute} {bare}"),
        (None, Some(tree)) => tree.clone(),
        (None, None) => words.recruit.clone(),
    }
}
