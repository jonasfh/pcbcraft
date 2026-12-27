//! Apply protocol template: pick a bus profile for selected nets, tune limits, and
//! review required companion parts before one undo step applies the profile.
//!
//! Context: issue #410. Open from a net row in the Layers tree. The preview uses
//! `Session::profile_preview`; Apply runs `rules.profile_apply` with `nets_override`.
//!
//! # Dependencies
//! - crates/engine/src/profiles.rs (`BUILT_INS`, `profile_apply` via `App::run`)
//! - crates/ui-egui/src/ui_kit/dialog.rs
//! - crates/rules/src/companion.rs (`companion_findings`)
//!
//! # Do not
//! - Open from programmatic command paths.
use crate::a11y::Named;
use crate::ui_kit::button::{self, Size};
use crate::ui_kit::chip::{self, BadgeKind};
use crate::ui_kit::dialog::{self, Dialog, Outcome};
use crate::ui_kit::segmented::{Segment, segmented};
use crate::ui_kit::select::select;
use crate::{App, fonts, number_entry, theme};
use pcbcraft_engine::profiles::BUILT_INS;
use pcbcraft_io::interface_profile_from_toml;
use pcbcraft_text::t;
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// One template choice in the segmented control.
struct TemplateChoice {
    profile_id: &'static str,
    label_key: &'static str,
    tip_key: &'static str,
}

const TEMPLATES: [TemplateChoice; 5] = [
    TemplateChoice {
        profile_id: "usb2",
        label_key: "rules.protocol.template.usb_hs",
        tip_key: "rules.protocol.template.usb_hs.tip",
    },
    TemplateChoice {
        profile_id: "usb2",
        label_key: "rules.protocol.template.usb_fs",
        tip_key: "rules.protocol.template.usb_fs.tip",
    },
    TemplateChoice {
        profile_id: "spi",
        label_key: "rules.protocol.template.spi",
        tip_key: "rules.protocol.template.spi.tip",
    },
    TemplateChoice {
        profile_id: "i2c",
        label_key: "rules.protocol.template.i2c",
        tip_key: "rules.protocol.template.i2c.tip",
    },
    TemplateChoice {
        profile_id: "can",
        label_key: "rules.protocol.template.can",
        tip_key: "rules.protocol.template.can.tip",
    },
];

const PLANE_KEYS: [&str; 3] = [
    "rules.protocol.plane.required",
    "rules.protocol.plane.recommended",
    "rules.protocol.plane.optional",
];

/// Editable limits shown in the dialog; loaded from the profile bus and pair tables.
#[derive(Clone, Debug)]
pub(crate) struct LimitsDraft {
    /// Target differential impedance in ohms.
    pub impedance_ohm: f64,
    /// Skew limit from the profile TOML when present; omitted on apply when `None` and still 0.
    pub skew_from_profile: Option<f64>,
    /// Skew budget in picoseconds.
    pub skew_ps: f64,
    /// Maximum stub length in millimetres.
    pub stub_mm: f64,
    /// Maximum via count on routed nets.
    pub max_vias: u32,
    /// Index into the reference-plane select (required, recommended, optional).
    pub reference_plane: usize,
}

/// Whether a companion row is satisfied on this design.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PartStatus {
    Found,
    Missing,
    Skip,
    Optional,
}

/// What the dialog keeps between frames.
#[derive(Default)]
pub(crate) struct State {
    /// Whether the dialog is open.
    pub open: bool,
    /// Net names the template will apply to.
    pub nets: Vec<String>,
    /// Selected row in the template segmented control.
    pub template: usize,
    /// Loaded limits for the active profile, or none when load failed.
    pub limits: Option<LimitsDraft>,
    /// Last `profile_preview` JSON from the engine.
    pub preview: Option<Value>,
    /// Project revision when preview was fetched; stale previews refresh.
    pub revision: u64,
    /// Companion roles the user chose to skip.
    pub skipped: BTreeSet<String>,
    /// Engine or validation error shown at the top.
    pub error: Option<String>,
    /// Short confirmation after adding missing parts.
    pub add_note: Option<String>,
}

