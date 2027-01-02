//! Every combat rule, with no engine (ADR-002).

// Grandfathered whole: ai splits in the AI milestone, where its seams are redrawn.
#[allow(clippy::too_many_lines)]
pub mod ai;
pub mod alarm;
// Grandfathered until a milestone touches it; flight/landing split is that work.
#[allow(clippy::too_many_lines)]
pub mod arrows;
pub mod attributes;
pub mod battle;
pub mod battlefield;
pub mod bodies;
pub(crate) mod breath;
pub mod casualties;
pub mod chain;
pub mod combat;
pub mod command;
pub mod commander;
pub mod company;
pub mod dice;
pub mod driver;
pub mod execution;
pub mod fight;
pub mod fighter;
pub mod fun;
pub mod leveling;
pub mod library;
pub mod line;
mod maths;
pub mod old_lineups;
pub mod pathing;
pub mod policy;
pub mod power;
pub mod scenario;
pub mod scenario_file;
pub mod skills;
pub mod soldier;
// Grandfathered until touched; examine splits when it next changes.
#[allow(clippy::too_many_lines)]
pub mod stats;
pub mod terrain;
pub mod titles;
pub mod trace;
pub mod troops;
pub mod tuning;
pub mod world;
