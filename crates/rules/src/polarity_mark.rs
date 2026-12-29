//! Polarity mark visibility on placed polarised parts.
//! `drc` calls it once per footprint. It reads library graphics and placed pads.
//!
//! # Rules
//! - Pin 1 dots, cathode bars, positive silk and chamfered pads count as marks.
//! - Chamfered pads are visible marks; only silk geometry is checked for cover.
//! - Silk marks hidden under a pad opening or under the fabrication body report.
//! - Resistors, inductors and unpolarised capacitors are skipped.
//!
//! # Dependencies
//! - crates/doc/src/lib.rs (`Component`, `Footprint`, `Pad`, `Project`)
//! - crates/library/src/lib.rs (`FootprintDefinition`, `Graphic`)
use super::{Finding, FindingMarkers};
use pcbcraft_doc::{Footprint, Layer, Project};
use pcbcraft_geom::{Point, point_in_polygon, segment_distance};
use pcbcraft_library::{FootprintDefinition, Graphic};

const SILK_LAYER: &str = "F.SilkS";
const FAB_LAYER: &str = "F.Fab";
const BODY_INSET_MM: f64 = 0.05;

#[derive(Clone, Copy)]
enum SilkCheck {
    Segment(Point, Point),
    Center(Point),
}

fn is_silk_layer(layer: &str) -> bool {
    layer == SILK_LAYER || layer == "B.SilkS"
}

fn to_world(f: &Footprint, p: Point) -> Point {
    let local = if f.board_side() == Layer::Back {
        Point::new(-p.x, p.y)
    } else {
        p
    };
    f.place(local)
}

fn needs_polarity_mark(kind: &str, has_library: bool, pin_names: &[String]) -> bool {
    match kind {
        "resistor" | "inductor" | "fuse" | "test_point" => false,
        "capacitor" => pin_names.iter().any(|n| {
            let t = n.trim();
            t == "+"
                || t == "-"
                || t.eq_ignore_ascii_case("cathode")
                || t.eq_ignore_ascii_case("anode")
        }),
        _ => has_library,
    }
}

fn pin1_mark_present(def: &FootprintDefinition) -> bool {
    for pad in &def.pads {
        if pad.number == "1" && pad.chamfer.is_some() {
            return true;
        }
    }
    let pad1 = def.pads.iter().find(|p| p.number.trim() == "1");
    for graphic in &def.graphics {
        let Graphic::Circle {
            center,
            radius,
            layer,
            ..
        } = graphic
        else {
            continue;
        };
        if !is_silk_layer(layer) || *radius <= 0.05 || *radius >= 2.0 {
            continue;
        }
        if center.x <= 0.0 && center.y <= 0.0 {
            return true;
        }
        if let Some(pad1) = pad1 {
            let reach = pad1.size.x.max(pad1.size.y) + 1.5;
            let dx = center.x - pad1.position.x;
            let dy = center.y - pad1.position.y;
            let d1_sq = dx * dx + dy * dy;
            if d1_sq <= reach * reach {
                let nearer_pad1 = def.pads.iter().all(|pad| {
                    if pad.number.trim() == "1" {
                        return true;
                    }
                    let pdx = center.x - pad.position.x;
                    let pdy = center.y - pad.position.y;
                    pdx * pdx + pdy * pdy >= d1_sq - 1e-12
                });
                if nearer_pad1 {
                    return true;
                }
            }
        }
    }
    false
}

fn silk_lines(def: &FootprintDefinition) -> Vec<(Point, Point)> {
    def.graphics
        .iter()
        .filter_map(|g| {
            let Graphic::Line {
                start, end, layer, ..
            } = g
            else {
                return None;
            };
            is_silk_layer(layer).then_some((*start, *end))
        })
        .collect()
}

fn segments_cross_near(a: (Point, Point), b: (Point, Point), tol: f64) -> bool {
    let mid = |s: (Point, Point)| Point::new((s.0.x + s.1.x) / 2.0, (s.0.y + s.1.y) / 2.0);
    let ma = mid(a);
    let mb = mid(b);
    if ma.distance(mb) > tol * 4.0 {
        return false;
    }
    let ax = (a.1.x - a.0.x).abs();
    let ay = (a.1.y - a.0.y).abs();
    let bx = (b.1.x - b.0.x).abs();
    let by = (b.1.y - b.0.y).abs();
    (ax > ay && bx < by) || (ay > ax && by < bx)
}

fn plus_mark_present(def: &FootprintDefinition) -> bool {
    let lines = silk_lines(def);
    for i in 0..lines.len() {
        for j in (i + 1)..lines.len() {
            if segments_cross_near(lines[i], lines[j], 0.2) {
                return true;
            }
        }
    }
    false
}

fn cathode_bar_present(def: &FootprintDefinition) -> bool {
    silk_lines(def).iter().any(|(a, b)| {
        let dx = (b.x - a.x).abs();
        let dy = (b.y - a.y).abs();
        dy >= 0.3 && dx < dy * 0.15
    })
}

fn has_polarity_mark(def: &FootprintDefinition) -> bool {
    if def.pads.iter().any(|p| p.chamfer.is_some()) {
        return true;
    }
    pin1_mark_present(def) || plus_mark_present(def) || cathode_bar_present(def)
}

fn fab_inner(def: &FootprintDefinition) -> Option<(Point, Point)> {
    for graphic in &def.graphics {
        if let Graphic::Rectangle {
            start, end, layer, ..
        } = graphic
            && layer == FAB_LAYER
        {
            let min = Point::new(start.x.min(end.x), start.y.min(end.y));
            let max = Point::new(start.x.max(end.x), start.y.max(end.y));
            let inner_min = Point::new(min.x + BODY_INSET_MM, min.y + BODY_INSET_MM);
            let inner_max = Point::new(max.x - BODY_INSET_MM, max.y - BODY_INSET_MM);
            if inner_min.x < inner_max.x && inner_min.y < inner_max.y {
                return Some((inner_min, inner_max));
            }
        }
    }
    None
}