fn profile_toml(id: &str) -> Result<&'static str, String> {
    BUILT_INS
        .iter()
        .find(|b| b.id == id)
        .map(|b| b.toml)
        .ok_or_else(|| format!("unknown profile {id}"))
}

fn load_limits(id: &str) -> Result<LimitsDraft, String> {
    let doc = interface_profile_from_toml(profile_toml(id)?)?;
    let bus = doc.bus.as_ref();
    let limits = bus.and_then(|b| b.limits.as_ref());
    let impedance = limits
        .and_then(|l| l.impedance_ohm)
        .or_else(|| {
            doc.pair.first().and_then(|p| {
                p.impedance
                    .as_ref()
                    .map(|z| z.target)
                    .filter(|v| v.is_finite())
            })
        })
        .unwrap_or(90.0);
    let skew_from_profile = limits.and_then(|l| l.skew_budget_ps);
    let skew = skew_from_profile.unwrap_or(0.0);
    let stub = limits
        .and_then(|l| l.max_stub_mm)
        .or_else(|| {
            doc.net_class
                .first()
                .and_then(|c| c.limits.as_ref())
                .and_then(|l| l.max_stub)
        })
        .unwrap_or(0.0);
    let max_vias = doc
        .net_class
        .first()
        .and_then(|c| c.limits.as_ref())
        .and_then(|l| l.max_vias)
        .unwrap_or(0);
    let reference_plane = limits
        .and_then(|l| l.reference_plane.as_deref())
        .map(|p| match p {
            "required" => 0,
            "recommended" => 1,
            _ => 2,
        })
        .unwrap_or(0);
    Ok(LimitsDraft {
        impedance_ohm: impedance,
        skew_from_profile,
        skew_ps: skew,
        stub_mm: stub,
        max_vias,
        reference_plane,
    })
}

fn finding_for_role(role: &str) -> Option<&'static str> {
    match role {
        "series_resistor" => Some("missing_series_resistor"),
        "esd" => Some("missing_tvs"),
        "pull_up" => Some("missing_pullup"),
        "termination" => Some("missing_bus_termination"),
        _ => None,
    }
}

fn part_status(
    project: &pcbcraft_doc::Project,
    skipped: &BTreeSet<String>,
    role: &str,
) -> PartStatus {
    if skipped.contains(role) {
        return PartStatus::Skip;
    }
    let Some(code) = finding_for_role(role) else {
        return PartStatus::Optional;
    };
    let missing = pcbcraft_rules::companion_findings(project)
        .iter()
        .any(|f| f.code == code);
    if missing {
        PartStatus::Missing
    } else {
        PartStatus::Found
    }
}

fn status_label(status: PartStatus) -> (&'static str, BadgeKind) {
    match status {
        PartStatus::Found => ("rules.protocol.status.found", BadgeKind::Success),
        PartStatus::Missing => ("rules.protocol.status.missing", BadgeKind::Warning),
        PartStatus::Skip => ("rules.protocol.status.skip", BadgeKind::Neutral),
        PartStatus::Optional => ("rules.protocol.status.optional", BadgeKind::Accent),
    }
}

fn role_kind(role: &str) -> Option<&'static str> {
    match role {
        "series_resistor" | "pull_up" | "termination" => Some("resistor"),
        "esd" => Some("tvs"),
        _ => None,
    }
}

fn pairs_blocked(preview: &Value) -> bool {
    preview
        .get("pairs")
        .and_then(Value::as_array)
        .is_some_and(|pairs| {
            pairs.iter().any(|pair| {
                pair.get("missing")
                    .and_then(Value::as_array)
                    .is_some_and(|m| !m.is_empty())
            })
        })
}

