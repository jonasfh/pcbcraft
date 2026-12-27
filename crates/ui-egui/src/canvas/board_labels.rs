//! Part reference and value placement on the board canvas.
//!
//! Labels sit just outside the courtyard outline, scale their offset with zoom, and
//! avoid overlapping neighbours or pads. Values hide when no side stays clear.
//!
//! # Rules
//! - Reference labels keep priority; place every reference before any value.
//! - Value labels hide rather than collide with references, values, or pads.
//!
//! # Dependencies
//! - crates/ui-egui/src/canvas/text_style.rs
//!
//! # Do not
//! - Paint text here; callers use `LabelSlot` with the board painters.
use egui::{Align2, Pos2, Rect, Vec2};

use super::text_style::{TextRole, role_font};

/// Board label gap scales with the reference font size but stays within a readable band.
const GAP_TO_FONT_SIZE: f32 = 0.35;
const MIN_EDGE_GAP_PX: f32 = 3.0;
const MAX_EDGE_GAP_PX: f32 = 18.0;

/// Width and height guesses for collision boxes before paint.
const CHAR_WIDTH_TO_FONT_SIZE: f32 = 0.55;
const LINE_HEIGHT_TO_FONT_SIZE: f32 = 1.2;
const LABEL_CLEARANCE_PAD_PX: f32 = 1.0;

const MIN_HORIZONTAL_NUDGE_PX: f32 = 8.0;
const MIN_VERTICAL_NUDGE_PX: f32 = 6.0;

/// Gap between courtyard and label anchor, in screen points, scaled with zoom.
pub(crate) fn edge_gap_px(zoom: f32) -> f32 {
    (role_font(TextRole::BoardReference, zoom).size * GAP_TO_FONT_SIZE)
        .clamp(MIN_EDGE_GAP_PX, MAX_EDGE_GAP_PX)
}

/// One label position chosen for painting.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LabelSlot {
    pub at: Pos2,
    pub align: Align2,
}

/// Reference and optional value slots for one footprint.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PartLabelPlan {
    pub reference: LabelSlot,
    pub value: Option<LabelSlot>,
}

/// Natural anchor points before collision handling.
#[derive(Clone, Debug)]
pub(crate) struct PartLabelDraft {
    pub reference: String,
    pub value: String,
    pub ref_natural: Pos2,
    pub val_natural: Pos2,
    pub pad_rects: Vec<Rect>,
}

fn label_rect(text: &str, slot: LabelSlot, role: TextRole, zoom: f32) -> Rect {
    let size = role_font(role, zoom).size;
    let width = text.chars().count() as f32 * size * CHAR_WIDTH_TO_FONT_SIZE;
    let height = size * LINE_HEIGHT_TO_FONT_SIZE;
    slot.align
        .anchor_size(slot.at, Vec2::new(width.max(size), height))
        .expand(LABEL_CLEARANCE_PAD_PX)
}

fn overlaps(blocked: &[Rect], candidate: Rect) -> bool {
    blocked.iter().any(|r| r.intersects(candidate))
}

fn ref_slot(natural: Pos2) -> LabelSlot {
    LabelSlot {
        at: natural,
        align: Align2::CENTER_BOTTOM,
    }
}

fn val_slot(natural: Pos2) -> LabelSlot {
    LabelSlot {
        at: natural,
        align: Align2::CENTER_TOP,
    }
}

fn reference_candidates(draft: &PartLabelDraft, zoom: f32) -> Vec<Pos2> {
    let n = draft.ref_natural;
    let rect = label_rect(
        &draft.reference,
        ref_slot(n),
        TextRole::BoardReference,
        zoom,
    );
    let dx = rect.width().max(MIN_HORIZONTAL_NUDGE_PX);
    let dy = rect.height().max(MIN_VERTICAL_NUDGE_PX);
    vec![
        n,
        n - Vec2::new(0.0, dy),
        n - Vec2::new(0.0, dy * 2.0),
        n - Vec2::new(dx, 0.0),
        n + Vec2::new(dx, 0.0),
        n - Vec2::new(dx, dy),
        n + Vec2::new(dx, dy),
        n - Vec2::new(dx, dy * 2.0),
        n + Vec2::new(dx, dy * 2.0),
    ]
}

