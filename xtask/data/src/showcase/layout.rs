//! Showcase part placement by block, plus a reference and value label audit.
//! The audit flags overlap with another label, a part or the board edge without opening the app.
//! Gaps and font sizes match the fitted-board canvas scale; courtyard margins follow pad outlines.
//! Part-to-part overlap uses library drawing bounds. Label anchors use the pad courtyard when pads
//! exist, as the canvas does; label-to-part checks use the courtyard union with library artwork.
//! Label overlap checks follow the fitted-board layout algorithm in `board_labels.rs`, including
//! nudge candidates; labels that would hide at run time are not treated as overlaps.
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

#[derive(Clone, Copy)]
enum Align {
    CenterBottom,
    CenterTop,
    RightCenter,
    LeftCenter,
}

#[derive(Clone, Copy)]
struct LabelSlot {
    at: (f64, f64),
    align: Align,
}

struct PartDraft {
    footprint_id: u64,
    reference: String,
    value: String,
    ref_natural: (f64, f64),
    val_natural: (f64, f64),
    own_body: Rect,
}

struct PadObstacle {
    rect: Rect,
    through: bool,
}

struct NeighbourBody {
    reference: String,
    rect: Rect,
}

fn contains_rect(outer: Rect, inner: Rect) -> bool {
    outer.0 <= inner.0 && outer.2 >= inner.2 && outer.1 <= inner.1 && outer.3 >= inner.3
}

fn expand(rect: Rect, margin: f64) -> Rect {
    (
        rect.0 - margin,
        rect.1 - margin,
        rect.2 + margin,
        rect.3 + margin,
    )
}

fn text_size_mm(text: &str, height_mm: f64, char_mm: f64) -> (f64, f64) {
    let w = text.chars().count() as f64 * char_mm;
    (w, height_mm)
}

fn anchor_rect(at: (f64, f64), align: Align, size: (f64, f64)) -> Rect {
    let (w, h) = size;
    let (x, y) = at;
    match align {
        Align::CenterBottom => (x - w / 2.0, y - h, x + w / 2.0, y),
        Align::CenterTop => (x - w / 2.0, y, x + w / 2.0, y + h),
        Align::RightCenter => (x - w, y - h / 2.0, x, y + h / 2.0),
        Align::LeftCenter => (x, y - h / 2.0, x + w, y + h / 2.0),
    }
}

fn measure_label(text: &str, slot: LabelSlot, is_reference: bool, clearance_mm: f64) -> Rect {
    let height = if is_reference {
        BOARD_REFERENCE_MM * 1.15
    } else {
        BOARD_VALUE_MM * 1.15
    };
    let char_w = if is_reference {
        BOARD_REFERENCE_MM * 0.62
    } else {
        BOARD_VALUE_MM * 0.62
    };
    expand(
        anchor_rect(slot.at, slot.align, text_size_mm(text, height, char_w)),
        clearance_mm,
    )
}

fn ref_slot(natural: (f64, f64)) -> LabelSlot {
    LabelSlot {
        at: natural,
        align: Align::CenterBottom,
    }
}

fn val_slot(natural: (f64, f64)) -> LabelSlot {
    LabelSlot {
        at: natural,
        align: Align::CenterTop,
    }
}

fn pad_obstacles_mm(f: &pcbcraft_doc::Footprint, clearance_mm: f64) -> Vec<PadObstacle> {
    let mut out = Vec::new();
    for pad in &f.pads {
        let pts: Vec<Point> = pad.outline_points();
        let Some(first) = pts.first() else {
            continue;
        };
        let (mut lo, mut hi) = (*first, *first);
        for q in &pts {
            lo = Point::new(lo.x.min(q.x), lo.y.min(q.y));
            hi = Point::new(hi.x.max(q.x), hi.y.max(q.y));
        }
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for q in [lo, hi] {
            let board = f.position.offset(q.rotate(-f.rotation));
            x0 = x0.min(board.x);
            y0 = y0.min(board.y);
            x1 = x1.max(board.x);
            y1 = y1.max(board.y);
        }
        let rect = expand((x0, y0, x1, y1), clearance_mm);
        if rect.0 < rect.2 && rect.1 < rect.3 {
            out.push(PadObstacle {
                rect,
                through: pad.drill_capsule().is_some(),
            });
        }
    }
    out
}

