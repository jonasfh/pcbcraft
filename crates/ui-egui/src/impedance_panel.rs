//! Properties sections for a selected track: signal-integrity Net, Impedance
//! and This track blocks, plus tune-length when not in that flow.
//!
//! Context: issue #408 wires the sheet focus in `si_findings.rs`.
//!
//! # Dependencies
//! - crates/engine command `net.impedance`, `impedance.apply_width`
//!
//! # Do not
//! - Change track width in the UI without a typed engine command.
use super::*;
use crate::a11y::Named;
use crate::ui_kit::section::section;

/// What the last Tune length run reported, kept for display under the button.
#[derive(Clone, Debug, Default)]
pub(crate) struct TuneReport {
    pub before: f64,
    pub after: f64,
    pub target: f64,
    pub delay_before: Option<f64>,
    pub delay_after: Option<f64>,
    pub warnings: Vec<String>,
    pub note: String,
}

/// Fields the section needs; held on the app as one value.
#[derive(Clone, Debug)]
pub(crate) struct ImpedanceUi {
    pub target_ohm: f64,
    pub tune_target: f64,
    pub tune_tolerance: f64,
    pub tune_rounded: bool,
    pub report: Option<TuneReport>,
}

impl Default for ImpedanceUi {
    fn default() -> Self {
        Self {
            target_ohm: 50.0,
            tune_target: 0.0,
            tune_tolerance: 0.1,
            tune_rounded: false,
            report: None,
        }
    }
}

impl App {
    /// Read-only engine call that leaves the status line alone.
    fn quiet_report(&self, command: &str, params: Value) -> Option<Value> {
        let s = self.session.lock().ok()?;
        s.peek(command, params).ok()
    }

    /// Net, Impedance and This track sections after a signal-integrity finding is shown.
    pub(crate) fn signal_integrity_track_properties(
        &mut self,
        ui: &mut egui::Ui,
        track: Id,
        net: Id,
    ) {
        let Some(net_rec) = self.project.nets.iter().find(|n| n.id == net).cloned() else {
            return;
        };
        let name = net_rec.name.clone();
        section(
            ui,
            "si-net",
            &t!("si.section.net"),
            &t!("si.section.net.tip"),
            |ui| {
                ui.label(&name).on_hover_text(t!("si.section.net_name.tip"));
                let structure = self
                    .project
                    .net_effective_line_structure(&net_rec)
                    .unwrap_or("—");
                ui.label(t!("si.section.structure", value = structure))
                    .on_hover_text(t!("si.section.structure.tip"));
                let refs = self.project.net_effective_reference_layers(&net_rec);
                let ref_text = if refs.is_empty() {
                    "—".to_string()
                } else {
                    refs.join(", ")
                };
                ui.label(t!("si.section.reference", value = ref_text))
                    .on_hover_text(t!("si.section.reference.tip"));
            },
        );
        self.impedance_detail_section(ui, track, net, true);
        section(
            ui,
            "si-track",
            &t!("si.section.track"),
            &t!("si.section.track.tip"),
            |ui| {
                if let Some(trec) = self.project.board.tracks.iter().find(|t| t.id == track) {
                    ui.label(t!(
                        "si.section.track_width",
                        width = format!("{:.3}", trec.width)
                    ))
                    .on_hover_text(t!("si.section.track_width.tip"));
                }
                self.si_mute_button(ui);
            },
        );
        self.tune_section(ui, track, net);
    }

    pub(crate) fn impedance_section(&mut self, ui: &mut egui::Ui, track: Id, net: Id) {
        self.impedance_detail_section(ui, track, net, false);
        self.tune_section(ui, track, net);
    }

    fn impedance_detail_section(&mut self, ui: &mut egui::Ui, track: Id, net: Id, si_layout: bool) {
        if si_layout {
            section(
                ui,
                "si-impedance",
                &t!("si.section.impedance"),
                &t!("si.section.impedance.tip"),
                |ui| self.impedance_fields(ui, track, net, true),
            );
        } else {
            ui.add_space(12.0);
            ui.label(
                egui::RichText::new("IMPEDANCE")
                    .size(10.0)
                    .color(self.muted()),
            );
            ui.add_space(4.0);
            self.impedance_fields(ui, track, net, false);
        }
    }

