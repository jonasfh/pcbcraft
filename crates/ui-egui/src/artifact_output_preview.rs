//! In-app preview of a selected artifact: plot geometry on the Layout canvas and
//! text outputs in Manufacture.
//!
//! Context: issue #65. Read-only `artifact.generate` feeds `plot_read` or a text pane.
//!
//! # Rules
//! - Preview never writes files; regeneration stays on the Outputs row buttons.
//! - Plot preview is skipped when generation fails or the kind is not textual or Gerber.
//!
//! # Dependencies
//! - crates/engine/src/lib.rs (`artifact.generate`)
//! - crates/io/src/plot_read.rs (`parse_gerber_layer`)
//! - crates/ui-egui/src/plot_viewer.rs
//!
//! # Do not
//! - Parse plot files from disk here; generation is the single source.
use super::*;
use crate::selection::Selection;
use egui::{Color32, Pos2, Stroke};
use pcbcraft_doc::Artifact;
use pcbcraft_io::{PlotLayer, PlotPackage, parse_gerber_layer};
use serde_json::{Value, json};

/// RGB for plot preview strokes on the Layout canvas (tests may count these marks).
pub(crate) const PLOT_PREVIEW_RGB: [u8; 3] = [230, 120, 40];

fn plot_kind(kind: &str) -> bool {
    matches!(
        kind,
        "copper_plot"
            | "mask_plot"
            | "silk_plot"
            | "paste_plot"
            | "profile_plot"
            | "conformal_coat_plot"
    )
}

fn text_kind(kind: &str) -> bool {
    matches!(
        kind,
        "bom" | "placement" | "placement_job" | "placement_yy1" | "drill_map"
    )
}

fn record<'a>(app: &'a App, rest: &str) -> Option<&'a Artifact> {
    crate::artifact_rows::record(&app.project, rest)
}

fn generated_text(app: &App, id: Id) -> Option<String> {
    let body = app.session.lock().ok().and_then(|s| {
        s.query("artifact.generate", json!({"id": id}), Some(app.revision))
            .ok()
    })?;
    let result = body.get("result")?;
    if let Some(files) = result.get("files").and_then(Value::as_array) {
        let first = files.first()?;
        let encoding = first.get("encoding")?.as_str()?;
        let payload = first.get("payload")?.as_str()?;
        return match encoding {
            "text" => Some(payload.to_owned()),
            "base64" => base64_decode(payload),
            _ => None,
        };
    }
    let encoding = result.get("encoding")?.as_str()?;
    let payload = result.get("payload")?.as_str()?;
    match encoding {
        "text" => Some(payload.to_owned()),
        "base64" => base64_decode(payload),
        _ => None,
    }
}

fn base64_decode(payload: &str) -> Option<String> {
    use base64::Engine as _;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(payload)
        .ok()?;
    String::from_utf8(bytes).ok()
}

fn parse_plot_layer(artifact: &Artifact, text: &str) -> Option<PlotLayer> {
    parse_gerber_layer(text, &artifact.path).ok()
}

impl App {
    /// Refreshes cached preview data when the selection or revision changes.
    pub(crate) fn refresh_artifact_preview(&mut self) {
        let Selection::Artifact(rest) = &self.subject else {
            self.artifact_preview_key = None;
            self.artifact_preview_layer = None;
            self.artifact_preview_text = None;
            return;
        };
        let Some(artifact) = record(self, rest).cloned() else {
            self.artifact_preview_key = None;
            self.artifact_preview_layer = None;
            self.artifact_preview_text = None;
            return;
        };
        let key = (self.revision, artifact.id);
        if self.artifact_preview_key == Some(key) {
            return;
        }
        self.artifact_preview_key = Some(key);
        self.artifact_preview_layer = None;
        self.artifact_preview_text = None;
        let Some(text) = generated_text(self, artifact.id) else {
            return;
        };
        if text_kind(&artifact.kind) {
            self.artifact_preview_text = Some(text);
            return;
        }
        if plot_kind(&artifact.kind) {
            self.artifact_preview_layer = parse_plot_layer(&artifact, &text);
        }
    }

    /// Fills the plot viewer from the selected plot artifact, when Manufacture is open.
    pub(crate) fn sync_artifact_plot_preview(&mut self) {
        self.refresh_artifact_preview();
        let Some(layer) = self.artifact_preview_layer.clone() else {
            return;
        };
        self.plot_viewer.hidden_layers.clear();
        self.plot_viewer.measure_pts.clear();
        self.plot_viewer.needs_fit = true;
        self.plot_viewer.hint_banner = None;
        self.plot_viewer.package = Some(PlotPackage {
            layers: vec![layer],
            drill_tools: Vec::new(),
            drill_hits: Vec::new(),
            hints: Vec::new(),
        });
    }

    /// Scrollable text preview of the selected text artifact in Manufacture.
    pub(crate) fn artifact_text_preview_ui(&mut self, ui: &mut egui::Ui) {
        let Selection::Artifact(rest) = &self.subject else {
            return;
        };
        let Some(artifact) = record(self, rest).cloned() else {
            return;
        };
        self.refresh_artifact_preview();
        let Some(text) = self.artifact_preview_text.as_ref() else {
            ui.label(t!("artifact.preview.failed"));
            return;
        };
        ui.label(egui::RichText::new(t!("artifact.preview.title")).strong());
        ui.label(
            egui::RichText::new(t!("artifact.preview.title.tip"))
                .font(crate::fonts::Role::Caption.font())
                .color(self.muted()),
        );
        ui.add_space(4.0);
        egui::ScrollArea::vertical()
            .max_height(220.0)
            .show(ui, |ui| {
                ui.add(egui::Label::new(crate::fonts::text(crate::fonts::Role::Mono, text)).wrap())
                    .named(&t!("artifact.preview.body"))
                    .on_hover_text(t!("artifact.preview.body.tip"));
            });
        ui.add_space(8.0);
    }

    /// Plot flashes and strokes for the selected plot artifact on the Layout canvas.
    pub(crate) fn paint_artifact_preview_overlay(
        &self,
        painter: &egui::Painter,
        rect: egui::Rect,
        camera: super::Camera,
    ) {
        if self.tab != Tab::Pcb {
            return;
        }
        let Selection::Artifact(rest) = &self.subject else {
            return;
        };
        let Some(artifact) = record(self, rest) else {
            return;
        };
        let Some(layer) = self.artifact_preview_layer.as_ref() else {
            return;
        };
        let color = Color32::from_rgb(
            PLOT_PREVIEW_RGB[0],
            PLOT_PREVIEW_RGB[1],
            PLOT_PREVIEW_RGB[2],
        );
        let stroke_w = (0.12 * camera.zoom).clamp(0.8, 4.0);
        for stroke in &layer.strokes {
            if stroke.points.len() < 2 {
                continue;
            }
            let pts: Vec<Pos2> = stroke
                .points
                .iter()
                .map(|(x, y)| camera.screen(pcbcraft_geom::Point::new(*x, *y), rect))
                .collect();
            for pair in pts.windows(2) {
                painter.line_segment([pair[0], pair[1]], Stroke::new(stroke_w, color));
            }
        }
        for flash in &layer.flashes {
            let center = camera.screen(pcbcraft_geom::Point::new(flash.x_mm, flash.y_mm), rect);
            let r = (0.18 * camera.zoom).clamp(2.0, 14.0);
            painter.circle_filled(center, r, color);
        }
    }
}
