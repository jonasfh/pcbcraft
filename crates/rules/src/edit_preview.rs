//! Old and new values for assistant approval before rule, net class or severity edits.
//!
//! # Rules
//! - Plain text lines only; one field change per line when both sides are known.
//!
//! # Dependencies
//! - crates/doc/src/lib.rs
//! - crates/doc/src/fab.rs

use pcbcraft_doc::{FabRules, NetClass, Project};
use serde_json::Value;

const MM_FIELDS: &[&str] = &[
    "clearance",
    "min_track",
    "min_space",
    "min_drill",
    "min_npth",
    "min_ring_via",
    "min_ring_pth",
    "hole_to_hole_via",
    "hole_to_hole_pad",
    "hole_to_copper_via",
    "hole_to_copper_pth",
    "hole_to_copper_npth",
    "mounting_hardware_position_tolerance",
    "edge_routed",
    "edge_vscore",
    "silk_line",
    "silk_text_height",
    "silk_to_pad",
    "mask_dam",
    "plating_allowance",
    "courtyard_excess",
    "width",
    "via_diameter",
    "via_drill",
    "pair_width",
    "pair_gap",
    "target_impedance",
    "min_width",
    "max_width",
    "target_length",
    "length_tolerance",
    "max_length",
    "max_stub",
    "track_width",
];

/// True when `command` changes board rules, a net class or a check severity override.
pub fn is_rules_edit_command(command: &str) -> bool {
    matches!(
        command,
        "board.clearance.set"
            | "board.track_width.set"
            | "board.rules.set"
            | "board.fab_limits.set"
            | "rules.preset_apply"
            | "rules.severity"
    ) || command.starts_with("netclass.")
}

/// Plain lines comparing current project state with `params` for one engine command.
pub fn preview_lines(project: &Project, command: &str, params: &Value) -> Vec<String> {
    if !is_rules_edit_command(command) {
        return Vec::new();
    }
    match command {
        "board.clearance.set" => {
            number_line("clearance", project.board.clearance, params, "clearance")
        }
        "board.track_width.set" => number_line(
            "track_width",
            project.board.track_width,
            params,
            "track_width",
        ),
        "board.rules.set" | "board.fab_limits.set" => fab_lines(project, params),
        "rules.preset_apply" => {
            let old = project
                .board
                .rules
                .as_ref()
                .and_then(|r| r.preset.as_deref())
                .unwrap_or("none");
            let new = params.get("name").and_then(Value::as_str).unwrap_or("?");
            vec![format!("fabrication preset: {old} -> {new}")]
        }
        "rules.severity" => severity_line(project, params),
        cmd if cmd.starts_with("netclass.") => netclass_lines(project, cmd, params),
        _ => Vec::new(),
    }
}

/// Joined preview for several commands, empty when nothing would change on paper.
pub fn preview_text(project: &Project, commands: &[(&str, &Value)]) -> String {
    let lines: Vec<String> = commands
        .iter()
        .flat_map(|(cmd, params)| preview_lines(project, cmd, params))
        .collect();
    lines.join("\n")
}

fn number_line(label: &str, old: f64, params: &Value, key: &str) -> Vec<String> {
    params
        .get(key)
        .and_then(Value::as_f64)
        .map(|new| vec![format!("{label}: {} -> {}", fmt_mm(old), fmt_mm(new))])
        .unwrap_or_default()
}

fn fab_lines(project: &Project, params: &Value) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(clearance) = params.get("clearance").and_then(Value::as_f64) {
        out.push(format!(
            "clearance: {} -> {}",
            fmt_mm(project.board.clearance),
            fmt_mm(clearance)
        ));
    }
    let rules = project.board.rules.as_ref();
    for key in MM_FIELDS {
        if *key == "clearance" || *key == "width" {
            continue;
        }
        if let Some(new) = params.get(*key).and_then(Value::as_f64) {
            let old = fab_field(rules, key);
            out.push(format!("{key}: {old} -> {}", fmt_mm(new)));
        }
    }
    if let Some(name) = params.get("preset").and_then(Value::as_str) {
        let old = rules.and_then(|r| r.preset.as_deref()).unwrap_or("none");
        out.push(format!("fabrication preset: {old} -> {name}"));
    }
    out
}

