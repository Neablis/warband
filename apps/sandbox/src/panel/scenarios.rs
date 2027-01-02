//! The scenario list as a player reads it, split from `panel.rs`
//! for the code-size cap. Presentation only: grouping, order and
//! labels; every scenario file stays where it is.

use sim::scenario_file::ScenarioFile;

/// The scenario list as a player reads it: grouped, practice and
/// command first and open, everything else collapsed. Presentation
/// only — every file stays on disk for tests and baselines; the
/// measure scenarios (company-naive-baseline,
/// company-commander-synergy, still-v-three,
/// recruit-in-forty, mixed-fire-anyway, the shield-role measures,
/// deadeye-v-skirmisher) are under Measures rather than mixed into
/// the play list, and near-duplicates (mixed-40/100/500, the duel
/// ladder) sit together instead of scattering the list.
pub(crate) const SCENARIO_GROUPS: [(&str, bool, &[&str]); 9] = [
    ("Practice", true, &["company-practice", "duel"]),
    (
        "Squads & command",
        true,
        &[
            "company-mixed",
            "company-shield-archer",
            "company-archers-hold",
            "company-guards-archers",
        ],
    ),
    (
        "Terrain",
        true,
        &[
            "terrain-river-bridge",
            "terrain-river-ford",
            "terrain-forest",
            "terrain-town",
            "terrain-mountain-pass",
            "terrain-cavern",
            "terrain-walled-field",
            "terrain-beach",
            "terrain-cliff-race",
            "terrain-dwarf-city",
            "terrain-elf-forest",
            "terrain-marsh-crossing",
            "terrain-snow-pass",
            "terrain-desert-ruins",
            "terrain-volcanic-field",
            "terrain-harbor-town",
            "terrain-canyon",
            "terrain-demon-volcanic",
            "terrain-old-bridge-town",
            "terrain-dwarf-gate",
            "terrain-elf-grove",
            "terrain-beach-landing",
            "terrain-demon-gate",
        ],
    ),
    (
        "The chain",
        false,
        &[
            "chain-1-hold-the-ring",
            "chain-2-guard-the-archers",
            "chain-3-the-army",
        ],
    ),
    (
        "Duels & small fights",
        false,
        &[
            "duel-veteran",
            "duel-master",
            "champions",
            "one-v-three",
            "champion-v-ten",
            "archer-mirror",
        ],
    ),
    (
        "Troop triangle",
        false,
        &[
            "warrior-v-shield",
            "shield-wall-pass",
            "shield-v-archer",
            "archer-v-warrior",
            "archers-v-charge",
            "shields-guard-archer",
        ],
    ),
    (
        "Line battles",
        false,
        &[
            "mixed-army",
            "mixed-40",
            "mixed-40-hold-ground",
            "mixed-100",
        ],
    ),
    (
        "Stress / perf",
        false,
        &[
            "crowd-500",
            "mixed-500",
            "terrain-mixed-500",
            "long-battle-500",
            "mixed-2000",
        ],
    ),
    (
        "Measures",
        false,
        &[
            "company-naive-baseline",
            "company-commander-synergy",
            "deadeye-v-skirmisher",
            "shields-flank-split",
            "shields-hold-ground",
            "recruit-in-forty",
            "still-v-three",
            "mixed-fire-anyway",
        ],
    ),
];

