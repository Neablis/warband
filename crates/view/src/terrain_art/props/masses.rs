//! The grown and built masses (autotiling): forests, a house, a stone hall,
//! each painted from its neighbour mask so joined tiles form one
//! wood or one building instead of a grid of stamps. Painted by
//! `terrain_art`'s canvas and palette.
//!
//! A forest is two pictures, because troops walk through it. The
//! prop is the wood's floor — trunks, roots, ferns, dappled shade
//! — and draws under every fighter. The canopy is its own picture
//! drawn over the fighters and faded where they stand (see
//! `canopy_alpha`), so a squad in the trees is under the leaves
//! and still readable, instead of walking on top of a green slab.
//!
//! A house is painted in whole-building coordinates: every tile
//! of a joined building samples its slice of one big house — one
//! roof with one ridge, one door, windows spaced across the whole
//! facade — so a 3x3 block reads as a hall, not nine cottages
//! sharing a roof.

mod forest;
mod house;
mod stone_hall;

pub use forest::canopy_alpha;
pub(crate) use forest::{ancient_canopy, ancient_tree, canopy, seal_edges, tree};
pub use house::building_variants;
pub(crate) use house::house;
pub(crate) use stone_hall::stone_hall;
