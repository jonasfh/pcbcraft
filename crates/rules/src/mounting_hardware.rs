//! Mounting hardware keep-out: copper and parts under a screw head, washer or standoff.
//!
//! Context: called from `drc` in `lib.rs` after the hole-to-copper fabrication checks.
//!
//! Local rules:
//! - Each diameter lives on `pcbcraft_doc::Hole`; the check runs only when at least one is set.
//! - The circle is centred at the hole centre (the slot midpoint for a slot).
//! - `FabRules::mounting_hardware_position_tolerance` grows the circle when set.
//! - Copper closer than the circle radius to its edge counts as under the hardware.
//! - A placed part counts when any pad centre lies inside the circle.
//! - The drill-shaped copper ring of the hole itself is skipped.
//!
//! Dependencies: `crates/rules/src/lib.rs` (`copper`, `point_to_copper`),
//! `crates/doc/src/lib.rs`, `crates/geom/src/lib.rs`.
use super::{Copper, Finding, FindingMarkers, copper, point_to_copper};
use pcbcraft_doc::{Hole, Id, Project};
use pcbcraft_geom::{Point, point_segment};

const SLACK_MM: f64 = 1e-6;

struct HardwareCircle<'a> {
    code: &'static str,
    label: &'static str,
    diameter: f64,
    hole: &'a Hole,
}

fn position_tolerance(project: &Project) -> f64 {
    project
        .board
        .rules
        .as_ref()
        .and_then(|r| r.mounting_hardware_position_tolerance)
        .unwrap_or(0.0)
}

fn is_hole_drill_copper(hole: &Hole, item: &Copper) -> bool {
    if item.pad || item.net != 0 || item.outline.is_some() {
        return false;
    }
    let center = hole.center();
    (item.radius - hole.diameter / 2.0).abs() < 1e-9
        && point_segment(center, item.start, item.end) < 1e-6
}

fn part_inside_circle(project: &Project, footprint_id: Id, center: Point, radius: f64) -> bool {
    let Some(fp) = project
        .board
        .footprints
        .iter()
        .find(|f| f.id == footprint_id)
    else {
        return false;
    };
    for pad in &fp.pads {
        let Some(pos) = fp.pad_position(&pad.number) else {
            continue;
        };
        if point_segment(center, pos) - pad.bounding_radius() < radius + SLACK_MM {
            return true;
        }
    }
    false
}

fn footprint_label(project: &Project, id: Id) -> String {
    project
        .board
        .footprints
        .iter()
        .find(|f| f.id == id)
        .and_then(|f| project.component(f.component))
        .map(|c| c.reference.clone())
        .unwrap_or_else(|| format!("footprint {id}"))
}