impl App {
    /// Opens the dialog for the given net names.
    pub(crate) fn open_protocol_template_dialog(&mut self, nets: Vec<String>) {
        if nets.is_empty() {
            return;
        }
        self.protocol_template.open = true;
        self.protocol_template.nets = nets;
        self.protocol_template.error = None;
        self.protocol_template.add_note = None;
        self.protocol_template.template = 0;
        self.protocol_template.skipped.clear();
        self.refresh_protocol_template_preview();
    }

    fn active_profile_id(&self) -> &str {
        let index = self
            .protocol_template
            .template
            .min(TEMPLATES.len().saturating_sub(1));
        TEMPLATES[index].profile_id
    }

    fn refresh_protocol_template_preview(&mut self) {
        let id = self.active_profile_id().to_owned();
        self.protocol_template.limits = load_limits(&id).ok();
        let params = json!({"id": id});
        let read = self
            .session
            .lock()
            .map_err(|_| t!("dialogs.run.session_unavailable"))
            .and_then(|session| session.profile_preview(&params).map_err(|e| e.to_string()));
        self.protocol_template.revision = self.revision;
        match read {
            Ok(plan) => {
                self.protocol_template.preview = Some(plan);
                self.protocol_template.error = None;
            }
            Err(reason) => {
                self.protocol_template.preview = None;
                self.protocol_template.error = Some(reason);
            }
        }
    }

    fn apply_protocol_template(&mut self) {
        let id = self.active_profile_id();
        let nets = self.protocol_template.nets.clone();
        let mut params = json!({"id": id, "nets_override": nets});
        if let Some(limits) = &self.protocol_template.limits {
            let plane = PLANE_KEYS
                .get(limits.reference_plane)
                .map(|key| match *key {
                    "rules.protocol.plane.required" => "required",
                    "rules.protocol.plane.recommended" => "recommended",
                    _ => "optional",
                });
            let mut lim = json!({
                "impedance_ohm": limits.impedance_ohm,
            });
            if limits.skew_from_profile.is_some() || limits.skew_ps != 0.0 {
                lim["skew_budget_ps"] = json!(limits.skew_ps);
            }
            if limits.stub_mm > 0.0 {
                lim["max_stub_mm"] = json!(limits.stub_mm);
            }
            if limits.max_vias > 0 {
                lim["max_vias"] = json!(limits.max_vias);
            }
            if let Some(plane) = plane {
                lim["reference_plane"] = json!(plane);
            }
            params["limits"] = lim;
        }
        self.run("rules.profile_apply", params);
        if self.canvas_refusal.is_none() {
            self.protocol_template.open = false;
        }
    }

    fn add_missing_protocol_parts(&mut self) {
        let Some(preview) = self.protocol_template.preview.clone() else {
            return;
        };
        let companions = preview
            .get("companions")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let id = self.active_profile_id();
        let doc = match profile_toml(id).and_then(interface_profile_from_toml) {
            Ok(d) => d,
            Err(_) => return,
        };
        let mut added = 0u32;
        let mut x = 30.0;
        for row in &companions {
            let role = row.get("role").and_then(Value::as_str).unwrap_or_default();
            if part_status(&self.project, &self.protocol_template.skipped, role)
                != PartStatus::Missing
            {
                continue;
            }
            let Some(kind) = role_kind(role) else {
                continue;
            };
            let spec = doc.companion.iter().find(|c| c.role == role);
            let value = spec
                .and_then(|s| match (s.value_min, s.value_max) {
                    (Some(a), Some(b)) => Some(format!("{:.0} ohm", (a + b) / 2.0)),
                    _ => None,
                })
                .unwrap_or_else(|| "1k".to_owned());
            self.run(
                "component.add",
                json!({"kind": kind, "value": value, "position": {"x": x, "y": 30.0}}),
            );
            if self.canvas_refusal.is_some() {
                break;
            }
            added += 1;
            x += 15.0;
        }
        self.protocol_template.add_note =
            Some(t!("rules.protocol.add_missing.done", count = added));
        self.refresh_protocol_template_preview();
    }

