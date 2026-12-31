//! Hosted E2E slow tests must finish within half of their nextest slow timeout.
//!
//! The E2E gate reads JUnit reports the shards left under `target/e2e-shards`.
//!
//! # Contract
//! - `.config/nextest.toml` `[profile.ci]` slow limits and overrides for each slow test.
//! - `crates/ui-egui/src/e2e/audit.rs` and `config_proof.rs` name the slow tests.
//!
//! # Do not
//! - Infer runtime from page counts or story filters alone.
use crate::ci_select::{Plan, Stories};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const HOSTED_SLOW_PERIOD_SECS: u64 = 60;

/// Full test names in the `ui-egui` integration test binary (JUnit `name` attribute).
const SLOW_WALK: &[&str] = &[
    "e2e_audit_walk_tabs",
    "e2e_audit_walk_analyze_scope",
    "e2e_audit_walk_analyze_rest",
    "e2e_audit_walk_library",
];

const SLOW_CONFIG_PROOF: &[&str] = &[
    "the_ui_suite_leaves_the_real_configuration_folder_untouched_board3d",
    "the_ui_suite_leaves_the_real_configuration_folder_untouched_files_settings",
    "the_ui_suite_leaves_the_real_configuration_folder_untouched_datasheet_online_tours",
    "the_library_stories_leave_the_real_configuration_folder_untouched",
];

const RETIRED_SLOW: &[&str] = &[
    "e2e_audit_walk",
    "the_ui_suite_leaves_the_real_configuration_folder_untouched",
];

struct SlowOverride {
    filter: String,
    terminate_after: u32,
}

fn repo_root() -> Result<PathBuf, String> {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .canonicalize()
        .map_err(|e| e.to_string())
}

fn profile_ci_overrides(text: &str) -> Vec<SlowOverride> {
    let mut out = Vec::new();
    let mut in_override = false;
    let mut filter = String::new();
    let mut terminate_after = None::<u32>;
    for line in text.lines() {
        let line = line.trim();
        if line == "[[profile.ci.overrides]]" {
            if in_override && let Some(periods) = terminate_after {
                out.push(SlowOverride {
                    filter: filter.clone(),
                    terminate_after: periods,
                });
            }
            in_override = true;
            filter.clear();
            terminate_after = None;
            continue;
        }
        if in_override {
            if let Some(rest) = line.strip_prefix("filter = ") {
                filter = rest.trim().trim_matches('"').to_owned();
            } else if let Some(rest) = line.strip_prefix("slow-timeout = ") {
                let after = rest.split("terminate-after").nth(1).unwrap_or_default();
                let digits: String = after.chars().filter(|c| c.is_ascii_digit()).collect();
                terminate_after = digits.parse().ok();
            } else if line.starts_with('[') {
                if let Some(periods) = terminate_after {
                    out.push(SlowOverride {
                        filter: filter.clone(),
                        terminate_after: periods,
                    });
                }
                in_override = false;
            }
        }
    }
    if in_override && let Some(periods) = terminate_after {
        out.push(SlowOverride {
            filter,
            terminate_after: periods,
        });
    }
    out
}

fn slow_kill_secs(test: &str, overrides: &[SlowOverride]) -> Result<u64, String> {
    let want = format!("test(=e2e::audit::{test})");
    let want_proof = format!("test(=e2e::config_proof::{test})");
    let entry = overrides
        .iter()
        .find(|o| o.filter == want || o.filter == want_proof)
        .ok_or_else(|| format!("missing nextest ci override for slow test {test}"))?;
    Ok(u64::from(entry.terminate_after) * HOSTED_SLOW_PERIOD_SECS)
}

fn testcase_times(junit: &str) -> Result<BTreeMap<String, f64>, String> {
    let mut out = BTreeMap::new();
    for line in junit.lines() {
        let Some(attributes) = line.trim_start().strip_prefix("<testcase ") else {
            continue;
        };
        let name = attribute(attributes, "name")?;
        let time: f64 = attribute(attributes, "time")?
            .parse()
            .map_err(|_| format!("bad time on {name}: {attributes}"))?;
        out.insert(name, time);
    }
    Ok(out)
}

fn attribute(attributes: &str, key: &str) -> Result<String, String> {
    attributes
        .split_once(&format!("{key}=\""))
        .and_then(|(_, rest)| rest.split_once('"'))
        .map(|(value, _)| value.to_string())
        .ok_or_else(|| format!("a test case without {key}: {attributes}"))
}

