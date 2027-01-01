//! Who a figure is, as paint: ancestry, side, troop, the palette
//! they pick, the bright team colour, and the ground mark under
//! their feet. Races (M9) add an `Ancestry` variant and a palette
//! row here; the body painting in `figure` does not change shape.

use sim::fighter::Side;
use sim::troops::TroopKind;

use super::{Rgb, SHADOW_HEIGHT, SHADOW_WIDTH};

/// Whose body a figure is painted with. One ancestry today; races
/// (M9) add variants here and rows in `palette`, and nothing else in
/// the drawing changes shape — the sim carries no ancestry yet, so
/// every fighter is painted `Human` and side still tells the teams
/// apart, as it always has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Ancestry {
    #[default]
    Human,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Look {
    pub side: Side,
    pub champion: bool,
    pub troop: TroopKind,
    pub ancestry: Ancestry,
}

impl Look {
    pub fn new(side: Side, champion: bool, troop: TroopKind) -> Look {
        Look {
            side,
            champion,
            troop,
            ancestry: Ancestry::default(),
        }
    }
}

/// The bright team colour: trim, crest and the ground mark under a
/// fighter's feet. Brighter than the cloth, because it has to read
/// against every ground M8 paints — deep water, forest floor,
/// cavern stone — at battle zoom.
pub fn team_colour(side: Side) -> Rgb {
    match side {
        Side::Blue => [72, 148, 255],
        Side::Red => [255, 88, 64],
    }
}

/// The colours one figure is painted from. Ancestry and side pick
/// the row; troop and pose never do, so a new race is a row here
/// plus whatever silhouette its body needs.
pub(super) struct Palette {
    pub(super) skin: Rgb,
    pub(super) cloth: Rgb,
    pub(super) hair: Rgb,
    pub(super) trim: Rgb,
    pub(super) hood: Rgb,
}

pub(super) fn palette(look: Look) -> Palette {
    match look.ancestry {
        Ancestry::Human => match look.side {
            Side::Blue => Palette {
                skin: [232, 176, 136],
                cloth: [56, 104, 192],
                hair: [176, 72, 32],
                trim: team_colour(Side::Blue),
                hood: [40, 66, 116],
            },
            Side::Red => Palette {
                skin: [96, 152, 64],
                cloth: [168, 48, 40],
                hair: [88, 80, 72],
                trim: team_colour(Side::Red),
                hood: [104, 38, 34],
            },
        },
    }
}

/// The shadow under a fighter, rimmed in the team colour. The dark
/// middle grounds the figure on bright ground (road, town, shallow
/// water); the bright rim names the side on dark or green ground
/// (forest, cavern, deep water), where cloth alone sank.
pub fn shadow(side: Side) -> Vec<u8> {
    let (w, h) = (SHADOW_WIDTH as f32, SHADOW_HEIGHT as f32);
    let trim = team_colour(side);
    let mut bytes = Vec::with_capacity((SHADOW_WIDTH * SHADOW_HEIGHT * 4) as usize);
    for y in 0..SHADOW_HEIGHT {
        for x in 0..SHADOW_WIDTH {
            let dx = (x as f32 + 0.5 - w / 2.0) / (w / 2.0);
            let dy = (y as f32 + 0.5 - h / 2.0) / (h / 2.0);
            let r = dx * dx + dy * dy;
            let pixel = if r > 1.0 {
                [0, 0, 0, 0]
            } else if r > 0.62 {
                [trim[0], trim[1], trim[2], 215]
            } else if r > 0.3 {
                [16, 14, 24, 150]
            } else {
                [10, 8, 18, 185]
            };
            bytes.extend(pixel);
        }
    }
    bytes
}