fn fab_field(rules: Option<&FabRules>, key: &str) -> String {
    let Some(rules) = rules else {
        return "not set".into();
    };
    let value = match key {
        "min_track" => rules.min_track,
        "min_space" => rules.min_space,
        "min_drill" => rules.min_drill,
        "min_npth" => rules.min_npth,
        "min_ring_via" => rules.min_ring_via,
        "min_ring_pth" => rules.min_ring_pth,
        "hole_to_hole_via" => rules.hole_to_hole_via,
        "hole_to_hole_pad" => rules.hole_to_hole_pad,
        "hole_to_copper_via" => rules.hole_to_copper_via,
        "hole_to_copper_pth" => rules.hole_to_copper_pth,
        "hole_to_copper_npth" => rules.hole_to_copper_npth,
        "mounting_hardware_position_tolerance" => rules.mounting_hardware_position_tolerance,
        "edge_routed" => rules.edge_routed,
        "edge_vscore" => rules.edge_vscore,
        "silk_line" => rules.silk_line,
        "silk_text_height" => rules.silk_text_height,
        "silk_to_pad" => rules.silk_to_pad,
        "mask_dam" => rules.mask_dam,
        "max_aspect_ratio" => rules.max_aspect_ratio,
        "plating_allowance" => rules.plating_allowance,
        "courtyard_excess" => rules.courtyard_excess,
        _ => None,
    };
    value.map(fmt_mm).unwrap_or_else(|| "not set".into())
}

fn severity_line(project: &Project, params: &Value) -> Vec<String> {
    let Some(code) = params.get("code").and_then(Value::as_str) else {
        return Vec::new();
    };
    let old = project
        .rule_severity
        .get(code)
        .map(String::as_str)
        .unwrap_or("not overridden");
    let new = match params.get("severity") {
        None | Some(Value::Null) => "not overridden",
        Some(v) => v.as_str().unwrap_or("?"),
    };
    vec![format!("{code} severity: {old} -> {new}")]
}

fn netclass_lines(project: &Project, command: &str, params: &Value) -> Vec<String> {
    if command == "netclass.add" {
        let name = params.get("name").and_then(Value::as_str).unwrap_or("?");
        return vec![format!("new net class: (none) -> {name}")];
    }
    if command == "netclass.remove" {
        let id = params.get("class").and_then(Value::as_u64);
        let name = id
            .and_then(|i| project.net_classes.iter().find(|c| c.id == i))
            .map(|c| c.name.as_str())
            .unwrap_or("?");
        return vec![format!("net class: {name} -> removed")];
    }
    let Some(id) = params.get("class").and_then(Value::as_u64) else {
        return Vec::new();
    };
    let Some(class) = project.net_classes.iter().find(|c| c.id == id) else {
        return vec![format!("net class {id}: unknown")];
    };
    let prefix = format!("{} ({})", class.name, id);
    let mut out = Vec::new();
    let obj = params.as_object();
    if let Some(map) = obj {
        for (key, new_val) in map {
            if key == "class" {
                continue;
            }
            if key == "net" && command == "netclass.assign" {
                let net_name = new_val
                    .as_u64()
                    .and_then(|nid| project.nets.iter().find(|n| n.id == nid))
                    .map(|n| n.name.as_str())
                    .unwrap_or("none");
                out.push(format!("{prefix} assign net: -> {net_name}"));
                continue;
            }
            let old = netclass_field(class, key);
            let new = value_label(new_val);
            if old != new {
                out.push(format!("{prefix} {key}: {old} -> {new}"));
            }
        }
    }
    out
}

