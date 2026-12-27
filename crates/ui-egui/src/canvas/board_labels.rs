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
//! - crates/doc/src/lib.rs (`Id`, `Layer`)
//!
//! # Do not
//! - Paint text here; callers use `LabelSlot` with the board painters.
use egui::{Align2, Pos2, Rect, Vec2};
use pcbcraft_doc::{Id, Layer};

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
    pub footprint_id: Id,
    pub mount_side: Layer,
    pub reference: String,
    pub value: String,
    pub ref_natural: Pos2,
    pub val_natural: Pos2,
}

fn label_rect(text: &str, slot: LabelSlot, role: TextRole, zoom: f32) -> Rect {
    let size = role_font(role, zoom).size;
    let width = text.chars().count() as f32 * size * CHAR_WIDTH_TO_FONT_SIZE;
    let height = size * LINE_HEIGHT_TO_FONT_SIZE;
    slot.align
        .anchor_size(slot.at, Vec2::new(width.max(size), height))
        .expand(LABEL_CLEARANCE_PAD_PX)
}

fn overlaps_same_side(blocked: &[(Layer, Rect)], side: Layer, candidate: Rect) -> bool {
    blocked
        .iter()
        .any(|(layer, rect)| *layer == side && rect.intersects(candidate))
}

fn overlaps_other_pads(
    footprint_pads: &[(Id, Layer, Vec<Rect>)],
    self_id: Id,
    side: Layer,
    candidate: Rect,
) -> bool {
    footprint_pads.iter().any(|(fid, layer, rects)| {
        *fid != self_id && *layer == side && rects.iter().any(|r| r.intersects(candidate))
    })
}

fn overlaps_own_pads(
    footprint_pads: &[(Id, Layer, Vec<Rect>)],
    self_id: Id,
    candidate: Rect,
) -> bool {
    footprint_pads
        .iter()
        .any(|(fid, _, rects)| *fid == self_id && rects.iter().any(|r| r.intersects(candidate)))
}

