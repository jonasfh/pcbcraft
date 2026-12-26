//! Issue numbers cited in a few repo docs must match the fork tracker.
//!
//! # Rules
//! - Checks are pure over file text; `run` is the only place that reads the repo root.
//! - Stale numbers from before the tracker move fail the check.
//!
//! # Dependencies
//! - docs/assistant-backends.md
//! - CONTRIBUTING.md
//! - docs/doc-standard.md
//!
//! # Do not
//! - Call the GitHub API from CI; use a fixed allow list per file.
use std::path::Path;

const ASSISTANT_BACKENDS: &str = "docs/assistant-backends.md";
const CONTRIBUTING: &str = "CONTRIBUTING.md";
const REPORTER_HEADING: &str = "### Reporter";

/// Issue numbers that used to mean assistant wire work but now name unrelated issues.
const STALE_ASSISTANT_ISSUES: [u64; 5] = [472, 473, 474, 475, 633];

/// Issue numbers allowed in `docs/assistant-backends.md`.
const ALLOWED_ASSISTANT_ISSUES: [u64; 2] = [213, 378];

/// Every `#N` in text, in order, without duplicates.
fn issue_refs(text: &str) -> Vec<u64> {
    let mut out = Vec::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '#' {
            let mut j = i + 1;
            let mut n = String::new();
            while j < chars.len() && chars[j].is_ascii_digit() {
                n.push(chars[j]);
                j += 1;
            }
            if let Ok(v) = n.parse::<u64>()
                && v > 0
                && !out.contains(&v)
            {
                out.push(v);
            }
            i = j.max(i + 1);
        } else {
            i += 1;
        }
    }
    out
}

/// The Reporter subsection of CONTRIBUTING, up to the next `###` heading.
fn reporter_section<'a>(text: &'a str) -> Option<&'a str> {
    let start = text.find(REPORTER_HEADING)?;
    let after = &text[start + REPORTER_HEADING.len()..];
    let end = after
        .find("\n### ")
        .map(|off| off)
        .unwrap_or(after.len());
    Some(&after[..end])
}

/// Validates cited issue numbers in the scoped docs.
pub fn check(root: &Path) -> Result<(), String> {
    let mut errors = Vec::new();
    errors.extend(check_assistant_backends(
        &read(root, ASSISTANT_BACKENDS)?,
    ));
    errors.extend(check_contributing_reporter(
        &read(root, CONTRIBUTING)?,
    ));
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("\n"))
    }
}

fn read(root: &Path, rel: &str) -> Result<String, String> {
    let path = root.join(rel);
    std::fs::read_to_string(&path).map_err(|e| format!("{rel}: {e}"))
}

fn check_assistant_backends(text: &str) -> Vec<String> {
    let refs = issue_refs(text);
    let mut errors = Vec::new();
    for stale in STALE_ASSISTANT_ISSUES {
        if refs.contains(&stale) {
            errors.push(format!(
                "{ASSISTANT_BACKENDS}: cites stale issue #{stale} from the old tracker"
            ));
        }
    }
    for n in refs {
        if !ALLOWED_ASSISTANT_ISSUES.contains(&n) {
            errors.push(format!(
                "{ASSISTANT_BACKENDS}: issue #{n} is not on the allow list for this doc"
            ));
        }
    }
    if !text.contains("#213") {
        errors.push(format!(
            "{ASSISTANT_BACKENDS}: expected a citation of issue #213 for local server presets"
        ));
    }
    if !text.contains("#378") {
        errors.push(format!(
            "{ASSISTANT_BACKENDS}: expected a citation of issue #378 for the wire-format audit"
        ));
    }
    errors
}

fn check_contributing_reporter(text: &str) -> Vec<String> {
    let mut errors = Vec::new();
    let Some(section) = reporter_section(text) else {
        return vec![format!("{CONTRIBUTING}: missing {REPORTER_HEADING} section")];
    };
    if section.contains("status epic #95") || section.contains("program status epic #95") {
        errors.push(format!(
            "{CONTRIBUTING}: Reporter section still cites status epic #95; use #4"
        ));
    }
    if !section.contains("program status epic #4") {
        errors.push(format!(
            "{CONTRIBUTING}: Reporter section must cite the program status epic #4"
        ));
    }
    let refs = issue_refs(section);
    if refs.len() != 1 || refs[0] != 4 {
        errors.push(format!(
            "{CONTRIBUTING}: Reporter section must cite only issue #4, found {refs:?}"
        ));
    }
    errors
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reporter_section_stops_at_the_next_heading() {
        let text = "### Reporter\nline #4\n\n### Worker\n#95\n";
        let section = reporter_section(text).expect("section");
        assert!(section.contains("#4"));
        assert!(!section.contains("#95"));
    }

    #[test]
    fn stale_assistant_numbers_fail() {
        let bad = "| OpenAI | #472 |\n";
        let errs = check_assistant_backends(bad);
        assert!(errs.iter().any(|e| e.contains("472")));
    }

    #[test]
    fn reporter_must_use_status_epic_four() {
        let bad = "4. Add the new issue to the program status epic #95.\n";
        assert!(!check_contributing_reporter(bad).is_empty());
        let ok = "### Reporter\n4. Add the new issue to the program status epic #4.\n### Worker\n";
        assert!(check_contributing_reporter(ok).is_empty());
    }
}