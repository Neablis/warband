//! What ground there is, as the sounds need to know it: what a battlefield is
//! best called, and how much of each kind is around the listener.

use std::collections::HashMap;

use bevy::prelude::*;
use sim::terrain::{Terrain, TerrainKind};

use crate::audio::Ears;

/// What makes a battlefield worth naming for, and the share of it that is enough.
/// A little water makes a river; a forest takes more trees.
const NAMES: [(&str, &[TerrainKind], f32); 13] = [
    (
        "cavern",
        &[TerrainKind::CavernFloor, TerrainKind::CavernWall],
        0.10,
    ),
    ("town", &[TerrainKind::Town, TerrainKind::Building], 0.10),
    ("mountain", &[TerrainKind::Rock], 0.08),
    ("river", &[TerrainKind::Deep, TerrainKind::Shallow], 0.04),
    (
        "walls",
        &[TerrainKind::LowWall, TerrainKind::HighWall],
        0.01,
    ),
    (
        "forest",
        &[TerrainKind::Forest, TerrainKind::AncientForest],
        0.18,
    ),
    // Locale places (terrain locales): a beach, a snow pass, a
    // marsh, a volcanic field, ruins, an elf wood, a dwarf city
    // and its demon-volcanic kin are worth naming for the music.
    ("beach", &[TerrainKind::Sand], 0.12),
    ("snowfield", &[TerrainKind::Snow], 0.15),
    ("marsh", &[TerrainKind::Marsh], 0.12),
    ("volcanic", &[TerrainKind::Lava], 0.06),
    ("ruins", &[TerrainKind::Ruin], 0.06),
    ("ancient-forest", &[TerrainKind::AncientForest], 0.12),
    ("dwarf-city", &[TerrainKind::StoneHall], 0.06),
];

/// The names of a battlefield, most telling first, for `music.ron` to give music
/// to. Every one ends with `grassland`, for a field that is nothing else. A fight
/// on no ground at all has none.
pub fn places(terrain: Option<&Terrain>) -> Vec<String> {
    let Some(terrain) = terrain else {
        return Vec::new();
    };
    let tiles = terrain.tiles();
    let mut found: Vec<(f32, &str)> = NAMES
        .iter()
        .filter_map(|(name, kinds, enough)| {
            let count = tiles.iter().filter(|t| kinds.contains(t)).count();
            let telling = count as f32 / tiles.len().max(1) as f32 / enough;
            (telling >= 1.0).then_some((telling, *name))
        })
        .collect();
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    let named = found.into_iter().map(|(_, name)| name);
    named.chain(["grassland"]).map(str::to_owned).collect()
}

/// Places looked at each way from the listener.
const LOOKS: i8 = 10;

/// How much of what is in earshot is each kind of ground, as shares of 1. What is
/// near counts for more. A fixed number of places is looked at, so a big map costs
/// no more than a small one.
#[derive(Debug, Default)]
pub(crate) struct Around(HashMap<TerrainKind, f32>);

impl Around {
    pub(crate) fn of(terrain: Option<&Terrain>, ears: &Ears) -> Around {
        let Some(terrain) = terrain else {
            // A fight with no terrain is on open grass.
            return Around(HashMap::from([(TerrainKind::Grass, 1.0)]));
        };
        let apart = ears.reach / f32::from(LOOKS);
        let mut heard = HashMap::new();
        let mut whole = 0.0;
        for x in -LOOKS..=LOOKS {
            for y in -LOOKS..=LOOKS {
                let place = ears.at + Vec2::new(f32::from(x), f32::from(y)) * apart;
                // Past the edge of the map there is nothing to hear.
                let kind = terrain
                    .tile_at(place)
                    .and_then(|(x, y)| terrain.at_tile(x, y));
                if let Some(kind) = kind {
                    let weight = ears.hear(place);
                    *heard.entry(kind).or_insert(0.0) += weight;
                    whole += weight;
                }
            }
        }
        if whole > 0.0 {
            heard.values_mut().for_each(|share| *share /= whole);
        }
        Around(heard)
    }

    pub(crate) fn share(&self, kinds: &[TerrainKind]) -> f32 {
        kinds.iter().filter_map(|kind| self.0.get(kind)).sum()
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use sim::scenario_file::ScenarioFile;
    use sim::tuning::Tuning;
    use sim::world::World as Fight;

    use super::*;

    #[test]
    fn every_shipped_battlefield_is_called_what_it_is() -> Result<(), String> {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content/scenarios");
        let first = [
            ("terrain-cavern", "cavern"),
            ("terrain-forest", "forest"),
            ("terrain-mixed-500", "river"),
            ("terrain-mountain-pass", "mountain"),
            ("terrain-old-bridge-town", "river"),
            ("terrain-river-bridge", "river"),
            ("terrain-river-ford", "river"),
            ("terrain-town", "town"),
            ("terrain-walled-field", "walls"),
        ];
        let mut told = Vec::new();
        for (name, _) in first {
            let file = ScenarioFile::find(Path::new(folder), name)?;
            let fight = Fight::new(&file.expand(1), Tuning::default(), 1);
            assert!(fight.terrain.is_some(), "{name} has no ground");
            let names = places(fight.terrain.as_ref());
            told.push((name, names.first().cloned().unwrap_or_default()));
        }
        assert_eq!(told, first.map(|(name, place)| (name, place.to_owned())));
        assert!(places(None).is_empty(), "flat ground was called something");
        Ok(())
    }

    #[test]
    fn a_river_is_heard_more_the_nearer_it_is() {
        // 80 m of grass with a river two tiles wide down the middle.
        let mut terrain = Terrain::new(2.0, 40, 40, TerrainKind::Grass);
        for y in 0..40 {
            terrain.set_tile(20, y, TerrainKind::Deep);
            terrain.set_tile(21, y, TerrainKind::Deep);
        }
        let heard = |x: f32| {
            let ears = Ears {
                at: Vec2::new(x, 0.0),
                reach: 17.0,
            };
            Around::of(Some(&terrain), &ears).share(&[TerrainKind::Deep])
        };
        let (over, near, far) = (heard(2.0), heard(12.0), heard(30.0));
        assert!(over > near && near > 0.0, "{over} over it, {near} near it");
        assert_eq!(far, 0.0, "heard from out of earshot");
    }
}
