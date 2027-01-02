//! Scoring ground for a piece: integral images of the kinds a
//! fit zone cares about, the road route's distance, and the
//! candidate score — fit first, then biome, combo adjacency and
//! the ground a template cannot stand on.

use super::super::super::FitZone;
use super::super::super::blocks::LandscapeBlock;
use super::super::{Anchors, Ask, Canvas, Path};
use super::Standing;
use crate::terrain::TerrainKind;

/// Ground categories scored by integral image, so a candidate's
/// footprint and ring shares are a few lookups.
#[derive(Clone, Copy)]
pub(super) enum Category {
    Forest,
    Deep,
    Townish,
    Rockish,
    Wet,
    Open,
}

pub(super) const CATEGORIES: [Category; 6] = [
    Category::Forest,
    Category::Deep,
    Category::Townish,
    Category::Rockish,
    Category::Wet,
    Category::Open,
];

pub(super) struct Ground {
    width: usize,
    height: usize,
    /// One integral image per category, (width+1) by (height+1).
    sums: Vec<Vec<i32>>,
    /// Distance to the road's route: deployment, objective,
    /// deployment, whether or not a road is asked for.
    route: Vec<f32>,
}

impl Ground {
    pub(super) fn read(canvas: &Canvas, anchors: &Anchors) -> Ground {
        let (width, height) = (canvas.width, canvas.height);
        let sums = CATEGORIES
            .iter()
            .map(|category| {
                let mut sum = vec![0i32; (width + 1) * (height + 1)];
                for y in 0..height {
                    let mut row = 0;
                    for x in 0..width {
                        let kind = canvas.tiles[y * width + x];
                        let hit = match category {
                            Category::Forest => {
                                matches!(kind, TerrainKind::Forest | TerrainKind::AncientForest)
                            }
                            Category::Deep => kind == TerrainKind::Deep,
                            Category::Townish => matches!(
                                kind,
                                TerrainKind::Town | TerrainKind::Building | TerrainKind::StoneHall
                            ),
                            Category::Rockish => {
                                kind == TerrainKind::Rock || canvas.heights[y * width + x] >= 1
                            }
                            Category::Wet => {
                                matches!(kind, TerrainKind::Marsh | TerrainKind::Shallow)
                            }
                            Category::Open => super::super::open_ground(kind),
                        };
                        row += i32::from(hit);
                        sum[(y + 1) * (width + 1) + x + 1] = sum[y * (width + 1) + x + 1] + row;
                    }
                }
                sum
            })
            .collect();
        let route = Path::new(vec![
            (
                anchors.deploy_a.0 as f32 + 0.5,
                anchors.deploy_a.1 as f32 + 0.5,
            ),
            (
                anchors.objective.0 as f32 + 0.5,
                anchors.objective.1 as f32 + 0.5,
            ),
            (
                anchors.deploy_b.0 as f32 + 0.5,
                anchors.deploy_b.1 as f32 + 0.5,
            ),
        ])
        .distance_grid(width, height, 16.0);
        Ground {
            width,
            height,
            sums,
            route,
        }
    }

    /// Share of a rectangle holding one category.
    pub(super) fn share(&self, category: Category, x0: i32, y0: i32, x1: i32, y1: i32) -> f32 {
        let (x0, y0) = (
            x0.clamp(0, self.width as i32),
            y0.clamp(0, self.height as i32),
        );
        let (x1, y1) = (
            x1.clamp(0, self.width as i32),
            y1.clamp(0, self.height as i32),
        );
        if x1 <= x0 || y1 <= y0 {
            return 0.0;
        }
        let sum = &self.sums[category as usize];
        let at = |x: i32, y: i32| sum[y as usize * (self.width + 1) + x as usize];
        let count = at(x1, y1) - at(x0, y1) - at(x1, y0) + at(x0, y0);
        count as f32 / ((x1 - x0) * (y1 - y0)) as f32
    }

    pub(super) fn route_at(&self, x: i32, y: i32) -> f32 {
        if x < 0 || y < 0 || x as usize >= self.width || y as usize >= self.height {
            16.0
        } else {
            self.route[y as usize * self.width + x as usize]
        }
    }
}

pub(super) fn clear_of_anchors(anchors: &Anchors, center: (i32, i32), half: f32) -> bool {
    let apart = |at: (i32, i32)| {
        let (dx, dy) = (center.0 - at.0, center.1 - at.1);
        ((dx * dx + dy * dy) as f32).sqrt()
    };
    apart(anchors.deploy_a) >= half + 7.0
        && apart(anchors.deploy_b) >= half + 7.0
        && apart(anchors.objective) >= half + 4.0
}

pub(super) fn clear_of_standing(
    entry: &LandscapeBlock,
    standing: &[Standing],
    center: (i32, i32),
    half: f32,
) -> bool {
    standing.iter().all(|other| {
        let (dx, dy) = (
            center.0 as f32 - other.center.0,
            center.1 as f32 - other.center.1,
        );
        let apart = (dx * dx + dy * dy).sqrt();
        apart >= half + other.half + entry.spacing.min(other.entry.spacing)
    })
}

