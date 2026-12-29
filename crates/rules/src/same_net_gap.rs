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
//!   between the two pieces along the full facing length of the narrow gap.
//! - One finding per pair that violates the limit.
//!
//! # Dependencies
//! - crates/rules/src/lib.rs (`Finding`, `Copper`, `copper`, `gap`, `Grid`, `drc`)
//! - crates/doc/src/fab.rs (`FabRules::min_space`)
//!
//! # Do not
//! - Reuse `min_space` findings for different nets; that check stays separate.
use super::{Copper, Finding, FindingMarkers, Grid, copper, copper_covers_witness_segment, gap};
use pcbcraft_doc::Project;
use pcbcraft_geom::Point;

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
                && same_net_copper_fills_gap(
                    a,
                    b,
                    separation,
                    &items,
                    (i, j),
                    candidates,
                    grid.near.get(j),
                )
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
    separation: f64,
    items: &[Copper],
    pair: (usize, usize),
    near_a: &[usize],
    near_b: Option<&Vec<usize>>,
) -> bool {
    let (i, j) = pair;
    let witnesses = gap_witness_samples(a, b, separation);
    if witnesses.is_empty() {
        return false;
    }
    let filler_indices: Vec<usize> = near_a
        .iter()
        .chain(near_b.into_iter().flat_map(|list| list.iter()))
        .copied()
        .filter(|k| *k != i && *k != j)
        .collect();
    witnesses.iter().all(|(witness_a, witness_b)| {
        filler_indices.iter().any(|k| {
            items.get(*k).is_some_and(|piece| {
                piece.net == a.net
                    && piece.layer == a.layer
                    && copper_covers_witness_segment(piece, *witness_a, *witness_b)
            })
        })
    })
}

/// Surface witness pairs sampled along the facing length where the gap matches `separation`.
fn gap_witness_samples(a: &Copper, b: &Copper, separation: f64) -> Vec<(Point, Point)> {
    if gap_spine(a).is_some() {
        witness_along_spine(a, b, separation)
    } else if gap_spine(b).is_some() {
        witness_along_spine(b, a, separation)
            .into_iter()
            .map(|(wa, wb)| (wb, wa))
            .collect()
    } else {
        vec![]
    }
}

fn witness_along_spine(carrier: &Copper, other: &Copper, separation: f64) -> Vec<(Point, Point)> {
    let Some(spine) = gap_spine(carrier) else {
        return vec![];
    };
    let count = facing_sample_count(&spine);
    let mut result = vec![];
    for i in 0..=count {
        let t = i as f64 / count as f64;
        let pa = lerp(spine[0], spine[1], t);
        let (qb, _) = closest_on_copper(other, pa);
        let Some((wa, wb)) = surface_witness(carrier, pa, other, qb) else {
            continue;
        };
        let sample_gap = wa.distance(wb);
        if sample_gap + 1e-6 >= separation && sample_gap <= separation + 1e-6 {
            result.push((wa, wb));
        }
    }
    result
}

fn gap_spine(c: &Copper) -> Option<[Point; 2]> {
    if c.outline.is_some() || c.start.distance(c.end) < 1e-9 {
        return None;
    }
    Some([c.start, c.end])
}

fn facing_sample_count(spine: &[Point; 2]) -> usize {
    let length = spine[0].distance(spine[1]);
    let along = (length / 0.5).ceil() as usize;
    along.clamp(3, 24)
}

fn lerp(a: Point, b: Point, t: f64) -> Point {
    Point::new(a.x + t * (b.x - a.x), a.y + t * (b.y - a.y))
}

fn closest_on_copper(c: &Copper, p: Point) -> (Point, f64) {
    match &c.outline {
        Some(points) => {
            let mut best = f64::INFINITY;
            let mut closest = p;
            for edge in points.windows(2) {
                let q = closest_on_segment(p, edge[0], edge[1]);
                let dist = p.distance(q);
                if dist < best {
                    best = dist;
                    closest = q;
                }
            }
            (closest, best)
        }
        None => {
            let q = closest_on_segment(p, c.start, c.end);
            (q, p.distance(q))
        }
    }
}

fn surface_witness(a: &Copper, pa: Point, b: &Copper, qb: Point) -> Option<(Point, Point)> {
    let dx = qb.x - pa.x;
    let dy = qb.y - pa.y;
    let length = (dx * dx + dy * dy).sqrt();
    if length < 1e-9 {
        return None;
    }
    let ux = dx / length;
    let uy = dy / length;
    let a_out = a
        .outline
        .as_ref()
        .map(|_| a.outline_error)
        .unwrap_or(a.radius);
    let b_in = b
        .outline
        .as_ref()
        .map(|_| b.outline_error)
        .unwrap_or(b.radius);
    Some((
        Point::new(pa.x + ux * a_out, pa.y + uy * a_out),
        Point::new(qb.x - ux * b_in, qb.y - uy * b_in),
    ))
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
