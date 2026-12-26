//! Keeps `USAGE` and workflow steps aligned with the dispatcher in `main.rs`.
//!
//! # Rules
//! - `DISPATCHED` is the set of first-argument names `run` accepts.
//! - `docs` with a second argument `check` is one command, not `check` on its own.
//!
//! # Dependencies
//! - xtask/src/main.rs
//!
//! # Do not
//! - List a name in `USAGE` that is missing from `DISPATCHED`.

/// First-argument names handled by `run` in `main.rs`.
pub const DISPATCHED: &[&str] = &[
    "a11y",
    "bench",
    "bless-parity",
    "board3d-bench",
    "changelog",
    "changeset",
    "ci",
    "clippy",
    "coverage",
    "datasheet-spike",
    "deny",
    "docs",
    "e2e",
    "fmt",
    "help",
    "--help",
    "-h",
    "i18n",
    "layers",
    "lint",
    "msrv",
    "policy",
    "screenshots",
    "showcase",
    "status-data",
    "strings",
    "test",
    "test-standards",
    "tooltips",
    "wasm",
    "wasm-bundle",
    "wasm-check",
    "wasm-deps",
];

/// Parses the command name from one line of the help text.
pub fn command_from_usage_line(line: &str) -> Option<String> {
    if !line.starts_with("  ") {
        return None;
    }
    let trimmed = line.trim_start();
    if trimmed.is_empty() {
        return None;
    }
    let mut words = trimmed.split_whitespace();
    let first = words.next()?;
    if first == "docs" && words.next() == Some("check") {
        return Some("docs".into());
    }
    Some(first.to_string())
}

/// Every command named in `usage`, in file order, including duplicates.
pub fn commands_in_usage(usage: &str) -> Vec<String> {
    usage.lines().filter_map(command_from_usage_line).collect()
}

/// Errors when help names a command the dispatcher does not handle.
pub fn verify_usage(usage: &str) -> Result<(), String> {
    let wired: std::collections::BTreeSet<&str> = DISPATCHED.iter().copied().collect();
    let mut errors = Vec::new();
    for name in commands_in_usage(usage) {
        if !wired.contains(name.as_str()) {
            errors.push(format!(
                "help lists `{name}` but the dispatcher has no arm for it"
            ));
        }
    }
    let listed: std::collections::BTreeSet<&str> = commands_in_usage(usage)
        .iter()
        .map(String::as_str)
        .collect();
    for name in DISPATCHED {
        if matches!(*name, "help" | "--help" | "-h") {
            continue;
        }
        if !listed.contains(name) {
            errors.push(format!(
                "dispatcher handles `{name}` but help does not list it"
            ));
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("\n"))
    }
}

/// Reads `cargo xtask <name>` from a workflow or script fragment.
pub fn xtask_commands(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (idx, _) in text.match_indices("cargo xtask ") {
        let rest = &text[idx + "cargo xtask ".len()..];
        let mut words = rest.split_whitespace();
        let Some(first) = words.next() else {
            continue;
        };
        let name = if first == "docs" && words.next() == Some("check") {
            "docs"
        } else {
            first
        };
        if !out.contains(&name.to_string()) {
            out.push(name.to_string());
        }
    }
    out
}

/// Errors when a workflow file invokes an unknown subcommand.
pub fn verify_workflow_xtask(text: &str, path: &str) -> Result<(), String> {
    let wired: std::collections::BTreeSet<&str> = DISPATCHED.iter().copied().collect();
    let mut errors = Vec::new();
    for name in xtask_commands(text) {
        if !wired.contains(name.as_str()) {
            errors.push(format!(
                "{path}: `cargo xtask {name}` has no dispatcher arm"
            ));
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn docs_check_is_one_command_in_help() {
        let line = "  docs check   paths and ratchet";
        assert_eq!(command_from_usage_line(line).as_deref(), Some("docs"));
    }

    #[test]
    fn help_and_dispatch_agree_on_the_repo_usage_text() {
        verify_usage(crate::USAGE).unwrap_or_else(|e| panic!("{e}"));
    }

    #[test]
    fn nightly_workflow_test_standards_is_dispatched() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("xtask crate directory");
        let nightly = std::fs::read_to_string(root.join(".github/workflows/nightly.yml"))
            .unwrap_or_else(|e| panic!("{e}"));
        verify_workflow_xtask(&nightly, ".github/workflows/nightly.yml")
            .unwrap_or_else(|e| panic!("{e}"));
        assert!(
            xtask_commands(&nightly)
                .iter()
                .any(|c| c == "test-standards"),
            "nightly must run the test standards gate"
        );
    }
}
