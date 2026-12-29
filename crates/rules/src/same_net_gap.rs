//! Reports same-net copper that is closer than the recorded spacing floor but not touching.
//!
//! Context: issue 1343. Fabricators need a minimum gap between disjoint copper
//! pieces of one net so etch does not bridge them. The limit is
//! `board.rules.min_space` when it is set.
//!
//! # Rules
//! - Only same-layer pairs with the same non-zero net are measured.
//! - Touching or overlapping copper (`gap` at or below zero) is left quiet.
//! - Net ties (`bridge`) are skipped like in clearance checks.
//! - One finding per pair that violates the limit.
//!
//! # Dependencies
//! - crates/rules/src/lib.rs (`Finding`, `copper`, `gap`, `Grid`, `drc`)
//! - crates/doc/src/fab.rs (`FabRules::min_space`)
//!
//! # Do not
//! - Reuse `min_space` findings for different nets; that check stays separate.
use super::{Finding, FindingMarkers, Grid, copper, gap};
use pcbcraft_doc::Project;

/// Same-net gap findings when disjoint copper sits below `min_space`.
///
/// # Rules
/// - Severity is set by `project.rule_severity("same_net_gap", "warning")`.
/// - Returns empty when fabrication rules or `min_space` are unset.
///
/// # Dependencies
/// - crates/rules/src/lib.rs (`drc` calls this once)
///
/// # Do not
/// - Run when `same_net_gap` is disabled on the project.
pub(crate) fn same_net_gap_findings(project: &Project) -> Vec<Finding> {
    if project.rule_disabled("same_net_gap") {
        return vec![];
    }
    let Some(rules) = project.board.rules.as_ref() else {
        return vec![];
    };
    let Some(min) = rules.min_space else {
        return vec![];
    };
    let items = copper(project);
    let grid = Grid::new(&items, min.max(0.0));
    let mut result = vec![];
    for (i, a) in items.iter().enumerate() {
        let candidates = grid.near.get(i).map(Vec::as_slice).unwrap_or_default();
        for &j in candidates.iter().filter(|other| **other > i) {
            let Some(b) = items.get(j) else {
                continue;
            };
            if a.net != b.net || a.net == 0 || a.layer != b.layer {
                continue;
            }
            if a.bridge.is_some() && a.bridge == b.bridge {
                continue;
            }
            let separation = gap(a, b);
            if separation <= 1e-6 {
                continue;
            }
            if separation + 1e-6 < min {
                result.push(Finding {
                    code: "same_net_gap",
                    severity: project.rule_severity("same_net_gap", "warning"),
                    message: format!(
                        "{} has disjoint copper {:.3} mm apart; fabrication needs at least {:.3} mm between same-net pieces",
                        project.net_name(a.net),
                        separation,
                        min
                    ),
                    objects: vec![a.id, b.id],
                    hint: Some(
                        "Merge the copper, move it apart, or lower the spacing floor only if the maker allows it."
                            .into(),
                    ),
                    markers: FindingMarkers::default(),
                });
            }
        }
    }
    result
}