fn pad_blocks(pad: &PadObstacle, candidate: Rect) -> bool {
    overlap(pad.rect, candidate)
}

fn neighbour_blocks(neighbour: &NeighbourBody, draft: &PartDraft, candidate: Rect) -> bool {
    if neighbour.reference == draft.reference {
        return false;
    }
    if draft.own_body.0 < draft.own_body.2
        && draft.own_body.1 < draft.own_body.3
        && contains_rect(neighbour.rect, draft.own_body)
    {
        return false;
    }
    overlap(neighbour.rect, candidate)
}

fn courtyard_reference_slots(draft: &PartDraft, edge_gap_mm: f64) -> Vec<LabelSlot> {
    let body = draft.own_body;
    if body.0 >= body.2 || body.1 >= body.3 {
        return Vec::new();
    }
    let below_gap = (draft.val_natural.1 - body.3).max(edge_gap_mm);
    let side_gap = (body.1 - draft.ref_natural.1).max(edge_gap_mm);
    let cy = (body.1 + body.3) / 2.0;
    let cx = (body.0 + body.2) / 2.0;
    vec![
        LabelSlot {
            at: (cx, body.3 + below_gap),
            align: Align::CenterTop,
        },
        LabelSlot {
            at: (body.0 - side_gap, cy),
            align: Align::RightCenter,
        },
        LabelSlot {
            at: (body.2 + side_gap, cy),
            align: Align::LeftCenter,
        },
    ]
}

fn reference_candidates(draft: &PartDraft, edge_gap_mm: f64, nudge: (f64, f64)) -> Vec<LabelSlot> {
    let n = draft.ref_natural;
    let (dx, dy) = nudge;
    let mut slots = vec![
        ref_slot(n),
        ref_slot((n.0, n.1 - dy)),
        ref_slot((n.0, n.1 - dy * 2.0)),
        ref_slot((n.0, n.1 + dy)),
        ref_slot((n.0 - dx, n.1)),
        ref_slot((n.0 + dx, n.1)),
        ref_slot((n.0 - dx, n.1 - dy)),
        ref_slot((n.0 + dx, n.1 - dy)),
        ref_slot((n.0 - dx, n.1 - dy * 2.0)),
        ref_slot((n.0 + dx, n.1 - dy * 2.0)),
        ref_slot((n.0 - dx, n.1 + dy)),
    ];
    slots.extend(courtyard_reference_slots(draft, edge_gap_mm));
    slots
}

fn value_candidates(draft: &PartDraft, nudge: (f64, f64)) -> Vec<(f64, f64)> {
    let n = draft.val_natural;
    let (dx, dy) = nudge;
    vec![
        n,
        (n.0 - dx, n.1),
        (n.0 - dx, n.1 - dy),
        (n.0 + dx, n.1),
        (n.0, n.1 + dy),
        (n.0 - dx, n.1 + dy),
        (n.0 + dx, n.1 + dy),
    ]
}

fn slot_clear(
    draft: &PartDraft,
    pads: &[PadObstacle],
    neighbours: &[NeighbourBody],
    blocked: &[Rect],
    candidate: Rect,
) -> bool {
    if blocked.iter().any(|b| overlap(*b, candidate)) {
        return false;
    }
    if pads.iter().any(|p| pad_blocks(p, candidate)) {
        return false;
    }
    if neighbours
        .iter()
        .any(|n| neighbour_blocks(n, draft, candidate))
    {
        return false;
    }
    if draft.own_body.0 < draft.own_body.2
        && draft.own_body.1 < draft.own_body.3
        && overlap(draft.own_body, candidate)
    {
        return false;
    }
    true
}

fn nudge_step(rect: Rect, min_h: f64, min_v: f64, gap: f64) -> (f64, f64) {
    let w = (rect.2 - rect.0).max(min_h) + gap;
    let h = (rect.3 - rect.1).max(min_v) + gap;
    (w, h)
}