    fn impedance_fields(&mut self, ui: &mut egui::Ui, _track: Id, net: Id, si_layout: bool) {
        let net_target = self.project.impedance_target_for_net(net);
        if let Some((goal, tol_pct)) = net_target {
            if si_layout {
                ui.label(t!("si.section.target", value = format!("{goal:.1}")))
                    .on_hover_text(t!("si.section.target.tip"));
                ui.label(t!("si.section.tolerance", value = format!("{tol_pct:.0}")))
                    .on_hover_text(t!("si.section.tolerance.tip"));
            } else {
                ui.label(format!("Target {goal:.1} ohm (recorded on the net)"))
                    .on_hover_text(t!("si.section.target.tip"));
            }
        } else if !si_layout {
            ui.horizontal(|ui| {
                ui.label("Target");
                ui.add(crate::number_entry::localized_active(
                    egui::DragValue::new(&mut self.impedance_ui.target_ohm)
                        .range(1.0..=1000.0)
                        .speed(0.5)
                        .suffix(" ohm"),
                    2,
                ))
                .named("Target impedance")
                .on_hover_text(
                    "The impedance this connection should have, for example 50 ohm for a radio line. The suggestion below is worked out for it.",
                );
            });
        }
        let target = net_target
            .map(|(t, _)| t)
            .unwrap_or(self.impedance_ui.target_ohm);
        let row = self
            .quiet_report("net.impedance", json!({"net": net, "target": target}))
            .and_then(|v| v.get("rows").and_then(|r| r.get(0)).cloned());
        match row {
            Some(r) if r.get("impedance_ohm").is_some() => {
                let num = |k: &str| r.get(k).and_then(Value::as_f64);
                let width = num("width").unwrap_or(0.0);
                let ohms = num("impedance_ohm").unwrap_or(0.0);
                ui.label(t!("si.section.computed", value = format!("{ohms:.1}")))
                    .on_hover_text(t!("si.section.computed.tip"));
                ui.label(t!("si.section.at_width", value = format!("{width:.3}")))
                    .on_hover_text(t!("si.section.at_width.tip"));
                let method = r.get("method").and_then(Value::as_str).unwrap_or("—");
                let unc = num("uncertainty_pct")
                    .map(|u| format!("{u:.0}"))
                    .unwrap_or_else(|| "—".into());
                ui.label(t!("si.section.method", value = method, uncertainty = unc))
                    .on_hover_text(t!("si.section.method.tip"));
                if let Some((goal, tol)) = net_target {
                    let band = tol / 100.0;
                    let lo = goal * (1.0 - band);
                    let hi = goal * (1.0 + band);
                    let outside = ohms < lo || ohms > hi;
                    let status = if outside {
                        t!("si.status.outside")
                    } else {
                        t!("si.status.within")
                    };
                    let colour = if outside {
                        egui::Color32::from_rgb(225, 90, 80)
                    } else {
                        egui::Color32::from_rgb(72, 187, 120)
                    };
                    ui.label(egui::RichText::new(status).color(colour))
                        .on_hover_text(t!("si.status.tip"));
                    if !si_layout {
                        ui.label(
                            egui::RichText::new(format!(
                                "Fab band {lo:.0} to {hi:.0} ohm (plus or minus {tol:.0} percent)"
                            ))
                            .small()
                            .color(self.muted()),
                        );
                    }
                } else if !si_layout {
                    let (lo, hi) = (target * 0.9, target * 1.1);
                    ui.label(
                        egui::RichText::new(format!(
                            "Fab band {lo:.0} to {hi:.0} ohm (plus or minus 10 percent)"
                        ))
                        .small()
                        .color(self.muted()),
                    );
                }
                match num("recommended_width") {
                    Some(w) => {
                        let in_pair = self
                            .project
                            .board
                            .diff_pairs
                            .iter()
                            .any(|d| d.net_p == net || d.net_n == net);
                        if si_layout && !in_pair {
                            let label = t!("si.fix_width", width = format!("{w:.2}"));
                            if ui
                                .button(label)
                                .on_hover_text(t!("si.fix_width.tip"))
                                .clicked()
                            {
                                self.run("impedance.apply_width", json!({"net": net}));
                                self.si_focus = None;
                            }
                        } else if !si_layout {
                            ui.label(
                                egui::RichText::new(format!("Suggested width {w:.3} mm")).strong(),
                            )
                            .on_hover_text(
                                "The wire width that reaches the target on this board. Fabs usually hold plus or minus 10 percent, so allow that band.",
                            );
                            if ui
                                .button("Use suggested width")
                                .on_hover_text(
                                    "Set the width for new wires to the suggestion. Undo does not apply; it only changes the width box.",
                                )
                                .clicked()
                            {
                                self.track_width = w;
                            }
                        }
                    }
                    None => {
                        let fallback = t!("si.section.no_width");
                        ui.label(
                            r.get("advice")
                                .and_then(Value::as_str)
                                .unwrap_or(fallback.as_str()),
                        );
                    }
                }
                let inputs = format!(
                    "Inputs: dielectric {:.2} mm, er {:.2}, copper {:.3} mm ({}), effective er {:.2}",
                    self.project.board.thickness,
                    self.project.board.er,
                    num("copper_mm").unwrap_or(0.0),
                    r.get("copper_source")
                        .and_then(Value::as_str)
                        .unwrap_or("default"),
                    num("eeff").unwrap_or(0.0),
                );
                ui.label(egui::RichText::new(inputs).small().color(self.muted()))
                    .on_hover_text(
                        "Every number the estimate used. Change the board thickness or dielectric constant in the stackup to change the answer.",
                    );
                if let Some(note) = r.get("validity").and_then(Value::as_str) {
                    ui.label(egui::RichText::new(note).small().color(self.muted()));
                }
            }
            _ => {
                ui.label(t!("si.section.no_estimate"));
            }
        }
    }