fn value_candidates(draft: &PartLabelDraft, zoom: f32) -> Vec<Pos2> {
    let n = draft.val_natural;
    let rect = label_rect(&draft.value, val_slot(n), TextRole::BoardValue, zoom);
    let dx = rect.width().max(MIN_HORIZONTAL_NUDGE_PX);
    let dy = rect.height().max(MIN_VERTICAL_NUDGE_PX);
    vec![
        n,
        n - Vec2::new(dx, 0.0),
        n + Vec2::new(dx, 0.0),
        n + Vec2::new(0.0, dy),
        n + Vec2::new(0.0, dy * 2.0),
        n - Vec2::new(dx, 0.0) + Vec2::new(0.0, dy),
        n + Vec2::new(dx, 0.0) + Vec2::new(0.0, dy),
    ]
}

/// Lay out reference and value labels for every part in `drafts`.
///
/// `painted_pad_rects` must list every pad rectangle currently painted on the canvas,
/// including pads on parts whose labels are hidden.
pub(crate) fn layout_part_labels(
    drafts: &[PartLabelDraft],
    painted_pad_rects: &[Rect],
    zoom: f32,
    canvas: Rect,
) -> Vec<PartLabelPlan> {
    let mut blocked: Vec<Rect> = Vec::new();
    let mut references: Vec<LabelSlot> = Vec::with_capacity(drafts.len());

    for draft in drafts {
        let mut reference = ref_slot(draft.ref_natural);
        let mut ref_rect = label_rect(
            &draft.reference,
            reference,
            TextRole::BoardReference,
            zoom,
        );
        for at in reference_candidates(draft, zoom) {
            let slot = ref_slot(at);
            let rect = label_rect(
                &draft.reference,
                slot,
                TextRole::BoardReference,
                zoom,
            );
            if canvas.intersects(rect)
                && !overlaps(&blocked, rect)
                && !overlaps(painted_pad_rects, rect)
            {
                reference = slot;
                ref_rect = rect;
                break;
            }
        }
        blocked.push(ref_rect);
        references.push(reference);
    }

    let mut out = Vec::with_capacity(drafts.len());
    for (draft, reference) in drafts.iter().zip(references) {
        let mut value = None;
        if !draft.value.is_empty() {
            for at in value_candidates(draft, zoom) {
                let slot = val_slot(at);
                let rect = label_rect(&draft.value, slot, TextRole::BoardValue, zoom);
                if canvas.intersects(rect)
                    && !overlaps(&blocked, rect)
                    && !overlaps(painted_pad_rects, rect)
                {
                    value = Some(slot);
                    blocked.push(rect);
                    break;
                }
            }
        }
        out.push(PartLabelPlan { reference, value });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_canvas() -> Rect {
        Rect::from_min_max(Pos2::ZERO, Pos2::new(2000.0, 2000.0))
    }

    fn pads_from_drafts(drafts: &[PartLabelDraft]) -> Vec<Rect> {
        drafts
            .iter()
            .flat_map(|draft| draft.pad_rects.iter().copied())
            .collect()
    }

    fn draft(reference: &str, value: &str, x: f32, gap: f32, pad: Option<Rect>) -> PartLabelDraft {
        PartLabelDraft {
            reference: reference.into(),
            value: value.into(),
            ref_natural: Pos2::new(x, 100.0 - gap),
            val_natural: Pos2::new(x, 100.0 + gap),
            pad_rects: pad.into_iter().collect(),
        }
    }

    #[test]
    fn edge_gap_grows_when_zoomed_in() {
        let near = edge_gap_px(12.0);
        let far = edge_gap_px(6.0);
        assert!(near > far, "gap tracks zoom: {near} vs {far}");
    }

    #[test]
    fn isolated_part_keeps_natural_label_anchors() {
        let gap = edge_gap_px(10.0);
        let pad = Rect::from_center_size(Pos2::new(50.0, 100.0), Vec2::new(20.0, 10.0));
        let drafts = vec![draft("R1", "1k", 50.0, gap, Some(pad))];
        let pads = pads_from_drafts(&drafts);
        let plans = layout_part_labels(&drafts, &pads, 10.0, test_canvas());
        assert_eq!(
            plans[0].reference.at, drafts[0].ref_natural,
            "an isolated reference stays on its anchor"
        );
        let value = plans[0]
            .value
            .expect("an isolated value paints when pads leave room");
        assert_eq!(
            value.at, drafts[0].val_natural,
            "an isolated value stays on its anchor"
        );
    }

    #[test]
    fn dense_references_shift_apart_without_overlap() {
        let gap = edge_gap_px(10.0);
        let pads = Rect::from_center_size(Pos2::new(50.0, 100.0), Vec2::new(20.0, 10.0));
        let drafts = vec![
            draft("R1", "1k", 45.0, gap, Some(pads)),
            draft("R2", "2k", 55.0, gap, Some(pads)),
        ];
        let pads = pads_from_drafts(&drafts);
        let plans = layout_part_labels(&drafts, &pads, 10.0, test_canvas());
        let mut rects = Vec::new();
        for (draft, plan) in drafts.iter().zip(&plans) {
            rects.push(label_rect(
                &draft.reference,
                plan.reference,
                TextRole::BoardReference,
                10.0,
            ));
        }
        for i in 0..rects.len() {
            for j in (i + 1)..rects.len() {
                assert!(
                    !rects[i].intersects(rects[j]),
                    "references {i} and {j} overlap: {:?} vs {:?}",
                    rects[i],
                    rects[j]
                );
            }
        }
    }

    #[test]
    fn references_stay_off_neighbour_pads() {
        let gap = edge_gap_px(10.0);
        let pad_a = Rect::from_center_size(Pos2::new(45.0, 100.0), Vec2::new(20.0, 10.0));
        let pad_b = Rect::from_center_size(Pos2::new(55.0, 100.0), Vec2::new(20.0, 10.0));
        let drafts = vec![
            draft("R1", "1k", 45.0, gap, Some(pad_a)),
            draft("R2", "2k", 55.0, gap, Some(pad_b)),
        ];
        let pads = pads_from_drafts(&drafts);
        let plans = layout_part_labels(&drafts, &pads, 10.0, test_canvas());
        let all_pads = [pad_a, pad_b];
        for (draft, plan) in drafts.iter().zip(&plans) {
            let rect = label_rect(
                &draft.reference,
                plan.reference,
                TextRole::BoardReference,
                10.0,
            );
            for pad in all_pads {
                assert!(
                    !rect.intersects(pad),
                    "{} overlaps a neighbour pad: {:?} on {:?}",
                    draft.reference,
                    rect,
                    pad
                );
            }
        }
    }

    #[test]
    fn stacked_references_separate_at_high_zoom() {
        let gap = edge_gap_px(30.0);
        let pad = Rect::from_center_size(Pos2::new(80.0, 120.0), Vec2::new(24.0, 12.0));
        let drafts = vec![
            draft("R1", "1k", 80.0, gap, Some(pad)),
            draft("R2", "2k", 80.0, gap, Some(pad)),
        ];
        let pads = pads_from_drafts(&drafts);
        let plans = layout_part_labels(&drafts, &pads, 30.0, test_canvas());
        let a = label_rect(
            &drafts[0].reference,
            plans[0].reference,
            TextRole::BoardReference,
            30.0,
        );
        let b = label_rect(
            &drafts[1].reference,
            plans[1].reference,
            TextRole::BoardReference,
            30.0,
        );
        assert!(
            !a.intersects(b),
            "stacked references must nudge apart at zoom 30: {:?} vs {:?}",
            a,
            b
        );
    }

    #[test]
    fn a_colliding_value_is_left_out() {
        let tight = vec![PartLabelDraft {
            reference: "R9".into(),
            value: "long_value".into(),
            ref_natural: Pos2::new(50.0, 40.0),
            val_natural: Pos2::new(50.0, 120.0),
            pad_rects: vec![Rect::from_min_max(
                Pos2::new(30.0, 110.0),
                Pos2::new(70.0, 140.0),
            )],
        }];
        let pads = pads_from_drafts(&tight);
        let plans = layout_part_labels(&tight, &pads, 10.0, test_canvas());
        assert!(
            plans[0].value.is_none(),
            "value hides when every candidate hits a pad: {:?}",
            plans[0]
        );
    }

    #[test]
    fn later_reference_wins_over_earlier_value() {
        let gap = edge_gap_px(10.0);
        let pad = Rect::from_center_size(Pos2::new(50.0, 100.0), Vec2::new(30.0, 12.0));
        let drafts = vec![
            draft("R1", "fills_natural", 50.0, gap, Some(pad)),
            draft("R2", "2k", 50.0, gap, Some(pad)),
        ];
        let pads = pads_from_drafts(&drafts);
        let plans = layout_part_labels(&drafts, &pads, 10.0, test_canvas());
        let second_ref = label_rect(
            &drafts[1].reference,
            plans[1].reference,
            TextRole::BoardReference,
            10.0,
        );
        let first_val = plans[0]
            .value
            .map(|slot| label_rect(&drafts[0].value, slot, TextRole::BoardValue, 10.0));
        if let Some(first_val) = first_val {
            assert!(
                !second_ref.intersects(first_val),
                "references place before values so the second reference is not blocked by {:?}",
                first_val
            );
        }
    }
}