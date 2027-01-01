//! Rules, net class and check severity edits need approval with an old and new preview.
//!
//! # Dependencies
//! - crates/rules/src/edit_preview.rs
//! - crates/assistant/src/gate.rs (`engine_commands`)

use crate::gate::engine_commands;
use pcbcraft_engine::Session;
use pcbcraft_rules::{is_rules_edit_command, preview_text};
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
    let pairs: Vec<(&str, &Value)> = engine_commands(tool, args)
        .iter()
        .filter_map(|c| {
            let command = c.get("command")?.as_str()?;
            let params = c.get("params").unwrap_or(&Value::Null);
            is_rules_edit_command(command).then_some((command, params))
        })
        .collect();
    if pairs.is_empty() {
        return None;
    }
    let text = preview_text(&session.project, &pairs);
    if text.is_empty() { None } else { Some(text) }
}
