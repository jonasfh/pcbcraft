//! Showcase part placement by block, plus a reference and value label audit.
//! The audit flags overlap with another label, a part or the board edge without opening the app.
//! Gaps and font sizes match the fitted-board canvas scale; courtyard margins follow pad outlines.
//! Part-to-part overlap uses library drawing bounds. Label anchors use the pad courtyard when pads
//! exist, as the canvas does; label-to-part checks use the courtyard union with library artwork.
//! Runtime nudging and hidden values are not modelled here; see `board_labels.rs` and its e2e stories.
//!
//! # Rules
//! - Coordinates are millimetres from the top-left corner of the board.
//! - Rotation is in degrees, in steps of 90.
//! - Parts of one block share a rotation unless a pin order demands otherwise.
//!
//! # Dependencies
//! - xtask/data/src/showcase/design.rs
//! - crates/ui-egui/src/canvas/board_labels.rs (runtime label layout; this audit is approximate)
//!
//! # Do not
//! - Move a part after routing has started.
use pcbcraft_geom::Point;

/// Board size in millimetres.
pub const WIDTH: f64 = 72.0;
pub const HEIGHT: f64 = 60.0;

/// Reference, x, y, rotation.
pub const PLACEMENT: &[(&str, f64, f64, f64)] = &[
    // USB power and protection, top left.
    ("J1", 8.4, 11.5, 90.0),
    ("R2", 11.9, 10.0, 0.0),
    ("D2", 17.5, 6.0, 270.0),
    ("F1", 22.5, 9.0, 0.0),
    ("C1", 26.7, 7.0, 90.0),
    ("R1", 15.0, 13.0, 0.0),
    // Charger.
    ("U1", 25.25, 15.5, 0.0),
    ("R3", 28.5, 18.6, 0.0),
    ("C2", 22.0, 17.2, 270.0),
    ("D1", 29.5, 12.0, 180.0),
    ("R4", 32.5, 12.0, 180.0),
    // Battery and regulator.
    ("J2", 6.0, 52.0, 0.0),
    ("U2", 17.0, 50.0, 0.0),
    ("C3", 11.5, 50.0, 90.0),
    ("C4", 22.5, 50.0, 90.0),
    ("TP1", 4.0, 44.0, 0.0),
    ("TP2", 14.5, 43.5, 0.0),
    // Microcontroller and support.
    ("U3", 40.0, 28.0, 0.0),
    ("Y1", 32.3, 24.0, 0.0),
    ("C5", 27.4, 26.0, 180.0),
    ("C6", 35.0, 18.2, 90.0),
    ("C7", 35.0, 32.0, 90.0),
    ("C8", 45.0, 32.5, 90.0),
    ("C9", 37.0, 21.0, 90.0),
    ("C10", 44.0, 21.0, 90.0),
    ("C11", 47.0, 21.0, 90.0),
    ("C12", 41.0, 14.0, 90.0),
    ("R5", 49.9, 12.3, 90.0),
    ("SW1", 55.0, 15.0, 0.0),
    ("J3", 40.5, 6.0, 90.0),
    ("U4", 53.0, 28.0, 0.0),
    ("C13", 53.6, 37.0, 0.0),
    // Sensors.
    ("U5", 66.0, 13.2, 0.0),
    ("C14", 66.0, 20.6, 0.0),
    ("C15", 70.0, 13.2, 90.0),
    ("U6", 66.0, 28.0, 0.0),
    ("C16", 66.0, 35.6, 0.0),
    ("R8", 61.5, 5.85, 180.0),
    ("R9", 64.3, 5.85, 180.0),
    ("U7", 66.0, 43.0, 0.0),
    ("C17", 70.0, 43.0, 90.0),
    // Indicators and buttons.
    ("R10", 27.0, 43.0, 270.0),
    ("R11", 33.0, 43.0, 270.0),
    ("R12", 39.25, 43.0, 270.0),
    ("R13", 45.0, 43.0, 270.0),
    ("R14", 51.0, 43.0, 270.0),
    ("R15", 57.0, 43.0, 270.0),
    ("D3", 27.0, 51.0, 270.0),
    ("D4", 33.0, 51.0, 270.0),
    ("D5", 39.25, 51.0, 270.0),
    ("D6", 45.0, 51.0, 270.0),
    ("D7", 51.0, 51.0, 270.0),
    ("D8", 57.0, 51.0, 270.0),
    ("SW2", 54.0, 5.5, 0.0),
    ("SW3", 21.0, 26.2, 180.0),
];

type Rect = (f64, f64, f64, f64);

fn overlap(a: Rect, b: Rect) -> bool {
    a.0 < b.2 && b.0 < a.2 && a.1 < b.3 && b.1 < a.3
}

/// Pixels per millimetre of the canvas when the whole board is fitted.
fn scale() -> f64 {
    729.0 / WIDTH
}

/// Board reference and value sizes in millimetres (`TextRole::BoardReference` / `BoardValue`).
const BOARD_REFERENCE_MM: f64 = 1.6;
const BOARD_VALUE_MM: f64 = 1.3;
/// Courtyard margin around pad bounds, as `layout_art::footprint_boxes` draws it.
const COURTYARD_PAD_MARGIN_MM: f64 = 0.9;

