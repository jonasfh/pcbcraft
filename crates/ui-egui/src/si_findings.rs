//! Signal integrity findings in the bottom sheet: group filter, Properties
//! sections and canvas overlays for return-path and parallel-run marks.
//!
//! Context: issue #408. Small hooks from `bottom_sheet.rs`, `impedance_panel.rs`
//! and `canvas.rs`; finding rows still come from `finding_set.rs`.
//!
//! # Rules
//! - Group filter uses `pcbcraft_rules::is_signal_integrity`; severity filter is unchanged.
//! - Selecting a row highlights its net and opens Properties on a track of that net.
//! - Overlays draw only while `si_focus` matches the focused finding.
//!
//! # Dependencies
//! - crates/rules/src/si_codes.rs
//! - crates/ui-egui/src/finding_set.rs (`Row`)
//! - crates/ui-egui/src/impedance_panel.rs (impedance sections)
//!
//! # Do not
//! - Add a top-level tab or a checks page outside the bottom sheet.

use super::finding_set::Row;
use super::*;
use pcbcraft_geom::Point;
use pcbcraft_rules::is_signal_integrity;

/// Which findings the Findings tab lists by check family.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum FindingsGroup {
    #[default]
    All,
    SignalIntegrity,
}

impl FindingsGroup {
    pub(crate) fn allows(self, code: &str) -> bool {
        match self {
            Self::All => true,
            Self::SignalIntegrity => is_signal_integrity(code),
        }
    }
}

/// The finding row the sheet last sent to the board and Properties.
#[derive(Clone, Debug)]
pub(crate) struct SiFocus {
    pub code: String,
    pub net: Id,
    pub object: Id,
    pub message: String,
}

impl App {
    pub(crate) fn si_group_label(g: FindingsGroup) -> String {
        match g {
            FindingsGroup::All => t!("sheet.group_all"),
            FindingsGroup::SignalIntegrity => t!("sheet.group_si"),
        }
    }

    pub(crate) fn net_for_finding_object(&self, object: Id) -> Option<Id> {
        if self.project.nets.iter().any(|n| n.id == object) {
            return Some(object);
        }
        self.project
            .board
            .tracks
            .iter()
            .find(|t| t.id == object)
            .map(|t| t.net)
            .or_else(|| {
                self.project
                    .board
                    .vias
                    .iter()
                    .find(|v| v.id == object)
                    .map(|v| v.net)
            })
    }

    /// Focuses a signal-integrity finding on the board and in Properties.
    pub(crate) fn focus_signal_integrity_finding(&mut self, row: &Row) {
        let Some(&object) = row.objects.first() else {
            return;
        };
        let Some(net) = self.net_for_finding_object(object) else {
            return;
        };
        self.highlight_net = Some(net);
        self.si_focus = Some(SiFocus {
            code: row.code.clone(),
            net,
            object,
            message: row.message.clone(),
        });
        self.change_tab(Tab::Pcb);
        let pick = if self.project.board.tracks.iter().any(|t| t.id == object) {
            object
        } else {
            self.project
                .board
                .tracks
                .iter()
                .find(|t| t.net == net)
                .map(|t| t.id)
                .unwrap_or(object)
        };
        self.select(Some(pick));
    }

    /// Canvas marks for the focused signal-integrity finding.
    pub(crate) fn paint_si_finding_overlay(
        &self,
        painter: &egui::Painter,
        rect: egui::Rect,
        camera: super::Camera,
    ) {
        let Some(focus) = &self.si_focus else {
            return;
        };
        if self.tab != Tab::Pcb {
            return;
        }
        let accent = self.accent();
        let warn = egui::Color32::from_rgb(230, 170, 60);
        let stroke = egui::Stroke::new(2.0, accent);
        match focus.code.as_str() {
            "return_path" => {
                self.paint_return_path_overlay(painter, rect, camera, focus, stroke, warn)
            }
            "parallel_crosstalk" => {
                self.paint_parallel_run_overlay(painter, rect, camera, focus, stroke)
            }
            _ => {}
        }
    }

    fn paint_return_path_overlay(
        &self,
        painter: &egui::Painter,
        rect: egui::Rect,
        camera: super::Camera,
        focus: &SiFocus,
        stroke: egui::Stroke,
        warn: egui::Color32,
    ) {
        if let Some(at) = near_point_mm(&focus.message) {
            let p = camera.screen(at, rect);
            let size = 6.0;
            painter.line_segment(
                [p + egui::vec2(-size, -size), p + egui::vec2(size, size)],
                stroke,
            );
            painter.line_segment(
                [p + egui::vec2(-size, size), p + egui::vec2(size, -size)],
                stroke,
            );
            painter.text(
                p + egui::vec2(8.0, -8.0),
                egui::Align2::LEFT_BOTTOM,
                t!("si.overlay.gap_label"),
                egui::FontId::proportional(11.0),
                warn,
            );
        }
        if let Some(via) = self
            .project
            .board
            .vias
            .iter()
            .find(|v| v.id == focus.object)
        {
            let centre = camera.screen(via.position, rect);
            painter.circle_stroke(centre, 5.0, stroke);
            let stitch = camera.screen(Point::new(via.position.x + 1.2, via.position.y), rect);
            painter.circle_stroke(stitch, 4.0, egui::Stroke::new(1.5, warn));
            painter.text(
                stitch + egui::vec2(6.0, -4.0),
                egui::Align2::LEFT_BOTTOM,
                t!("si.overlay.stitch_label"),
                egui::FontId::proportional(11.0),
                warn,
            );
        }
    }