    /// Draws the dialog for one frame when it is open.
    pub(crate) fn protocol_template_dialog_window(&mut self, ctx: &egui::Context) {
        if !self.protocol_template.open {
            return;
        }
        if self.protocol_template.revision != self.revision {
            self.refresh_protocol_template_preview();
        }
        let title = t!("rules.protocol.title");
        let note = t!("rules.protocol.note");
        let close = (t!("rules.protocol.close"), t!("rules.protocol.close.tip"));
        let apply = (t!("rules.protocol.apply"), t!("rules.protocol.apply.tip"));
        let add = (
            t!("rules.protocol.add_missing"),
            t!("rules.protocol.add_missing.tip"),
        );
        let width = (ctx.content_rect().width() - 80.0).clamp(560.0, 920.0);
        let spec = Dialog {
            id: "protocol-template",
            title: &title,
            width,
            tabs: &[],
            note: Some(&note),
            cancel: Some((&close.0, &close.1)),
            primary: (&apply.0, &apply.1),
        };
        let blocked = self
            .protocol_template
            .preview
            .as_ref()
            .is_some_and(pairs_blocked);
        let mut tab = 0usize;
        let (outcome, extra) =
            dialog::show_with_extra(ctx, &spec, &mut tab, Some((&add.0, &add.1)), |ui| {
                self.protocol_template_body(ui, blocked)
            });
        if extra {
            self.add_missing_protocol_parts();
        }
        match outcome {
            Outcome::Primary if !blocked => self.apply_protocol_template(),
            Outcome::Primary => {
                self.protocol_template.error = Some(t!("rules.protocol.blocked"));
            }
            Outcome::Cancel => self.protocol_template.open = false,
            Outcome::Open => {}
        }
    }