pub(super) fn jitter(phase: u32, cx: i32, cy: i32, rotation: u8, mirror: bool) -> f32 {
    let mut hash = phase
        ^ (cx as u32).wrapping_mul(0x9E37_79B9)
        ^ (cy as u32).wrapping_mul(0x85EB_CA6B)
        ^ u32::from(rotation).wrapping_mul(0xC2B2_AE35)
        ^ u32::from(mirror).wrapping_mul(0x27D4_EB2F);
    hash ^= hash >> 13;
    hash = hash.wrapping_mul(0x5BD1_E995);
    hash ^= hash >> 15;
    (hash % 100) as f32 / 100.0 * 1.2
}

/// How well the ground at a footprint suits the piece: the best
/// of its fit zones, biome affinity, and combo adjacency.
pub(super) fn score(
    entry: &LandscapeBlock,
    ask: &Ask,
    ground: &Ground,
    origin: (i32, i32),
    size: (usize, usize),
    standing: &[Standing],
) -> f32 {
    let (x0, y0) = origin;
    let (x1, y1) = (x0 + size.0 as i32, y0 + size.1 as i32);
    let ring = 3;
    let share = |category: Category, pad: i32| {
        ground.share(category, x0 - pad, y0 - pad, x1 + pad, y1 + pad)
    };
    let center = ((x0 + x1) as f32 / 2.0, (y0 + y1) as f32 / 2.0);
    let half = size.0.max(size.1) as f32 / 2.0;
    let route = ground.route_at(center.0 as i32, center.1 as i32);
    let edge = center
        .0
        .min(center.1)
        .min(ground.width as f32 - center.0)
        .min(ground.height as f32 - center.1);
    let centre_apart = {
        let (dx, dy) = (
            center.0 - ground.width as f32 / 2.0,
            center.1 - ground.height as f32 / 2.0,
        );
        (dx * dx + dy * dy).sqrt()
    };
    // The first fit zone is the piece's home ground and carries
    // the score; the rest are where it can also stand.
    let fit_scores: Vec<f32> = entry
        .fit
        .iter()
        .map(|zone| match zone {
            FitZone::ForestEdge => {
                10.0 - 18.0 * (share(Category::Forest, ring) - 0.45).abs()
                    - share(Category::Forest, 0) * 4.0
            }
            FitZone::ForestClearing => {
                share(Category::Forest, ring) * 11.0 - share(Category::Forest, 0) * 6.0
            }
            FitZone::Roadside => 10.0 - 1.1 * (route - (half + 4.0)).abs(),
            FitZone::Riverbank => {
                let ring_deep = share(Category::Deep, ring);
                if ring_deep <= 0.0 {
                    -8.0
                } else {
                    6.0 + ring_deep * 10.0 - share(Category::Deep, 0) * 14.0
                }
            }
            FitZone::TownEdge => {
                10.0 - 16.0 * (share(Category::Townish, ring) - 0.30).abs()
                    - share(Category::Townish, 0) * 5.0
            }
            FitZone::MountainFoot => {
                10.0 - 16.0 * (share(Category::Rockish, ring) - 0.25).abs()
                    - share(Category::Rockish, 0) * 8.0
            }
            FitZone::FieldEdge => 10.0 - 1.2 * (edge - (half + 2.0)).abs(),
            FitZone::FieldCentre => 10.0 - centre_apart * 0.45,
            FitZone::Shore => {
                let wet = share(Category::Deep, ring) + share(Category::Wet, ring);
                10.0 - 16.0 * (wet - 0.35).abs() - share(Category::Deep, 0) * 6.0
            }
            FitZone::Marsh => 10.0 - 16.0 * (share(Category::Wet, ring) - 0.40).abs(),
            FitZone::OpenField => {
                share(Category::Open, 0) * 8.0 + share(Category::Open, ring) * 2.0
            }
        })
        .collect();
    let fit = fit_scores.first().copied().unwrap_or(0.0)
        + if fit_scores.len() > 1 {
            0.3 * fit_scores[1..].iter().sum::<f32>() / (fit_scores.len() - 1) as f32
        } else {
            0.0
        };
    let biome = if entry.biomes.is_empty() {
        0.0
    } else if entry.biomes.contains(&ask.biome) {
        3.0
    } else {
        -3.0
    };
    let combo = standing
        .iter()
        .filter(|other| {
            entry.combos.contains(&other.entry.name) || other.entry.combos.contains(&entry.name)
        })
        .map(|other| {
            let (dx, dy) = (center.0 - other.center.0, center.1 - other.center.1);
            let apart = (dx * dx + dy * dy).sqrt();
            let ideal = half + other.half + entry.spacing + 3.0;
            (6.0 - (apart - ideal).abs() * 0.5).max(0.0)
        })
        .fold(0.0, f32::max);
    // Ground the piece cannot stand on at all counts against a
    // candidate here, so the best-scoring ground is also ground
    // the template check will accept: buildings, rock and deep
    // water under the footprint, beyond the water and rock the
    // template itself paints.
    let template_share = |wanted: &[char]| {
        let (mut hits, mut total) = (0usize, 0usize);
        for row in entry.rows {
            for ch in row.chars() {
                total += 1;
                hits += usize::from(wanted.contains(&ch));
            }
        }
        hits as f32 / total.max(1) as f32
    };
    let penalty = share(Category::Townish, 0) * 6.0
        + (share(Category::Rockish, 0) - template_share(&['^'])).max(0.0) * 6.0
        + (share(Category::Deep, 0) - template_share(&['#', '~'])).max(0.0) * 12.0;
    fit + biome + combo - penalty
}
