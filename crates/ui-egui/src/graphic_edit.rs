//! Properties and rotation for board silk and mask graphics drawn on the layout.
//!
//! Context: free board graphics could be picked and moved, but the tree named
//! them by shape kind only and Properties showed read-only rows. This file adds
//! editable words, stroke or text size, top or bottom fabrication side, and
//! ties the R shortcut to `graphic.rotate`.
//! Local rules: every change is an engine command; drafts live in egui memory
//! until a field commits.
//!
//! # Dependencies
//! - crates/engine/src/lib.rs for `graphic.set` and `graphic.rotate`
//! - crates/ui-egui/src/properties.rs (calls [`App::graphic_controls`])
//!
//! # Do not
//! - Edit schematic sheet graphics here; board fabrication sublayers only.

use super::*;
use crate::a11y::Named;
use crate::ui_kit::{
    button::{Size, secondary_button},
    form_row::{FormWidth, form_row},
    number_field::{NumberSpec, number_field},
    section::section,
    segmented::{Segment, SegmentedStyle, segmented_styled},
};
use pcbcraft_doc::{GRAPHIC_SUBLAYERS, Graphic};

fn board_fabrication_graphic(project: &Project, id: Id) -> Option<Graphic> {
    project
        .graphics
        .iter()
        .find(|g| {
            g.id == id && g.layer == "board" && GRAPHIC_SUBLAYERS.contains(&g.sublayer.as_str())
        })
        .cloned()
}

fn graphic_side_index(sublayer: &str) -> usize {
    if sublayer.starts_with('B') { 1 } else { 0 }
}

fn flipped_sublayer(sublayer: &str, front: bool) -> Option<&'static str> {
    match sublayer {
        "F.SilkS" | "B.SilkS" => {
            if front {
                Some("F.SilkS")
            } else {
                Some("B.SilkS")
            }
        }
        "F.Mask" | "B.Mask" => {
            if front {
                Some("F.Mask")
            } else {
                Some("B.Mask")
            }
        }
        _ => None,
    }
}

impl App {
    /// Properties for a selected board silk or mask graphic.
    ///
    /// # Rules
    /// - Text commits on Enter or when the field loses focus as `graphic.set`.
    /// - Width or text size commits on change as `graphic.set`.
    /// - Side is one `graphic.set` per pick on the top or bottom control.
    ///
    /// # Dependencies
    /// - crates/engine/src/lib.rs for `graphic.set`
    ///
    /// # Do not
    /// - Run a command while typing; only on commit.
    pub(crate) fn graphic_controls(&mut self, ui: &mut egui::Ui, id: Id) {
        let Some(graphic) = board_fabrication_graphic(&self.project, id) else {
            return;
        };
        let is_text = graphic.shape == "text";
        let width_label = if is_text {
            t!("library.graphic.text_size")
        } else {
            t!("library.graphic.stroke")
        };
        let width_tip = if is_text {
            t!("props.graphic.text_size.tip")
        } else {
            t!("props.graphic.width.tip")
        };
        let mut width = graphic.width;
        let mut width_changed = false;
        let mut side_pick = graphic_side_index(&graphic.sublayer);
        let text_key = egui::Id::new(("graphic-text-draft", id));
        let mut text_commit: Option<String> = None;
        section(
            ui,
            "board-graphic",
            &t!("props.graphic"),
            &t!("props.graphic.tip"),
            |ui| {
                if is_text {
                    let mut text: String = ui
                        .data(|d| d.get_temp(text_key))
                        .unwrap_or_else(|| graphic.text.clone());
                    form_row(ui, FormWidth::Aside, &t!("props.value"), None, None, |ui| {
                        let r = ui
                            .add(crate::targets::text_field(&mut text).desired_width(140.0))
                            .on_hover_text(t!("props.graphic.text.tip"))
                            .named(&t!("props.value"));
                        if r.changed() {
                            ui.data_mut(|d| d.insert_temp(text_key, text.clone()));
                        }
                        if r.lost_focus() {
                            ui.data_mut(|d| d.remove::<String>(text_key));
                            text_commit = Some(text.trim().to_owned());
                        } else if !r.has_focus() && !r.changed() {
                            ui.data_mut(|d| d.remove::<String>(text_key));
                        }
                    });
                }
                let spec = NumberSpec {
                    width: 110.0,
                    min: 0.01,
                    max: 1000.0,
                    ..NumberSpec::default()
                };
                width_changed = form_row(ui, FormWidth::Aside, &width_label, None, None, |ui| {
                    number_field(
                        ui,
                        "prop-graphic-width",
                        &mut width,
                        &spec,
                        "Graphic width",
                        &width_tip,
                    )
                    .changed()
                });
                let side_label = t!("props.side");
                let on_mask = graphic.sublayer.ends_with("Mask");
                let items = if on_mask {
                    [
                        Segment::text(&t!("tree.layer.top_mask"), &t!("props.side_top.tip")),
                        Segment::text(&t!("tree.layer.bottom_mask"), &t!("props.side_bottom.tip")),
                    ]
                } else {
                    [
                        Segment::text(&t!("tree.layer.top_silk"), &t!("props.side_top.tip")),
                        Segment::text(&t!("tree.layer.bottom_silk"), &t!("props.side_bottom.tip")),
                    ]
                };
                form_row(ui, FormWidth::Aside, &side_label, None, None, |ui| {
                    segmented_styled(
                        ui,
                        "graphic-side",
                        &mut side_pick,
                        &items,
                        SegmentedStyle {
                            group_name: Some(&side_label),
                            ..Default::default()
                        },
                    );
                });
                ui.horizontal(|ui| {
                    if secondary_button(
                        ui,
                        None,
                        &t!("board.inspector.rotate_90_r"),
                        &command_tip("graphic.rotate"),
                        Size::Normal,
                        true,
                    )
                    .clicked()
                    {
                        self.rotate_graphic(id);
                    }
                });
            },
        );
        if let Some(text) = text_commit
            && !text.is_empty()
            && text != graphic.text
        {
            self.run("graphic.set", json!({"id": id, "text": text}));
        }
        if width_changed && width.is_finite() && width > 0.0 && (width - graphic.width).abs() > 1e-9
        {
            self.run("graphic.set", json!({"id": id, "width": width}));
        }
        let want_front = side_pick == 0;
        if let Some(next) = flipped_sublayer(&graphic.sublayer, want_front)
            && next != graphic.sublayer.as_str()
        {
            self.run("graphic.set", json!({"id": id, "sublayer": next}));
        }
    }

    /// Turn one selected graphic ninety degrees when R does not apply to a part.
    pub(crate) fn rotate_graphic(&mut self, id: Id) {
        if board_fabrication_graphic(&self.project, id).is_some()
            || self
                .project
                .graphics
                .iter()
                .any(|g| g.id == id && g.layer == "schematic")
        {
            self.run("graphic.rotate", json!({"id": id, "degrees": 90.0}));
        }
    }
}