    fn paint_parallel_run_overlay(
        &self,
        painter: &egui::Painter,
        rect: egui::Rect,
        camera: super::Camera,
        focus: &SiFocus,
        stroke: egui::Stroke,
    ) {
        let overlap = parallel_overlap_mm(&focus.message).unwrap_or(5.0);
        let Some(track) = self
            .project
            .board
            .tracks
            .iter()
            .find(|t| t.id == focus.object)
        else {
            return;
        };
        let len = track.start.distance(track.end);
        if len < 1e-6 {
            return;
        }
        let run = overlap.min(len);
        let ux = (track.end.x - track.start.x) / len;
        let uy = (track.end.y - track.start.y) / len;
        let mid = len / 2.0;
        let t0 = mid - run / 2.0;
        let t1 = mid + run / 2.0;
        let a = Point::new(track.start.x + ux * t0, track.start.y + uy * t0);
        let b = Point::new(track.start.x + ux * t1, track.start.y + uy * t1);
        let perp = egui::vec2(-(uy as f32), ux as f32) * 4.0;
        let sa = camera.screen(a, rect);
        let sb = camera.screen(b, rect);
        painter.line_segment([sa + perp, sb + perp], stroke);
        painter.line_segment([sa - perp, sa + perp], stroke);
        painter.line_segment([sb - perp, sb + perp], stroke);
    }

    /// Mute control in Properties for the focused finding.
    pub(crate) fn si_mute_button(&mut self, ui: &mut egui::Ui) {
        let Some(row) = self.si_focus_row() else {
            return;
        };
        if ui
            .button(t!("sheet.mute"))
            .on_hover_text(t!("sheet.mute.tip"))
            .clicked()
        {
            self.mute_area(&row);
        }
    }

    fn si_focus_row(&self) -> Option<Row> {
        let f = self.si_focus.as_ref()?;
        Some(Row {
            key: "drc",
            code: f.code.clone(),
            message: f.message.clone(),
            objects: vec![f.object],
            loudness: super::finding_set::Loudness::Warning,
            footprint: None,
            hint: String::new(),
        })
    }

    /// One line listing the signal-integrity finding families when that group is on.
    pub(crate) fn si_group_kinds_line(&self, ui: &mut egui::Ui) {
        if self.sheet.group != FindingsGroup::SignalIntegrity {
            return;
        }
        ui.label(
            egui::RichText::new(t!("si.group.kinds_line"))
                .size(Self::CAPTION)
                .color(self.muted()),
        )
        .on_hover_text(t!("si.group.kinds_line.tip"));
    }
}

fn near_point_mm(message: &str) -> Option<Point> {
    let start = message.find("near (")? + 6;
    let rest = &message[start..];
    let end = rest.find(')')?;
    let parts: Vec<&str> = rest[..end].split(',').collect();
    if parts.len() != 2 {
        return None;
    }
    let x = parts[0].trim().parse().ok()?;
    let y = parts[1].trim().parse().ok()?;
    Some(Point::new(x, y))
}

fn parallel_overlap_mm(message: &str) -> Option<f64> {
    let needle = "parallel run estimate ";
    let start = message.find(needle)? + needle.len();
    let rest = &message[start..];
    let end = rest.find(" mm")?;
    rest[..end].trim().parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn near_point_parses_return_path_messages() -> Result<(), String> {
        let msg =
            "SIG: track 3 crosses a gap in the reference plane on F.Cu near (12.34, 56.78) mm";
        let p = near_point_mm(msg).ok_or("coordinates parse")?;
        assert!((p.x - 12.34).abs() < 1e-6, "x: {}", p.x);
        assert!((p.y - 56.78).abs() < 1e-6, "y: {}", p.y);
        Ok(())
    }

    #[test]
    fn signal_integrity_group_filters_codes() -> Result<(), String> {
        assert!(FindingsGroup::SignalIntegrity.allows("return_path"));
        assert!(!FindingsGroup::SignalIntegrity.allows("clearance"));
        assert!(FindingsGroup::All.allows("clearance"));
        Ok(())
    }
}