    fn protocol_template_body(&mut self, ui: &mut egui::Ui, blocked: bool) {
        if let Some(error) = self.protocol_template.error.clone() {
            ui.label(fonts::text(fonts::Role::Body, error).color(theme::tokens(ui.ctx()).red));
        }
        if let Some(note) = self.protocol_template.add_note.clone() {
            ui.label(fonts::caption(note).color(self.muted()));
        }
        ui.label(t!(
            "rules.protocol.nets",
            nets = self.protocol_template.nets.join(", ")
        ))
        .on_hover_text(t!("rules.protocol.nets.tip"));
        let labels: Vec<String> = TEMPLATES
            .iter()
            .map(|choice| pcbcraft_text::lookup(choice.label_key, &[]))
            .collect();
        let tips: Vec<String> = TEMPLATES
            .iter()
            .map(|choice| pcbcraft_text::lookup(choice.tip_key, &[]))
            .collect();
        let segments: Vec<Segment<'_>> = labels
            .iter()
            .zip(tips.iter())
            .map(|(label, tip)| Segment {
                label,
                tip,
                icon: None,
                count: None,
                disabled: None,
            })
            .collect();
        let pick = segmented(
            ui,
            "protocol-template-pick",
            &mut self.protocol_template.template,
            &segments,
        );
        if pick.changed() {
            self.refresh_protocol_template_preview();
        }
        ui.add_space(8.0);
        ui.label(egui::RichText::new(t!("rules.protocol.limits")).strong())
            .on_hover_text(t!("rules.protocol.limits.tip"));
        if let Some(limits) = &mut self.protocol_template.limits {
            ui.horizontal(|ui| {
                let impedance = t!("rules.protocol.impedance");
                ui.label(impedance.clone());
                ui.add(number_entry::localized_active(
                    egui::DragValue::new(&mut limits.impedance_ohm)
                        .range(20.0..=200.0)
                        .speed(0.5),
                    1,
                ))
                .on_hover_text(t!("rules.protocol.impedance.tip"))
                .named(&impedance);
                let skew = t!("rules.protocol.skew");
                ui.label(skew.clone());
                ui.add(number_entry::localized_active(
                    egui::DragValue::new(&mut limits.skew_ps)
                        .range(0.0..=1_000_000.0)
                        .speed(1.0),
                    0,
                ))
                .on_hover_text(t!("rules.protocol.skew.tip"))
                .named(&skew);
            });
            ui.horizontal(|ui| {
                let stub = t!("rules.protocol.stub");
                ui.label(stub.clone());
                ui.add(number_entry::localized_active(
                    egui::DragValue::new(&mut limits.stub_mm)
                        .range(0.0..=100.0)
                        .speed(0.05),
                    2,
                ))
                .on_hover_text(t!("rules.protocol.stub.tip"))
                .named(&stub);
                let vias = t!("rules.protocol.vias");
                ui.label(vias.clone());
                ui.add(
                    egui::DragValue::new(&mut limits.max_vias)
                        .range(0..=1024)
                        .speed(1.0),
                )
                .on_hover_text(t!("rules.protocol.vias.tip"))
                .named(&vias);
            });
            let planes: Vec<String> = PLANE_KEYS
                .iter()
                .map(|k| pcbcraft_text::lookup(k, &[]))
                .collect();
            let plane_refs: Vec<&str> = planes.iter().map(String::as_str).collect();
            select(
                ui,
                "rules.protocol.plane",
                &mut limits.reference_plane,
                &plane_refs,
                &t!("rules.protocol.plane"),
                &t!("rules.protocol.plane.tip"),
                200.0,
            );
        }
        ui.add_space(8.0);
        ui.label(egui::RichText::new(t!("rules.protocol.parts")).strong())
            .on_hover_text(t!("rules.protocol.parts.tip"));
        if let Some(preview) = self.protocol_template.preview.clone() {
            let companions = preview
                .get("companions")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            if companions.is_empty() {
                ui.label(
                    crate::fonts::caption(t!("rules.protocol.parts.empty")).color(self.muted()),
                );
            }
            for row in companions {
                let role = row
                    .get("role")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned();
                let source = row
                    .get("source")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let status = part_status(&self.project, &self.protocol_template.skipped, &role);
                let (key, kind) = status_label(status);
                let status_word = pcbcraft_text::lookup(key, &[]);
                let status_tip = match status {
                    PartStatus::Found => t!("rules.protocol.status.found.tip"),
                    PartStatus::Missing => t!("rules.protocol.status.missing.tip"),
                    PartStatus::Skip => t!("rules.protocol.status.skip.tip"),
                    PartStatus::Optional => t!("rules.protocol.status.optional.tip"),
                };
                let role_label = pcbcraft_text::lookup(&format!("rules.protocol.role.{role}"), &[]);
                ui.horizontal(|ui| {
                    ui.label(role_label);
                    chip::badge(ui, &status_word, kind, &status_tip);
                    if status == PartStatus::Missing
                        && button::ghost_button(
                            ui,
                            None,
                            &t!("rules.protocol.mark_skip"),
                            &t!("rules.protocol.mark_skip.tip"),
                            Size::Small,
                            true,
                        )
                        .clicked()
                    {
                        self.protocol_template.skipped.insert(role);
                    }
                });
                ui.label(crate::fonts::caption(source).color(self.muted()));
            }
        }
        if blocked {
            ui.colored_label(ui.visuals().error_fg_color, t!("rules.protocol.blocked"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn companion_status_uses_all_four_labels() {
        let project = pcbcraft_doc::Project::default();
        let skipped = BTreeSet::from(["series_resistor".to_owned()]);
        assert_eq!(
            part_status(&project, &skipped, "series_resistor"),
            PartStatus::Skip
        );
        assert_eq!(
            part_status(&project, &BTreeSet::new(), "custom_part"),
            PartStatus::Optional
        );
        assert_eq!(
            status_label(PartStatus::Found).0,
            "rules.protocol.status.found"
        );
        assert_eq!(
            status_label(PartStatus::Missing).0,
            "rules.protocol.status.missing"
        );
    }
}