/// Findings for copper or parts inside the screw head, washer or standoff circles.
pub fn mounting_hardware_findings(project: &Project) -> Vec<Finding> {
    let tolerance = position_tolerance(project);
    let items = copper(project);
    let mut out = vec![];
    for hole in &project.board.holes {
        let center = hole.center();
        let circles = [
            hole.screw_head_diameter.map(|d| HardwareCircle {
                code: "mounting_hole_screw_head",
                label: "screw head",
                diameter: d,
                hole,
            }),
            hole.washer_diameter.map(|d| HardwareCircle {
                code: "mounting_hole_washer",
                label: "washer",
                diameter: d,
                hole,
            }),
            hole.standoff_diameter.map(|d| HardwareCircle {
                code: "mounting_hole_standoff",
                label: "standoff",
                diameter: d,
                hole,
            }),
        ];
        for circle in circles.into_iter().flatten() {
            if project.rule_disabled(circle.code) {
                continue;
            }
            let radius = circle.diameter / 2.0 + tolerance;
            for item in &items {
                if is_hole_drill_copper(hole, item) {
                    continue;
                }
                let gap = point_to_copper(item, center);
                if gap >= radius - SLACK_MM {
                    continue;
                }
                let net = if item.net == 0 {
                    "no net".to_string()
                } else {
                    project.net_name(item.net)
                };
                let layer = project.layer_name(item.layer);
                out.push(Finding {
                    code: circle.code,
                    severity: project.rule_severity(circle.code, "warning"),
                    message: format!(
                        "Mounting hole {}: {net} on {layer} lies under the {} ({:.3} mm circle)",
                        hole.id, circle.label, circle.diameter
                    ),
                    objects: vec![hole.id, item.id],
                    hint: None,
                    markers: FindingMarkers::default(),
                });
            }
            for fp in &project.board.footprints {
                if fp.id == hole.id {
                    continue;
                }
                if part_inside_circle(project, fp.id, center, radius) {
                    let reference = footprint_label(project, fp.id);
                    out.push(Finding {
                        code: circle.code,
                        severity: project.rule_severity(circle.code, "warning"),
                        message: format!(
                            "Mounting hole {}: {reference} sits under the {} ({:.3} mm circle)",
                            hole.id, circle.label, circle.diameter
                        ),
                        objects: vec![hole.id, fp.id],
                        hint: None,
                        markers: FindingMarkers::default(),
                    });
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::mounting_hardware_findings;
    use crate::drc;
    use pcbcraft_doc::{FabRules, Hole, Layer, Net, Project, Track};
    use pcbcraft_geom::Point;

    fn bare_project() -> Project {
        let mut p = Project::default();
        p.board.width = 80.0;
        p.board.height = 60.0;
        p.nets.push(Net {
            id: 1,
            name: "gnd".into(),
            ..Default::default()
        });
        p
    }

    fn hole_with(diameters: (Option<f64>, Option<f64>, Option<f64>)) -> Hole {
        Hole {
            id: 50,
            position: Point::new(20.0, 30.0),
            diameter: 3.2,
            end: None,
            screw_head_diameter: diameters.0,
            washer_diameter: diameters.1,
            standoff_diameter: diameters.2,
        }
    }

    fn track_at_y(y: f64) -> Track {
        Track {
            id: 60,
            net: 1,
            start: Point::new(10.0, y),
            end: Point::new(30.0, y),
            width: 0.2,
            layer: Layer::Front,
            arc: None,
            preserved: pcbcraft_doc::PreservedSource::default(),
        }
    }

    fn count_code(p: &Project, code: &str) -> usize {
        drc(p).iter().filter(|f| f.code == code).count()
    }

    // Screw head circle radius 5 mm at (20, 30). Track centre line at y = 35 is 5 mm away;
    // half-width 0.1 mm puts copper 4.9 mm out, inside the circle.
    #[test]
    fn mounting_hole_warns_on_copper_under_screw() {
        let mut p = bare_project();
        p.board.holes.push(hole_with((Some(10.0), None, None)));
        p.board.tracks.push(track_at_y(35.0));
        assert_eq!(count_code(&p, "mounting_hole_screw_head"), 1);
        assert_eq!(count_code(&p, "mounting_hole_washer"), 0);
        assert_eq!(count_code(&p, "mounting_hole_standoff"), 0);
    }

    #[test]
    fn mounting_hole_warns_on_copper_under_washer() {
        let mut p = bare_project();
        p.board.holes.push(hole_with((None, Some(14.0), None)));
        p.board.tracks.push(track_at_y(37.0));
        assert_eq!(count_code(&p, "mounting_hole_washer"), 1);
        assert_eq!(count_code(&p, "mounting_hole_screw_head"), 0);
    }

    #[test]
    fn mounting_hole_warns_on_copper_under_standoff() {
        let mut p = bare_project();
        p.board.holes.push(hole_with((None, None, Some(18.0))));
        p.board.tracks.push(track_at_y(39.0));
        assert_eq!(count_code(&p, "mounting_hole_standoff"), 1);
    }

    // Track at y = 36 is 6 mm from centre; minus half-width leaves 5.9 mm, outside radius 5 mm.
    #[test]
    fn mounting_hole_no_warning_with_clearance() {
        let mut p = bare_project();
        p.board.holes.push(hole_with((Some(10.0), None, None)));
        p.board.tracks.push(track_at_y(36.0));
        assert_eq!(mounting_hardware_findings(&p).len(), 0);
    }

    // Copper at 5.3 mm from centre: outside a 10 mm head (r = 5) but inside with 0.5 mm tolerance.
    #[test]
    fn mounting_hole_respects_position_tolerance() {
        let mut p = bare_project();
        p.board.holes.push(hole_with((Some(10.0), None, None)));
        p.board.tracks.push(track_at_y(35.3));
        assert_eq!(mounting_hardware_findings(&p).len(), 0);
        p.board.rules = Some(FabRules {
            mounting_hardware_position_tolerance: Some(0.5),
            ..FabRules::default()
        });
        assert_eq!(count_code(&p, "mounting_hole_screw_head"), 1);
    }
}