fn layout_painted_labels(
    drafts: &[PartDraft],
    pads: &[PadObstacle],
    neighbours: &[NeighbourBody],
    edge_gap_mm: f64,
    clearance_mm: f64,
    min_h_nudge_mm: f64,
    min_v_nudge_mm: f64,
) -> Vec<(String, Rect)> {
    let nudge_gap = 1.0 / scale();
    let mut blocked: Vec<Rect> = Vec::new();
    let mut painted: Vec<(String, Rect)> = Vec::new();

    for draft in drafts {
        let base = measure_label(
            &draft.reference,
            ref_slot(draft.ref_natural),
            true,
            clearance_mm,
        );
        let ref_nudge = nudge_step(base, min_h_nudge_mm, min_v_nudge_mm, nudge_gap);
        let mut placed = None;
        for slot in reference_candidates(draft, edge_gap_mm, ref_nudge) {
            let rect = measure_label(&draft.reference, slot, true, clearance_mm);
            if slot_clear(draft, pads, neighbours, &blocked, rect) {
                placed = Some(rect);
                blocked.push(rect);
                break;
            }
        }
        if let Some(rect) = placed {
            painted.push((format!("{} label", draft.reference), rect));
        }
    }
    for draft in drafts {
        if draft.value.is_empty() {
            continue;
        }
        let base = measure_label(
            &draft.value,
            val_slot(draft.val_natural),
            false,
            clearance_mm,
        );
        let val_nudge = nudge_step(base, min_h_nudge_mm, min_v_nudge_mm, nudge_gap);
        let mut placed = None;
        for at in value_candidates(draft, val_nudge) {
            let slot = val_slot(at);
            let rect = measure_label(&draft.value, slot, false, clearance_mm);
            if slot_clear(draft, pads, neighbours, &blocked, rect) {
                placed = Some(rect);
                blocked.push(rect);
                break;
            }
        }
        if let Some(rect) = placed {
            painted.push((format!("{} value", draft.reference), rect));
        }
    }
    painted
}

/// Label layout at fitted-board scale, plus part outline overlap checks.
pub fn audit(project: &pcbcraft_doc::Project) -> Vec<String> {
    let s = scale();
    let ref_font_px = BOARD_REFERENCE_MM * s;
    let edge_gap_mm = ((ref_font_px * 0.35).clamp(3.0, 18.0)) / s;
    let clearance_mm = 1.0 / s;
    let min_h_nudge_mm = 8.0 / s;
    let min_v_nudge_mm = 6.0 / s;
    let p = project;

    let mut placement_bodies: Vec<(String, Rect)> = Vec::new();
    let mut drafts: Vec<PartDraft> = Vec::new();
    let mut neighbours: Vec<NeighbourBody> = Vec::new();
    let mut pads: Vec<PadObstacle> = Vec::new();

    for f in &p.board.footprints {
        let Some(c) = p.component(f.component) else {
            continue;
        };
        let anchor = label_anchor_mm(f, p);
        pads.extend(pad_obstacles_mm(f, clearance_mm));
        let own_body = anchor;
        let cx = (anchor.0 + anchor.2) / 2.0;
        let ref_natural = (cx, anchor.1 - edge_gap_mm);
        let val_natural = (cx, anchor.3 + edge_gap_mm);
        neighbours.push(NeighbourBody {
            reference: c.reference.clone(),
            rect: footprint_courtyard_mm(f, p),
        });
        placement_bodies.push((c.reference.clone(), drawing_outline_mm(f, p)));
        drafts.push(PartDraft {
            footprint_id: f.id,
            reference: c.reference.clone(),
            value: c.value.clone(),
            ref_natural,
            val_natural,
            own_body,
        });
    }
    drafts.sort_by_key(|d| d.footprint_id);

    let labels = layout_painted_labels(
        &drafts,
        &pads,
        &neighbours,
        edge_gap_mm,
        clearance_mm,
        min_h_nudge_mm,
        min_v_nudge_mm,
    );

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
        for (nb, b) in &neighbours {
            if nb != owner && overlap(*a, b.rect) {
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
