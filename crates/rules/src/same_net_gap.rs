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
//! - Arc track samples with the same id on one layer are not compared.
//! - A pair is skipped when other same-net copper on that layer fills the space
//!   between the two pieces along the shortest gap.
//! - One finding per pair that violates the limit.
//!
//! # Dependencies
//! - crates/rules/src/lib.rs (`Finding`, `Copper`, `copper`, `gap`, `Grid`, `drc`)
//! - crates/doc/src/fab.rs (`FabRules::min_space`)
//!
//! # Do not
//! - Reuse `min_space` findings for different nets; that check stays separate.
use super::{Copper, Finding, FindingMarkers, Grid, copper, gap};
use pcbcraft_doc::Project;
use pcbcraft_geom::{Point, segment_distance, segments_cross};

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
            if track_arc_samples(a, b) {
                continue;
            }
            let separation = gap(a, b);
            if separation <= 1e-6 {
                continue;
            }
            if separation + 1e-6 < min
                && same_net_copper_fills_gap(a, b, &items, candidates, grid.near.get(j), i, j)
            {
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

/// Two chord samples from one arc track on the same layer (same id, not pads).
fn track_arc_samples(a: &Copper, b: &Copper) -> bool {
    a.id == b.id && a.layer == b.layer && !a.pad && !b.pad
}

fn same_net_copper_fills_gap(
    a: &Copper,
    b: &Copper,
    items: &[Copper],
    near_a: &[usize],
    near_b: Option<&Vec<usize>>,
    i: usize,
    j: usize,
) -> bool {
    let Some((witness_a, witness_b)) = gap_witness_surface(a, b) else {
        return false;
    };
    for &k in near_a
        .iter()
        .chain(near_b.into_iter().flat_map(|list| list.iter()))
    {
        if k == i || k == j {
            continue;
        }
        let Some(piece) = items.get(k) else {
            continue;
        };
        if piece.net != a.net || piece.layer != a.layer {
            continue;
        }
        if copper_covers_gap(witness_a, witness_b, piece) {
            return true;
        }
    }
    false
}

/// Endpoints of the shortest air line between two capsule tracks (no outlines).
fn gap_witness_surface(a: &Copper, b: &Copper) -> Option<(Point, Point)> {
    if a.outline.is_some() || b.outline.is_some() {
        return None;
    }
    let (center_a, center_b) = closest_points_between_segments(a.start, a.end, b.start, b.end);
    let dx = center_b.x - center_a.x;
    let dy = center_b.y - center_a.y;
    let length = (dx * dx + dy * dy).sqrt();
    if length < 1e-9 {
        return None;
    }
    let ux = dx / length;
    let uy = dy / length;
    Some((
        Point::new(center_a.x + ux * a.radius, center_a.y + uy * a.radius),
        Point::new(center_b.x - ux * b.radius, center_b.y - uy * b.radius),
    ))
}

fn copper_covers_gap(witness_a: Point, witness_b: Point, piece: &Copper) -> bool {
    if piece.outline.is_some() {
        return false;
    }
    segment_distance(piece.start, piece.end, witness_a, witness_b) - piece.radius <= 1e-6
}

fn closest_on_segment(point: Point, a: Point, b: Point) -> Point {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let length_sq = dx * dx + dy * dy;
    if length_sq < 1e-20 {
        return a;
    }
    let t = (((point.x - a.x) * dx + (point.y - a.y) * dy) / length_sq).clamp(0.0, 1.0);
    Point::new(a.x + t * dx, a.y + t * dy)
}

fn closest_points_between_segments(a0: Point, a1: Point, b0: Point, b1: Point) -> (Point, Point) {
    if segments_cross(a0, a1, b0, b1) {
        let ab_c = cross2(a0, a1, b0);
        let ab_d = cross2(a0, a1, b1);
        let cd_a = cross2(b0, b1, a0);
        let cd_b = cross2(b0, b1, a1);
        if ab_c * ab_d < 0.0 && cd_a * cd_b < 0.0 {
            let hit = segment_crossing(a0, a1, b0, b1);
            return (hit, hit);
        }
    }
    let mut best = f64::INFINITY;
    let mut best_pair = (a0, b0);
    let consider = |pa: Point, pb: Point, best: &mut f64, pair: &mut (Point, Point)| {
        let dist = pa.distance(pb);
        if dist < *best {
            *best = dist;
            *pair = (pa, pb);
        }
    };
    consider(
        closest_on_segment(b0, a0, a1),
        b0,
        &mut best,
        &mut best_pair,
    );
    consider(
        closest_on_segment(b1, a0, a1),
        b1,
        &mut best,
        &mut best_pair,
    );
    consider(
        closest_on_segment(a0, b0, b1),
        a0,
        &mut best,
        &mut best_pair,
    );
    consider(
        closest_on_segment(a1, b0, b1),
        a1,
        &mut best,
        &mut best_pair,
    );
    best_pair
}

fn cross2(a: Point, b: Point, c: Point) -> f64 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

fn segment_crossing(a: Point, b: Point, c: Point, d: Point) -> Point {
    let ab_c = cross2(a, b, c);
    let ab_d = cross2(a, b, d);
    let t = ab_c / (ab_c - ab_d);
    Point::new(a.x + t * (b.x - a.x), a.y + t * (b.y - a.y))
}
