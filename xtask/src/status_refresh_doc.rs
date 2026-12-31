//! Keeps the Status data section of `docs/ci.md` aligned with `fetch_snapshot`.
//!
//! # Rules
//! - Every GitHub list path on a cold refresh must be named in `docs/ci.md`.
//! - The doc must say issues and pulls are paged separately.
//! - Every `repos/{repo}/` path template in `fetch_snapshot` must match a `REFRESH_PATH_NEEDLES` entry.
//! - A path matches an entry only when it is equal or adds query parameters; a sub-path is a new request.
//!
//! # Dependencies
//! - docs/ci.md
//! - xtask/src/status_data.rs
//!
//! # Do not
//! - Count warm-cache `since=` requests as separate kinds; the doc covers them as issue pages.
use std::collections::BTreeSet;
use std::path::Path;

const CI_DOC: &str = "docs/ci.md";
const STATUS_DATA_HEADING: &str = "## Status data (`cargo xtask status-data`)";
const STATUS_DATA_RS: &str = "xtask/src/status_data.rs";

/// Path fragments that must appear in `fetch_snapshot` (repo prefix omitted).
pub const REFRESH_PATH_NEEDLES: [&str; 5] = [
    "issues?state=all",
    "pulls?state=closed",
    "actions/workflows/ci.yml/runs",
    "releases?per_page=30",
    "branches/main",
];

/// Fails when the Status data section omits a refresh request kind.
pub fn run(root: &Path) -> Result<(), String> {
    let docs = read(root, CI_DOC)?;
    let status_data = read(root, STATUS_DATA_RS)?;
    let mut problems = check_all(&docs);
    problems.extend(fetch_snapshot_covers_documented_paths(&status_data));
    problems.extend(fetch_snapshot_requests_are_documented(&status_data));
    if problems.is_empty() {
        println!("status refresh docs check passed");
        Ok(())
    } else {
        Err(problems.join("\n"))
    }
}

fn read(root: &Path, rel: &str) -> Result<String, String> {
    let path = root.join(rel);
    std::fs::read_to_string(&path).map_err(|e| format!("{rel}: {e}"))
}

/// Collects every problem so unit tests can call the logic without disk I/O.
pub fn check_all(ci: &str) -> Vec<String> {
    let mut out = Vec::new();
    let section = match status_data_section(ci) {
        Some(s) => s,
        None => {
            out.push(format!("{CI_DOC} missing section `{STATUS_DATA_HEADING}`"));
            return out;
        }
    };
    let phrases: [(&str, &str); 6] = [
        ("issues", "the issues list"),
        ("pulls", "the closed pulls list"),
        (
            "paged separately",
            "that issues and pulls are paged separately",
        ),
        ("workflow runs", "workflow runs"),
        ("releases", "releases"),
        ("`main` branch", "the main branch tip"),
    ];
    for (needle, label) in phrases {
        if !section.contains(needle) {
            out.push(format!(
                "{CI_DOC} Status data section must mention {label} (`{needle}`)"
            ));
        }
    }
    out
}

/// The `## Status data` section through the next top-level `##` heading.
fn status_data_section(ci: &str) -> Option<&str> {
    let start = ci.find(STATUS_DATA_HEADING)?;
    let rest = &ci[start + STATUS_DATA_HEADING.len()..];
    let end = rest.find("\n## ").unwrap_or(rest.len());
    Some(&rest[..end])
}

/// True when `status_data.rs` still references every path the doc must list.
pub fn fetch_snapshot_covers_documented_paths(status_data_rs: &str) -> Vec<String> {
    let mut out = Vec::new();
    for needle in REFRESH_PATH_NEEDLES {
        if !status_data_rs.contains(needle) {
            out.push(format!(
                "{STATUS_DATA_RS} no longer references `{needle}`; update {CI_DOC} and this check"
            ));
        }
    }
    out
}

/// Fails when `fetch_snapshot` introduces a GitHub path with no `REFRESH_PATH_NEEDLES` entry.
pub fn fetch_snapshot_requests_are_documented(status_data_rs: &str) -> Vec<String> {
    let body = match fetch_snapshot_body(status_data_rs) {
        Some(b) => b,
        None => {
            return vec![format!("{STATUS_DATA_RS} missing `fn fetch_snapshot`")];
        }
    };
    let kinds = request_kinds_in_fetch_snapshot(body);
    let mut out = Vec::new();
    for kind in kinds {
        if !REFRESH_PATH_NEEDLES
            .iter()
            .any(|needle| is_same_request(kind, needle))
        {
            out.push(format!(
                "{STATUS_DATA_RS} `fetch_snapshot` uses `{kind}` with no entry in REFRESH_PATH_NEEDLES; update {CI_DOC} and this module"
            ));
        }
    }
    out
}

/// True when `path` is `needle` itself or `needle` with more query parameters.
///
/// A longer path such as `branches/main/protection` is another endpoint, so it does not match.
fn is_same_request(path: &str, needle: &str) -> bool {
    let separator = if needle.contains('?') { '&' } else { '?' };
    path.strip_prefix(needle)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(separator))
}

