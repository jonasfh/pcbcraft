//! MCU pin function table in Properties for the firmware design MCU.
//!
//! # Rules
//! - Shown only when the selected part is the MCU named in the firmware design.
//! - Status text is never colour alone; each row has a plain status label.
//! - Fix calls `pinmap.assignment.relocate` to drop duplicates or move invalid functions.
//!
//! # Dependencies
//! - crates/plugin/src/pin_map_detail.rs `pin_map_detail`
//! - crates/doc/src/firmware_design.rs `load_firmware_context`
//! - crates/ui-egui/src/properties.rs (`part_properties`)
//!
//! # Do not
//! - Edit assignments except through the engine command.
use super::*;
use crate::fonts::{self, Role};
use crate::theme;
use crate::ui_kit::{
    button::{Size, secondary_button},
    chip::{self, BadgeKind},
    section::section,
};
use pcbcraft_doc::Component;
use pcbcraft_doc::firmware_design::load_firmware_context;
use pcbcraft_plugin::pin_map_detail::pin_map_detail;
use serde_json::Value;

#[derive(Clone, Copy, PartialEq, Eq)]
enum RowStatus {
    Ok,
    Conflict,
    Invalid,
}

struct DisplayRow {
    pin: String,
    function: String,
    net: String,
    status: RowStatus,
    status_text: String,
}

fn message_mentions_pin(message: &str, pin: &str) -> bool {
    message
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .any(|token| token == pin)
}

fn row_status(
    checks: &Value,
    mcu_id: pcbcraft_doc::Id,
    pin: &str,
    function: &str,
) -> (RowStatus, String) {
    let Some(list) = checks.get("peripheral").and_then(Value::as_array) else {
        return (RowStatus::Ok, t!("props.mcu_pins.status_ok"));
    };
    for finding in list {
        let code = finding.get("code").and_then(Value::as_str).unwrap_or("");
        let message = finding.get("message").and_then(Value::as_str).unwrap_or("");
        let objects = finding
            .get("objects")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_u64).collect::<Vec<_>>())
            .unwrap_or_default();
        if !objects.iter().any(|id| *id == mcu_id) {
            continue;
        }
        if !message_mentions_pin(message, pin) {
            continue;
        }
        match code {
            "peripheral_invalid_function" if message.contains(function) => {
                return (RowStatus::Invalid, t!("props.mcu_pins.status_invalid"));
            }
            "peripheral_instance_conflict" => {
                return (RowStatus::Conflict, t!("props.mcu_pins.status_conflict"));
            }
            _ => {}
        }
    }
    (RowStatus::Ok, t!("props.mcu_pins.status_ok"))
}

fn conflict_count(rows: &[DisplayRow]) -> usize {
    rows.iter().filter(|r| r.status != RowStatus::Ok).count()
}

fn build_rows(app: &App, mcu_id: pcbcraft_doc::Id) -> Result<Vec<DisplayRow>, String> {
    let detail = pin_map_detail(&app.project)?;
    let mut rows = Vec::new();
    for row in detail.rows {
        let (status, status_text) = row_status(&app.checks, mcu_id, &row.pin, &row.function);
        rows.push(DisplayRow {
            pin: row.pin,
            function: row.function,
            net: row.net,
            status,
            status_text,
        });
    }
    Ok(rows)
}

/// Pin, function, net and status for the firmware MCU, plus conflict header and fix.
pub(crate) fn mcu_pin_functions_section(app: &mut App, ui: &mut egui::Ui, c: &Component) {
    let ctx = match load_firmware_context(&app.project) {
        Ok(ctx) if ctx.mcu_component.id == c.id => ctx,
        _ => return,
    };
    let rows = match build_rows(app, ctx.mcu_component.id) {
        Ok(rows) => rows,
        Err(_) => return,
    };
    let conflicts = conflict_count(&rows);
    let t = theme::tokens(ui.ctx());
    section(
        ui,
        "mcu-pin-functions",
        &t!("props.mcu_pins"),
        &t!("props.mcu_pins.tip"),
        |ui| {
            if conflicts > 0 {
                let (text, kind) = (
                    t!("props.mcu_pins.conflicts", count = conflicts),
                    BadgeKind::Warning,
                );
                chip::badge(ui, &text, kind, &t!("props.mcu_pins.conflicts.tip"));
            }
            egui::Grid::new("mcu-pin-function-table")
                .num_columns(5)
                .spacing([12.0, 8.0])
                .show(ui, |ui| {
                    for head in [
                        t!("props.mcu_pins.col_pin"),
                        t!("props.mcu_pins.col_function"),
                        t!("props.mcu_pins.col_net"),
                        t!("props.mcu_pins.col_status"),
                        t!("props.mcu_pins.col_fix"),
                    ] {
                        ui.label(fonts::section_caption(head).color(t.muted));
                    }
                    ui.end_row();
                    for row in &rows {
                        ui.label(fonts::mono(&row.pin).color(t.text));
                        ui.label(fonts::text(Role::Body, &row.function).color(t.text));
                        let net = if row.net.is_empty() {
                            t!("props.pin_unassigned")
                        } else {
                            row.net.clone()
                        };
                        ui.label(fonts::text(Role::Body, &net).color(t.text));
                        let (kind, tip) = match row.status {
                            RowStatus::Ok => {
                                (BadgeKind::Success, t!("props.mcu_pins.status_ok.tip"))
                            }
                            RowStatus::Invalid => {
                                (BadgeKind::Warning, t!("props.mcu_pins.status_invalid.tip"))
                            }
                            RowStatus::Conflict => {
                                (BadgeKind::Warning, t!("props.mcu_pins.status_conflict.tip"))
                            }
                        };
                        chip::badge(ui, &row.status_text, kind, &tip);
                        let needs_fix = row.status != RowStatus::Ok;
                        if secondary_button(
                            ui,
                            None,
                            &t!("props.mcu_pins.fix"),
                            &t!("props.mcu_pins.fix.tip"),
                            Size::Small,
                            needs_fix,
                        )
                        .clicked()
                        {
                            app.run(
                                "pinmap.assignment.relocate",
                                json!({"pin": row.pin, "function": row.function}),
                            );
                        }
                        ui.end_row();
                    }
                });
        },
    );
}
