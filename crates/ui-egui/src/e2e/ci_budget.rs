//! Checks the hosted E2E slow tests stay within half of the CI slow timeout.
//!
//! # Contract
//! - `.config/nextest.toml` sets the hosted runner slow limit to five 60 s periods.
//! - Walk and configuration-proof tests are split so each shard stays under half of that.
use super::audit::WalkShard;

/// Default profile `slow-timeout.terminate-after` on hosted runners (see `.config/nextest.toml`).
const HOSTED_SLOW_PERIODS: u32 = 5;
const HOSTED_SLOW_PERIOD_SECS: u64 = 60;
const MAX_PAGES_PER_WALK_SHARD: usize = 12;

const WALK_TESTS: [&str; 3] = [
    "e2e::audit::e2e_audit_walk_tabs",
    "e2e::audit::e2e_audit_walk_analyze",
    "e2e::audit::e2e_audit_walk_library",
];

const CONFIG_PROOF_TESTS: [&str; 3] = [
    "e2e::config_proof::the_ui_suite_leaves_the_real_configuration_folder_untouched_board_files_settings",
    "e2e::config_proof::the_ui_suite_leaves_the_real_configuration_folder_untouched_datasheet_online_tours",
    "e2e::config_proof::the_library_stories_leave_the_real_configuration_folder_untouched",
];

const RETIRED_SLOW_TESTS: [&str; 2] = [
    "tests::the_ui_suite_leaves_the_real_configuration_folder_untouched",
    "e2e_audit_walk",
];

struct SlowOverride {
    filter: String,
    terminate_after: u32,
}

fn repo_root() -> Result<std::path::PathBuf, String> {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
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
            if in_override {
                if let Some(periods) = terminate_after {
                    out.push(SlowOverride {
                        filter: filter.clone(),
                        terminate_after: periods,
                    });
                }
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
    if in_override {
        if let Some(periods) = terminate_after {
            out.push(SlowOverride {
                filter,
                terminate_after: periods,
            });
        }
    }
    out
}

fn expected_filter(full_name: &str) -> String {
    format!("test(={full_name})")
}

#[test]
fn neither_slow_e2e_test_exceeds_half_the_hosted_runner_time_limit() -> Result<(), String> {
    let hosted_limit_secs = u64::from(HOSTED_SLOW_PERIODS) * HOSTED_SLOW_PERIOD_SECS;
    let half_hosted_secs = hosted_limit_secs / 2;
    let nextest = std::fs::read_to_string(repo_root()?.join(".config/nextest.toml"))
        .map_err(|e| e.to_string())?;
    for name in RETIRED_SLOW_TESTS {
        if nextest.contains(&format!("test(={name})")) {
            return Err(format!(
                "nextest still lists the retired slow test {name}; use split tests instead"
            ));
        }
    }
    for shard in WalkShard::ALL {
        if shard.page_count() > MAX_PAGES_PER_WALK_SHARD {
            return Err(format!(
                "walk shard {shard:?} paints {} pages; keep each shard at or below {MAX_PAGES_PER_WALK_SHARD}",
                shard.page_count()
            ));
        }
    }
    let overrides = profile_ci_overrides(&nextest);
    for test in WALK_TESTS.into_iter().chain(CONFIG_PROOF_TESTS) {
        let want = expected_filter(test);
        let entry = overrides
            .iter()
            .find(|o| o.filter == want)
            .ok_or_else(|| format!("missing nextest ci override with filter {want}"))?;
        let kill_secs = u64::from(entry.terminate_after) * HOSTED_SLOW_PERIOD_SECS;
        if kill_secs > hosted_limit_secs {
            return Err(format!(
                "{test} may run {kill_secs} s before nextest kills it; the hosted limit is {hosted_limit_secs} s"
            ));
        }
        let runtime_budget_secs = kill_secs / 2;
        if runtime_budget_secs > half_hosted_secs {
            return Err(format!(
                "{test} allows {runtime_budget_secs} s of runtime (half of its {kill_secs} s cap); the issue budget is {half_hosted_secs} s"
            ));
        }
        if kill_secs < half_hosted_secs {
            return Err(format!(
                "{test} caps at {kill_secs} s; the slow-timeout must allow at least {half_hosted_secs} s on hosted runners"
            ));
        }
    }
    Ok(())
}