fn junit_paths(shard_dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut paths = Vec::new();
    if !shard_dir.is_dir() {
        return Ok(paths);
    }
    for entry in
        std::fs::read_dir(shard_dir).map_err(|e| format!("{}: {e}", shard_dir.display()))?
    {
        let entry = entry.map_err(|e| e.to_string())?;
        let junit = entry.path().join("junit.xml");
        if junit.is_file() {
            paths.push(junit);
        }
    }
    paths.sort();
    Ok(paths)
}

fn merged_times(paths: &[PathBuf]) -> Result<BTreeMap<String, f64>, String> {
    let mut out = BTreeMap::new();
    for path in paths {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        for (name, secs) in testcase_times(&text)? {
            out.insert(name, secs);
        }
    }
    Ok(out)
}

fn required_slow_tests(plan: &Plan) -> Vec<&'static str> {
    if plan.stories == Stories::None {
        return Vec::new();
    }
    let mut names: Vec<&str> = SLOW_WALK.to_vec();
    if plan.stories == Stories::All {
        names.extend(SLOW_CONFIG_PROOF);
        return names;
    }
    // Stories::Some: configuration proofs run when a touched module is in CONFIG_PROOF_COVERS.
    if crate::ci_select::CONFIG_PROOF_COVERS
        .iter()
        .any(|module| plan_story_modules(plan).contains(module))
    {
        names.extend(SLOW_CONFIG_PROOF);
    }
    names
}

fn plan_story_modules(plan: &Plan) -> Vec<&str> {
    match &plan.stories {
        Stories::Some(modules) => modules.iter().map(String::as_str).collect(),
        Stories::All | Stories::None => Vec::new(),
    }
}

/// Fails when a slow test that should run exceeded half of its nextest slow cap.
pub fn check_gate(plan: &Plan, shard_dir: &Path) -> Result<(), String> {
    let required = required_slow_tests(plan);
    if required.is_empty() {
        return Ok(());
    }
    let nextest = std::fs::read_to_string(repo_root()?.join(".config/nextest.toml"))
        .map_err(|e| e.to_string())?;
    for name in RETIRED_SLOW {
        if nextest.contains(&format!("test(={name})")) {
            return Err(format!(
                "nextest still lists the retired slow test {name}; use split tests instead"
            ));
        }
    }
    let overrides = profile_ci_overrides(&nextest);
    let paths = junit_paths(shard_dir)?;
    if paths.is_empty() {
        return Err(format!(
            "no JUnit reports under {}; the E2E shards must leave junit.xml with their logs",
            shard_dir.display()
        ));
    }
    let times = merged_times(&paths)?;
    let mut problems = Vec::new();
    for test in required {
        let Some(&secs) = times.get(test) else {
            problems.push(format!(
                "{test} did not run in this E2E pass but the plan required it"
            ));
            continue;
        };
        let kill_secs = slow_kill_secs(test, &overrides)?;
        let budget = kill_secs / 2;
        if secs > budget as f64 {
            problems.push(format!(
                "{test} took {secs:.1} s on the hosted runner; half of its {kill_secs} s slow cap is {budget} s"
            ));
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ci_select::Plan;

    #[test]
    fn a_slow_test_over_half_the_cap_fails() -> Result<(), String> {
        let junit = r#"<testsuites>
          <testcase name="e2e_audit_walk_tabs" classname="pcbcraft-ui-egui" time="95"/>
        </testsuites>"#;
        let overrides = vec![SlowOverride {
            filter: "test(=e2e::audit::e2e_audit_walk_tabs)".into(),
            terminate_after: 3,
        }];
        let kill = slow_kill_secs("e2e_audit_walk_tabs", &overrides)?;
        let times = testcase_times(junit)?;
        let secs = times["e2e_audit_walk_tabs"];
        assert!(secs > (kill / 2) as f64);
        Ok(())
    }

    #[test]
    fn a_missing_required_test_is_caught() -> Result<(), String> {
        let dir = std::env::temp_dir().join(format!("e2e-budget-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("e2e-shard-1")).map_err(|e| e.to_string())?;
        std::fs::write(
            dir.join("e2e-shard-1/junit.xml"),
            r#"<testcase name="other" classname="x" time="1"/>"#,
        )
        .map_err(|e| e.to_string())?;
        let plan = Plan::full("test");
        let err = match check_gate(&plan, &dir) {
            Ok(()) => return Err("expected the gate to fail on a missing slow test".into()),
            Err(msg) => msg,
        };
        assert!(err.contains("did not run"), "unexpected error: {err}");
        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }
}