    fn net_length(&self, net: Id) -> f64 {
        self.project
            .board
            .tracks
            .iter()
            .filter(|t| t.net == net)
            .map(track_length)
            .sum()
    }

    fn tune_section(&mut self, ui: &mut egui::Ui, track: Id, net: Id) {
        ui.add_space(12.0);
        ui.label(
            egui::RichText::new("TUNE LENGTH")
                .size(10.0)
                .color(self.muted()),
        );
        ui.add_space(4.0);
        let now = self.net_length(net);
        if self.impedance_ui.tune_target <= 0.0 {
            self.impedance_ui.tune_target = (now + 5.0).clamp(0.1, 10000.0);
        }
        ui.label(format!("Connection is {now:.2} mm long"))
            .on_hover_text(
                "Total of all copper wires on this connection. Via barrels are not counted.",
            );
        ui.horizontal(|ui| {
            ui.label("Target");
            ui.add(crate::number_entry::localized_active(
                egui::DragValue::new(&mut self.impedance_ui.tune_target)
                    .range(0.1..=10000.0)
                    .speed(0.1)
                    .suffix(" mm"),
                3,
            ))
            .named("Tuning target")
            .on_hover_text(
                "How long the whole connection should end up, so it matches its partners.",
            );
        });
        ui.horizontal(|ui| {
            ui.label("Allowed miss");
            ui.add(crate::number_entry::localized_active(
                egui::DragValue::new(&mut self.impedance_ui.tune_tolerance)
                    .range(0.01..=10.0)
                    .speed(0.01)
                    .suffix(" mm"), 3
            ))
            .named("Allowed miss")
            .on_hover_text("Set how far the tuned result may land from the target, so tuning stops sooner. From 0.01 to 10 millimetres.");
        });
        ui.checkbox(&mut self.impedance_ui.tune_rounded, "Rounded bends")
            .on_hover_text(
                "Round the corners of the zigzag instead of cutting them at 45 degrees. Legs are kept at least 3 times the board thickness apart.",
            );
        if ui
            .button("Tune length")
            .on_hover_text(
                "Replace this straight wire with a zigzag so the whole connection reaches the target length. Nothing changes if there is no room. Undo puts the straight wire back in one step.",
            )
            .clicked()
        {
            let params = json!({
                "track": track,
                "target": self.impedance_ui.tune_target,
                "tolerance": self.impedance_ui.tune_tolerance,
                "style": if self.impedance_ui.tune_rounded { "rounded" } else { "trombone" },
            });
            let outcome = self
                .session
                .lock()
                .map_err(|_| "Session unavailable".to_string())
                .and_then(|mut s| {
                    s.execute("track.tune_length", params, Some(self.revision))
                        .map_err(|e| e.to_string())
                });
            match outcome {
                Ok(v) => {
                    let r = v.pointer("/result").cloned().unwrap_or(Value::Null);
                    let f = |k: &str| r.get(k).and_then(Value::as_f64);
                    self.impedance_ui.report = Some(TuneReport {
                        before: f("before").unwrap_or(0.0),
                        after: f("after").unwrap_or(0.0),
                        target: f("target").unwrap_or(0.0),
                        delay_before: f("delay_ps_before"),
                        delay_after: f("delay_ps_after"),
                        warnings: r
                            .get("warnings")
                            .and_then(Value::as_array)
                            .map(|a| {
                                a.iter().filter_map(Value::as_str).map(String::from).collect()
                            })
                            .unwrap_or_default(),
                        note: "Via barrels are not counted in the length.".into(),
                    });
                    self.message = "track.tune_length · committed".into();
                    if let Some(first) = r
                        .get("ids")
                        .and_then(|i| i.get(0))
                        .and_then(Value::as_u64)
                    {
                        self.selected = Some(first);
                    }
                }
                Err(e) => {
                    self.impedance_ui.report = None;
                    self.message = e;
                }
            }
            self.refresh();
        }
        if let Some(rep) = self.impedance_ui.report.clone() {
            ui.add_space(4.0);
            ui.label(format!(
                "Before {:.2} mm, after {:.2} mm (target {:.2} mm)",
                rep.before, rep.after, rep.target
            ));
            if let (Some(a), Some(b)) = (rep.delay_before, rep.delay_after) {
                ui.label(
                    egui::RichText::new(format!("Delay {a:.1} ps to {b:.1} ps"))
                        .small()
                        .color(self.muted()),
                );
            }
            for w in &rep.warnings {
                ui.label(egui::RichText::new(w).small().color(self.muted()));
            }
            ui.label(egui::RichText::new(&rep.note).small().color(self.muted()));
        }
    }
}