fn pad_courtyard_mm(f: &pcbcraft_doc::Footprint) -> Option<(f64, f64, f64, f64)> {
    let pts: Vec<Point> = f.pads.iter().flat_map(|pad| pad.outline_points()).collect();
    let first = pts.first()?;
    let (mut lo, mut hi) = (*first, *first);
    for q in &pts {
        lo = Point::new(lo.x.min(q.x), lo.y.min(q.y));
        hi = Point::new(hi.x.max(q.x), hi.y.max(q.y));
    }
    let m = COURTYARD_PAD_MARGIN_MM;
    let corners = [
        Point::new(lo.x - m, lo.y - m),
        Point::new(hi.x + m, lo.y - m),
        Point::new(hi.x + m, hi.y + m),
        Point::new(lo.x - m, hi.y + m),
    ];
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for q in corners {
        let board = f.position.offset(q.rotate(-f.rotation));
        x0 = x0.min(board.x);
        y0 = y0.min(board.y);
        x1 = x1.max(board.x);
        y1 = y1.max(board.y);
    }
    Some((x0, y0, x1, y1))
}

fn label_anchor_mm(f: &pcbcraft_doc::Footprint, p: &pcbcraft_doc::Project) -> (f64, f64, f64, f64) {
    pad_courtyard_mm(f).unwrap_or_else(|| drawing_outline_mm(f, p))
}

fn footprint_courtyard_mm(
    f: &pcbcraft_doc::Footprint,
    p: &pcbcraft_doc::Project,
) -> (f64, f64, f64, f64) {
    let art = drawing_outline_mm(f, p);
    let Some((px0, py0, px1, py1)) = pad_courtyard_mm(f) else {
        return art;
    };
    (
        art.0.min(px0),
        art.1.min(py0),
        art.2.max(px1),
        art.3.max(py1),
    )
}

fn drawing_outline_mm(
    f: &pcbcraft_doc::Footprint,
    p: &pcbcraft_doc::Project,
) -> (f64, f64, f64, f64) {
    let pts: Vec<Point> = f
        .drawing_points(p)
        .into_iter()
        .map(|q| q.rotate(-f.rotation))
        .collect();
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for q in &pts {
        x0 = x0.min(q.x);
        y0 = y0.min(q.y);
        x1 = x1.max(q.x);
        y1 = y1.max(q.y);
    }
    (
        f.position.x + x0,
        f.position.y + y0,
        f.position.x + x1,
        f.position.y + y1,
    )
}

/// Label and courtyard rectangles at fitted-board scale; runtime nudging is not modelled here.
pub fn audit(project: &pcbcraft_doc::Project) -> Vec<String> {
    let s = scale();
    let ref_font_px = BOARD_REFERENCE_MM * s;
    let edge_gap_mm = ((ref_font_px * 0.35).clamp(3.0, 18.0)) / s;
    let ref_height_mm = BOARD_REFERENCE_MM * 1.15;
    let val_height_mm = BOARD_VALUE_MM * 1.15;
    let ref_char_mm = BOARD_REFERENCE_MM * 0.62;
    let val_char_mm = BOARD_VALUE_MM * 0.62;
    let p = project;
    let mut placement_bodies: Vec<(String, Rect)> = Vec::new();
    let mut courtyard_bodies: Vec<(String, Rect)> = Vec::new();
    let mut labels: Vec<(String, Rect)> = Vec::new();
    for f in &p.board.footprints {
        let Some(c) = p.component(f.component) else {
            continue;
        };
        let anchor = label_anchor_mm(f, p);
        let courtyard = footprint_courtyard_mm(f, p);
        placement_bodies.push((c.reference.clone(), drawing_outline_mm(f, p)));
        courtyard_bodies.push((c.reference.clone(), courtyard));
        let cx = (anchor.0 + anchor.2) / 2.0;
        let rw = c.reference.chars().count() as f64 * ref_char_mm;
        let vw = c.value.chars().count() as f64 * val_char_mm;
        labels.push((
            format!("{} label", c.reference),
            (
                cx - rw / 2.0,
                anchor.1 - edge_gap_mm - ref_height_mm,
                cx + rw / 2.0,
                anchor.1 - edge_gap_mm,
            ),
        ));
        labels.push((
            format!("{} value", c.reference),
            (
                cx - vw / 2.0,
                anchor.3 + edge_gap_mm,
                cx + vw / 2.0,
                anchor.3 + edge_gap_mm + val_height_mm,
            ),
        ));
    }
    let mut out = Vec::new();
    for (i, (na, a)) in labels.iter().enumerate() {
        if a.0 < 0.0 || a.1 < 0.0 || a.2 > WIDTH || a.3 > HEIGHT {
            out.push(format!("{na} leaves the board"));
        }
        for (nb, b) in labels.iter().skip(i + 1) {
            if overlap(*a, *b) {
                out.push(format!("{na} overlaps {nb}"));
            }
        }
        let owner = na.split(' ').next().unwrap_or("");
        for (nb, b) in &courtyard_bodies {
            if nb != owner && overlap(*a, *b) {
                out.push(format!("{na} covers part {nb}"));
            }
        }
    }
    for (i, (na, a)) in placement_bodies.iter().enumerate() {
        for (nb, b) in placement_bodies.iter().skip(i + 1) {
            if overlap(*a, *b) {
                out.push(format!("part {na} overlaps part {nb}"));
            }
        }
    }
    out
}
