//! Content checks for simulation decision choices in docs/adr-0001-simulation.md.
//!
//! # Rules
//! - Checks are pure over file text; `check` is the only place that reads the repo root.
//!
//! # Dependencies
//! - docs/adr-0001-simulation.md
//! - docs/doc-standard.md
//!
//! # Do not
//! - Call the network from CI; match on fixed substrings from the decision record.
use std::path::Path;

const ADR: &str = "docs/adr-0001-simulation.md";

/// Validates that #1121 records all six simulation decisions in the ADR.
pub fn check(root: &Path) -> Result<(), String> {
    let text = read(root, ADR)?;
    let errors = check_text(&text);
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("\n"))
    }
}

fn read(root: &Path, rel: &str) -> Result<String, String> {
    std::fs::read_to_string(root.join(rel)).map_err(|e| format!("{rel}: {e}"))
}

fn check_text(text: &str) -> Vec<String> {
    let mut errors = Vec::new();
    let need = |errors: &mut Vec<String>, ok: bool, msg: &str| {
        if !ok {
            errors.push(format!("{ADR}: {msg}"));
        }
    };
    need(
        &mut errors,
        text.contains("Decided in #1121")
            && text.contains("dune-core")
            && text.contains("pause and resume"),
        "expected choice 1: dune-core engine with pause and resume (#1121)",
    );
    need(
        &mut errors,
        text.contains("ECL-2.0") && text.contains("BSIM4") && text.contains("licence exception"),
        "expected choice 2: ECL-2.0 BSIM4 licence exception (#1121)",
    );
    need(
        &mut errors,
        text.contains("BSIM Research Group") || text.contains("UC Berkeley"),
        "expected UC Berkeley BSIM3 terms acceptance (#1121)",
    );
    need(
        &mut errors,
        text.contains("Levels 1 to 3")
            && text.contains("published list")
            && text.contains("refused"),
        "expected choice 3: levels 1 to 3 with a published refusal list (#1121)",
    );
    need(
        &mut errors,
        text.contains("fingerprint")
            && text.contains("shared or published project")
            && text.contains("author's own saved project"),
        "expected choice 4: fingerprint in shared projects, file text allowed locally (#1121)",
    );
    need(
        &mut errors,
        text.contains("never shipped")
            && text.contains("outside the product")
            && text.contains("reference numbers")
            && text.contains("test tooling"),
        "expected choice 5: reference simulator outside the product for test numbers only (#1121)",
    );
    need(
        &mut errors,
        text.contains("vendor/dune-core") && text.contains("#1161"),
        "expected choice 6: vendored engine under vendor/dune-core with long run open (#1161)",
    );
    need(
        &mut errors,
        !text.contains("Still open in #1121"),
        "must not list #1121 choices as still open",
    );
    need(
        &mut errors,
        text.contains("no longer holds"),
        "expected section 8 update that a dependency option exists",
    );
    need(
        &mut errors,
        section_one_scope(&text),
        "section 1 must point transient and AC scope to section 10, not an external engine only",
    );
    need(
        &mut errors,
        section_seven_superseded(&text),
        "section 7 must mark transient and AC as superseded by section 10",
    );
    errors
}

fn section_one_scope(text: &str) -> bool {
    let Some(end) = text.find("## 2.") else {
        return false;
    };
    let head = &text[..end];
    head.contains("section 10")
        && head.contains("#1121")
        && !head.contains("leaves transient work to whichever engine the user already trusts")
}

fn section_seven_superseded(text: &str) -> bool {
    let Some(start) = text.find("## 7. Out of version one") else {
        return false;
    };
    let rest = &text[start..];
    let end = rest.find("## 8.").unwrap_or(rest.len());
    let body = &rest[..end];
    body.contains("Superseded")
        && body.contains("section 10")
        && body.contains("#1121")
        && body.contains("Level 2")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_adr_pins() -> &'static str {
        "Decided in #1121: dune-core pause and resume\n\
         ECL-2.0 BSIM4 licence exception\n\
         UC Berkeley BSIM Research Group\n\
         Levels 1 to 3 published list refused\n\
         fingerprint shared or published project author's own saved project\n\
         never shipped outside the product reference numbers test tooling\n\
         vendor/dune-core #1161\n\
         no longer holds\n"
    }

    #[test]
    fn docs_check_simulation_decision_reads_adr_from_disk() -> Result<(), String> {
        check(&crate::root()?)
    }

    #[test]
    fn missing_full_support_levels_fails() -> Result<(), String> {
        let sample = sample_adr_pins().replace("Levels 1 to 3", "");
        let errs = check_text(&sample);
        if errs.iter().any(|e| e.contains("choice 3")) {
            Ok(())
        } else {
            Err(format!("expected choice 3 error, got {errs:?}"))
        }
    }

    #[test]
    fn still_open_wording_fails() -> Result<(), String> {
        let sample = format!("{}\nStill open in #1121\n", sample_adr_pins());
        let errs = check_text(&sample);
        if errs.iter().any(|e| e.contains("still open")) {
            Ok(())
        } else {
            Err(format!("expected still open error, got {errs:?}"))
        }
    }

    #[test]
    fn missing_vendor_path_fails() -> Result<(), String> {
        let sample = sample_adr_pins().replace("vendor/dune-core", "");
        let errs = check_text(&sample);
        if errs.iter().any(|e| e.contains("choice 6")) {
            Ok(())
        } else {
            Err(format!("expected choice 6 error, got {errs:?}"))
        }
    }

    fn adr_with_scope_sections(section_one: &str, section_seven_body: &str) -> String {
        format!(
            "## 1. Decision\n{section_one}\n## 2.\n{}\n## 7. Out of version one\n{section_seven_body}\n## 8.\n",
            sample_adr_pins()
        )
    }

    #[test]
    fn external_engine_transient_wording_in_section_one_fails() -> Result<(), String> {
        let sample = adr_with_scope_sections(
            "leaves transient work to whichever engine the user already trusts",
            "Superseded section 10 #1121 Level 2",
        );
        let errs = check_text(&sample);
        if errs.iter().any(|e| e.contains("section 1")) {
            Ok(())
        } else {
            Err(format!("expected section 1 error, got {errs:?}"))
        }
    }

    #[test]
    fn section_seven_without_superseded_fails() -> Result<(), String> {
        let sample = adr_with_scope_sections(
            "section 10 (#1121) transient and AC",
            "- Transient only SPICE hand-off",
        );
        let errs = check_text(&sample);
        if errs.iter().any(|e| e.contains("section 7")) {
            Ok(())
        } else {
            Err(format!("expected section 7 error, got {errs:?}"))
        }
    }
}