fn slot_clear(
    draft: &PartLabelDraft,
    footprint_pads: &[(Id, Layer, Vec<Rect>)],
    blocked: &[(Layer, Rect)],
    rect: Rect,
) -> bool {
    !overlaps_same_side(blocked, draft.mount_side, rect)
        && !overlaps_other_pads(footprint_pads, draft.footprint_id, draft.mount_side, rect)
        && !overlaps_own_pads(footprint_pads, draft.footprint_id, rect)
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
pub(crate) fn layout_part_labels(
    drafts: &[PartLabelDraft],
    footprint_pads: &[(Id, Layer, Vec<Rect>)],
    zoom: f32,
) -> Vec<PartLabelPlan> {
    let mut blocked: Vec<(Layer, Rect)> = Vec::new();
    let mut references: Vec<LabelSlot> = Vec::with_capacity(drafts.len());

    for draft in drafts {
        let mut reference = ref_slot(draft.ref_natural);
        let mut ref_rect = label_rect(&draft.reference, reference, TextRole::BoardReference, zoom);
        for at in reference_candidates(draft, zoom) {
            let slot = ref_slot(at);
            let rect = label_rect(&draft.reference, slot, TextRole::BoardReference, zoom);
            if slot_clear(draft, footprint_pads, &blocked, rect) {
                reference = slot;
                ref_rect = rect;
                break;
            }
        }
        blocked.push((draft.mount_side, ref_rect));
        references.push(reference);
    }

    let mut out = Vec::with_capacity(drafts.len());
    for (draft, reference) in drafts.iter().zip(references) {
        let mut value = None;
        if !draft.value.is_empty() {
            for at in value_candidates(draft, zoom) {
                let slot = val_slot(at);
                let rect = label_rect(&draft.value, slot, TextRole::BoardValue, zoom);
                if slot_clear(draft, footprint_pads, &blocked, rect) {
                    value = Some(slot);
                    blocked.push((draft.mount_side, rect));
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

    const SIDE: Layer = Layer::Front;

    fn pads(entries: &[(Id, Vec<Rect>)]) -> Vec<(Id, Layer, Vec<Rect>)> {
        entries
            .iter()
            .map(|(id, rects)| (*id, SIDE, rects.clone()))
            .collect()
    }

    fn draft(footprint_id: Id, reference: &str, value: &str, x: f32, gap: f32) -> PartLabelDraft {
        PartLabelDraft {
            footprint_id,
            mount_side: SIDE,
            reference: reference.into(),
            value: value.into(),
            ref_natural: Pos2::new(x, 100.0 - gap),
            val_natural: Pos2::new(x, 100.0 + gap),
        }
    }

    #[test]
    fn edge_gap_grows_when_zoomed_in() {
        let near = edge_gap_px(12.0);
        let far = edge_gap_px(6.0);
        assert!(near > far, "gap tracks zoom: {near} vs {far}");
    }

    #[test]
    fn isolated_part_keeps_natural_label_anchors() -> Result<(), String> {
        let gap = edge_gap_px(10.0);
        let drafts = vec![draft(1, "R1", "1k", 50.0, gap)];
        let footprint_pads = pads(&[(
            1,
            vec![Rect::from_center_size(
                Pos2::new(50.0, 100.0),
                Vec2::new(12.0, 6.0),
            )],
        )]);
        let plans = layout_part_labels(&drafts, &footprint_pads, 10.0);
        assert_eq!(
            plans[0].reference.at, drafts[0].ref_natural,
            "an isolated reference stays on its anchor"
        );
        let value = plans[0]
            .value
            .ok_or_else(|| "an isolated value paints when pads leave room".to_owned())?;
        assert_eq!(
            value.at, drafts[0].val_natural,
            "an isolated value stays on its anchor"
        );
        Ok(())
    }

    #[test]
    fn dense_references_shift_apart_without_overlap() {
        let gap = edge_gap_px(10.0);
        let drafts = vec![
            draft(1, "R1", "1k", 45.0, gap),
            draft(2, "R2", "2k", 55.0, gap),
        ];
        let footprint_pads = pads(&[(1, vec![]), (2, vec![])]);
        let plans = layout_part_labels(&drafts, &footprint_pads, 10.0);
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
            draft(1, "R1", "1k", 45.0, gap),
            draft(2, "R2", "2k", 55.0, gap),
        ];
        let footprint_pads = pads(&[(1, vec![pad_a]), (2, vec![pad_b])]);
        let plans = layout_part_labels(&drafts, &footprint_pads, 10.0);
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
        let neighbour_pad = Rect::from_center_size(Pos2::new(80.0, 120.0), Vec2::new(24.0, 12.0));
        let drafts = vec![
            draft(1, "R1", "1k", 80.0, gap),
            draft(2, "R2", "2k", 80.0, gap),
        ];
        let footprint_pads = pads(&[(1, vec![]), (2, vec![neighbour_pad])]);
        let plans = layout_part_labels(&drafts, &footprint_pads, 30.0);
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
    fn a_colliding_value_is_left_out() -> Result<(), String> {
        let pad_block = Rect::from_min_max(Pos2::new(-500.0, 100.0), Pos2::new(500.0, 500.0));
        let tight = vec![PartLabelDraft {
            footprint_id: 9,
            mount_side: SIDE,
            reference: "R9".into(),
            value: "long_value".into(),
            ref_natural: Pos2::new(50.0, 40.0),
            val_natural: Pos2::new(50.0, 120.0),
        }];
        let footprint_pads = pads(&[(9, vec![pad_block])]);
        let plans = layout_part_labels(&tight, &footprint_pads, 10.0);
        assert!(
            plans[0].value.is_none(),
            "value hides when every candidate hits a pad: {:?}",
            plans[0]
        );
        Ok(())
    }

    #[test]
    fn nudged_reference_stays_off_own_pads() -> Result<(), String> {
        let gap = edge_gap_px(10.0);
        let own_pad = Rect::from_min_max(Pos2::new(35.0, 98.0), Pos2::new(75.0, 130.0));
        let blocker = PartLabelDraft {
            footprint_id: 1,
            mount_side: SIDE,
            reference: "WIDE_BLOCK".into(),
            value: String::new(),
            ref_natural: Pos2::new(50.0, 100.0 - gap),
            val_natural: Pos2::new(50.0, 100.0 + gap),
        };
        let target = PartLabelDraft {
            footprint_id: 2,
            mount_side: SIDE,
            reference: "R2".into(),
            value: String::new(),
            ref_natural: Pos2::new(50.0, 100.0 - gap),
            val_natural: Pos2::new(50.0, 100.0 + gap),
        };
        let drafts = vec![blocker, target];
        let footprint_pads = pads(&[(1, vec![]), (2, vec![own_pad])]);
        let plans = layout_part_labels(&drafts, &footprint_pads, 10.0);
        let rect = label_rect(
            &drafts[1].reference,
            plans[1].reference,
            TextRole::BoardReference,
            10.0,
        );
        let down_right = Pos2::new(
            drafts[1].ref_natural.x + rect.width().max(MIN_HORIZONTAL_NUDGE_PX),
            drafts[1].ref_natural.y + rect.height().max(MIN_VERTICAL_NUDGE_PX),
        );
        assert_ne!(
            plans[1].reference.at, down_right,
            "layout must reject the down-right slot that sits on the footprint pads"
        );
        assert!(
            !rect.intersects(own_pad),
            "a nudged reference must not land on its own pads: {:?} on {:?}",
            rect,
            own_pad
        );
        Ok(())
    }

    #[test]
    fn later_reference_wins_over_earlier_value() -> Result<(), String> {
        let gap = edge_gap_px(10.0);
        let drafts = vec![
            draft(1, "R1", "MMMMMMMMMM", 40.0, gap),
            draft(2, "R2", "2k", 59.0, gap),
        ];
        let footprint_pads = pads(&[(1, vec![]), (2, vec![])]);
        let plans = layout_part_labels(&drafts, &footprint_pads, 10.0);
        assert_eq!(
            plans[0].reference.at, drafts[0].ref_natural,
            "the first reference keeps its anchor when references do not overlap"
        );
        assert_eq!(
            plans[1].reference.at, drafts[1].ref_natural,
            "references place before values so the second reference keeps its anchor"
        );
        let first_val = label_rect(
            &drafts[0].value,
            plans[0]
                .value
                .ok_or_else(|| "the wide first value paints after both references".to_owned())?,
            TextRole::BoardValue,
            10.0,
        );
        let second_ref = label_rect(
            &drafts[1].reference,
            plans[1].reference,
            TextRole::BoardReference,
            10.0,
        );
        assert!(
            !second_ref.intersects(first_val),
            "the second reference must not sit on the first value: {:?} vs {:?}",
            second_ref,
            first_val
        );
        let natural_val = label_rect(
            &drafts[0].value,
            val_slot(drafts[0].val_natural),
            TextRole::BoardValue,
            10.0,
        );
        assert!(
            natural_val.intersects(second_ref),
            "the natural value slot would overlap the second reference without reference-first ordering"
        );
        Ok(())
    }
}