fn point_in_rect(p: Point, min: Point, max: Point) -> bool {
    p.x >= min.x && p.x <= max.x && p.y >= min.y && p.y <= max.y
}

fn silk_checks(def: &FootprintDefinition) -> Vec<SilkCheck> {
    let check_lines = plus_mark_present(def) || cathode_bar_present(def);
    let check_dots = pin1_mark_present(def) && def.pads.iter().all(|p| p.chamfer.is_none());
    if !check_lines && !check_dots {
        return vec![];
    }
    def.graphics
        .iter()
        .filter_map(|graphic| match graphic {
            Graphic::Circle {
                center,
                radius,
                layer,
                ..
            } if check_dots && is_silk_layer(layer) && *radius > 0.05 && *radius < 2.0 => {
                Some(SilkCheck::Center(*center))
            }
            Graphic::Line {
                start, end, layer, ..
            } if check_lines && is_silk_layer(layer) => Some(SilkCheck::Segment(*start, *end)),
            _ => None,
        })
        .collect()
}

fn segment_hidden_by_pad(f: &Footprint, a: Point, b: Point, pad_outline: &[Point]) -> bool {
    if pad_outline.is_empty() {
        return false;
    }
    let wa = to_world(f, a);
    let wb = to_world(f, b);
    let world: Vec<Point> = pad_outline.iter().map(|p| f.place(*p)).collect();
    if point_in_polygon(wa, &world) || point_in_polygon(wb, &world) {
        return true;
    }
    let mid = Point::new((wa.x + wb.x) / 2.0, (wa.y + wb.y) / 2.0);
    if point_in_polygon(mid, &world) {
        return true;
    }
    world
        .windows(2)
        .any(|edge| segment_distance(wa, wb, edge[0], edge[1]) <= 1e-9)
}

fn center_hidden_by_pad(f: &Footprint, center: Point, pad_outline: &[Point]) -> bool {
    let wc = to_world(f, center);
    let world: Vec<Point> = pad_outline.iter().map(|p| f.place(*p)).collect();
    point_in_polygon(wc, &world)
}

fn silk_hidden_under_body(def: &FootprintDefinition, check: SilkCheck) -> bool {
    let Some((inner_min, inner_max)) = fab_inner(def) else {
        return false;
    };
    match check {
        SilkCheck::Segment(a, b) => {
            point_in_rect(a, inner_min, inner_max) && point_in_rect(b, inner_min, inner_max)
        }
        SilkCheck::Center(c) => point_in_rect(c, inner_min, inner_max),
    }
}

fn silk_hidden_under_pad(f: &Footprint, check: SilkCheck) -> bool {
    for pad in &f.pads {
        let outline = pad.outline_points();
        if outline.len() < 3 {
            continue;
        }
        let hidden = match check {
            SilkCheck::Segment(a, b) => segment_hidden_by_pad(f, a, b, &outline),
            SilkCheck::Center(c) => center_hidden_by_pad(f, c, &outline),
        };
        if hidden {
            return true;
        }
    }
    false
}

fn only_chamfer_mark(def: &FootprintDefinition) -> bool {
    def.pads.iter().any(|p| p.chamfer.is_some()) && silk_checks(def).is_empty()
}

/// Findings for missing or obscured polarity marks on placed parts.
pub(crate) fn polarity_mark_findings(project: &Project) -> Vec<Finding> {
    let mut result = vec![];
    for f in &project.board.footprints {
        let Some(component) = project.component(f.component) else {
            continue;
        };
        let Some(library) = component.library_footprint.as_ref() else {
            continue;
        };
        let pin_names: Vec<String> = component.pins.iter().map(|p| p.name.clone()).collect();
        if !needs_polarity_mark(&component.kind, true, &pin_names) {
            continue;
        }
        let def = &library.definition;
        let reference = component.reference.clone();
        let footprint_id = f.id;
        if !has_polarity_mark(def) {
            result.push(Finding {
                code: "polarity_mark_missing",
                severity: project.rule_severity("polarity_mark_missing", "warning"),
                message: format!(
                    "{reference} is polarised but has no pin 1, cathode or positive mark on the footprint"
                ),
                objects: vec![footprint_id, component.id],
                hint: Some(
                    "Add a silk dot, a cathode bar, a plus sign or a chamfered polarity pad"
                        .into(),
                ),
                markers: FindingMarkers::default(),
            });
            continue;
        }
        if only_chamfer_mark(def) {
            continue;
        }
        for check in silk_checks(def) {
            if silk_hidden_under_pad(f, check) {
                result.push(Finding {
                    code: "polarity_mark_under_pad",
                    severity: project.rule_severity("polarity_mark_under_pad", "warning"),
                    message: format!("{reference} has a polarity mark hidden under a pad opening"),
                    objects: vec![footprint_id, component.id],
                    hint: Some(
                        "Move the silk mark clear of the pad or rely on a chamfered pad".into(),
                    ),
                    markers: FindingMarkers::default(),
                });
                break;
            }
            if silk_hidden_under_body(def, check) {
                result.push(Finding {
                    code: "polarity_mark_under_body",
                    severity: project.rule_severity("polarity_mark_under_body", "warning"),
                    message: format!(
                        "{reference} has a polarity mark hidden under the package body"
                    ),
                    objects: vec![footprint_id, component.id],
                    hint: Some("Draw the mark outside the fabrication body outline on silk".into()),
                    markers: FindingMarkers::default(),
                });
                break;
            }
        }
    }
    result
}
