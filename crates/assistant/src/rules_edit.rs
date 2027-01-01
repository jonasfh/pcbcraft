//! Rules, net class and check severity edits need approval with an old and new preview.
//!
//! # Dependencies
//! - crates/rules/src/edit_preview.rs
//! - crates/assistant/src/gate.rs (`engine_commands`)

use crate::gate::engine_commands;
use pcbcraft_engine::Session;
use pcbcraft_engine::profiles::profile_apply_approval_lines;
use pcbcraft_rules::{is_rules_edit_command, preview_lines};
use serde_json::Value;

/// True when a tool call would change board rules, a net class or a check severity.
pub fn tool_touches_rules_edit(tool: &str, args: &Value) -> bool {
    engine_commands(tool, args).iter().any(|c| {
        c.get("command")
            .and_then(Value::as_str)
            .is_some_and(is_rules_edit_command)
    })
}

/// Old and new values for every rules-related command in `tool` and `args`.
pub fn tool_rules_edit_detail(tool: &str, args: &Value, session: &Session) -> Option<String> {
    let commands = engine_commands(tool, args);
    let owned: Vec<(String, Value)> = commands
        .iter()
        .filter_map(|c| {
            let command = c.get("command")?.as_str()?;
            if !is_rules_edit_command(command) {
                return None;
            }
            let params = c.get("params").cloned().unwrap_or(Value::Null);
            Some((command.to_string(), params))
        })
        .collect();
    if owned.is_empty() {
        return None;
    }
    let mut lines: Vec<String> = Vec::new();
    for (command, params) in &owned {
        if command == "rules.profile_apply" {
            if let Ok(mut profile_lines) =
                profile_apply_approval_lines(&session.project, &session.config, params)
            {
                lines.append(&mut profile_lines);
            }
            continue;
        }
        lines.extend(preview_lines(&session.project, command, params));
    }
    if lines.is_empty() {
        None
    } else {
        Some(lines.join("\n"))
    }
}