/// The `fetch_snapshot` function body, including its outer braces.
fn fetch_snapshot_body(src: &str) -> Option<&str> {
    let start = src.find("fn fetch_snapshot")?;
    let open = src[start..].find('{')? + start;
    let mut i = open;
    let mut depth = 0;
    while i < src.len() {
        let b = src.as_bytes()[i];
        if b == b'"' {
            i += 1;
            while i < src.len() {
                let c = src.as_bytes()[i];
                if c == b'\\' {
                    i = i.saturating_add(2);
                    continue;
                }
                if c == b'"' {
                    i += 1;
                    break;
                }
                i += 1;
            }
            continue;
        }
        if b == b'{' {
            depth += 1;
        } else if b == b'}' {
            depth -= 1;
            if depth == 0 {
                return Some(&src[open..=i]);
            }
        }
        i += 1;
    }
    None
}

/// Distinct path templates after `repos/{repo}/` inside `fetch_snapshot`, placeholders included.
fn request_kinds_in_fetch_snapshot(body: &str) -> BTreeSet<&str> {
    const PREFIX: &str = "repos/{repo}/";
    let mut kinds = BTreeSet::new();
    let mut search = body;
    while let Some(idx) = search.find(PREFIX) {
        let tail = &search[idx + PREFIX.len()..];
        let end = tail.find('"').unwrap_or(tail.len());
        kinds.insert(&tail[..end]);
        search = &tail[end..];
    }
    kinds
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    const SAMPLE_SECTION: &str = r#"
- Offline by default. `--refresh` rewrites the snapshot with one GitHub API request per 100
  issues and pulls on a cold cache (issues and pulls are paged separately, so each list
  needs at least one request), plus one request each for workflow runs, releases and the
  `main` branch.
"#;

    #[test]
    fn a_complete_status_data_section_passes() {
        let ci = format!("{STATUS_DATA_HEADING}\n{SAMPLE_SECTION}\n## Other\n");
        assert!(check_all(&ci).is_empty());
    }

    #[test]
    fn a_missing_main_branch_phrase_fails() {
        let bad = SAMPLE_SECTION.replace("`main` branch", "");
        let ci = format!("{STATUS_DATA_HEADING}\n{bad}\n");
        let problems = check_all(&ci);
        assert!(
            problems.iter().any(|p| p.contains("main branch")),
            "{problems:?}"
        );
    }

    #[test]
    fn each_documented_fragment_still_matches_fetch_snapshot() -> Result<(), String> {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let src = std::fs::read_to_string(root.join("src/status_data.rs"))
            .map_err(|e| format!("status_data.rs: {e}"))?;
        let problems = fetch_snapshot_covers_documented_paths(&src);
        if problems.is_empty() {
            Ok(())
        } else {
            Err(problems.join("\n"))
        }
    }

    #[test]
    fn adding_a_fetch_snapshot_request_without_updating_the_check_fails() {
        let snippet = r#"
fn fetch_snapshot(
    client: &mut dyn ApiClient,
    repo: &str,
    fetched_at: &str,
    root: &Path,
) -> Result<(Value, RequestStats), String> {
    let _ = format!("repos/{repo}/issues?state=all");
    let _ = format!("repos/{repo}/pulls?state=closed");
    let _ = format!("repos/{repo}/milestones?per_page=30");
    Ok((json!({}), RequestStats::default()))
}
"#;
        let problems = fetch_snapshot_requests_are_documented(snippet);
        assert!(
            problems
                .iter()
                .any(|p| p.contains("milestones") && p.contains(CI_DOC)),
            "{problems:?}"
        );
    }

    #[test]
    fn a_request_below_a_listed_path_fails() {
        for path in [
            "branches/main/protection",
            "branches/main{suffix}",
            "actions/workflows/ci.yml/runs/{id}/jobs",
        ] {
            let snippet =
                format!("fn fetch_snapshot() {{ let _ = format!(\"repos/{{repo}}/{path}\"); }}");
            let problems = fetch_snapshot_requests_are_documented(&snippet);
            assert!(
                problems.len() == 1 && problems.iter().all(|p| p.contains(path)),
                "{path}: {problems:?}"
            );
        }
    }

    #[test]
    fn more_query_parameters_on_a_listed_path_pass() {
        for path in [
            "branches/main",
            "issues?state=all&since={since_ts}",
            "actions/workflows/ci.yml/runs?branch=main&per_page=100",
        ] {
            let snippet =
                format!("fn fetch_snapshot() {{ let _ = format!(\"repos/{{repo}}/{path}\"); }}");
            let problems = fetch_snapshot_requests_are_documented(&snippet);
            assert!(problems.is_empty(), "{path}: {problems:?}");
        }
    }

    #[test]
    fn current_status_data_and_ci_md_pass_the_refresh_doc_check() -> Result<(), String> {
        let xtask = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let repo = xtask
            .parent()
            .ok_or_else(|| "xtask manifest has no parent".to_string())?;
        run(repo)
    }
}
