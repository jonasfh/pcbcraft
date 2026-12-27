//! Issue #522: `docs/page-layouts.md` records where the Scope view lives.
//!
//! # Rules
//! - Checks are pure over file text; `check` is the only place that reads the repo root.
//!
//! # Dependencies
//! - docs/page-layouts.md
//!
//! # Do not
//! - Call the GitHub API from CI; match on fixed phrases the doc must keep.
use std::path::Path;

const PAGE_LAYOUTS: &str = "docs/page-layouts.md";

/// Phrases that prove the Scope placement decision is written down.
const REQUIRED: &[&str] = &[
    "Files, Schematic, Layout, Analyze, Manufacture, Library",
    ".cursor/rules/pcbcraft-ui.mdc",
    "compact scope strip",
    "ScopeId",
    "Simulation (run list",
];

/// Validates scope placement text in page-layouts.md.
pub fn check(root: &Path) -> Result<(), String> {
    let path = root.join(PAGE_LAYOUTS);
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{PAGE_LAYOUTS}: {e}"))?;
    let mut errors = Vec::new();
    for phrase in REQUIRED {
        if !text.contains(phrase) {
            errors.push(format!(
                "{PAGE_LAYOUTS}: missing required phrase `{phrase}` (issue #522)"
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

    #[test]
    fn scope_location_doc_exists() -> Result<(), String> {
        let good = "Files, Schematic, Layout, Analyze, Manufacture, Library\n\
            .cursor/rules/pcbcraft-ui.mdc\n\
            compact scope strip\n\
            ScopeId\n\
            Simulation (run list\n";
        if check_scope_text(good).is_ok() {
            Ok(())
        } else {
            Err("complete text should pass".into())
        }
    }

    #[test]
    fn scope_location_doc_rejects_missing_strip() -> Result<(), String> {
        let bad = "Files, Schematic, Layout, Analyze, Manufacture, Library\n\
            .cursor/rules/pcbcraft-ui.mdc\n\
            ScopeId\n\
            Simulation (run list\n";
        if check_scope_text(bad).is_err() {
            Ok(())
        } else {
            Err("text without compact scope strip should fail".into())
        }
    }

    fn check_scope_text(text: &str) -> Result<(), String> {
        for phrase in REQUIRED {
            if !text.contains(phrase) {
                return Err(format!("missing `{phrase}`"));
            }
        }
        Ok(())
    }
}
