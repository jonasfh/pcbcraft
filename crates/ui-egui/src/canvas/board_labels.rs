//! Part reference and value placement on the board canvas.
//!
//! Labels sit just outside the silk outline, scale their offset with zoom, and
//! avoid overlapping neighbours or pads. Values hide when no side stays clear.
//!
//! # Rules
//! - Reference labels keep priority; they nudge before they overlap another reference.
//! - Value labels hide rather than collide with references, values, or pads.
//!
//! # Dependencies
//! - crates/ui-egui/src/canvas/text_style.rs
//!
//! # Do not
//! - Paint text here; callers use `LabelSlot` with the board painters.
use egui::{Align2, Pos2, Rect, Vec2};

use super::text_style::{TextRole, role_font};

/// Gap between silk and label anchor, in screen points, scaled with zoom.
pub(crate) fn edge_gap_px(zoom: f32) -> f32 {
    (role_font(TextRole::BoardReference, zoom).size * 0.35).clamp(3.0, 18.0)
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

fn estimate_rect(anchor: Pos2, align: Align2, text: &str, role: TextRole, zoom: f32) -> Rect {
    let size = role_font(role, zoom).size;
    let width = text.chars().count() as f32 * size * 0.55;
    let height = size * 1.2;
    align.anchor_size(anchor, Vec2::new(width.max(size), height))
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

fn nudge(scale: f32, x: f32, y: f32) -> Vec2 {
    Vec2::new(x * scale, y * scale)
}

fn all_pad_rects(drafts: &[PartLabelDraft]) -> Vec<Rect> {
    drafts
        .iter()
        .flat_map(|draft| draft.pad_rects.iter().copied())
        .collect()
}

/// Pads padded for value clearance so a label cannot sit just below a pad it still spans.
fn value_pad_obstacles(pads: &[Rect], zoom: f32) -> Vec<Rect> {
    let margin = role_font(TextRole::BoardValue, zoom).size * 1.2;
    pads.iter().map(|pad| pad.expand(margin)).collect()
}

/// Lay out reference and value labels for every part in `drafts`.
pub(crate) fn layout_part_labels(
    drafts: &[PartLabelDraft],
    zoom: f32,
    canvas: Rect,
) -> Vec<PartLabelPlan> {
    let scale = (zoom / 10.0).clamp(0.6, 2.0);
    let pad_obstacles = all_pad_rects(drafts);
    let value_pad_obstacles = value_pad_obstacles(&pad_obstacles, zoom);
    let mut blocked: Vec<Rect> = Vec::new();
    let mut out = Vec::with_capacity(drafts.len());
    for draft in drafts {
        let ref_candidates = {
            let n = draft.ref_natural;
            let h = nudge(scale, 12.0, 0.0);
            let v = nudge(scale, 0.0, 10.0);
            [n, n - v, n - v * 2.0, n - h, n + h, n - h - v, n + h - v]
        };
        let mut reference = ref_slot(draft.ref_natural);
        let mut ref_rect = estimate_rect(
            reference.at,
            reference.align,
            &draft.reference,
            TextRole::BoardReference,
            zoom,
        )
        .expand(1.0);
        for at in ref_candidates {
            let slot = ref_slot(at);
            let rect = estimate_rect(
                slot.at,
                slot.align,
                &draft.reference,
                TextRole::BoardReference,
                zoom,
            )
            .expand(1.0);
            if canvas.intersects(rect)
                && !overlaps(&blocked, rect)
                && !overlaps(&pad_obstacles, rect)
            {
                reference = slot;
                ref_rect = rect;
                break;
            }
        }
        blocked.push(ref_rect);

        let val_candidates = {
            let n = draft.val_natural;
            let h = nudge(scale, 14.0, 0.0);
            let v = nudge(scale, 0.0, 12.0);
            [n, n - h, n + h, n + v, n + v * 2.0, n - h + v, n + h + v]
        };
        let mut value = None;
        for at in val_candidates {
            let slot = val_slot(at);
            let rect = estimate_rect(
                slot.at,
                slot.align,
                &draft.value,
                TextRole::BoardValue,
                zoom,
            )
            .expand(1.0);
            if draft.value.is_empty() {
                break;
            }
            if canvas.intersects(rect)
                && !overlaps(&blocked, rect)
                && !overlaps(&value_pad_obstacles, rect)
            {
                value = Some(slot);
                blocked.push(rect);
                break;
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
    fn dense_references_shift_apart_without_overlap() {
        let gap = edge_gap_px(10.0);
        let pads = Rect::from_center_size(Pos2::new(50.0, 100.0), Vec2::new(20.0, 10.0));
        let drafts = vec![
            draft("R1", "1k", 45.0, gap, Some(pads)),
            draft("R2", "2k", 55.0, gap, Some(pads)),
        ];
        let plans = layout_part_labels(&drafts, 10.0, test_canvas());
        let mut rects = Vec::new();
        for (draft, plan) in drafts.iter().zip(&plans) {
            rects.push(estimate_rect(
                plan.reference.at,
                plan.reference.align,
                &draft.reference,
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
        let plans = layout_part_labels(&drafts, 10.0, test_canvas());
        let pads = [pad_a, pad_b];
        for (draft, plan) in drafts.iter().zip(&plans) {
            let rect = estimate_rect(
                plan.reference.at,
                plan.reference.align,
                &draft.reference,
                TextRole::BoardReference,
                10.0,
            );
            for pad in pads {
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
        let plans = layout_part_labels(&tight, 10.0, test_canvas());
        assert!(
            plans[0].value.is_none(),
            "value hides when it would sit on a pad: {:?}",
            plans[0]
        );
    }
}
