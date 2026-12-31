//! Content checks for simulation decision choices in docs/adr-0001-simulation.md.
//!
//! # Rules
//! - Checks are pure over file text; `check` is the only place that reads the repo root.
//! - Choices 1 to 6 match only inside section 10; section 8 and the global guards use the full file.
//!
//! # Dependencies
//! - docs/adr-0001-simulation.md
//! - docs/doc-standard.md
//!
//! # Do not
//! - Call the network from CI; match on fixed substrings from the decision record.
//! - Match choice substrings outside section 10; earlier sections mention the same names.
use std::path::Path;

const ADR: &str = "docs/adr-0001-simulation.md";
const SECTION_10_MARKER: &str = "## 10.";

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

/// Section 10 body only, from its heading through the next `##` heading or EOF.
fn section_10(text: &str) -> Option<&str> {
    let start = text.find(SECTION_10_MARKER)?;
    let after_heading = &text[start..];
    let body_start = after_heading.find('\n').map(|i| i + 1).unwrap_or(0);
    let body = &after_heading[body_start..];
    let end = body.find("\n## ").unwrap_or(body.len());
    Some(body[..end].trim())
}

fn check_text(text: &str) -> Vec<String> {
    let mut errors = Vec::new();
    let need = |errors: &mut Vec<String>, ok: bool, msg: &str| {
        if !ok {
            errors.push(format!("{ADR}: {msg}"));
        }
    };
    let Some(section) = section_10(text) else {
        errors.push(format!("{ADR}: missing section 10 heading"));
        return errors;
    };
    need(
        &mut errors,
        section.contains("Decided in #1121")
            && section.contains("dune-core")
            && section.contains("pause and resume"),
        "expected choice 1: dune-core engine with pause and resume (#1121)",
    );
    need(
        &mut errors,
        section.contains("ECL-2.0")
            && section.contains("BSIM4")
            && section.contains("licence exception"),
        "expected choice 2: ECL-2.0 BSIM4 licence exception (#1121)",
    );
    need(
        &mut errors,
        section.contains("BSIM Research Group") || section.contains("UC Berkeley"),
        "expected UC Berkeley BSIM3 terms acceptance (#1121)",
    );
    need(
        &mut errors,
        section.contains("Levels 1 to 3")
            && section.contains("published list")
            && section.contains("refused"),
        "expected choice 3: levels 1 to 3 with a published refusal list (#1121)",
    );
    need(
        &mut errors,
        section.contains("fingerprint")
            && section.contains("shared or published project")
            && section.contains("author's own saved project"),
        "expected choice 4: fingerprint in shared projects, file text allowed locally (#1121)",
    );
    need(
        &mut errors,
        section.contains("never shipped")
            && section.contains("outside the product")
            && section.contains("reference numbers")
            && section.contains("test tooling"),
        "expected choice 5: reference simulator outside the product for test numbers only (#1121)",
    );
    need(
        &mut errors,
        section.contains("vendor/dune-core") && section.contains("#1161"),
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
    errors
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_adr_pins() -> String {
        let choices = "Decided in #1121: dune-core pause and resume\n\
         ECL-2.0 BSIM4 licence exception\n\
         UC Berkeley BSIM Research Group\n\
         Levels 1 to 3 published list refused\n\
         fingerprint shared or published project author's own saved project\n\
         never shipped outside the product reference numbers test tooling\n\
         vendor/dune-core #1161\n";
        format!("## 8. Licence\nno longer holds\n\n## 10. The engine\n{choices}")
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

    #[test]
    fn choices_only_outside_section_10_fail() -> Result<(), String> {
        let choices = "Decided in #1121: dune-core pause and resume\n\
             ECL-2.0 BSIM4 licence exception\n\
             UC Berkeley BSIM Research Group\n\
             Levels 1 to 3 published list refused\n\
             fingerprint shared or published project author's own saved project\n\
             never shipped outside the product reference numbers test tooling\n\
             vendor/dune-core #1161\n";
        let misplaced =
            format!("## 8. Licence\n{choices}\nno longer holds\n\n## 10. The engine\nTBD.\n");
        let errs = check_text(&misplaced);
        if errs.iter().any(|e| e.contains("choice 1"))
            && errs.iter().any(|e| e.contains("choice 6"))
        {
            Ok(())
        } else {
            Err(format!(
                "expected choice errors for misplaced text, got {errs:?}"
            ))
        }
    }

    #[test]
    fn section_10_stops_at_the_next_heading() -> Result<(), String> {
        let sample = format!(
            "{}\n## 11. Later\nDecided in #1121: dune-core pause and resume\n",
            sample_adr_pins().replace("Decided in #1121: dune-core pause and resume\n", "",)
        );
        let errs = check_text(&sample);
        if errs.iter().any(|e| e.contains("choice 1")) {
            Ok(())
        } else {
            Err(format!(
                "expected choice 1 error when decision moved to section 11, got {errs:?}"
            ))
        }
    }
}