fn netclass_field(class: &NetClass, key: &str) -> String {
    match key {
        "name" => class.name.clone(),
        "clearance" => fmt_mm(class.clearance),
        "width" => fmt_mm(class.width),
        "min_width" => class
            .min_width
            .map(fmt_mm)
            .unwrap_or_else(|| "not set".into()),
        "max_width" => class
            .max_width
            .map(fmt_mm)
            .unwrap_or_else(|| "not set".into()),
        "target_length" => class
            .target_length
            .map(fmt_mm)
            .unwrap_or_else(|| "not set".into()),
        "length_tolerance" => class
            .length_tolerance
            .map(fmt_mm)
            .unwrap_or_else(|| "not set".into()),
        "max_length" => class
            .max_length
            .map(fmt_mm)
            .unwrap_or_else(|| "not set".into()),
        "max_stub" => class
            .max_stub
            .map(fmt_mm)
            .unwrap_or_else(|| "not set".into()),
        "via_diameter" => class
            .via_diameter
            .map(fmt_mm)
            .unwrap_or_else(|| "not set".into()),
        "via_drill" => class
            .via_drill
            .map(fmt_mm)
            .unwrap_or_else(|| "not set".into()),
        "pair_width" => class
            .pair_width
            .map(fmt_mm)
            .unwrap_or_else(|| "not set".into()),
        "pair_gap" => class
            .pair_gap
            .map(fmt_mm)
            .unwrap_or_else(|| "not set".into()),
        "target_impedance" => class
            .target_impedance
            .map(|z| format!("{z} ohm"))
            .unwrap_or_else(|| "not set".into()),
        "fast" => class.fast.to_string(),
        "max_vias" => class
            .max_vias
            .map(|v| v.to_string())
            .unwrap_or_else(|| "not set".into()),
        _ => "not set".into(),
    }
}

fn fmt_mm(v: f64) -> String {
    format!("{v} mm")
}

fn value_label(value: &Value) -> String {
    match value {
        Value::Null => "not set".into(),
        Value::Number(n) => n.as_f64().map(fmt_mm).unwrap_or_else(|| n.to_string()),
        Value::String(s) => s.clone(),
        Value::Bool(b) => b.to_string(),
        _ => value.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcbcraft_doc::{NetClass, Project};
    use serde_json::json;

    fn board_with_class() -> (Project, u64) {
        let mut project = Project::default();
        project.board.clearance = 0.2;
        project.net_classes.push(NetClass {
            id: 7,
            name: "SIG".into(),
            clearance: 0.18,
            width: 0.25,
            min_width: None,
            max_width: None,
            target_length: None,
            length_tolerance: None,
            max_length: None,
            max_stub: None,
            max_vias: None,
            via_diameter: None,
            via_drill: None,
            pair_width: None,
            pair_gap: None,
            nets: Vec::new(),
            profile: None,
            backdrill: None,
            target_impedance: None,
            impedance_target: None,
            impedance_tolerance_pct: None,
            line_structure: None,
            reference_layers: Vec::new(),
            current: None,
            temperature_rise: None,
            working_voltage: None,
            insulation: None,
            return_path_rule: None,
            fast: false,
            rise_time: None,
            min_radius: None,
            corner_radius: None,
        });
        (project, 7)
    }

    #[test]
    fn assistant_rule_change_shows_old_and_new_values_before_apply() {
        let mut project = Project::default();
        project.board.clearance = 0.15;
        let lines = preview_lines(&project, "board.clearance.set", &json!({"clearance": 0.25}));
        assert_eq!(lines.len(), 1);
        assert!(lines[0].contains("0.15 mm"));
        assert!(lines[0].contains("0.25 mm"));
    }

    #[test]
    fn assistant_net_class_change_requires_approval_before_apply() {
        let (project, class) = board_with_class();
        let lines = preview_lines(
            &project,
            "netclass.set",
            &json!({"class": class, "width": 0.42}),
        );
        assert!(
            lines
                .iter()
                .any(|l| l.contains("width") && l.contains("0.42")),
            "{lines:?}"
        );
        assert!(lines.iter().any(|l| l.contains("0.25 mm")), "{lines:?}");
    }

    #[test]
    fn assistant_finding_severity_change_requires_approval_before_apply() {
        let project = Project::default();
        let lines = preview_lines(
            &project,
            "rules.severity",
            &json!({"code": "clearance", "severity": "warning"}),
        );
        assert_eq!(lines.len(), 1);
        assert!(lines[0].contains("clearance severity"));
        assert!(lines[0].contains("not overridden"));
        assert!(lines[0].contains("warning"));
    }

    #[test]
    fn small_board_fixture_exercises_assistant_rules_approval_flow() {
        let (project, class) = board_with_class();
        let preview = preview_text(
            &project,
            &[
                ("board.clearance.set", &json!({"clearance": 0.22})),
                ("netclass.set", &json!({"class": class, "width": 0.35})),
                (
                    "rules.severity",
                    &json!({"code": "stub_length", "severity": "error"}),
                ),
            ],
        );
        assert!(preview.contains("clearance"));
        assert!(preview.contains("width"));
        assert!(preview.contains("stub_length"));
    }
}