/// Offered scenarios in group order; anything unlisted (a saved
/// scenario of your own) goes in Yours, open, at the top.
pub(crate) fn grouped(offered: &[ScenarioFile]) -> Vec<(&'static str, Vec<&ScenarioFile>, bool)> {
    let mut out: Vec<(&'static str, Vec<&ScenarioFile>, bool)> = Vec::new();
    let yours: Vec<&ScenarioFile> = offered
        .iter()
        .filter(|f| {
            !SCENARIO_GROUPS
                .iter()
                .any(|(_, _, names)| names.contains(&f.name.as_str()))
        })
        .collect();
    if !yours.is_empty() {
        out.push(("Yours", yours, true));
    }
    for (group, open, names) in SCENARIO_GROUPS {
        let files: Vec<&ScenarioFile> = names
            .iter()
            .filter_map(|name| offered.iter().find(|f| f.name == *name))
            .collect();
        if !files.is_empty() {
            out.push((group, files, open));
        }
    }
    out
}

/// A scenario name as a person reads it.
pub(crate) fn scenario_label(name: &str) -> String {
    match name {
        "company-practice" => "Company practice — learn Q / E / orders".to_owned(),
        "company-mixed" => "Mixed company vs charge".to_owned(),
        "company-shield-archer" => "Shields + archers vs flank".to_owned(),
        "company-archers-hold" => "Archers hold: fire or hold fire".to_owned(),
        "company-guards-archers" => "Guards + archers vs the many".to_owned(),
        "company-naive-baseline" => "Naive baseline (gate measure)".to_owned(),
        "company-commander-synergy" => "Commander synergy (measure)".to_owned(),
        "chain-1-hold-the-ring" => "Chain 1 — hold the ring".to_owned(),
        "chain-2-guard-the-archers" => "Chain 2 — guard the archers".to_owned(),
        "chain-3-the-army" => "Chain 3 — the army".to_owned(),
        "terrain-river-bridge" => "River bridge — hold the crossing".to_owned(),
        "terrain-river-ford" => "River ford — wade or wait".to_owned(),
        "terrain-forest" => "Forest — cover is the line".to_owned(),
        "terrain-town" => "Town — streets and walls".to_owned(),
        "terrain-mountain-pass" => "Mountain pass — the high road".to_owned(),
        "terrain-cavern" => "Cavern — mouths and chambers".to_owned(),
        "terrain-walled-field" => "Walled field — gaps and low walls".to_owned(),
        "terrain-beach" => "Beach — fight along the waterline".to_owned(),
        "terrain-cliff-race" => "Cliff race — hold the high shelf".to_owned(),
        "terrain-dwarf-city" => "Dwarf city — halls and gates".to_owned(),
        "terrain-elf-forest" => "Elf forest — ancient trees".to_owned(),
        "terrain-marsh-crossing" => "Marsh crossing — the causeway".to_owned(),
        "terrain-snow-pass" => "Snow pass — the high road in winter".to_owned(),
        "terrain-desert-ruins" => "Desert ruins — cover in the open".to_owned(),
        "terrain-volcanic-field" => "Volcanic field — islands of safe ground".to_owned(),
        "terrain-harbor-town" => "Harbor town — streets and quays".to_owned(),
        "terrain-canyon" => "Canyon — no wide flank".to_owned(),
        "terrain-demon-volcanic" => "Demon volcanic — the gate country".to_owned(),
        "terrain-old-bridge-town" => "Old bridge town — hold the bridge".to_owned(),
        "terrain-dwarf-gate" => "Dwarf gate — hold the gate".to_owned(),
        "terrain-elf-grove" => "Elf grove — the clearing".to_owned(),
        "terrain-beach-landing" => "Beach landing — hold the sand".to_owned(),
        "terrain-demon-gate" => "Demon gate — hold the gate".to_owned(),
        "mixed-2000" => "Mixed 2,000 (meant to be too much)".to_owned(),
        "terrain-mixed-500" => "Mixed 500 on a river bridge (terrain)".to_owned(),
        "long-battle-500" => "Long battle 500 (perf leak measure)".to_owned(),
        other => other.replace('-', " "),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shipped_scenario_is_grouped_once_and_practice_leads() {
        let folder = std::path::Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../content/scenarios"
        ));
        let mut shipped: Vec<String> = std::fs::read_dir(folder)
            .expect("scenarios folder")
            .filter_map(|e| e.ok())
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                name.strip_suffix(".ron").map(str::to_owned)
            })
            .collect();
        shipped.sort();
        let mut grouped_names: Vec<&str> = SCENARIO_GROUPS
            .iter()
            .flat_map(|(_, _, names)| names.iter().copied())
            .collect();
        grouped_names.sort_unstable();
        assert_eq!(
            grouped_names,
            shipped.iter().map(String::as_str).collect::<Vec<_>>(),
            "a shipped scenario is ungrouped or grouped twice: put it in SCENARIO_GROUPS"
        );
        let (first, open, names) = SCENARIO_GROUPS[0];
        assert_eq!(first, "Practice");
        assert!(open, "practice starts collapsed");
        assert_eq!(names[0], "company-practice");
        // Practice, Squads & command, and Terrain (the current
        // milestone) start open.
        assert_eq!(
            SCENARIO_GROUPS.iter().filter(|(_, open, _)| *open).count(),
            3
        );
    }
}
